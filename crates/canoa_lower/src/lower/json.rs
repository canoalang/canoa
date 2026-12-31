//! The made functions of `json.encode` and `json.decode` (prelude 17): each type that the module encodes or
//! decodes gets one private writer or reader, the same on every target.
//!
//! A reader gets the parsed text and the number of a value in it. The runtime keeps the first error.
use super::equality::{
    BOOL, binary, boolean, conditional, expr, project, read, returned, variant_test,
};
use super::*;
use canoa_base::Fixed;

const VOID: i::TypeId = i::TypeId(0);
const INT: i::TypeId = i::TypeId(3);
const STRING: i::TypeId = i::TypeId(5);

/// The place of a call of a made function, until the function has its item.
const FIRST: u32 = u32::MAX - (1 << 24);

/// What `JsonOpen` expects; a tuple gives its number of elements.
const ARRAY: i128 = -1;
const MAP: i128 = -2;
const OBJECT: i128 = -3;

fn origin() -> i::Origin {
    i::Origin::Made(Span::default())
}
fn literal(value: i128) -> i::Expr {
    expr(i::ExprKind::Lit(i::Lit::Int(value)), INT, origin())
}
fn text(value: &str) -> i::Expr {
    expr(
        i::ExprKind::Lit(i::Lit::Str(value.into())),
        STRING,
        origin(),
    )
}
fn null(ty: i::TypeId) -> i::Expr {
    expr(i::ExprKind::Lit(i::Lit::Null), ty, origin())
}
fn made_call(key: i::Intrinsic, args: Vec<i::Expr>, ty: i::TypeId) -> i::Expr {
    let args = args.into_iter().map(i::Arg::Value).collect();
    expr(
        i::ExprKind::call(call(i::Callee::Intrinsic(key), args, false, false)),
        ty,
        origin(),
    )
}
fn place(local: i::LocalId) -> i::Place {
    i::Place {
        root: i::Root::Local(local),
        steps: Vec::new(),
    }
}
fn when(cond: i::Expr, then: Vec<i::Stmt>, els: Vec<i::Stmt>) -> i::Stmt {
    stmt(
        i::StmtKind::If {
            cond,
            then: i::Block { stmts: then },
            els: i::Block { stmts: els },
        },
        origin(),
    )
}
/// The name of a field or a variant in the text.
fn spelled(name: &i::Name) -> &str {
    match name {
        i::Name::User(name) => name,
        _ => unreachable!("a declared name"),
    }
}

/// The type parameters of a function, and its parameters that hold the codecs of those with `Json`: for each
/// one a function that encodes a value and a function that reads one.
#[derive(Clone, PartialEq, Default)]
pub(super) struct Scope {
    pub(super) type_params: Vec<i::TypeParam>,
    codecs: Vec<Codecs>,
}

/// The codecs of the type parameter `param`, each with its type.
#[derive(Clone, Copy, PartialEq)]
struct Codecs {
    param: u32,
    encode: (i::LocalId, i::TypeId),
    read: (i::LocalId, i::TypeId),
}

impl Scope {
    /// The codecs in the order of the parameters.
    pub(super) fn codecs(&self, origin: i::Origin) -> impl Iterator<Item = i::Expr> {
        let all = self.codecs.iter().flat_map(|held| [held.encode, held.read]);
        all.map(move |(local, ty)| read(local, ty, origin))
    }

    /// The codec of a type parameter.
    fn codec(&self, ty: &i::Type, kind: i::JsonFn) -> Option<(i::LocalId, i::TypeId)> {
        let i::Type::Param(param) = *ty else {
            return None;
        };
        let held = self.codecs.iter().find(|held| held.param == param)?;
        match kind {
            i::JsonFn::Encode => Some(held.encode),
            i::JsonFn::Read => Some(held.read),
            _ => None,
        }
    }
}

impl Function<'_, '_> {
    /// Adds the parameters that hold the codecs of the type parameters.
    pub(super) fn codec_params(&mut self, type_params: &[i::TypeParam]) -> Vec<i::Param> {
        let scope = self
            .ctx
            .codec_scope(type_params, &mut self.locals, &mut self.temps);
        self.scope = scope;
        self.scope.params()
    }

    /// The codecs that a call with these type arguments passes.
    pub(super) fn codec_args(
        &mut self,
        type_params: &[i::TypeParam],
        type_args: &[i::TypeId],
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) -> Vec<i::Arg> {
        let scope = self.scope.clone();
        let codecs = self
            .ctx
            .codec_values(&scope, type_params, type_args, origin);
        codecs
            .into_iter()
            .map(|codec| {
                // A function of the module needs no name of its own at each call.
                let fixed = matches!(&codec.kind, i::ExprKind::FnRef(_, held) if held.is_empty());
                i::Arg::Value(if fixed { codec } else { self.temp(codec, out) })
            })
            .collect()
    }
}

impl Scope {
    fn params(&self) -> Vec<i::Param> {
        let all = self.codecs.iter().flat_map(|held| [held.encode, held.read]);
        all.map(|(local, _)| i::Param {
            local,
            mode: i::ParamMode::Read,
        })
        .collect()
    }
}

impl Module<'_> {
    fn codec_type(&mut self, kind: i::JsonFn, ty: i::TypeId) -> i::TypeId {
        let (params, result) = match kind {
            i::JsonFn::Encode => (vec![ty], STRING),
            _ => (
                vec![self.json_type("JsonReader"), INT],
                self.json_result(ty),
            ),
        };
        intern(
            &mut self.out,
            i::Type::Fn {
                params,
                result,
                is_async: false,
            },
        )
    }

    fn codec_scope(
        &mut self,
        type_params: &[i::TypeParam],
        locals: &mut IdVec<i::LocalId, i::Local>,
        temps: &mut u32,
    ) -> Scope {
        let mut codecs = Vec::new();
        for (param, declared) in type_params.iter().enumerate() {
            if !declared.constraints.json {
                continue;
            }
            let of = intern(&mut self.out, i::Type::Param(param as u32));
            let [encode, read] = [i::JsonFn::Encode, i::JsonFn::Read].map(|kind| {
                let ty = self.codec_type(kind, of);
                *temps += 1;
                let local = locals.push(i::Local {
                    name: i::Name::Temp {
                        prefix: i::TempPrefix::T,
                        n: *temps,
                    },
                    ty,
                    kind: i::LocalKind::Param,
                    repr: i::LocalRepr::Plain,
                    changed: false,
                    unused: false,
                    counter: None,
                    origin: origin(),
                });
                (local, ty)
            });
            codecs.push(Codecs {
                param: param as u32,
                encode,
                read,
            });
        }
        Scope {
            type_params: type_params.to_vec(),
            codecs,
        }
    }

    /// The codec parameters of a function of another module.
    pub(super) fn codec_params(
        &mut self,
        type_params: &[i::TypeParam],
        locals: &mut IdVec<i::LocalId, i::Local>,
        temps: &mut u32,
    ) -> Vec<i::Param> {
        self.codec_scope(type_params, locals, temps).params()
    }

    fn codec_values(
        &mut self,
        scope: &Scope,
        type_params: &[i::TypeParam],
        type_args: &[i::TypeId],
        origin: i::Origin,
    ) -> Vec<i::Expr> {
        let mut values = Vec::new();
        for (declared, &of) in type_params.iter().zip(type_args) {
            if !declared.constraints.json {
                continue;
            }
            for kind in [i::JsonFn::Encode, i::JsonFn::Read] {
                if let Some((local, ty)) = scope.codec(&self.out.types[of], kind) {
                    values.push(read(local, ty, origin));
                    continue;
                }
                let ty = self.codec_type(kind, of);
                let (item, scope) = self.json_function(kind, of, scope);
                let held = scope.codecs(origin).collect();
                values.push(expr(i::ExprKind::FnRef(item, held), ty, origin));
            }
        }
        values
    }

    /// The made function of `kind` for a type, and the scope that it takes: none for a type without type parameters.
    fn json_function(
        &mut self,
        kind: i::JsonFn,
        ty: i::TypeId,
        scope: &Scope,
    ) -> (i::ItemRef, Scope) {
        let scope = if self.holds_param(ty) {
            scope.clone()
        } else {
            Scope::default()
        };
        let index = self
            .json_fns
            .iter()
            .position(|(had, of, held)| {
                (*had, *of) == (kind, ty) && held.type_params == scope.type_params
            })
            .unwrap_or_else(|| {
                self.json_fns.push((kind, ty, scope.clone()));
                self.json_fns.len() - 1
            });
        (i::ItemRef::Own(i::ItemId(FIRST + index as u32)), scope)
    }

    fn holds_param(&self, ty: i::TypeId) -> bool {
        match &self.out.types[ty] {
            i::Type::Param(_) => true,
            i::Type::Optional(inner) | i::Type::Array(inner) | i::Type::Set(inner) => {
                self.holds_param(*inner)
            }
            i::Type::Map(key, held) => self.holds_param(*key) || self.holds_param(*held),
            i::Type::Tuple(parts)
            | i::Type::Named { args: parts, .. }
            | i::Type::Shape { args: parts, .. } => {
                parts.iter().any(|&part| self.holds_param(part))
            }
            _ => false,
        }
    }

    /// The call of the made function of `kind` for a type, or of the codec that the scope holds.
    pub(super) fn json_call(
        &mut self,
        scope: &Scope,
        kind: i::JsonFn,
        ty: i::TypeId,
        mut args: Vec<i::Arg>,
        result: i::TypeId,
        origin: i::Origin,
    ) -> i::Expr {
        let invocation = if let Some((local, _)) = scope.codec(&self.out.types[ty], kind) {
            call(i::Callee::Local(local), args, false, false)
        } else {
            let (item, scope) = self.json_function(kind, ty, scope);
            args.extend(scope.codecs(origin).map(i::Arg::Value));
            let mut invocation = call(i::Callee::Fn(item), args, false, false);
            invocation.type_args = (0..scope.type_params.len())
                .map(|index| intern(&mut self.out, i::Type::Param(index as u32)))
                .collect();
            invocation.hidden = self.hidden_arguments(&scope.type_params, &invocation.type_args);
            invocation
        };
        expr(i::ExprKind::call(invocation), result, origin)
    }

    /// `Result<T, JsonError>`.
    fn json_result(&mut self, ty: i::TypeId) -> i::TypeId {
        let error = self.json_type("JsonError");
        let def = self
            .sigs
            .prelude_result
            .expect("the prelude declares `Result`");
        let decl = self.declaration(def);
        intern(
            &mut self.out,
            i::Type::Named {
                decl,
                args: vec![ty, error],
            },
        )
    }

    pub(super) fn finish_json(&mut self) {
        let first = self.out.items.len() as u32;
        let mut index = 0;
        // The functions that need the main actor, and the calls between the functions.
        let mut main = Vec::new();
        let mut calls = Vec::new();
        while let Some((kind, ty, held)) = self.json_fns.get(index) {
            let (kind, ty, type_params) = (*kind, *ty, held.type_params.clone());
            let name = i::Name::Made(i::MadeName::Json {
                kind,
                number: index as u32 + 1,
            });
            let codec = Codec {
                ctx: self,
                locals: IdVec::new(),
                temps: 0,
                scope: Scope::default(),
                main: false,
                calls: Vec::new(),
            };
            let (func, needs_main, called) = codec.function(kind, ty, name, &type_params);
            main.push(needs_main);
            calls.push(called);
            self.out.items.push(i::Item {
                attrs: Vec::new(),
                cfg: self.native_type(ty),
                kind: i::ItemKind::Fn(func),
                origin: origin(),
            });
            index += 1;
        }
        while let Some(caller) = (0..index).find(|&caller| {
            !main[caller] && calls[caller].iter().any(|&called: &usize| main[called])
        }) {
            main[caller] = true;
        }
        for (item, _) in self.out.items.as_mut_slice()[first as usize..]
            .iter_mut()
            .zip(main)
            .filter(|(_, main)| *main)
        {
            if let i::ItemKind::Fn(func) = &mut item.kind {
                func.isolation = i::Isolation::MainActor;
            }
        }
        if index > 0 {
            crate::cleanup::remap_references(&mut self.out, &mut |reference| {
                if let i::ItemRef::Own(id) = reference
                    && (FIRST..FIRST + index as u32).contains(&id.0)
                {
                    id.0 = id.0 - FIRST + first;
                }
            });
        }
    }

    pub(super) fn json_type(&mut self, name: &str) -> i::TypeId {
        self.std_type(h::JSON_FILE, name)
    }

    /// A type of a `std` module without type parameters.
    pub(super) fn std_type(&mut self, file: canoa_base::FileId, name: &str) -> i::TypeId {
        let def = *self
            .sigs
            .defs
            .iter()
            .find(|(def, sig)| {
                let opaque = matches!(sig.kind, h::DefKind::Opaque { .. });
                def.file == file && &*sig.name == name && (opaque || self.runtime_data(**def))
            })
            .expect("a type of a `std` module")
            .0;
        self.type_of(&h::Ty::Named(def, Box::new([])))
    }
}

struct Codec<'m, 'a> {
    ctx: &'m mut Module<'a>,
    locals: IdVec<i::LocalId, i::Local>,
    temps: u32,
    scope: Scope,
    /// Whether the function calls a default that needs the main actor.
    main: bool,
    /// The places in `json_fns` of the readers that the function calls.
    calls: Vec<usize>,
}

/// The parameters of a reader, and its result.
#[derive(Clone, Copy)]
struct At {
    reader: i::LocalId,
    at: i::LocalId,
    result: i::TypeId,
}

impl Codec<'_, '_> {
    fn local(&mut self, name: i::Name, ty: i::TypeId, kind: i::LocalKind) -> i::LocalId {
        self.locals.push(i::Local {
            name,
            ty,
            kind,
            repr: i::LocalRepr::Plain,
            changed: false,
            unused: false,
            counter: None,
            origin: origin(),
        })
    }

    fn temp(&mut self, ty: i::TypeId, init: Option<i::Expr>, out: &mut Vec<i::Stmt>) -> i::LocalId {
        self.temps += 1;
        let name = i::Name::Temp {
            prefix: i::TempPrefix::T,
            n: self.temps,
        };
        let local = self.local(name, ty, i::LocalKind::Temp);
        out.push(stmt(i::StmtKind::Let { local, init }, origin()));
        local
    }

    fn read(&self, local: i::LocalId) -> i::Expr {
        read(local, self.locals[local].ty, origin())
    }

    /// The value of a temporary that nothing reads again.
    fn moved(&self, mut value: i::Expr) -> i::Expr {
        if let i::ExprKind::Use { how, .. } = &mut value.kind {
            *how = i::Use::Store(match self.ctx.out.classes[value.ty] {
                i::TypeClass::Plain => i::StoreMark::Plain,
                _ => i::StoreMark::Move,
            });
        }
        value
    }

    fn array(&mut self, element: i::TypeId) -> i::TypeId {
        intern(&mut self.ctx.out, i::Type::Array(element))
    }

    fn optional(&mut self, inner: i::TypeId) -> i::TypeId {
        intern(&mut self.ctx.out, i::Type::Optional(inner))
    }

    fn is_optional(&self, ty: i::TypeId) -> bool {
        matches!(self.ctx.out.types[ty], i::Type::Optional(_))
    }

    /// `Result<T, JsonError>`.
    fn result(&mut self, ty: i::TypeId) -> i::TypeId {
        self.ctx.json_result(ty)
    }

    fn function(
        mut self,
        kind: i::JsonFn,
        ty: i::TypeId,
        name: i::Name,
        type_params: &[i::TypeParam],
    ) -> (i::Func, bool, Vec<usize>) {
        let param = |index| i::Name::Made(i::MadeName::DerivedArg(index));
        let mut stmts = Vec::new();
        self.scope = self
            .ctx
            .codec_scope(type_params, &mut self.locals, &mut self.temps);
        // A function value needs the main actor.
        self.main = !self.scope.codecs.is_empty();
        let (params, result) = match kind {
            i::JsonFn::Encode => {
                let value = self.local(param(0), ty, i::LocalKind::Param);
                let writer = intern(&mut self.ctx.out, i::Type::TextWriter);
                let construct = made_call(i::Intrinsic::TextwriterConstruct, Vec::new(), writer);
                let writer = self.temp(writer, Some(construct), &mut stmts);
                let value_read = self.read(value);
                self.write_all(writer, value_read, &mut stmts);
                let text = made_call(
                    i::Intrinsic::TextwriterToString,
                    vec![self.moved(self.read(writer))],
                    STRING,
                );
                stmts.push(returned(text, origin()));
                (vec![(value, i::ParamMode::Read)], STRING)
            }
            i::JsonFn::Write => {
                let writer = intern(&mut self.ctx.out, i::Type::TextWriter);
                let writer = self.local(param(0), writer, i::LocalKind::Param);
                let value = self.local(param(1), ty, i::LocalKind::Param);
                let value_read = self.read(value);
                self.write_parts(writer, value_read, &mut stmts);
                (
                    vec![(writer, i::ParamMode::Mut), (value, i::ParamMode::Read)],
                    VOID,
                )
            }
            i::JsonFn::Decode => {
                let text = self.local(param(0), STRING, i::LocalKind::Param);
                let reader = self.ctx.json_type("JsonReader");
                let parse = made_call(i::Intrinsic::JsonParse, vec![self.read(text)], reader);
                let reader = self.temp(reader, Some(parse), &mut stmts);
                let result = self.result(ty);
                let call = self.read_call(ty, reader, literal(0), result);
                stmts.push(returned(call, origin()));
                (vec![(text, i::ParamMode::Read)], result)
            }
            i::JsonFn::Body => {
                let bytes = intern(&mut self.ctx.out, i::Type::Bytes);
                let body = self.local(param(0), bytes, i::LocalKind::Param);
                let result = self.result(ty);
                let found = self.optional(STRING);
                let decoded = made_call(i::Intrinsic::StringFromUtf8, vec![self.read(body)], found);
                let decoded = self.temp(found, Some(decoded), &mut stmts);
                let error = self.ctx.json_type("JsonError");
                let fields = [text("invalid UTF-8"), text("$")];
                let fields = fields.into_iter().enumerate();
                let error = i::ExprKind::Record {
                    ty: error,
                    fields: fields
                        .map(|(index, value)| i::FieldInit {
                            field: index as u32,
                            value,
                            from: i::FieldFrom::Written,
                        })
                        .collect(),
                };
                let failed = i::ExprKind::Variant {
                    ty: result,
                    variant: 1,
                    payload: vec![expr(error, self.ctx.json_type("JsonError"), origin())],
                };
                stmts.push(conditional(
                    binary(i::BinOp::Eq, self.read(decoded), null(found), origin()),
                    expr(failed, result, origin()),
                    origin(),
                ));
                let decoded = project(self.read(decoded), i::Step::Unwrap { proved: true }, STRING);
                let args = vec![i::Arg::Value(decoded)];
                let call =
                    self.ctx
                        .json_call(&self.scope, i::JsonFn::Decode, ty, args, result, origin());
                self.called(&call);
                stmts.push(returned(call, origin()));
                (vec![(body, i::ParamMode::Read)], result)
            }
            i::JsonFn::Read => {
                let reader = self.ctx.json_type("JsonReader");
                let reader = self.local(param(0), reader, i::LocalKind::Param);
                let at = self.local(param(1), INT, i::LocalKind::Param);
                let result = self.result(ty);
                let at = At { reader, at, result };
                if let Some(value) = self.read_parts(at, ty, &mut stmts) {
                    let ok = self.ok(at, Some(value));
                    stmts.push(returned(ok, origin()));
                }
                (
                    vec![(reader, i::ParamMode::Read), (at.at, i::ParamMode::Read)],
                    result,
                )
            }
        };
        let params = params
            .into_iter()
            .map(|(local, mode)| i::Param { local, mode })
            .chain(self.scope.params())
            .collect();
        let func = i::Func {
            type_params: type_params.to_vec(),
            name,
            vis: i::Vis::Private,
            params,
            result,
            is_async: false,
            isolation: i::Isolation::Nonisolated,
            kotlin_inline: false,
            recursive: false,
            entry: Default::default(),
            native: None,
            owner: None,
            method: false,
            locals: self.locals,
            labels: IdVec::new(),
            body: i::Block { stmts },
        };
        (func, self.main, self.calls)
    }

    // ----- Encoding -----

    /// Writes the collected pieces of text in one call.
    fn flush(
        &mut self,
        writer: i::LocalId,
        parts: &mut Vec<i::TemplatePart>,
        out: &mut Vec<i::Stmt>,
    ) {
        let parts = std::mem::take(parts);
        let value = match parts.as_slice() {
            [] => return,
            [i::TemplatePart::Text(only)] => text(only),
            [i::TemplatePart::Hole(_)] => match parts.into_iter().next() {
                Some(i::TemplatePart::Hole(only)) => only,
                _ => unreachable!(),
            },
            _ => expr(
                i::ExprKind::template(i::Template {
                    parts,
                    scratch: i::Scratch::default(),
                }),
                STRING,
                origin(),
            ),
        };
        let call = call(
            i::Callee::Intrinsic(i::Intrinsic::TextwriterWrite),
            vec![
                i::Arg::Mut(place(writer), i::MutPass::InPlace),
                i::Arg::Value(value),
            ],
            false,
            false,
        );
        out.push(stmt(
            i::StmtKind::Expr(expr(i::ExprKind::call(call), VOID, origin())),
            origin(),
        ));
    }

    /// Writes one value: a leaf joins the pieces in `parts`, and any other value has its function.
    fn write(
        &mut self,
        writer: i::LocalId,
        value: i::Expr,
        parts: &mut Vec<i::TemplatePart>,
        out: &mut Vec<i::Stmt>,
    ) {
        let ty = value.ty;
        let string = |value| made_call(i::Intrinsic::StringConstruct, vec![value], STRING);
        let quote = |value| made_call(i::Intrinsic::JsonQuote, vec![value], STRING);
        let hole = match self.ctx.out.types[ty] {
            i::Type::Fixed(Fixed::I64 | Fixed::U64) => {
                push_text(parts, "\"");
                parts.push(i::TemplatePart::Hole(string(value)));
                push_text(parts, "\"");
                return;
            }
            i::Type::Float | i::Type::Fixed(Fixed::F32) => {
                // A NaN and the infinities are `null`.
                let difference = expr(
                    i::ExprKind::Binary {
                        op: i::BinOp::Sub,
                        lhs: Box::new(value.clone()),
                        rhs: Box::new(value.clone()),
                        mark: mark(false, false),
                        scratch: i::Scratch::default(),
                    },
                    ty,
                    origin(),
                );
                let zero = expr(i::ExprKind::Lit(i::Lit::Float(0.0)), ty, origin());
                self.flush(writer, parts, out);
                let [then, els] = [string(value), text("null")].map(|value| {
                    let mut parts = vec![i::TemplatePart::Hole(value)];
                    let mut out = Vec::new();
                    self.flush(writer, &mut parts, &mut out);
                    out
                });
                out.push(when(
                    binary(i::BinOp::Eq, difference, zero, origin()),
                    then,
                    els,
                ));
                return;
            }
            i::Type::Bool | i::Type::Int | i::Type::Fixed(_) => string(value),
            i::Type::String => quote(value),
            i::Type::Char => quote(string(value)),
            i::Type::Bytes => made_call(i::Intrinsic::JsonBase64, vec![value], STRING),
            i::Type::Param(_) => {
                let args = vec![i::Arg::Value(value)];
                self.ctx
                    .json_call(&self.scope, i::JsonFn::Encode, ty, args, STRING, origin())
            }
            _ => {
                self.flush(writer, parts, out);
                let args = vec![
                    i::Arg::Mut(place(writer), i::MutPass::InPlace),
                    i::Arg::Value(value),
                ];
                let call =
                    self.ctx
                        .json_call(&self.scope, i::JsonFn::Write, ty, args, VOID, origin());
                out.push(stmt(i::StmtKind::Expr(call), origin()));
                return;
            }
        };
        parts.push(i::TemplatePart::Hole(hole));
    }

    fn write_all(&mut self, writer: i::LocalId, value: i::Expr, out: &mut Vec<i::Stmt>) {
        let mut parts = Vec::new();
        self.write(writer, value, &mut parts, out);
        self.flush(writer, &mut parts, out);
    }

    /// Writes the fields of an object; a field with the value `null` is left out (17.3).
    fn write_fields(
        &mut self,
        writer: i::LocalId,
        fields: Vec<(Box<str>, i::Expr, bool)>,
        mut parts: Vec<i::TemplatePart>,
        mut first: bool,
        out: &mut Vec<i::Stmt>,
    ) {
        // Before the first field that is always written, a local holds the comma.
        let mut comma = None;
        for (name, value, always) in fields {
            let optional = !always && self.is_optional(value.ty);
            let key = format!("\"{name}\":");
            if !optional {
                match (comma, first) {
                    (Some(comma), true) => {
                        parts.push(i::TemplatePart::Hole(self.read(comma)));
                        push_text(&mut parts, &key);
                    }
                    (_, true) => push_text(&mut parts, &key),
                    _ => push_text(&mut parts, &format!(",{key}")),
                }
                first = false;
                self.write(writer, value, &mut parts, out);
                continue;
            }
            self.flush(writer, &mut parts, out);
            let mut then = Vec::new();
            if first {
                let comma = *comma.get_or_insert_with(|| {
                    let local = self.temp(STRING, Some(text("")), out);
                    self.locals[local].changed = true;
                    local
                });
                parts.push(i::TemplatePart::Hole(self.read(comma)));
                push_text(&mut parts, &key);
            } else {
                push_text(&mut parts, &format!(",{key}"));
            }
            let i::Type::Optional(inner) = self.ctx.out.types[value.ty] else {
                unreachable!("an optional field")
            };
            let present = project(value.clone(), i::Step::Unwrap { proved: true }, inner);
            self.write(writer, present, &mut parts, &mut then);
            self.flush(writer, &mut parts, &mut then);
            if let Some(comma) = comma.filter(|_| first) {
                then.push(self.assign(comma, text(",")));
            }
            let absent = null(value.ty);
            out.push(when(
                binary(i::BinOp::Ne, value, absent, origin()),
                then,
                Vec::new(),
            ));
        }
        push_text(&mut parts, "}");
        self.flush(writer, &mut parts, out);
    }

    fn assign(&self, local: i::LocalId, value: i::Expr) -> i::Stmt {
        stmt(
            i::StmtKind::Assign {
                place: place(local),
                op: None,
                value,
                mark: mark(false, false),
                scratch: i::Scratch::default(),
            },
            origin(),
        )
    }

    fn write_parts(&mut self, writer: i::LocalId, value: i::Expr, out: &mut Vec<i::Stmt>) {
        let ty = value.ty;
        match self.ctx.out.types[ty].clone() {
            i::Type::Optional(inner) => {
                let mut present = Vec::new();
                let part = project(value.clone(), i::Step::Unwrap { proved: true }, inner);
                self.write_all(writer, part, &mut present);
                let mut absent = Vec::new();
                self.flush(
                    writer,
                    &mut vec![i::TemplatePart::Text("null".into())],
                    &mut absent,
                );
                out.push(when(
                    binary(i::BinOp::Ne, value, null(ty), origin()),
                    present,
                    absent,
                ));
            }
            i::Type::Array(element) => self.write_list(writer, value, element, out),
            i::Type::Set(element) => {
                let list = self.array(element);
                let values = made_call(i::Intrinsic::SetValues, vec![value], list);
                self.write_list(writer, values, element, out);
            }
            i::Type::Map(key, held) => {
                let pair = intern(&mut self.ctx.out, i::Type::Tuple(vec![key, held]));
                let list = self.array(pair);
                let entries = made_call(i::Intrinsic::MapEntries, vec![value], list);
                if key == STRING {
                    self.write_members(writer, entries, pair, held, out);
                } else {
                    self.write_list(writer, entries, pair, out);
                }
            }
            i::Type::Tuple(elements) => {
                let mut parts = Vec::new();
                for (index, element) in elements.into_iter().enumerate() {
                    push_text(&mut parts, if index == 0 { "[" } else { "," });
                    let part = project(value.clone(), i::Step::Elem(index as u32), element);
                    self.write(writer, part, &mut parts, out);
                }
                push_text(&mut parts, "]");
                self.flush(writer, &mut parts, out);
            }
            _ if self.ctx.out.is_error(ty) => {
                let fields = [
                    ("name", i::Intrinsic::ErrorName),
                    ("message", i::Intrinsic::ErrorMessage),
                ]
                .into_iter()
                .map(|(name, key)| {
                    (
                        name.into(),
                        made_call(key, vec![value.clone()], STRING),
                        true,
                    )
                })
                .collect();
                let parts = vec![i::TemplatePart::Text("{".into())];
                self.write_fields(writer, fields, parts, true, out);
            }
            _ if self.ctx.out.is_headers(ty) => {
                let pair = intern(&mut self.ctx.out, i::Type::Tuple(vec![STRING, STRING]));
                let entries = project(value, i::Step::Field(0), self.array(pair));
                self.write_members(writer, entries, pair, STRING, out);
            }
            i::Type::Named { decl, .. }
                if matches!(self.ctx.out.decls[decl].kind, i::DeclKind::Enum { .. }) =>
            {
                self.write_enum(writer, value, decl, out);
            }
            _ => {
                self.ctx.out.materialize_record_fields(ty);
                let fields = self
                    .ctx
                    .out
                    .record_fields(ty)
                    .expect("an encoded record")
                    .into_iter()
                    .enumerate()
                    .map(|(index, field)| {
                        let part = project(value.clone(), i::Step::Field(index as u32), field.ty);
                        let always = field.default.is_some_and(|default| !is_null(default));
                        (spelled(field.name).into(), part, always)
                    })
                    .collect();
                let parts = vec![i::TemplatePart::Text("{".into())];
                self.write_fields(writer, fields, parts, true, out);
            }
        }
    }

    fn write_enum(
        &mut self,
        writer: i::LocalId,
        value: i::Expr,
        decl: i::DeclId,
        out: &mut Vec<i::Stmt>,
    ) {
        let open = self.ctx.out.decls[decl].name == i::Name::Made(i::MadeName::JsonValue);
        for (index, variant) in self.variants(value.ty, decl).into_iter().enumerate() {
            let mut then = Vec::new();
            let mut parts = Vec::new();
            let fields: Vec<_> = variant
                .fields
                .into_iter()
                .enumerate()
                .map(|(field, (name, ty))| {
                    let step = i::Step::Payload {
                        variant: index as u32,
                        field: field as u32,
                    };
                    (name, project(value.clone(), step, ty), false)
                })
                .collect();
            if open {
                // `json.Value` is the JSON that it holds (17.7).
                match fields.into_iter().next() {
                    Some((_, held, _)) => self.write(writer, held, &mut parts, &mut then),
                    None => push_text(&mut parts, "null"),
                }
                self.flush(writer, &mut parts, &mut then);
            } else if variant.payloads {
                push_text(&mut parts, &format!("{{\"kind\":\"{}\"", variant.name));
                self.write_fields(writer, fields, parts, false, &mut then);
            } else {
                let whole = match &variant.raw {
                    Some(i::Lit::Int(raw)) => raw.to_string(),
                    Some(i::Lit::Str(raw)) => quoted(raw),
                    _ => quoted(&variant.name),
                };
                push_text(&mut parts, &whole);
                self.flush(writer, &mut parts, &mut then);
            }
            then.push(stmt(i::StmtKind::Return(None), origin()));
            out.push(when(
                variant_test(value.clone(), index as u32, origin()),
                then,
                Vec::new(),
            ));
        }
        // Every variant returns.
        if let Some(i::Stmt {
            kind: i::StmtKind::If { then, .. },
            ..
        }) = out.last_mut()
        {
            let last = std::mem::take(&mut then.stmts);
            out.pop();
            out.extend(last);
        }
        if matches!(
            out.last(),
            Some(i::Stmt {
                kind: i::StmtKind::Return(None),
                ..
            })
        ) {
            out.pop();
        }
    }

    /// The entries of an object.
    fn write_members(
        &mut self,
        writer: i::LocalId,
        entries: i::Expr,
        pair: i::TypeId,
        held: i::TypeId,
        out: &mut Vec<i::Stmt>,
    ) {
        self.write_each(
            writer,
            entries,
            pair,
            ["{", "}"],
            out,
            |this, pair, parts, out| {
                let name = project(pair.clone(), i::Step::Elem(0), STRING);
                this.write(writer, name, parts, out);
                push_text(parts, ":");
                let held = project(pair, i::Step::Elem(1), held);
                this.write(writer, held, parts, out);
            },
        );
    }

    fn write_list(
        &mut self,
        writer: i::LocalId,
        list: i::Expr,
        element: i::TypeId,
        out: &mut Vec<i::Stmt>,
    ) {
        self.write_each(
            writer,
            list,
            element,
            ["[", "]"],
            out,
            |this, value, parts, out| {
                this.write(writer, value, parts, out);
            },
        );
    }

    fn write_each(
        &mut self,
        writer: i::LocalId,
        list: i::Expr,
        element: i::TypeId,
        [open, close]: [&str; 2],
        out: &mut Vec<i::Stmt>,
        each: impl FnOnce(&mut Self, i::Expr, &mut Vec<i::TemplatePart>, &mut Vec<i::Stmt>),
    ) {
        self.flush(writer, &mut vec![i::TemplatePart::Text(open.into())], out);
        // The entries of a map and the values of a set have no index: a loop takes them with no list of copies.
        let walked = matches!(list.kind, i::ExprKind::Call(_));
        let mut body = Vec::new();
        let mut comma = Vec::new();
        self.flush(
            writer,
            &mut vec![i::TemplatePart::Text(",".into())],
            &mut comma,
        );
        let (local, part) = if walked {
            let first = self.temp(BOOL, Some(boolean(true, origin())), out);
            self.locals[first].changed = true;
            let started = self.assign(first, boolean(false, origin()));
            body.push(when(self.read(first), vec![started], comma));
            self.temps += 1;
            let name = i::Name::Temp {
                prefix: i::TempPrefix::T,
                n: self.temps,
            };
            let held = self.local(name, element, i::LocalKind::LoopVar);
            (held, self.read(held))
        } else {
            let counter = self.counter();
            let later = binary(i::BinOp::Ne, self.read(counter), literal(0), origin());
            body.push(when(later, comma, Vec::new()));
            (counter, self.element(list.clone(), counter, element))
        };
        let mut parts = Vec::new();
        each(self, part, &mut parts, &mut body);
        self.flush(writer, &mut parts, &mut body);
        out.push(if walked {
            stmt(
                i::StmtKind::ForEach {
                    label: None,
                    binding: i::LoopBinding::One(local),
                    over: list,
                    kind: i::LoopKind::Consume,
                    body: i::Block { stmts: body },
                    scratch: i::Scratch::default(),
                },
                origin(),
            )
        } else {
            let length = made_call(i::Intrinsic::ArrayLength, vec![list], INT);
            self.range(local, length, body)
        });
        self.flush(writer, &mut vec![i::TemplatePart::Text(close.into())], out);
    }

    fn counter(&mut self) -> i::LocalId {
        self.temps += 1;
        let name = i::Name::Temp {
            prefix: i::TempPrefix::I,
            n: self.temps,
        };
        let local = self.local(name, INT, i::LocalKind::LoopVar);
        self.locals[local].counter = Some(i::CounterMark::Counter64);
        local
    }

    fn element(&self, list: i::Expr, counter: i::LocalId, element: i::TypeId) -> i::Expr {
        project(
            list,
            i::Step::Index {
                index: Box::new(self.read(counter)),
                check: i::IndexCheck {
                    passed: false,
                    elem_may_be_null: matches!(
                        self.ctx.out.types[element],
                        i::Type::Optional(_) | i::Type::Param(_)
                    ),
                },
            },
            element,
        )
    }

    fn range(&self, counter: i::LocalId, to: i::Expr, body: Vec<i::Stmt>) -> i::Stmt {
        stmt(
            i::StmtKind::ForRange {
                label: None,
                counter,
                range: i::RangeExpr {
                    from: Box::new(literal(0)),
                    to: Box::new(to),
                    closed: false,
                },
                body: i::Block { stmts: body },
            },
            origin(),
        )
    }

    fn variants(&mut self, ty: i::TypeId, decl: i::DeclId) -> Vec<Variant> {
        self.ctx.out.materialize_record_fields(ty);
        let i::DeclKind::Enum { variants, .. } = self.ctx.out.decls[decl].kind.clone() else {
            unreachable!("an enum")
        };
        let payloads = variants.iter().any(|variant| !variant.fields.is_empty());
        variants
            .iter()
            .enumerate()
            .map(|(index, variant)| Variant {
                name: spelled(&variant.name).into(),
                raw: variant.raw.clone(),
                payloads,
                fields: variant
                    .fields
                    .iter()
                    .enumerate()
                    .map(|(field, declared)| {
                        let ty = self
                            .ctx
                            .out
                            .enum_variant_field(ty, index, field)
                            .expect("the type of a payload field");
                        (spelled(&declared.name).into(), ty)
                    })
                    .collect(),
            })
            .collect()
    }

    // ----- Decoding -----

    fn ok(&self, at: At, value: Option<i::Expr>) -> i::Expr {
        self.outcome(at, 0, value)
    }

    fn outcome(&self, at: At, variant: u32, value: Option<i::Expr>) -> i::Expr {
        expr(
            i::ExprKind::Variant {
                ty: at.result,
                variant,
                payload: value.into_iter().collect(),
            },
            at.result,
            origin(),
        )
    }

    /// Returns the error that an operation of the runtime gives.
    fn fail(
        &mut self,
        at: At,
        key: i::Intrinsic,
        value: Option<i::Expr>,
        name: Option<&str>,
    ) -> i::Stmt {
        let error = self.ctx.json_type("JsonError");
        let mut args = vec![self.read(at.reader)];
        args.extend(value);
        args.extend(name.map(text));
        let error = made_call(key, args, error);
        returned(self.outcome(at, 1, Some(error)), origin())
    }

    fn reader(&self, at: At, key: i::Intrinsic, args: Vec<i::Expr>, ty: i::TypeId) -> i::Expr {
        let mut all = vec![self.read(at.reader)];
        all.extend(args);
        made_call(key, all, ty)
    }

    /// Opens an object or an array and gives its count, or returns the error.
    fn open(
        &mut self,
        at: At,
        value: i::Expr,
        expected: i128,
        out: &mut Vec<i::Stmt>,
    ) -> i::LocalId {
        let open = self.reader(
            at,
            i::Intrinsic::JsonOpen,
            vec![value, literal(expected)],
            INT,
        );
        let count = self.temp(INT, Some(open), out);
        let fail = self.fail(at, i::Intrinsic::JsonError, None, None);
        out.push(when(
            binary(i::BinOp::Lt, self.read(count), literal(0), origin()),
            vec![fail],
            Vec::new(),
        ));
        count
    }

    fn read_call(
        &mut self,
        ty: i::TypeId,
        reader: i::LocalId,
        at: i::Expr,
        result: i::TypeId,
    ) -> i::Expr {
        let args = vec![i::Arg::Value(self.read(reader)), i::Arg::Value(at)];
        let call = self
            .ctx
            .json_call(&self.scope, i::JsonFn::Read, ty, args, result, origin());
        self.called(&call);
        call
    }

    /// The function needs the main actor when the reader that it calls does.
    fn called(&mut self, call: &i::Expr) {
        if let Some(i::Callee::Fn(i::ItemRef::Own(id))) = call.kind.callee() {
            self.calls.push((id.0 - FIRST) as usize);
        }
    }

    fn leaf(&self, ty: i::TypeId) -> bool {
        matches!(
            self.ctx.out.types[ty],
            i::Type::Bool
                | i::Type::Int
                | i::Type::Float
                | i::Type::Fixed(_)
                | i::Type::String
                | i::Type::Char
                | i::Type::Bytes
        )
    }

    /// Reads the value with the number `value`, or returns its error.
    fn take(&mut self, at: At, value: i::Expr, ty: i::TypeId, out: &mut Vec<i::Stmt>) -> i::Expr {
        if self.leaf(ty) {
            let found = self.optional(ty);
            let leaf = self.reader(at, i::Intrinsic::JsonRead, vec![value], found);
            let local = self.temp(found, Some(leaf), out);
            let fail = self.fail(at, i::Intrinsic::JsonError, None, None);
            out.push(when(
                binary(i::BinOp::Eq, self.read(local), null(found), origin()),
                vec![fail],
                Vec::new(),
            ));
            let present = project(self.read(local), i::Step::Unwrap { proved: true }, ty);
            return self.moved(present);
        }
        let result = self.result(ty);
        let call = self.read_call(ty, at.reader, value, result);
        let taken = expr(i::ExprKind::Try(Box::new(call)), ty, origin());
        let local = self.temp(ty, Some(taken), out);
        self.moved(self.read(local))
    }

    /// Reads one field; a missing field takes its default, or is `null`, or is an error (17.5, rule 1).
    fn take_field(
        &mut self,
        at: At,
        name: &str,
        ty: i::TypeId,
        default: Option<i::Expr>,
        out: &mut Vec<i::Stmt>,
    ) -> i::Expr {
        let find = self.reader(
            at,
            i::Intrinsic::JsonField,
            vec![self.read(at.at), text(name)],
            INT,
        );
        let found = self.temp(INT, Some(find), out);
        let missing = binary(i::BinOp::Lt, self.read(found), literal(0), origin());
        if let Some(default) = default {
            let local = self.temp(ty, None, out);
            let absent = vec![self.assign(local, default)];
            let mut present = Vec::new();
            let value = self.take(at, self.read(found), ty, &mut present);
            present.push(self.assign(local, value));
            out.push(when(missing, absent, present));
            return self.moved(self.read(local));
        }
        // The kind of a missing value is `null`.
        if !self.is_optional(ty) {
            let fail = self.fail(
                at,
                i::Intrinsic::JsonMissing,
                Some(self.read(at.at)),
                Some(name),
            );
            out.push(when(missing, vec![fail], Vec::new()));
        }
        self.take(at, self.read(found), ty, out)
    }

    /// Reads the value at `at`. Without a value, the statements return.
    fn read_parts(&mut self, at: At, ty: i::TypeId, out: &mut Vec<i::Stmt>) -> Option<i::Expr> {
        let here = self.read(at.at);
        Some(match self.ctx.out.types[ty].clone() {
            _ if self.leaf(ty) => self.take(at, here, ty, out),
            i::Type::Optional(inner) => {
                let kind = self.reader(at, i::Intrinsic::JsonKind, vec![here.clone()], INT);
                let absent = self.ok(at, Some(null(ty)));
                out.push(conditional(
                    binary(i::BinOp::Eq, kind, literal(0), origin()),
                    absent,
                    origin(),
                ));
                self.take(at, here, inner, out)
            }
            i::Type::Array(element) => {
                let count = self.open(at, here, ARRAY, out);
                let list = expr(i::ExprKind::Array(Vec::new()), ty, origin());
                let list = self.temp(ty, Some(list), out);
                self.read_each(at, count, out, |this, part, out| {
                    let value = this.take(at, part, element, out);
                    let more = expr(
                        i::ExprKind::Array(vec![i::ArrayPart::Elem(value)]),
                        ty,
                        origin(),
                    );
                    this.change(i::Intrinsic::ArrayPush, list, vec![more])
                });
                self.moved(self.read(list))
            }
            i::Type::Set(element) => {
                let count = self.open(at, here, ARRAY, out);
                let set = made_call(i::Intrinsic::SetConstruct, Vec::new(), ty);
                let set = self.temp(ty, Some(set), out);
                self.read_each(at, count, out, |this, part, out| {
                    let value = this.take(at, part, element, out);
                    this.change(i::Intrinsic::SetAdd, set, vec![value])
                });
                self.moved(self.read(set))
            }
            i::Type::Map(key, held) => {
                let object = key == STRING;
                let count = self.open(at, here, if object { MAP } else { ARRAY }, out);
                let map = made_call(i::Intrinsic::MapConstruct, Vec::new(), ty);
                let map = self.temp(ty, Some(map), out);
                let here = at.at;
                self.read_each(at, count, out, |this, part, out| {
                    let part = this.temp(INT, Some(part), out);
                    if object {
                        let value = this.take(at, this.read(part), held, out);
                        let args = vec![this.read(here), this.read(part)];
                        let name = this.reader(at, i::Intrinsic::JsonKey, args, STRING);
                        let name = this.temp(STRING, Some(name), out);
                        let name = this.moved(this.read(name));
                        return this.change(i::Intrinsic::MapSet, map, vec![name, value]);
                    }
                    this.open(at, this.read(part), 2, out);
                    let [name, value] = [(0, key), (1, held)].map(|(index, ty)| {
                        let args = vec![this.read(part), literal(index)];
                        let part = this.reader(at, i::Intrinsic::JsonItem, args, INT);
                        this.take(at, part, ty, out)
                    });
                    this.change(i::Intrinsic::MapSet, map, vec![name, value])
                });
                self.moved(self.read(map))
            }
            i::Type::Tuple(elements) => {
                self.open(at, here.clone(), elements.len() as i128, out);
                let elements = elements
                    .into_iter()
                    .enumerate()
                    .map(|(index, element)| {
                        let args = vec![here.clone(), literal(index as i128)];
                        let part = self.reader(at, i::Intrinsic::JsonItem, args, INT);
                        self.take(at, part, element, out)
                    })
                    .collect();
                expr(i::ExprKind::Tuple(elements), ty, origin())
            }
            _ if self.ctx.out.is_error(ty) => {
                self.open(at, here, OBJECT, out);
                let args = ["name", "message"]
                    .map(|name| self.take_field(at, name, STRING, None, out))
                    .to_vec();
                made_call(i::Intrinsic::ErrorFrom, args, ty)
            }
            _ if self.ctx.out.is_headers(ty) => {
                let count = self.open(at, here, MAP, out);
                let pair = intern(&mut self.ctx.out, i::Type::Tuple(vec![STRING, STRING]));
                let list = self.array(pair);
                let none = expr(i::ExprKind::Array(Vec::new()), list, origin());
                let entries = self.temp(list, Some(none), out);
                let here = at.at;
                self.read_each(at, count, out, |this, part, out| {
                    let part = this.temp(INT, Some(part), out);
                    let value = this.take(at, this.read(part), STRING, out);
                    let args = vec![this.read(here), this.read(part)];
                    let name = this.reader(at, i::Intrinsic::JsonKey, args, STRING);
                    let entry = expr(i::ExprKind::Tuple(vec![name, value]), pair, origin());
                    let more = i::ExprKind::Array(vec![i::ArrayPart::Elem(entry)]);
                    let more = expr(more, list, origin());
                    this.change(i::Intrinsic::ArrayPush, entries, vec![more])
                });
                let args = vec![self.read(entries)];
                made_call(i::Intrinsic::HttpHeadersConstruct, args, ty)
            }
            i::Type::Named { decl, .. }
                if matches!(self.ctx.out.decls[decl].kind, i::DeclKind::Enum { .. }) =>
            {
                self.read_enum(at, ty, decl, out);
                return None;
            }
            _ => {
                self.open(at, here, OBJECT, out);
                self.ctx.out.materialize_record_fields(ty);
                let fields: Vec<_> = self
                    .ctx
                    .out
                    .record_fields(ty)
                    .expect("a decoded record")
                    .into_iter()
                    .map(|field| {
                        let name: Box<str> = spelled(field.name).into();
                        (name, field.ty, field.default.cloned())
                    })
                    .collect();
                let fields = fields
                    .into_iter()
                    .enumerate()
                    .map(|(index, (name, field, default))| {
                        let default = default
                            .filter(|default| !is_null(default))
                            .map(|default| self.default(ty, index as u32, field, default));
                        i::FieldInit {
                            field: index as u32,
                            value: self.take_field(at, &name, field, default, out),
                            from: i::FieldFrom::Written,
                        }
                    })
                    .collect();
                expr(i::ExprKind::Record { ty, fields }, ty, origin())
            }
        })
    }

    /// The default value of a field of a record type, with the type arguments put in.
    fn default(
        &mut self,
        of: i::TypeId,
        index: u32,
        ty: i::TypeId,
        default: i::FieldDefault,
    ) -> i::Expr {
        let i::Type::Named { decl, args } = self.ctx.out.types[of].clone() else {
            unreachable!("a field with a default")
        };
        match default {
            i::FieldDefault::Constant(mut value) => {
                value.ty = self.ctx.subst(value.ty, &args);
                value
            }
            i::FieldDefault::Hidden(reference) => {
                let mut ids = self.ctx.decl_ids.iter();
                let (&def, _) = ids.find(|(_, id)| **id == decl).expect("a declared type");
                let key = h::FnKey::Default(def, index);
                self.main |= !self.ctx.facts.free.contains(&key);
                let params = self.ctx.out.decls[decl].type_params.clone();
                let codecs = self.ctx.codec_values(&self.scope, &params, &args, origin());
                let codecs = codecs.into_iter().map(i::Arg::Value).collect();
                let mut invocation = call(i::Callee::Fn(reference), codecs, false, false);
                invocation.hidden = self.ctx.hidden_arguments(&params, &args);
                invocation.type_args = args;
                expr(i::ExprKind::call(invocation), ty, origin())
            }
        }
    }

    fn change(&self, key: i::Intrinsic, target: i::LocalId, values: Vec<i::Expr>) -> i::Stmt {
        let mut args = vec![i::Arg::Mut(place(target), i::MutPass::InPlace)];
        args.extend(values.into_iter().map(i::Arg::Value));
        stmt(
            i::StmtKind::Expr(expr(
                i::ExprKind::call(call(i::Callee::Intrinsic(key), args, false, false)),
                VOID,
                origin(),
            )),
            origin(),
        )
    }

    /// Visits the parts of the array or the object at `at`.
    fn read_each(
        &mut self,
        at: At,
        count: i::LocalId,
        out: &mut Vec<i::Stmt>,
        each: impl FnOnce(&mut Self, i::Expr, &mut Vec<i::Stmt>) -> i::Stmt,
    ) {
        let counter = self.counter();
        let mut body = Vec::new();
        let args = vec![self.read(at.at), self.read(counter)];
        let part = self.reader(at, i::Intrinsic::JsonItem, args, INT);
        let last = each(self, part, &mut body);
        body.push(last);
        let count = self.read(count);
        out.push(self.range(counter, count, body));
    }

    fn read_enum(&mut self, at: At, ty: i::TypeId, decl: i::DeclId, out: &mut Vec<i::Stmt>) {
        let here = self.read(at.at);
        let variants = self.variants(ty, decl);
        let made = |variant: usize, payload| {
            expr(
                i::ExprKind::Variant {
                    ty,
                    variant: variant as u32,
                    payload,
                },
                ty,
                origin(),
            )
        };
        if self.ctx.out.decls[decl].name == i::Name::Made(i::MadeName::JsonValue) {
            let kind = self.reader(at, i::Intrinsic::JsonKind, vec![here.clone()], INT);
            let kind = self.temp(INT, Some(kind), out);
            let last = variants.len() - 1;
            // The variants stand in the order of the kinds. The last one also reports an invalid text.
            for (index, variant) in variants.into_iter().enumerate() {
                let mut then = Vec::new();
                let payload = variant
                    .fields
                    .into_iter()
                    .map(|(_, ty)| self.take(at, here.clone(), ty, &mut then))
                    .collect();
                let ok = self.ok(at, Some(made(index, payload)));
                then.push(returned(ok, origin()));
                if index == last {
                    out.extend(then);
                } else {
                    let test = binary(
                        i::BinOp::Eq,
                        self.read(kind),
                        literal(index as i128),
                        origin(),
                    );
                    out.push(when(test, then, Vec::new()));
                }
            }
            return;
        }
        let payloads = variants.iter().any(|variant| variant.payloads);
        let whole = matches!(
            variants.first(),
            Some(Variant {
                raw: Some(i::Lit::Int(_)),
                ..
            })
        );
        let (tag, value) = if payloads {
            self.open(at, here.clone(), OBJECT, out);
            let find = self.reader(at, i::Intrinsic::JsonField, vec![here, text("kind")], INT);
            let found = self.temp(INT, Some(find), out);
            let fail = self.fail(
                at,
                i::Intrinsic::JsonMissing,
                Some(self.read(at.at)),
                Some("kind"),
            );
            out.push(when(
                binary(i::BinOp::Lt, self.read(found), literal(0), origin()),
                vec![fail],
                Vec::new(),
            ));
            (self.read(found), STRING)
        } else {
            (here, if whole { INT } else { STRING })
        };
        let read = self.take(at, tag.clone(), value, out);
        let name = self.temp(value, Some(read), out);
        for (index, variant) in variants.into_iter().enumerate() {
            let expected = match &variant.raw {
                Some(i::Lit::Int(raw)) => literal(*raw),
                Some(i::Lit::Str(raw)) => text(raw),
                _ => text(&variant.name),
            };
            let mut then = Vec::new();
            let payload = variant
                .fields
                .into_iter()
                .map(|(name, ty)| self.take_field(at, &name, ty, None, &mut then))
                .collect();
            let ok = self.ok(at, Some(made(index, payload)));
            then.push(returned(ok, origin()));
            out.push(when(
                binary(i::BinOp::Eq, self.read(name), expected, origin()),
                then,
                Vec::new(),
            ));
        }
        let unknown = self.fail(at, i::Intrinsic::JsonUnknown, Some(tag), None);
        out.push(unknown);
    }
}

/// A variant with the types of its payload fields.
struct Variant {
    name: Box<str>,
    raw: Option<i::Lit>,
    /// Whether a variant of the enum has a payload.
    payloads: bool,
    fields: Vec<(Box<str>, i::TypeId)>,
}

pub(super) fn is_null(default: &i::FieldDefault) -> bool {
    matches!(
        default,
        i::FieldDefault::Constant(i::Expr {
            kind: i::ExprKind::Lit(i::Lit::Null),
            ..
        })
    )
}

fn push_text(parts: &mut Vec<i::TemplatePart>, more: &str) {
    if let Some(i::TemplatePart::Text(last)) = parts.last_mut() {
        *last = format!("{last}{more}").into();
    } else {
        parts.push(i::TemplatePart::Text(more.into()));
    }
}

/// A string of the source as JSON text (17.3).
fn quoted(value: &str) -> String {
    let mut out = String::from("\"");
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
