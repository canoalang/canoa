//! The variants with the mark `from`, and the record literal that stands for a list of variants
//! (`language/types-and-checking.md`, sections 5.4 and 5.5).
//!
//! The checker decides which variant takes a value; `written` then writes that variant into a copy of the HIR,
//! as a person would write it: `"a"` becomes `.Words("a")`. So the facts, the lowering and the targets have one form.

use canoa_base::{FxHashMap, IdVec, Span, Symbol};

use crate::diag::{diag, label};
use crate::hir::field_span;
use crate::resolve::{SigError, SigPlace};
use crate::{
    Arg, Arm, ArrayPart, BinOp, Body, BodySpans, BodyTypes, DeclIndex, DeclPart, DefId, DefKind,
    Expr, ExprId, FieldTy, FileHir, Lit, Local, LocalKind, Pat, PatId, RecordPart, ResolveInput,
    Signatures, TakenNull, Ty, TypeParamTy, VariantTy, Written,
};

/// What the form of an expression shows, and what its type shows. No two marked variants of an enum share one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Null,
    Bool,
    Number,
    Char,
    String,
    Bytes,
    Function,
    Record,
    List,
    Map,
    Set,
    Named(DefId),
}

impl Kind {
    pub(crate) fn text(self, sigs: &Signatures) -> String {
        match self {
            Kind::Null => "`null`".into(),
            Kind::Bool => "a `bool`".into(),
            Kind::Number => "a number".into(),
            Kind::Char => "a `char`".into(),
            Kind::String => "a `string`".into(),
            Kind::Bytes => "`Bytes`".into(),
            Kind::Function => "a function".into(),
            Kind::Record => "a record".into(),
            Kind::List => "a list".into(),
            Kind::Map => "a `Map`".into(),
            Kind::Set => "a `Set`".into(),
            Kind::Named(def) => format!("a `{}`", sigs.defs[&def].name),
        }
    }
}

/// The kinds of the values that a place of this type takes. A type parameter shows none.
pub(crate) fn kinds(ty: &Ty, sigs: &Signatures) -> Vec<Kind> {
    let one = match ty {
        Ty::Optional(inner) => {
            let mut all = kinds(inner, sigs);
            all.push(Kind::Null);
            return all;
        }
        // A record literal stands for a list of variants.
        Ty::Array(inner) if matches!(&**inner, Ty::Named(def, _) if matches!(sigs.defs[def].kind, DefKind::Enum { .. })) =>
        {
            return vec![Kind::List, Kind::Record];
        }
        Ty::Bool => Kind::Bool,
        Ty::Int | Ty::Float | Ty::Fixed(_) => Kind::Number,
        Ty::Char => Kind::Char,
        Ty::String => Kind::String,
        Ty::Bytes => Kind::Bytes,
        Ty::Fn { .. } => Kind::Function,
        Ty::Shape(_) => Kind::Record,
        Ty::Array(_) | Ty::Tuple(_) => Kind::List,
        Ty::Map(..) => Kind::Map,
        Ty::Set(_) => Kind::Set,
        Ty::Named(def, _) => match sigs.defs[def].kind {
            DefKind::Record { .. } => Kind::Record,
            _ => Kind::Named(*def),
        },
        Ty::Error
        | Ty::Never
        | Ty::Void
        | Ty::Param(_)
        | Ty::Foreign
        | Ty::TextWriter
        | Ty::Range => return Vec::new(),
    };
    vec![one]
}

/// What two payload fields both take, whatever the type arguments are: a kind, or the values of a type parameter.
pub(crate) fn both_take(
    a: &Ty,
    b: &Ty,
    parameters: &[TypeParamTy],
    sigs: &Signatures,
) -> Option<String> {
    let others = kinds(b, sigs);
    if let Some(kind) = kinds(a, sigs).iter().find(|kind| others.contains(kind)) {
        return Some(kind.text(sigs));
    }
    let parameter = |ty: &Ty| match ty {
        Ty::Param(at) => Some(*at),
        Ty::Optional(inner) => match **inner {
            Ty::Param(at) => Some(at),
            _ => None,
        },
        _ => None,
    };
    let at = parameter(a).filter(|_| parameter(a) == parameter(b))?;
    Some(format!("a `{}`", parameters[at as usize].name))
}

impl VariantTy {
    /// The one field of a marked variant that takes a value.
    pub(crate) fn taker(&self) -> Option<&FieldTy> {
        match &self.fields[..] {
            [field] if self.from => Some(field),
            _ => None,
        }
    }
    /// The value field of the marked variant that takes the entries with a quoted name.
    pub fn open_entry(&self) -> Option<&FieldTy> {
        match &self.fields[..] {
            [name, value] if self.from && name.ty == Ty::String => Some(value),
            _ => None,
        }
    }
}

/// The errors of the marks of every enum.
pub(crate) fn validate(files: &[ResolveInput<'_>], sigs: &mut Signatures) {
    let mut found = Vec::new();
    for input in files {
        for index in 0..input.summary.decls.len() {
            let def = DefId {
                file: input.file,
                decl: DeclIndex(index as u32),
            };
            if let Some(kind @ DefKind::Enum { variants, .. }) =
                sigs.defs.get(&def).map(|sig| &sig.kind)
                && variants.iter().any(|variant| variant.from)
            {
                marks(def, kind, sigs, &mut found);
            }
        }
    }
    sigs.errors.extend(found);
}

fn marks(def: DefId, kind: &DefKind, sigs: &Signatures, out: &mut Vec<SigError>) {
    let DefKind::Enum {
        raw,
        variants,
        type_params,
        ..
    } = kind
    else {
        unreachable!("an enum with marks")
    };
    let mut taken: Vec<(&FieldTy, usize)> = Vec::new();
    let mut open: Option<usize> = None;
    for (index, variant) in variants.iter().enumerate().filter(|(_, v)| v.from) {
        let name = &variant.name;
        let mut first = None;
        let message = if raw.is_some() {
            Some("An enum with raw values has no `from` variant.".to_string())
        } else if variant.open_entry().is_some() {
            first = open.replace(index);
            first.map(|first| {
                let other = &variants[first].name;
                format!("`{other}` and `{name}` both take the entries with a quoted name.")
            })
        } else if let Some(field) = variant.taker() {
            let clash = taken.iter().find_map(|&(other, at)| {
                Some((at, both_take(&field.ty, &other.ty, type_params, sigs)?))
            });
            taken.push((field, index));
            if let Some((other, what)) = clash {
                first = Some(other);
                Some(format!(
                    "`{}` and `{name}` both take {what}. Remove one `from`; its variant is then written.",
                    variants[other].name,
                ))
            } else if kinds(&field.ty, sigs).is_empty()
                && !matches!(field.ty, Ty::Param(_) | Ty::Error)
            {
                Some(format!(
                    "`from {name}` takes no value that a program can write."
                ))
            } else {
                None
            }
        } else {
            Some(format!(
                "`from {name}` takes one value, so it has one payload field, or a name of type `string` and a value."
            ))
        };
        let Some(message) = message else { continue };
        let mut diagnostic = diag("from-variant", Span::default(), message);
        if first.is_some() {
            diagnostic
                .labels
                .push(label(def.file, Span::default(), "The other variant."));
        }
        let place = |index: usize| SigPlace::Decl(def, DeclPart::Variant(index as u32));
        out.push(SigError {
            diagnostic,
            at: place(index),
            label_at: first.map(place).into_iter().collect(),
            edit_at: Vec::new(),
        });
    }
}

fn variants(def: DefId, sigs: &Signatures) -> &[VariantTy] {
    match &sigs.defs[&def].kind {
        DefKind::Enum { variants, .. } => variants,
        _ => unreachable!("the owner of a variant is an enum"),
    }
}

fn sorted<T: Copy>(found: &FxHashMap<ExprId, T>) -> Vec<(ExprId, T)> {
    let mut list: Vec<_> = found.iter().map(|(&id, &item)| (id, item)).collect();
    list.sort_unstable_by_key(|(id, _)| *id);
    list
}

/// The HIR of the file with the variants that its values take, or `None` when no value takes one.
pub(crate) fn written(
    file: &FileHir,
    sigs: &Signatures,
    types: &IdVec<crate::BodyId, BodyTypes>,
) -> Option<FileHir> {
    if (types.iter()).all(|(_, body)| body.taken.is_empty() && body.entries.is_empty()) {
        return None;
    }
    let mut hir = file.clone();
    for (id, types) in types.iter() {
        let body = &mut hir.bodies[id];
        let spans = &mut hir.index.bodies[id];
        for (expr, def) in sorted(&types.entries) {
            let Expr::Record(parts) = body.exprs[expr].clone() else {
                unreachable!("the entries of a record literal")
            };
            let record = spans.exprs[expr];
            let items = parts.into_iter().map(|part| {
                let (name, value, quoted) = match part {
                    RecordPart::Field {
                        name,
                        value,
                        quoted,
                    } => (name, value, quoted),
                    RecordPart::Spread(list) => return ArrayPart::Spread(list),
                    RecordPart::Shorthand(_) => {
                        unreachable!("the HIR builder gives a shorthand its name expression")
                    }
                };
                let span = spans.exprs[value];
                let key = field_span(&hir.index.occurrences, record, span);
                let declared = |name: &str| (variants(def, sigs).iter()).any(|v| &*v.name == name);
                if !quoted || declared(hir.names.name(name)) {
                    return ArrayPart::Item(construct(body, spans, (span, key), name, vec![value]));
                }
                let text = Lit::Str(hir.names.name(name).into());
                let text = node(body, spans, key, Expr::Lit(text));
                let open = variants(def, sigs)
                    .iter()
                    .find(|variant| variant.open_entry().is_some());
                let open = hir
                    .names
                    .intern(&open.expect("a variant for the name").name);
                ArrayPart::Item(construct(body, spans, (span, key), open, vec![text, value]))
            });
            body.exprs[expr] = Expr::Array(items.collect());
        }
        for (expr, taken) in sorted(&types.taken) {
            let name = &variants(taken.owner, sigs)[taken.variant as usize].name;
            let name = hir.names.intern(name);
            // The nodes that no text writes stand at the start of the value.
            let span = spans.exprs[expr];
            let start = Span::new(span.start, span.start);
            let value = body.exprs[expr].clone();
            let value = node(body, spans, span, value);
            if let Some(adapter) = body.adapters.remove(&expr) {
                body.adapters.insert(value, adapter);
            }
            // `x`, or `x == null ? .None(null) : .Some(x)` when another variant takes `null`.
            let null = taken.null.map(|null| match null {
                TakenNull::Place => None,
                TakenNull::Variant(at) => {
                    let name = &variants(taken.owner, sigs)[at as usize].name;
                    Some(hir.names.intern(name))
                }
            });
            let names = (hir.names.intern("x"), hir.names.intern("map"));
            body.exprs[expr] = if taken.spread {
                let (param, item) = binding(
                    body,
                    spans,
                    start,
                    names.0,
                    LocalKind::Param(Written::Plain),
                );
                let lambda = Expr::Lambda {
                    params: vec![param],
                    param_types: vec![None],
                    result: None,
                    body: chosen(body, spans, (span, start), name, null, item),
                    is_async: false,
                };
                let lambda = node(body, spans, start, lambda);
                let member = Expr::Member {
                    receiver: value,
                    name: names.1,
                    optional: taken.optional,
                };
                call(node(body, spans, start, member), vec![lambda])
            } else if null.is_some() {
                let (pat, item) = binding(body, spans, span, names.0, LocalKind::Bind);
                let arm = Arm {
                    pat,
                    guard: None,
                    body: chosen(body, spans, (span, start), name, null, item),
                };
                Expr::Match {
                    on: value,
                    arms: vec![arm],
                }
            } else {
                call(node(body, spans, start, Expr::Variant(name)), vec![value])
            };
            body.made.insert(expr);
        }
    }
    Some(hir)
}

/// A new local with its pattern, and the name that reads it.
fn binding(
    body: &mut Body,
    spans: &mut BodySpans,
    at: Span,
    name: Symbol,
    kind: LocalKind,
) -> (PatId, Expr) {
    let local = body.locals.push(Local { name, kind });
    spans.locals.push(at);
    spans.local_keywords.push(None);
    let pat = body.pats.push(Pat::Bind(local));
    spans.pats.push(at);
    (pat, Expr::Name(name))
}

/// `.name(item)`, after a test of `null` when something else takes it: `Some(None)` is the place itself.
/// The item shows as the whole value, `span`; the nodes that no text writes stand at `at`.
fn chosen(
    body: &mut Body,
    spans: &mut BodySpans,
    (span, at): (Span, Span),
    name: Symbol,
    null: Option<Option<Symbol>>,
    item: Expr,
) -> ExprId {
    let value = node(body, spans, span, item.clone());
    let made = construct(body, spans, (at, at), name, vec![value]);
    let Some(null) = null else {
        return made;
    };
    let mut nothing = node(body, spans, at, Expr::Lit(Lit::Null));
    if let Some(taker) = null {
        nothing = construct(body, spans, (at, at), taker, vec![nothing]);
    }
    let item = node(body, spans, at, item);
    let literal = node(body, spans, at, Expr::Lit(Lit::Null));
    let cond = node(body, spans, at, Expr::Binary(BinOp::Eq, item, literal));
    let choice = Expr::Cond {
        cond,
        then: nothing,
        otherwise: made,
    };
    node(body, spans, at, choice)
}

fn node(body: &mut Body, spans: &mut BodySpans, span: Span, value: Expr) -> ExprId {
    spans.exprs.push(span);
    body.exprs.push(value)
}

fn call(callee: ExprId, args: Vec<ExprId>) -> Expr {
    Expr::Call {
        callee,
        type_args: Vec::new(),
        args: args.into_iter().map(Arg::Value).collect(),
        optional: false,
    }
}

/// The call `.name(args)`; `key` is the place that names the variant.
fn construct(
    body: &mut Body,
    spans: &mut BodySpans,
    (span, key): (Span, Span),
    name: Symbol,
    args: Vec<ExprId>,
) -> ExprId {
    let callee = node(body, spans, key, Expr::Variant(name));
    let made = node(body, spans, span, call(callee, args));
    body.made.insert(made);
    made
}

/// The name that a person most likely wanted.
pub(crate) fn nearest<'a>(name: &str, names: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    names
        .filter_map(|other| Some((name_distance(name, other)?, other)))
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, other)| other)
}

/// How far `other` is from `name`, when a person can have written `name` for it: the same letters in another case, or
/// at most two letters away.
pub fn name_distance(name: &str, other: &str) -> Option<usize> {
    let distance = distance(&name.to_lowercase(), &other.to_lowercase());
    (distance <= 2 && distance < name.len().div_ceil(2)).then_some(distance)
}

/// The bytes to add, drop, change or swap with the next one between two texts.
fn distance(a: &str, b: &str) -> usize {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut before = Vec::new();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut next = vec![i];
        for j in 1..=b.len() {
            let change = row[j - 1] + usize::from(a[i - 1] != b[j - 1]);
            let mut best = change.min(row[j].min(next[j - 1]) + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(before[j - 2] + 1);
            }
            next.push(best);
        }
        before = std::mem::replace(&mut row, next);
    }
    row[b.len()]
}
