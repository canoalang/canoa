//! The one-pass reader of `json.decode` for a type (targets/rust.md, section 6.4, rule 2). It reads the members in any
//! order and gives `None` for all that is not usual; the reader of the IR decides then.
use canoa_base::{FxHashMap, FxHashSet};
use canoa_ir::{
    Call, FieldDefault, LocalKind, LocalRepr, OpMark, RecordField, StoreMark, TempPrefix, Use,
};

use super::*;

/// The one-pass reader `cn_jsonq<n>` of a type, next to its function `cn_jsonr<n>`.
#[derive(Clone, Copy)]
pub(super) struct Direct {
    number: u32,
    /// The type holds itself, or a type that does, so the text alone sets how many levels a value has.
    deep: bool,
}

/// The types that also have a one-pass reader.
pub(super) fn direct_readers(ir: &FileIr) -> FxHashMap<TypeId, Direct> {
    let mut numbers = FxHashMap::default();
    for item in ir.items.iter() {
        if let ItemKind::Fn(func) = &item.kind
            && func.type_params.is_empty()
            && let Name::Made(MadeName::Json {
                kind: JsonFn::Read,
                number,
            }) = func.name
            && let Some(ty) = read_type(ir, func)
        {
            numbers.insert(ty, number);
        }
    }
    // A type has a reader when each of its parts has one.
    let known = settled(numbers.keys().copied().collect(), |known, ty| {
        parts(ir, ty).is_some_and(|parts| {
            (parts.iter()).all(|part| leaf(ir, *part).is_some() || known.contains(part))
        })
    });
    let deep = settled(known.clone(), |deep, ty| {
        (parts(ir, ty).iter().flatten()).any(|part| deep.contains(part))
    });
    (known.into_iter())
        .map(|ty| {
            let (number, deep) = (numbers[&ty], deep.contains(&ty));
            (ty, Direct { number, deep })
        })
        .collect()
}

/// Takes the types out that do not fit to the others, until all of them fit.
fn settled(
    mut types: FxHashSet<TypeId>,
    fits: impl Fn(&FxHashSet<TypeId>, TypeId) -> bool,
) -> FxHashSet<TypeId> {
    loop {
        let left: Vec<_> = (types.iter().copied())
            .filter(|ty| !fits(&types, *ty))
            .collect();
        if left.is_empty() {
            return types;
        }
        for ty in left {
            types.remove(&ty);
        }
    }
}

/// The type that a function `cn_jsonr<n>` or `cn_jsond<n>` gives: `T` of `Result<T, JsonError>`.
fn read_type(ir: &FileIr, func: &Func) -> Option<TypeId> {
    match &ir.types[func.result] {
        Type::Named { args, .. } => args.first().copied(),
        _ => None,
    }
}

/// The method of `cn_rt::CnJsonDirect` that reads a type with no parts of the program.
fn leaf(ir: &FileIr, ty: TypeId) -> Option<String> {
    Some(match ir.types[ty] {
        Type::Bool => "bool()".into(),
        Type::Int => "int()".into(),
        Type::Float => "float()".into(),
        Type::Fixed(Fixed::F32) => "float().map(|cn_v| cn_v as ::std::primitive::f32)".into(),
        Type::Fixed(fixed) => {
            let method = match fixed {
                Fixed::I64 | Fixed::U64 => "wide",
                _ => "fixed",
            };
            format!("{method}::<::std::primitive::{}>()", fixed.name())
        }
        Type::String => "string()".into(),
        Type::Char => "char()".into(),
        Type::Bytes => "bytes()".into(),
        Type::Named { decl, .. } if ir.decls[decl].name == Name::Made(MadeName::JsonValue) => {
            "value()".into()
        }
        _ => return None,
    })
}

/// The types of the parts of a type, or `None` for a type with no one-pass reader.
fn parts(ir: &FileIr, ty: TypeId) -> Option<Vec<TypeId>> {
    if leaf(ir, ty).is_some() {
        return Some(Vec::new());
    }
    Some(match &ir.types[ty] {
        Type::Optional(part) | Type::Array(part) | Type::Set(part) => vec![*part],
        Type::Map(key, held) => vec![*key, *held],
        Type::Tuple(parts) => parts.clone(),
        _ if ir.is_error(ty) || ir.is_headers(ty) => return None,
        _ => match ir.record_fields(ty) {
            Some(fields) => fields.iter().map(|field| field.ty).collect(),
            None => (variants(ir, ty)?.into_iter())
                .flat_map(|(_, fields)| fields)
                .map(|(_, ty)| ty)
                .collect(),
        },
    })
}

/// The variants of an enum: what the text has for each one, and its fields.
type Variants = Vec<(Lit, Vec<(Box<str>, TypeId)>)>;

fn variants(ir: &FileIr, ty: TypeId) -> Option<Variants> {
    let variants = ir.enum_variants(ty)?;
    let payloads = !ir.is_plain_enum(ty);
    let mut names = field_names(ir, ty)?.into_iter();
    (variants.iter().enumerate())
        .map(|(index, variant)| {
            let fields = (0..variant.fields.len())
                .map(|field| {
                    let name = names.next()?;
                    let ty = ir.enum_variant_field(ty, index, field)?;
                    (name != "kind").then_some((name.into(), ty))
                })
                .collect::<Option<_>>()?;
            let text = match &variant.raw {
                Some(raw) if !payloads || matches!(raw, Lit::Str(_)) => raw.clone(),
                Some(_) => return None,
                None => Lit::Str(user(&variant.name)?.into()),
            };
            Some((text, fields))
        })
        .collect()
}

/// The names that the text has for the fields of a record, or of each variant of an enum in turn.
fn field_names(ir: &FileIr, ty: TypeId) -> Option<Vec<&str>> {
    match &ir.types[ty] {
        // The fields of a `public` type have their native names here (MOD5).
        Type::Named { decl, .. } if !ir.decls[*decl].source_fields.is_empty() => {
            ir.decls[*decl].source_fields.iter().map(user).collect()
        }
        Type::Named { decl, .. } => (ir.decls[*decl].kind.fields())
            .map(|field| user(&field.name))
            .collect(),
        _ => (ir.record_fields(ty)?.iter())
            .map(|field| user(field.name))
            .collect(),
    }
}

fn user(name: &Name) -> Option<&str> {
    match name {
        Name::User(name) => Some(name),
        _ => None,
    }
}

const NONE: &str = "::std::option::Option::None";
const SOME: &str = "::std::option::Option::Some";

fn line(w: &mut CodeWriter, text: &str) {
    w.newline();
    w.text(text);
}

/// The name of the one-pass reader of a function `cn_jsonr<n>`.
fn direct_name(number: u32) -> String {
    format!("cn_jsonq{number}")
}

/// A member of an object: its name, its type, and the default of a missing one, `None` when it has to be there.
struct Member<'a> {
    name: &'a str,
    ty: TypeId,
    default: Missing<'a>,
}

enum Missing<'a> {
    /// The other reader decides.
    GiveUp,
    Null,
    Value(&'a Expr),
    /// The call of a default that runs code of the program. It must not run two times.
    Run(Box<Expr>),
}

impl Body<'_> {
    /// The one-pass reader of the type of a function `cn_jsonr<n>`, where it has one.
    pub(super) fn direct_reader(&self) -> Option<(TypeId, Direct)> {
        let Name::Made(MadeName::Json {
            kind: JsonFn::Read, ..
        }) = self.func.name
        else {
            return None;
        };
        let ty = read_type(self.m.ir, self.func)?;
        let reader = (self.func.type_params.is_empty()).then(|| self.m.direct.get(&ty))??;
        Some((ty, *reader))
    }

    /// The first statement of a function `cn_jsond<n>`, for a type with a one-pass reader.
    pub(super) fn direct_decoder(&self) -> Option<String> {
        let Name::Made(MadeName::Json {
            kind: JsonFn::Decode,
            ..
        }) = self.func.name
        else {
            return None;
        };
        let ty = read_type(self.m.ir, self.func)?;
        let reader = self.m.direct.get(&ty)?;
        let (start, value) = match reader.deep {
            true => ("json_deep", "*cn_v"),
            false => ("json_direct", "cn_v"),
        };
        Some(format!(
            "if let {SOME}(cn_v) = {}(cn_a0, {}) {{ return ::std::result::Result::Ok({value}); }}",
            self.rt(start),
            direct_name(reader.number)
        ))
    }

    /// The reader that a generic function takes for `read`, a function `cn_jsonr<n>`.
    pub(super) fn direct_codec(&self, item: ItemRef, read: &str) -> Option<String> {
        let (_, reader) = Body::new(self.m, self.head(item)).direct_reader()?;
        let codec = match reader.deep {
            true => "json_deep_codec",
            false => "json_codec",
        };
        let direct = direct_name(reader.number);
        Some(format!("{}({direct}, {direct}, {read})", self.rt(codec)))
    }

    pub(super) fn direct_function(&self, w: &mut CodeWriter, ty: TypeId, reader: Direct) {
        let locals = self.direct_locals(ty);
        let func = Func {
            locals,
            params: Vec::new(),
            body: Block::default(),
            ..self.func.clone()
        };
        let body = Body::new(self.m, &func);
        self.m.guard(w);
        w.text(&format!(
            "fn {}<const CnQ: bool>(cn_p: &mut {}<CnQ>) -> ::std::option::Option<{}> {{",
            direct_name(reader.number),
            self.rt("CnJsonDirect"),
            self.type_text(ty, false)
        ));
        w.indented(|w| {
            if reader.deep {
                line(w, "cn_p.shallow()?;");
            }
            body.direct_body(w, ty);
        });
        w.newline();
        w.text("}");
    }

    /// A local for each part: the fields of the record, or of each variant in turn, or the elements of the tuple.
    fn direct_locals(&self, ty: TypeId) -> canoa_base::IdVec<LocalId, Local> {
        let mut locals = canoa_base::IdVec::new();
        for (index, ty) in parts(self.m.ir, ty).into_iter().flatten().enumerate() {
            locals.push(Local {
                name: Name::Temp {
                    prefix: TempPrefix::T,
                    n: index as u32 + 1,
                },
                ty,
                kind: LocalKind::Temp,
                repr: LocalRepr::Plain,
                changed: false,
                unused: false,
                counter: None,
                origin: Origin::Made(Default::default()),
            });
        }
        locals
    }

    /// The call that reads a value of a type.
    fn direct_call(&self, ty: TypeId) -> String {
        match leaf(self.m.ir, ty) {
            Some(leaf) => format!("cn_p.{leaf}"),
            None => format!("{}(cn_p)", direct_name(self.m.direct[&ty].number)),
        }
    }

    fn direct_body(&self, w: &mut CodeWriter, ty: TypeId) {
        if leaf(self.m.ir, ty).is_some() {
            return line(w, &self.direct_call(ty));
        }
        match self.ty(ty) {
            Type::Optional(inner) => {
                line(w, &format!("if cn_p.null() {{ return {SOME}({NONE}); }}"));
                line(w, &format!("{SOME}({SOME}({}?))", self.direct_call(*inner)));
            }
            Type::Array(part) | Type::Set(part) => {
                let (new, add) = match self.ty(ty) {
                    Type::Array(_) => ("::std::vec::Vec::new()".to_owned(), "push"),
                    _ => (self.rt("CnSet::new()"), "add"),
                };
                line(w, "cn_p.open(b'[')?;");
                line(w, &format!("let mut cn_all = {new};"));
                line(
                    w,
                    &format!(
                        "while cn_p.item()? {{ cn_all.{add}({}?); }}",
                        self.direct_call(*part)
                    ),
                );
                line(w, &format!("{SOME}(cn_all)"));
            }
            Type::Map(key, held) => {
                line(w, "let mut cn_all = ::std::vec::Vec::new();");
                let object = matches!(self.ty(*key), Type::String);
                if object {
                    line(w, "cn_p.open(b'{')?;");
                    line(
                        w,
                        &format!(
                            "while let {SOME}(cn_key) = cn_p.entry()? {{ cn_all.push((cn_key, {}?)); }}",
                            self.direct_call(*held)
                        ),
                    );
                } else {
                    line(w, "cn_p.open(b'[')?;");
                    line(
                        w,
                        &format!(
                            "while cn_p.item()? {{ cn_p.open(b'[')?; cn_all.push(({}, {})); cn_p.end()?; }}",
                            self.direct_part(*key),
                            self.direct_part(*held)
                        ),
                    );
                }
                let make = if object {
                    "json_map"
                } else {
                    "CnMap::from_entries"
                };
                line(w, &format!("{SOME}({}(cn_all))", self.rt(make)));
            }
            Type::Tuple(parts) => {
                line(w, "cn_p.open(b'[')?;");
                let parts: Vec<_> = parts.iter().map(|part| self.direct_part(*part)).collect();
                line(w, &format!("let cn_all = ({},);", parts.join(", ")));
                line(w, "cn_p.end()?;");
                line(w, &format!("{SOME}(cn_all)"));
            }
            _ => match self.m.ir.record_fields(ty) {
                Some(fields) => {
                    let names = field_names(self.m.ir, ty).expect("declared fields");
                    let members: Vec<_> = (fields.iter().zip(names))
                        .map(|(field, name)| Member {
                            name,
                            ty: field.ty,
                            default: self.missing(ty, field),
                        })
                        .collect();
                    self.direct_object(w, &members, 0, false);
                    let fields = (members.iter().enumerate())
                        .map(|(index, member)| canoa_ir::FieldInit {
                            field: index as u32,
                            value: self.taken(index, member.ty),
                            from: canoa_ir::FieldFrom::Written,
                        })
                        .collect();
                    self.direct_value(w, ty, ExprKind::Record { ty, fields });
                }
                None => self.direct_enum(w, ty),
            },
        }
    }

    /// An element that has to stand here.
    fn direct_part(&self, ty: TypeId) -> String {
        format!("{{ cn_p.part()?; {}? }}", self.direct_call(ty))
    }

    fn direct_value(&self, w: &mut CodeWriter, ty: TypeId, kind: ExprKind) {
        line(w, &format!("{SOME}("));
        let value = Expr {
            kind,
            ty,
            origin: Origin::Made(Default::default()),
        };
        self.expr(w, &value, At::Any, Want::Owned);
        w.text(")");
    }

    fn direct_enum(&self, w: &mut CodeWriter, ty: TypeId) {
        let plain = self.m.ir.is_plain_enum(ty);
        let variants = variants(self.m.ir, ty).expect("an enum with a reader");
        let whole = matches!(variants.first(), Some((Lit::Int(_), _)));
        w.newline();
        w.text(match (plain, whole) {
            (true, true) => "match cn_p.int()? {",
            (true, false) => "match cn_p.word()? {",
            _ => "match cn_p.tag()? {",
        });
        w.indented(|w| {
            let mut first = 0;
            for (index, (text, fields)) in variants.iter().enumerate() {
                w.newline();
                w.text(&match text {
                    Lit::Str(text) => string_literal(text),
                    other => typed_literal(other, &Type::Int),
                });
                w.text(" => {");
                w.indented(|w| {
                    let members: Vec<_> = (fields.iter())
                        .map(|(name, ty)| Member {
                            name,
                            ty: *ty,
                            default: match self.ty(*ty) {
                                Type::Optional(_) => Missing::Null,
                                _ => Missing::GiveUp,
                            },
                        })
                        .collect();
                    if !plain {
                        self.direct_object(w, &members, first, true);
                    }
                    let payload = (members.iter().enumerate())
                        .map(|(index, member)| self.taken(first + index, member.ty))
                        .collect();
                    let variant = index as u32;
                    self.direct_value(
                        w,
                        ty,
                        ExprKind::Variant {
                            ty,
                            variant,
                            payload,
                        },
                    );
                });
                w.newline();
                w.text("}");
                first += fields.len();
            }
            line(w, &format!("_ => {NONE},"));
        });
        w.newline();
        w.text("}");
    }

    /// What a missing field gives.
    fn missing<'b>(&self, holder: TypeId, field: &RecordField<'b>) -> Missing<'b> {
        // The type of another default can hold a type parameter of the holder.
        let known = matches!(self.ty(holder), Type::Named { args, .. } if args.is_empty());
        match field.default {
            Some(FieldDefault::Constant(value))
                if matches!(value.kind, ExprKind::Lit(Lit::Null)) =>
            {
                Missing::Null
            }
            Some(FieldDefault::Constant(value)) => {
                let simple = match &value.kind {
                    ExprKind::Lit(_) => true,
                    ExprKind::Array(parts) => known && parts.is_empty(),
                    ExprKind::Variant { payload, .. } => known && payload.is_empty(),
                    _ => false,
                };
                if simple {
                    Missing::Value(value)
                } else {
                    Missing::GiveUp
                }
            }
            Some(FieldDefault::Hidden(default)) if known => Missing::Run(Box::new(Expr {
                kind: ExprKind::call(Call {
                    callee: Callee::Fn(*default),
                    type_args: Vec::new(),
                    args: Vec::new(),
                    hidden: Vec::new(),
                    mark: OpMark {
                        proof: Proof::NoCheck,
                        zero_test: false,
                        non_negative: false,
                        in_index: false,
                    },
                    fit_test: false,
                    scratch: Default::default(),
                }),
                ty: field.ty,
                origin: Origin::Made(Default::default()),
            })),
            Some(FieldDefault::Hidden(_)) => Missing::GiveUp,
            None if matches!(self.ty(field.ty), Type::Optional(_)) => Missing::Null,
            None => Missing::GiveUp,
        }
    }

    /// Reads the members of an object into the locals from `first` on. The object of a variant holds its name too.
    fn direct_object(&self, w: &mut CodeWriter, members: &[Member], first: usize, tagged: bool) {
        let names: Vec<_> = (tagged.then_some("kind").into_iter())
            .chain(members.iter().map(|member| member.name))
            .map(string_literal)
            .collect();
        let read = |index: usize, member: &Member| {
            let value = self.direct_call(member.ty);
            format!("cn_t{} = {SOME}({value}?)", first + index + 1)
        };
        line(w, "cn_p.open(b'{')?;");
        line(w, "let mut cn_next = 0usize;");
        if tagged {
            line(w, "let mut cn_kind = false;");
        }
        for (index, member) in members.iter().enumerate() {
            line(
                w,
                &format!(
                    "let mut cn_t{}: ::std::option::Option<{}> = {NONE};",
                    first + index + 1,
                    self.type_text(member.ty, false)
                ),
            );
        }
        // Most texts have the members in the order of the type and no spaces.
        if tagged {
            line(
                w,
                r#"if cn_p.usual("\"kind\":") { cn_kind = true; cn_p.word()?; }"#,
            );
        }
        for (index, member) in members.iter().enumerate() {
            let comma = if index > 0 || tagged { "," } else { "" };
            line(
                w,
                &format!(
                    "if cn_p.usual({}) {{ {}; }}",
                    string_literal(&format!("{comma}\"{}\":", member.name)),
                    read(index, member)
                ),
            );
        }
        line(w, "loop {");
        w.indented(|w| {
            line(
                w,
                &format!(
                    "cn_next = match cn_p.member(cn_next, &[{}])? {{",
                    names.join(", ")
                ),
            );
            w.indented(|w| {
                if tagged {
                    line(w, "0 if !cn_kind => { cn_kind = true; cn_p.word()?; 1 }");
                }
                for (index, member) in members.iter().enumerate() {
                    let place = index + usize::from(tagged);
                    line(
                        w,
                        &format!(
                            "{place} if cn_t{}.is_none() => {{ {}; {} }}",
                            first + index + 1,
                            read(index, member),
                            place + 1
                        ),
                    );
                }
                line(
                    w,
                    &format!("{} => {{ cn_p.skip()?; cn_next }}", names.len()),
                );
                line(w, &format!("{} => break,", self.rt("JSON_END")));
                line(w, &format!("_ => return {NONE},"));
            });
            line(w, "};");
        });
        line(w, "}");
        // After a default that runs, nothing may give up.
        let runs = |member: &Member| matches!(member.default, Missing::Run(_));
        let (last, before): (Vec<_>, Vec<_>) =
            (members.iter().enumerate()).partition(|(_, member)| runs(member));
        for (index, member) in before.into_iter().chain(last) {
            let local = format!("cn_t{}", first + index + 1);
            let (value, open, close) = match &member.default {
                Missing::GiveUp => {
                    line(w, &format!("let {local} = {local}?;"));
                    continue;
                }
                Missing::Null => {
                    line(w, &format!("let {local} = {local}.unwrap_or_default();"));
                    continue;
                }
                Missing::Value(value) => (*value, "", ""),
                Missing::Run(call) => (&**call, "{ cn_p.whole()?; ", " }"),
            };
            let given = format!("{SOME}(cn_v) => cn_v, {NONE} => {open}");
            line(w, &format!("let {local} = match {local} {{ {given}"));
            self.expected(w, value, At::Any, Want::Owned, member.ty);
            w.text(&format!("{close} }};"));
        }
    }

    /// The value of a local, which nothing reads again.
    fn taken(&self, index: usize, ty: TypeId) -> Expr {
        let mark = match self.m.ir.classes[ty] {
            canoa_ir::TypeClass::Plain => StoreMark::Plain,
            _ => StoreMark::Move,
        };
        Expr {
            kind: ExprKind::Use {
                place: Place {
                    root: Root::Local(LocalId(index as u32)),
                    steps: Vec::new(),
                },
                how: Use::Store(mark),
            },
            ty,
            origin: Origin::Made(Default::default()),
        }
    }
}
