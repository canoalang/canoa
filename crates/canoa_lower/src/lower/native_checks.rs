//! The checks of a value from native code below its top (`language/interop.md`, section 9.4).
//!
//! The printer converts a number or a `char` at the top of a result. Every other type with a part that needs
//! work gets one private function for the target, which visits its parts and calls the function of each part.
use super::equality::{binary, expr, project, read, variant_test};
use super::*;
use canoa_base::Target;

const VOID: i::TypeId = i::TypeId(0);

struct Checks<'a> {
    ir: &'a mut i::FileIr,
    target: Target,
    functions: FxHashMap<i::TypeId, i::ItemId>,
    pending: Vec<i::TypeId>,
}

/// Gives each `extern fn` the checks of its result as its body.
pub(crate) fn run(ir: &mut i::FileIr, target: Target) {
    let mut checks = Checks {
        ir,
        target,
        functions: FxHashMap::default(),
        pending: Vec::new(),
    };
    let sources = checks.ir.items.len();
    for index in 0..sources {
        let i::ItemKind::Fn(func) = &checks.ir.items[index].kind else {
            continue;
        };
        if func.native.is_none() {
            continue;
        }
        let (ty, _) = checks.ir.native_result(func);
        let params: Vec<_> = func
            .params
            .iter()
            .filter(|param| param.mode == i::ParamMode::Mut)
            .map(|param| (param.local, func.locals[param.local].ty))
            .collect();
        let origin = checks.ir.items[index].origin;
        // An `&` parameter holds a value of the native code after the call.
        let mut stmts = Vec::new();
        for (local, ty) in params {
            if target_stores(target) || !checks.converted(ty) {
                stmts.extend(checks.part(read(local, ty, origin), origin));
            }
        }
        let result = !checks.converted(ty) && checks.needs(ty);
        let item = result.then(|| checks.function(ty));
        let i::ItemKind::Fn(func) = &mut checks.ir.items[index].kind else {
            unreachable!()
        };
        if let Some(item) = item {
            let value = func.locals.push(i::Local {
                name: i::Name::Made(i::MadeName::DerivedValue),
                ty,
                kind: i::LocalKind::Temp,
                repr: i::LocalRepr::Plain,
                changed: false,
                unused: false,
                counter: None,
                origin,
            });
            stmts.push(invoke(item, read(value, ty, origin), origin));
        }
        func.body.stmts = stmts;
    }
    let origin = i::Origin::Made(Span::default());
    while let Some(ty) = checks.pending.pop() {
        let item = checks.functions[&ty];
        let mut func = head(ty, item.0 - sources as u32 + 1, origin);
        func.body.stmts = checks.parts(&mut func.locals, ty, origin);
        checks.ir.items[item.index()].kind = i::ItemKind::Fn(func);
    }
}

/// Whether the native code stores the new value of every `&` parameter itself (VAL6). The printer of the other targets
/// takes such a value back, and converts it as it converts a result.
fn target_stores(target: Target) -> bool {
    matches!(target, Target::Rust | Target::Swift)
}

fn head(ty: i::TypeId, index: u32, origin: i::Origin) -> i::Func {
    let mut locals = IdVec::new();
    let local = locals.push(i::Local {
        name: i::Name::Made(i::MadeName::DerivedValue),
        ty,
        kind: i::LocalKind::Param,
        repr: i::LocalRepr::Plain,
        changed: false,
        unused: false,
        counter: None,
        origin,
    });
    i::Func {
        type_params: Vec::new(),
        name: i::Name::Made(i::MadeName::NativeIn(index)),
        vis: i::Vis::Private,
        params: vec![i::Param {
            local,
            mode: i::ParamMode::Read,
        }],
        result: VOID,
        is_async: false,
        isolation: i::Isolation::Nonisolated,
        kotlin_inline: false,
        native: None,
        owner: None,
        method: false,
        locals,
        labels: IdVec::new(),
        body: i::Block::default(),
    }
}

fn invoke(item: i::ItemId, value: i::Expr, origin: i::Origin) -> i::Stmt {
    let call = call(
        i::Callee::Fn(i::ItemRef::Own(item)),
        vec![i::Arg::Value(value)],
        false,
        false,
    );
    stmt(
        i::StmtKind::Expr(expr(i::ExprKind::Call(call), VOID, origin)),
        origin,
    )
}

impl Checks<'_> {
    /// Whether the value itself has a check on the target.
    fn leaf(&self, ty: i::TypeId) -> bool {
        match self.ir.types[ty] {
            i::Type::Int => true,
            i::Type::Fixed(fixed) => self.target == Target::Ts && fixed.is_whole(),
            i::Type::Char => matches!(self.target, Target::Ts | Target::Kotlin),
            _ => false,
        }
    }

    /// Whether the conversion at the top of a value checks all of it.
    fn converted(&self, ty: i::TypeId) -> bool {
        self.leaf(match self.ir.types[ty] {
            i::Type::Optional(inner) => inner,
            _ => ty,
        })
    }

    /// Whether a part of the value has a check. A function value below the top has none.
    fn needs(&self, ty: i::TypeId) -> bool {
        let mut seen = canoa_base::FxHashSet::default();
        let mut pending = vec![ty];
        while let Some(ty) = pending.pop() {
            if !seen.insert(ty) {
                continue;
            }
            if self.leaf(ty) {
                return true;
            }
            match &self.ir.types[ty] {
                i::Type::Optional(inner) | i::Type::Array(inner) | i::Type::Set(inner) => {
                    pending.push(*inner);
                }
                i::Type::Map(key, value) => pending.extend([*key, *value]),
                i::Type::Tuple(parts) => pending.extend(parts),
                _ => {
                    if let Some(fields) = self.ir.record_fields(ty) {
                        pending.extend(fields.iter().map(|field| field.ty));
                    }
                    for (variant, declaration) in
                        self.ir.enum_variants(ty).into_iter().flatten().enumerate()
                    {
                        pending
                            .extend((0..declaration.fields.len()).filter_map(|field| {
                                self.ir.enum_variant_field(ty, variant, field)
                            }));
                    }
                }
            }
        }
        false
    }

    fn function(&mut self, ty: i::TypeId) -> i::ItemId {
        if let Some(item) = self.functions.get(&ty) {
            return *item;
        }
        let item = i::ItemId(self.ir.items.len() as u32);
        let origin = i::Origin::Made(Span::default());
        self.ir.items.push(i::Item {
            cfg: None,
            kind: i::ItemKind::Fn(head(ty, 0, origin)),
            origin,
        });
        self.functions.insert(ty, item);
        self.pending.push(ty);
        item
    }

    /// The check of one part, when it has one.
    fn part(&mut self, value: i::Expr, origin: i::Origin) -> Option<i::Stmt> {
        if self.leaf(value.ty) {
            let ty = value.ty;
            let check = call(
                i::Callee::Intrinsic(i::Intrinsic::CoreNativeIn),
                vec![i::Arg::Value(value)],
                false,
                false,
            );
            return Some(stmt(
                i::StmtKind::Drop(expr(i::ExprKind::Call(check), ty, origin)),
                origin,
            ));
        }
        self.needs(value.ty).then(|| {
            let item = self.function(value.ty);
            invoke(item, value, origin)
        })
    }

    fn fields(
        &mut self,
        value: &i::Expr,
        fields: Vec<(i::Step, i::TypeId)>,
        origin: i::Origin,
    ) -> Vec<i::Stmt> {
        fields
            .into_iter()
            .filter_map(|(step, ty)| self.part(project(value.clone(), step, ty), origin))
            .collect()
    }

    fn parts(
        &mut self,
        locals: &mut IdVec<i::LocalId, i::Local>,
        ty: i::TypeId,
        origin: i::Origin,
    ) -> Vec<i::Stmt> {
        let value = read(i::LocalId(0), ty, origin);
        match self.ir.types[ty].clone() {
            i::Type::Optional(inner) => {
                let null = expr(i::ExprKind::Lit(i::Lit::Null), ty, origin);
                let present = project(value.clone(), i::Step::Unwrap { proved: true }, inner);
                let stmts = self.part(present, origin).into_iter().collect();
                vec![stmt(
                    i::StmtKind::If {
                        cond: binary(i::BinOp::Ne, value, null, origin),
                        then: i::Block { stmts },
                        els: i::Block::default(),
                    },
                    origin,
                )]
            }
            i::Type::Array(inner) => {
                vec![self.each(locals, value, inner, i::LoopKind::View, origin)]
            }
            i::Type::Set(inner) => {
                let values = self.values(value, i::Intrinsic::SetValues, inner, origin);
                vec![self.each(locals, values, inner, i::LoopKind::Consume, origin)]
            }
            i::Type::Map(key, held) => {
                let mut stmts = Vec::new();
                for (part, list) in [
                    (key, i::Intrinsic::MapKeys),
                    (held, i::Intrinsic::MapValues),
                ] {
                    if self.needs(part) {
                        let values = self.values(value.clone(), list, part, origin);
                        stmts.push(self.each(locals, values, part, i::LoopKind::Consume, origin));
                    }
                }
                stmts
            }
            i::Type::Tuple(parts) => {
                let parts = parts.iter().enumerate();
                let parts = parts
                    .map(|(at, ty)| (i::Step::Elem(at as u32), *ty))
                    .collect();
                self.fields(&value, parts, origin)
            }
            _ => {
                if let Some(fields) = self.ir.record_fields(ty) {
                    let fields = fields.iter().enumerate();
                    let fields = fields
                        .map(|(at, field)| (i::Step::Field(at as u32), field.ty))
                        .collect();
                    return self.fields(&value, fields, origin);
                }
                let counts: Vec<_> = self
                    .ir
                    .enum_variants(ty)
                    .into_iter()
                    .flatten()
                    .map(|variant| variant.fields.len())
                    .collect();
                let mut stmts = Vec::new();
                for (variant, count) in counts.into_iter().enumerate() {
                    let fields = (0..count)
                        .filter_map(|field| {
                            let ty = self.ir.enum_variant_field(ty, variant, field)?;
                            let step = i::Step::Payload {
                                variant: variant as u32,
                                field: field as u32,
                            };
                            Some((step, ty))
                        })
                        .collect();
                    let checks = self.fields(&value, fields, origin);
                    if !checks.is_empty() {
                        stmts.push(stmt(
                            i::StmtKind::If {
                                cond: variant_test(value.clone(), variant as u32, origin),
                                then: i::Block { stmts: checks },
                                els: i::Block::default(),
                            },
                            origin,
                        ));
                    }
                }
                stmts
            }
        }
    }

    fn values(
        &mut self,
        value: i::Expr,
        list: i::Intrinsic,
        element: i::TypeId,
        origin: i::Origin,
    ) -> i::Expr {
        let ty = intern(self.ir, i::Type::Array(element));
        let call = call(
            i::Callee::Intrinsic(list),
            vec![i::Arg::Value(value)],
            false,
            false,
        );
        expr(i::ExprKind::Call(call), ty, origin)
    }

    fn each(
        &mut self,
        locals: &mut IdVec<i::LocalId, i::Local>,
        over: i::Expr,
        element: i::TypeId,
        kind: i::LoopKind,
        origin: i::Origin,
    ) -> i::Stmt {
        let local = locals.push(i::Local {
            name: i::Name::Temp {
                prefix: i::TempPrefix::T,
                n: locals.len() as u32,
            },
            ty: element,
            kind: i::LocalKind::LoopVar,
            repr: i::LocalRepr::Plain,
            changed: false,
            unused: false,
            counter: None,
            origin,
        });
        let stmts = self
            .part(read(local, element, origin), origin)
            .into_iter()
            .collect();
        stmt(
            i::StmtKind::ForEach {
                label: None,
                binding: i::LoopBinding::One(local),
                over,
                kind,
                body: i::Block { stmts },
                scratch: i::Scratch::default(),
            },
            origin,
        )
    }
}
