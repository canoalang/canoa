//! Match typing and the pattern-matrix check of TYP9. Additional pattern families remain gated.
use super::*;

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(super) enum Key {
    True,
    False,
    Null,
    Some,
    Product,
    Variant(u32),
    Int(i128),
    Float(u64),
    Str(Box<str>),
    Char(char),
}
#[derive(Clone, Debug)]
pub(super) enum Pattern {
    Wild,
    Constructor(Key, Vec<Pattern>),
    Or(Vec<(PatId, Pattern)>),
    Bad,
}
impl Pattern {
    fn bad(&self) -> bool {
        match self {
            Self::Bad => true,
            Self::Constructor(_, parts) => parts.iter().any(Self::bad),
            Self::Or(parts) => parts.iter().any(|(_, part)| part.bad()),
            Self::Wild => false,
        }
    }
}
#[derive(Clone)]
struct Column {
    ty: TypeId,
    cases: Option<Vec<bool>>,
}
#[derive(Clone)]
struct Constructor {
    key: Key,
    parts: Vec<TypeId>,
    display: Display,
}
#[derive(Clone)]
enum Display {
    Text(String),
    Variant(String),
    Tuple,
    Record(Vec<Box<str>>),
    Some,
}
#[derive(Clone)]
enum Witness {
    Wild,
    Constructor(Display, Vec<Witness>),
}
impl Witness {
    fn text(&self, fix: bool) -> String {
        match self {
            Self::Wild => "_".into(),
            Self::Constructor(Display::Some, parts) => match &parts[0] {
                Self::Wild if !fix => "a value that is not `null`".into(),
                part => part.text(fix),
            },
            Self::Constructor(Display::Text(text), _) => text.clone(),
            Self::Constructor(Display::Variant(name), parts) => {
                if parts.iter().all(|part| matches!(part, Self::Wild)) {
                    format!(".{name}")
                } else {
                    format!(
                        ".{name}({})",
                        parts
                            .iter()
                            .map(|part| part.text(fix))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                }
            }
            Self::Constructor(Display::Tuple, parts) => format!(
                "[{}]",
                parts
                    .iter()
                    .map(|part| part.text(fix))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Self::Constructor(Display::Record(names), parts) => {
                let fields = names
                    .iter()
                    .zip(parts)
                    .filter(|(_, part)| !matches!(part, Witness::Wild))
                    .map(|(name, part)| format!("{name}: {}", part.text(fix)))
                    .collect::<Vec<_>>();
                if fields.is_empty() {
                    "_".into()
                } else {
                    format!("{{ {} }}", fields.join(", "))
                }
            }
        }
    }
}
type Matrix = Vec<Vec<Pattern>>;
type Bindings = FxHashMap<Symbol, (PatId, TypeId)>;

pub(super) fn statement_matches(body: &Body) -> canoa_base::FxHashSet<ExprId> {
    let mut found = canoa_base::FxHashSet::default();
    let mut pending: Vec<_> = body
        .stmts
        .iter()
        .filter_map(|(_, statement)| match statement {
            Stmt::Expr(value) => Some(*value),
            _ => None,
        })
        .collect();
    while let Some(value) = pending.pop() {
        if let Expr::Match { arms, .. } = &body.exprs[value]
            && found.insert(value)
        {
            pending.extend(arms.iter().map(|arm| arm.body));
        }
    }
    found
}

impl BodyCheck<'_, '_> {
    fn matched_type(&mut self, subject: ExprId) -> TypeId {
        self.value(subject, None);
        self.declared_match_type(subject)
    }
    fn declared_match_type(&mut self, subject: ExprId) -> TypeId {
        let read = self.out.uncoerced[subject];
        // A call of a function value names that value, not a place with the type of the result.
        if matches!(self.body.exprs[subject], Expr::Call { .. })
            || self.out.chains[subject].is_some_and(|chain| chain.nullable)
        {
            return read;
        }
        match self.out.res[subject] {
            Some(Res::Local(local)) => self.out.locals[local],
            Some(Res::Def(def)) => match &self.sigs.defs[&def].kind {
                DefKind::Const(Some(ty)) | DefKind::Let(Some(ty)) => self.table.ty(ty),
                _ => self.globals.get(&def).copied().unwrap_or(read),
            },
            Some(Res::Field(_, index)) => {
                let Expr::Member { receiver, .. } = self.body.exprs[subject] else {
                    return read;
                };
                let ty = self.declared_match_type(receiver);
                let base = match self.table.values[ty] {
                    TypeData::Optional(inner) => inner,
                    _ => ty,
                };
                self.record_fields(base)
                    .and_then(|fields| fields.get(index as usize).map(|field| field.1))
                    .unwrap_or(read)
            }
            Some(Res::Payload(def, variant, field)) => {
                let Expr::Member { receiver, .. } = self.body.exprs[subject] else {
                    return read;
                };
                let ty = self.declared_match_type(receiver);
                let base = match self.table.values[ty] {
                    TypeData::Optional(inner) => inner,
                    _ => ty,
                };
                if let TypeData::Named(_, arguments) = self.table.values[base].clone()
                    && let DefKind::Enum { variants, .. } = &self.sigs.defs[&def].kind
                    && let Some(field) = variants
                        .get(variant as usize)
                        .and_then(|variant| variant.fields.get(field as usize))
                {
                    let template = self.table.ty(&field.ty);
                    self.substitute_type(template, &arguments)
                } else {
                    read
                }
            }
            Some(Res::ShapeField(index)) => {
                let Expr::Member { receiver, .. } = self.body.exprs[subject] else {
                    return read;
                };
                let ty = self.declared_match_type(receiver);
                let base = match self.table.values[ty] {
                    TypeData::Optional(inner) => inner,
                    _ => ty,
                };
                if let TypeData::Shape(fields) = &self.table.values[base] {
                    fields[index as usize].1
                } else {
                    read
                }
            }
            _ => {
                if let Expr::Index {
                    receiver, index, ..
                } = self.body.exprs[subject]
                {
                    let ty = self.declared_match_type(receiver);
                    match &self.table.values[ty] {
                        TypeData::Array(element) => *element,
                        TypeData::Tuple(parts) => {
                            if let Expr::Lit(Lit::Int(text)) = &self.body.exprs[index] {
                                integer(text)
                                    .and_then(|index| usize::try_from(index).ok())
                                    .and_then(|index| parts.get(index).copied())
                                    .unwrap_or(read)
                            } else {
                                read
                            }
                        }
                        _ => read,
                    }
                } else {
                    read
                }
            }
        }
    }
    pub(super) fn match_type(
        &mut self,
        id: ExprId,
        on: ExprId,
        arms: &[crate::Arm],
        expected: Option<TypeId>,
    ) -> TypeId {
        let statement = self.statement_matches.contains(&id);
        let ty = if let Expr::Array(parts) = self.body.exprs[on].clone() {
            if !(2..=6).contains(&parts.len())
                || parts
                    .iter()
                    .any(|part| matches!(part, crate::ArrayPart::Spread(_)))
            {
                self.error(
                    "tuple-size",
                    self.spans.exprs[on],
                    "A match subject written as a tuple has two to six elements, without a spread.",
                );
                let error = self.table.put(TypeData::Error);
                self.value(on, Some(error));
                error
            } else {
                let parts = parts
                    .iter()
                    .map(|part| match part {
                        crate::ArrayPart::Item(value) => self.value(*value, None),
                        _ => unreachable!(),
                    })
                    .collect();
                let ty = self.table.put(TypeData::Tuple(parts));
                self.value(on, Some(ty));
                ty
            }
        } else {
            self.matched_type(on)
        };
        let ty = if self.is_foreign(ty) {
            self.needs_type(on)
        } else {
            ty
        };
        self.out.match_subjects.insert(id, ty);
        let infer = expected.is_none() && !statement;
        let mut order: Vec<_> = arms.iter().collect();
        if infer {
            order.sort_by_key(|arm| self.match_context(arm.body));
        }
        let contexts: Vec<_> = arms
            .iter()
            .filter(|arm| self.match_context(arm.body))
            .map(|arm| arm.body)
            .collect();
        let untyped = self.untyped_context(&contexts);
        // No arm gives a type, so `untyped` reports its error.
        let mut no_type = false;
        let mut inferred_context = None;
        let mut result = self.table.put(TypeData::Never);
        let mut values = Vec::new();
        for arm in order {
            self.scopes.push();
            let (pattern, bindings) = self.check_pattern(arm.pat, ty);
            self.match_patterns.insert(arm.pat, pattern);
            let mut bindings: Vec<_> = bindings.into_values().collect();
            bindings.sort_by_key(|(pat, _)| pat.index());
            for (pat, ty) in bindings {
                self.bind(pat, ty, None);
            }
            if let Some(guard) = arm.guard {
                let ty = self.value(guard, None);
                self.bool(guard, ty);
            }
            let block = matches!(self.body.exprs[arm.body], Expr::Block(_));
            let context = if statement || block {
                None
            } else if infer && self.match_context(arm.body) {
                if let Some(common) = inferred_context {
                    (!no_type || untyped != Some(arm.body)).then_some(common)
                } else {
                    let mut common = result;
                    let float = contexts
                        .iter()
                        .any(|body| collections::numeric_literal(self.body, *body) == Some(true));
                    no_type =
                        untyped.is_some() && matches!(self.table.values[common], TypeData::Never);
                    if no_type {
                        let error = self.table.put(TypeData::Error);
                        inferred_context = Some(error);
                        (untyped != Some(arm.body)).then_some(error)
                    } else {
                        if matches!(self.table.values[common], TypeData::Never) {
                            common = self.table.put(if float {
                                TypeData::Float
                            } else {
                                TypeData::Int
                            });
                        }
                        let base = match self.table.values[common] {
                            TypeData::Optional(inner) => inner,
                            _ => common,
                        };
                        if float && matches!(self.table.values[base], TypeData::Int) {
                            let promoted = self.table.put(TypeData::Float);
                            common = if base != common {
                                self.table.optional(promoted)
                            } else {
                                promoted
                            };
                        }
                        if contexts
                            .iter()
                            .any(|body| matches!(self.body.exprs[*body], Expr::Lit(Lit::Null)))
                        {
                            common = if self.is_foreign(common) {
                                self.foreign_beside(id, "null")
                            } else {
                                self.table.optional(common)
                            };
                        }
                        if !matches!(self.table.values[common], TypeData::Error)
                            && contexts
                                .iter()
                                .any(|body| !self.match_context_accepts(*body, common))
                        {
                            self.error(
                                "branch-types",
                                self.spans.exprs[id],
                                "The match arms have no common result type.",
                            );
                            common = self.table.put(TypeData::Error);
                        }
                        result = common;
                        inferred_context = Some(common);
                        Some(common)
                    }
                }
            } else {
                expected
            };
            let mut value = if statement || block {
                self.expr(arm.body, context)
            } else {
                self.value(arm.body, context)
            };
            if !statement
                && block
                && !matches!(self.table.values[value], TypeData::Never | TypeData::Error)
            {
                self.error("arm-must-leave", self.spans.exprs[arm.body], "A block arm of a match value must leave with `return`, `break`, `continue` or a `never` call.");
                value = self.table.put(TypeData::Error);
            }
            if statement && !block {
                if matches!(self.body.exprs[arm.body], Expr::Await(_) | Expr::Try(_))
                    && self.result_arguments(value).is_some()
                {
                    self.dropped_result(arm.body, true);
                }
                self.dropped_task(arm.body, value, true);
            }
            if statement
                && !block
                && !matches!(
                    self.body.exprs[arm.body],
                    Expr::Call { .. }
                        | Expr::New { .. }
                        | Expr::Await(_)
                        | Expr::Spawn(_)
                        | Expr::Try(_)
                        | Expr::Match { .. }
                        | Expr::Return(_)
                        | Expr::Break(_)
                        | Expr::Continue(_)
                )
                && !matches!(self.table.values[value], TypeData::Error)
            {
                self.error(
                    "dropped-value",
                    self.spans.exprs[arm.body],
                    "This arm computes a value and drops it.",
                );
            }
            values.push((arm.body, value));
            result = match self.joined_choices(id, result, value, expected) {
                Some(joined) => joined,
                None if statement => self.table.put(TypeData::Void),
                None => {
                    self.error(
                        "branch-types",
                        self.spans.exprs[arm.body],
                        "The match arms have no common result type.",
                    );
                    self.table.put(TypeData::Error)
                }
            };
            self.scopes.pop();
        }
        if statement {
            if matches!(self.table.values[result], TypeData::Never) {
                result
            } else {
                self.table.put(TypeData::Void)
            }
        } else {
            // An `int?` joins a `float` to `float?`, but it does not convert to it.
            let unfit = values.iter().find(|&&(_, ty)| {
                infer && !self.table.fits(ty, result) && !self.shorter_function_value(ty, result)
            });
            if let Some(&(arm, _)) = unfit {
                self.error(
                    "branch-types",
                    self.spans.exprs[arm],
                    "The match arms have no common result type.",
                );
                result = self.table.put(TypeData::Error);
            }
            if !matches!(self.table.values[result], TypeData::Error | TypeData::Never) {
                for arm in arms {
                    if !matches!(
                        self.table.values[self.out.exprs[arm.body]],
                        TypeData::Error | TypeData::Never
                    ) {
                        self.out.exprs[arm.body] = result;
                    }
                }
            }
            result
        }
    }
    /// The context form that reports its error when no standalone form gives a type (types 5.3, step 4): none where
    /// number literals give the type, alone or beside `null`.
    pub(super) fn untyped_context(&self, contexts: &[ExprId]) -> Option<ExprId> {
        let number = |id: ExprId| collections::numeric_literal(self.body, id).is_some();
        let first = contexts.iter().copied().find(|&id| !number(id))?;
        let typed = contexts.iter().any(|&id| number(id))
            && (contexts.iter())
                .all(|&id| number(id) || matches!(self.body.exprs[id], Expr::Lit(Lit::Null)));
        (!typed).then_some(first)
    }
    pub(super) fn match_context(&self, id: ExprId) -> bool {
        collections::numeric_literal(self.body, id).is_some()
            || self.empty_array(id)
            || matches!(self.body.exprs[id], Expr::Lit(Lit::Null))
            // Below a `try` the variants of `Result` find its two types together.
            || self.joins_context(id) && self.typing.contexts[id.index()].partial_result.is_none()
    }
    pub(super) fn match_context_accepts(&self, id: ExprId, ty: TypeId) -> bool {
        let base = match self.table.values[ty] {
            TypeData::Optional(inner) => inner,
            _ => ty,
        };
        if collections::numeric_literal(self.body, id).is_some() {
            return matches!(
                self.table.values[base],
                TypeData::Int | TypeData::Float | TypeData::Fixed(_)
            );
        }
        match &self.body.exprs[id] {
            Expr::Lit(Lit::Null) => base != ty,
            Expr::Array(parts) if parts.is_empty() => {
                matches!(self.table.values[base], TypeData::Array(_))
            }
            Expr::Variant(name) => {
                // The editor asks for the enum while the name of the variant is not written yet.
                matches!(self.table.values[base], TypeData::Named(def, _) if matches!(&self.sigs.defs[&def].kind, DefKind::Enum { variants, .. } if self.expected.is_some() || variants.iter().any(|variant| variant.name.as_ref() == self.name(*name))))
            }
            Expr::Name(name) => matches!(
                (self.name(*name), &self.table.values[base]),
                ("Map", TypeData::Map(..)) | ("Set", TypeData::Set(_))
            ),
            Expr::Call { callee, .. } => self.match_context_accepts(*callee, ty),
            Expr::Lambda { params, .. } => {
                matches!(&self.table.values[base], TypeData::Fn { params: target, .. } if target.len() >= params.len())
            }
            _ => false,
        }
    }
    fn pattern_error(&mut self, pat: PatId, code: &str, message: impl Into<String>) {
        self.error(code, self.spans.pats[pat], message);
    }
    fn check_pattern(&mut self, pat: PatId, ty: TypeId) -> (Pattern, Bindings) {
        let base = match self.table.values[ty] {
            TypeData::Optional(inner) => inner,
            _ => ty,
        };
        let nullable = base != ty;
        let mut bindings = Bindings::default();
        let source = self.body.pats[pat].clone();
        let mut pattern = match source {
            Pat::Missing => Pattern::Bad,
            Pat::Wild => Pattern::Wild,
            Pat::Bind(local) => {
                if matches!(self.table.values[ty], TypeData::Void) {
                    self.pattern_error(
                        pat,
                        "void-value",
                        "A `void` payload is matched with `_`, without a binding.",
                    );
                    bindings.insert(
                        self.body.locals[local].name,
                        (pat, self.table.put(TypeData::Error)),
                    );
                    Pattern::Bad
                } else {
                    bindings.insert(self.body.locals[local].name, (pat, ty));
                    Pattern::Wild
                }
            }
            Pat::Lit(literal) => self.literal_pattern(pat, &literal, ty),
            Pat::Variant {
                qualifier,
                name,
                fields,
            } => {
                if let TypeData::Named(def, arguments) = self.table.values[base].clone()
                    && let DefKind::Enum { variants, .. } = &self.sigs.defs[&def].kind
                {
                    let variants = variants.clone();
                    if !qualifier.is_empty() && self.pattern_owner(&qualifier) != Some(def) {
                        self.pattern_error(
                            pat,
                            "pattern-type",
                            "This variant belongs to another enum.",
                        );
                        self.error_bindings(pat, &mut bindings);
                        Pattern::Bad
                    } else if let Some(index) = variants
                        .iter()
                        .position(|variant| variant.name.as_ref() == self.name(name))
                    {
                        self.out.pattern_variants.insert(pat, index as u32);
                        let variant = &variants[index];
                        if let Some(fields) = fields {
                            if fields.len() != variant.fields.len() || fields.is_empty() {
                                self.pattern_error(
                                    pat,
                                    "variant-args",
                                    format!(
                                        "Variant `{}` has {} payload fields.",
                                        variant.name,
                                        variant.fields.len()
                                    ),
                                );
                                self.error_bindings(pat, &mut bindings);
                                Pattern::Bad
                            } else {
                                let mut parts = Vec::new();
                                for (field, declaration) in fields.iter().zip(&variant.fields) {
                                    let template = self.table.ty(&declaration.ty);
                                    let ty = self.substitute_type(template, &arguments);
                                    parts.push(self.pattern_part(*field, ty, &mut bindings));
                                }
                                Pattern::Constructor(Key::Variant(index as u32), parts)
                            }
                        } else {
                            Pattern::Constructor(
                                Key::Variant(index as u32),
                                vec![Pattern::Wild; variant.fields.len()],
                            )
                        }
                    } else {
                        self.pattern_error(
                            pat,
                            "unknown-variant",
                            format!(
                                "`{}` has no variant `{}`.",
                                self.sigs.defs[&def].name,
                                self.name(name)
                            ),
                        );
                        self.error_bindings(pat, &mut bindings);
                        Pattern::Bad
                    }
                } else {
                    if !matches!(self.table.values[base], TypeData::Error) {
                        self.pattern_error(
                            pat,
                            "pattern-type",
                            "A variant pattern needs its enum type.",
                        );
                    }
                    self.error_bindings(pat, &mut bindings);
                    Pattern::Bad
                }
            }
            Pat::Tuple(parts) => {
                if let TypeData::Tuple(types) = self.table.values[base].clone()
                    && parts.len() == types.len()
                {
                    Pattern::Constructor(
                        Key::Product,
                        parts
                            .iter()
                            .zip(types.iter())
                            .map(|(part, ty)| self.pattern_part(*part, *ty, &mut bindings))
                            .collect(),
                    )
                } else {
                    if !matches!(self.table.values[base], TypeData::Error) {
                        self.pattern_error(pat, if matches!(self.table.values[base], TypeData::Array(_)) { "array-pattern" } else { "pattern-type" }, "This pattern needs a tuple with the same number of elements; arrays have no pattern.");
                    }
                    self.error_bindings(pat, &mut bindings);
                    Pattern::Bad
                }
            }
            Pat::Record(fields) => {
                if let Some(types) = self.record_fields(base) {
                    let mut parts = vec![Pattern::Wild; types.len()];
                    let mut indices = Vec::new();
                    let mut seen = canoa_base::FxHashSet::default();
                    let mut valid = true;
                    for (name, field) in fields {
                        if !seen.insert(name) {
                            self.pattern_error(
                                field,
                                "duplicate-member",
                                "This field occurs twice in the pattern.",
                            );
                            valid = false;
                        }
                        if let Some(index) = types
                            .iter()
                            .position(|(field, _, _)| field.as_ref() == self.name(name))
                        {
                            indices.push(index as u32);
                            parts[index] = self.pattern_part(field, types[index].1, &mut bindings);
                        } else {
                            self.pattern_error(
                                field,
                                "unknown-field",
                                format!("This record has no field `{}`.", self.name(name)),
                            );
                            self.error_bindings(field, &mut bindings);
                            valid = false;
                        }
                    }
                    if valid {
                        self.out.pattern_fields.insert(pat, indices);
                        Pattern::Constructor(Key::Product, parts)
                    } else {
                        Pattern::Bad
                    }
                } else {
                    if !matches!(self.table.values[base], TypeData::Error) {
                        self.pattern_error(
                            pat,
                            "pattern-type",
                            "A record pattern needs a record type.",
                        );
                    }
                    self.error_bindings(pat, &mut bindings);
                    Pattern::Bad
                }
            }
            Pat::Or(parts) => {
                let mut alternatives = Vec::new();
                let mut established = false;
                for part in parts {
                    let (value, names) = self.check_pattern(part, ty);
                    if value.bad() {
                        if !established {
                            bindings.extend(names);
                        }
                        alternatives.push((part, value));
                        continue;
                    }
                    if !established {
                        bindings = names;
                        established = true;
                    } else if names.len() != bindings.len()
                        || names.iter().any(|(name, (_, ty))| {
                            bindings.get(name).is_none_or(|(_, first)| first != ty)
                        })
                    {
                        self.pattern_error(
                            part,
                            "alternative-bindings",
                            "Alternatives must bind the same names with the same types.",
                        );
                        alternatives.push((part, Pattern::Bad));
                        continue;
                    }
                    alternatives.push((part, value));
                }
                Pattern::Or(alternatives)
            }
        };
        // Optional enums use their variants directly, rather than a synthetic Some constructor.
        if nullable
            && !matches!(pattern, Pattern::Wild | Pattern::Bad | Pattern::Or(_))
            && !matches!(pattern, Pattern::Constructor(Key::Null, _))
            && !matches!(self.table.values[base], TypeData::Named(def, _) if matches!(self.sigs.defs[&def].kind, DefKind::Enum { .. }))
        {
            pattern = Pattern::Constructor(Key::Some, vec![pattern]);
        }
        self.out.pats[pat] = if pattern.bad() && self.expected.is_none() {
            self.table.put(TypeData::Error)
        } else {
            ty
        };
        (pattern, bindings)
    }
    fn pattern_part(&mut self, pat: PatId, ty: TypeId, bindings: &mut Bindings) -> Pattern {
        let (value, names) = self.check_pattern(pat, ty);
        for (name, (binding, ty)) in names {
            if bindings.insert(name, (binding, ty)).is_some() {
                self.pattern_error(
                    pat,
                    "duplicate-name",
                    format!("`{}` is bound twice in this pattern.", self.name(name)),
                );
                return Pattern::Bad;
            }
        }
        value
    }
    fn error_bindings(&mut self, root: PatId, bindings: &mut Bindings) {
        let mut pending = vec![root];
        let error = self.table.put(TypeData::Error);
        while let Some(pat) = pending.pop() {
            self.out.pats[pat] = error;
            match &self.body.pats[pat] {
                Pat::Bind(local) => {
                    bindings.insert(self.body.locals[*local].name, (pat, error));
                }
                Pat::Tuple(parts)
                | Pat::Or(parts)
                | Pat::Variant {
                    fields: Some(parts),
                    ..
                } => pending.extend(parts),
                Pat::Record(parts) => pending.extend(parts.iter().map(|(_, pat)| pat)),
                _ => {}
            }
        }
    }
    fn pattern_owner(&self, path: &[Symbol]) -> Option<DefId> {
        let [name] = path else {
            return None;
        };
        match self
            .sigs
            .scopes
            .get(&self.file)?
            .get(self.name(*name))?
            .first()?
        {
            Binding::Def(def) => Some(*def),
            _ => None,
        }
    }
    fn literal_pattern(&mut self, pat: PatId, literal: &Lit, ty: TypeId) -> Pattern {
        let base = match self.table.values[ty] {
            TypeData::Optional(inner) => inner,
            _ => ty,
        };
        let key = match (literal, &self.table.values[base]) {
            (_, TypeData::Error) => return Pattern::Bad,
            (Lit::Null, _) if base != ty => Some(Key::Null),
            (Lit::Null, TypeData::Param(_)) => {
                self.pattern_error(
                    pat,
                    "optional-of-type-parameter",
                    "This type parameter can be optional; a `null` pattern cannot test it.",
                );
                return Pattern::Bad;
            }
            (Lit::Bool(true), TypeData::Bool) => Some(Key::True),
            (Lit::Bool(false), TypeData::Bool) => Some(Key::False),
            (Lit::Str(value), TypeData::String) => Some(Key::Str(value.clone())),
            (Lit::Char(value), TypeData::Char) => Some(Key::Char(*value)),
            (Lit::Int(value), TypeData::Int) => integer(value)
                .filter(|value| (-9_007_199_254_740_991..=9_007_199_254_740_991).contains(value))
                .map(Key::Int),
            (Lit::Int(value) | Lit::Float(value), TypeData::Fixed(fixed)) if fixed.is_whole() => {
                super::whole_value(value)
                    .filter(|value| (fixed.range().0..=fixed.range().1).contains(value))
                    .map(Key::Int)
            }
            (Lit::Int(value), TypeData::Fixed(_)) => whole_literal_float(value)
                .filter(|value| f64::from(*value as f32) == *value)
                .map(float_key),
            (Lit::Float(value), TypeData::Fixed(_)) => value
                .replace('_', "")
                .parse::<f32>()
                .ok()
                .filter(|value| value.is_finite())
                .map(|value| float_key(value.into())),
            (Lit::Int(value), TypeData::Float) => whole_literal_float(value).map(float_key),
            (Lit::Float(value), TypeData::Float) => value
                .replace('_', "")
                .parse::<f64>()
                .ok()
                .filter(|value| value.is_finite())
                .map(float_key),
            _ => {
                self.pattern_error(
                    pat,
                    "pattern-type",
                    format!("This literal cannot match `{}`.", self.shown(ty)),
                );
                return Pattern::Bad;
            }
        };
        match key {
            Some(key) => Pattern::Constructor(key, Vec::new()),
            None => {
                self.pattern_error(
                    pat,
                    "literal-out-of-range",
                    "This numeric pattern is outside the range of its matched type.",
                );
                Pattern::Bad
            }
        }
    }

    fn constructors(&mut self, column: &Column) -> Option<Vec<Constructor>> {
        let (ty, nullable) = match self.table.values[column.ty] {
            TypeData::Optional(inner) => (inner, true),
            _ => (column.ty, false),
        };
        let mut constructors = if let TypeData::Named(def, arguments) =
            self.table.values[ty].clone()
            && let DefKind::Enum { variants, .. } = &self.sigs.defs[&def].kind
        {
            let variants = variants.clone();
            let mut constructors = Vec::new();
            for (index, variant) in variants.iter().enumerate() {
                if column
                    .cases
                    .as_ref()
                    .is_none_or(|cases| cases.get(index + 1).copied().unwrap_or(true))
                {
                    constructors.push(Constructor {
                        key: Key::Variant(index as u32),
                        parts: variant
                            .fields
                            .iter()
                            .map(|field| {
                                let template = self.table.ty(&field.ty);
                                self.substitute_type(template, &arguments)
                            })
                            .collect(),
                        display: Display::Variant(variant.name.to_string()),
                    });
                }
            }
            constructors
        } else if nullable {
            if column
                .cases
                .as_ref()
                .is_none_or(|cases| cases.get(1).copied().unwrap_or(true))
            {
                vec![Constructor {
                    key: Key::Some,
                    parts: vec![ty],
                    display: Display::Some,
                }]
            } else {
                Vec::new()
            }
        } else {
            match self.table.values[ty].clone() {
                TypeData::Bool => vec![
                    Constructor {
                        key: Key::True,
                        parts: Vec::new(),
                        display: Display::Text("true".into()),
                    },
                    Constructor {
                        key: Key::False,
                        parts: Vec::new(),
                        display: Display::Text("false".into()),
                    },
                ],
                TypeData::Tuple(parts) => vec![Constructor {
                    key: Key::Product,
                    parts: parts.into_vec(),
                    display: Display::Tuple,
                }],
                _ => {
                    let fields = self.record_fields(ty)?;
                    vec![Constructor {
                        key: Key::Product,
                        parts: fields.iter().map(|(_, ty, _)| *ty).collect(),
                        display: Display::Record(
                            fields.into_iter().map(|(name, _, _)| name).collect(),
                        ),
                    }]
                }
            }
        };
        constructors
            .retain(|constructor| constructor.parts.iter().all(|part| self.inhabited(*part)));
        if nullable
            && column
                .cases
                .as_ref()
                .is_none_or(|cases| cases.first().copied().unwrap_or(true))
        {
            constructors.push(Constructor {
                key: Key::Null,
                parts: Vec::new(),
                display: Display::Text("null".into()),
            });
        }
        Some(constructors)
    }

    fn useful(&mut self, matrix: &Matrix, query: &[Pattern], columns: &[Column]) -> bool {
        if query.is_empty() {
            return matrix.is_empty();
        }
        if matrix
            .iter()
            .any(|row| row.iter().all(|pattern| matches!(pattern, Pattern::Wild)))
        {
            return false;
        }
        // Skip a whole run of unconstrained product fields at once, rather than
        // recursing and copying every suffix of a large flat record.
        let skip = query
            .iter()
            .enumerate()
            .take_while(|(index, pattern)| {
                matches!(pattern, Pattern::Wild)
                    && matrix
                        .iter()
                        .all(|row| matches!(row[*index], Pattern::Wild))
            })
            .count();
        if skip > 0 {
            let rest = matrix.iter().map(|row| row[skip..].to_vec()).collect();
            return self.useful(&rest, &query[skip..], &columns[skip..]);
        }
        match &query[0] {
            Pattern::Bad => false,
            Pattern::Or(parts) => parts.iter().any(|(_, part)| {
                let mut query = query.to_vec();
                query[0] = part.clone();
                self.useful(matrix, &query, columns)
            }),
            Pattern::Constructor(key, parts) => {
                let constructor = match self.constructors(&columns[0]) {
                    Some(all) => {
                        match all.into_iter().find(|constructor| constructor.key == *key) {
                            Some(constructor) => constructor,
                            None => return false,
                        }
                    }
                    None => Constructor {
                        key: key.clone(),
                        parts: Vec::new(),
                        display: Display::Text(String::new()),
                    },
                };
                let mut specialized = parts.clone();
                specialized.extend_from_slice(&query[1..]);
                let mut types: Vec<_> = constructor
                    .parts
                    .iter()
                    .map(|ty| Column {
                        ty: *ty,
                        cases: None,
                    })
                    .collect();
                types.extend_from_slice(&columns[1..]);
                self.useful(&specialize(matrix, key, parts.len()), &specialized, &types)
            }
            Pattern::Wild => {
                let heads = head_keys(matrix);
                if let Some(all) = self.constructors(&columns[0])
                    && all
                        .iter()
                        .all(|constructor| heads.contains(&constructor.key))
                {
                    for constructor in all {
                        let mut specialized = vec![Pattern::Wild; constructor.parts.len()];
                        specialized.extend_from_slice(&query[1..]);
                        let mut types: Vec<_> = constructor
                            .parts
                            .iter()
                            .map(|ty| Column {
                                ty: *ty,
                                cases: None,
                            })
                            .collect();
                        types.extend_from_slice(&columns[1..]);
                        if self.useful(
                            &specialize(matrix, &constructor.key, constructor.parts.len()),
                            &specialized,
                            &types,
                        ) {
                            return true;
                        }
                    }
                    false
                } else {
                    self.useful(&defaults(matrix), &query[1..], &columns[1..])
                }
            }
        }
    }

    fn witnesses(&mut self, matrix: &Matrix, columns: &[Column]) -> Vec<Vec<Witness>> {
        if columns.is_empty() {
            return if matrix.is_empty() {
                vec![Vec::new()]
            } else {
                Vec::new()
            };
        }
        if matrix
            .iter()
            .any(|row| row.iter().all(|pattern| matches!(pattern, Pattern::Wild)))
        {
            return Vec::new();
        }
        let skip = (0..columns.len())
            .take_while(|index| {
                matrix
                    .iter()
                    .all(|row| matches!(row[*index], Pattern::Wild))
            })
            .count();
        if skip > 0 {
            let rest = matrix.iter().map(|row| row[skip..].to_vec()).collect();
            return self
                .witnesses(&rest, &columns[skip..])
                .into_iter()
                .map(|row| {
                    let mut prefix = vec![Witness::Wild; skip];
                    prefix.extend(row);
                    prefix
                })
                .collect();
        }
        let heads = head_keys(matrix);
        let constructors = self.constructors(&columns[0]);
        let mut found = Vec::new();
        if let Some(all) = &constructors
            && all
                .iter()
                .all(|constructor| heads.contains(&constructor.key))
        {
            for constructor in all {
                let arity = constructor.parts.len();
                let mut types: Vec<_> = constructor
                    .parts
                    .iter()
                    .map(|ty| Column {
                        ty: *ty,
                        cases: None,
                    })
                    .collect();
                types.extend_from_slice(&columns[1..]);
                for mut row in self.witnesses(&specialize(matrix, &constructor.key, arity), &types)
                {
                    let tail = row.split_off(arity);
                    let mut rebuilt = vec![Witness::Constructor(constructor.display.clone(), row)];
                    rebuilt.extend(tail);
                    found.push(rebuilt);
                    if found.len() == 4 {
                        return found;
                    }
                }
            }
        } else {
            let tails = self.witnesses(&defaults(matrix), &columns[1..]);
            let missing: Vec<_> = match constructors {
                Some(all) if !heads.is_empty() => all
                    .into_iter()
                    .filter(|constructor| !heads.contains(&constructor.key))
                    .map(|constructor| {
                        Witness::Constructor(
                            constructor.display,
                            vec![Witness::Wild; constructor.parts.len()],
                        )
                    })
                    .collect(),
                _ => vec![Witness::Wild],
            };
            for first in missing {
                for tail in &tails {
                    let mut row = vec![first.clone()];
                    row.extend_from_slice(tail);
                    found.push(row);
                    if found.len() == 4 {
                        return found;
                    }
                }
            }
        }
        found
    }

    pub(super) fn check_matches(&mut self) {
        let matches: Vec<_> = self
            .body
            .exprs
            .iter()
            .filter_map(|(id, expr)| {
                if let Expr::Match { on, arms } = expr {
                    Some((id, *on, arms.clone()))
                } else {
                    None
                }
            })
            .collect();
        for (id, on, arms) in matches {
            let Some(&ty) = self.out.match_subjects.get(&id) else {
                continue;
            };
            if matches!(self.table.values[ty], TypeData::Error) {
                continue;
            }
            let previous = self.diagnostics.current.replace(id.index());
            let suppressed = self.diagnostics.suppressed;
            self.diagnostics.suppressed = false;
            let columns = [Column {
                ty,
                cases: self.flow.as_ref().and_then(|flow| flow.possible_cases(on)),
            }];
            let mut matrix = Matrix::new();
            let mut bad = false;
            for (index, arm) in arms.iter().enumerate() {
                let Some(pattern) = self.match_patterns.get(&arm.pat).cloned() else {
                    continue;
                };
                bad |= pattern.bad();
                if !pattern.bad() && !self.useful(&matrix, std::slice::from_ref(&pattern), &columns)
                {
                    let start = self.spans.pats[arm.pat].start;
                    let body_end = self.spans.exprs[arm.body].end;
                    let next = arms.get(index + 1).map_or(self.spans.exprs[id].end, |arm| {
                        self.spans.pats[arm.pat].start
                    });
                    let end = self
                        .find_token(body_end, next, canoa_syntax::SyntaxKind::Comma)
                        .map_or(body_end, |comma| comma.end);
                    self.unreachable_pattern(
                        self.spans.pats[arm.pat],
                        Span::new(start, end),
                        "This arm is never reached; the preceding arms or tests exclude it.",
                    );
                } else {
                    self.check_alternatives(&pattern, &[], &matrix, &columns);
                }
                if arm.guard.is_none() {
                    matrix.push(vec![pattern]);
                }
            }
            if !bad && self.useful(&matrix, &[Pattern::Wild], &columns) {
                let witnesses = self.witnesses(&matrix, &columns);
                let names: Vec<_> = witnesses
                    .iter()
                    .take(3)
                    .map(|row| row[0].text(false))
                    .collect();
                let more = if witnesses.len() > 3 {
                    ", and more"
                } else {
                    ""
                };
                let mut diagnostic = diag(
                    "non-exhaustive",
                    self.spans.exprs[on],
                    format!("This match does not handle {}{more}.", names.join(", ")),
                );
                let missing = if witnesses.len() > 3 {
                    vec!["_".into()]
                } else {
                    witnesses
                        .iter()
                        .map(|row| row[0].text(true))
                        .collect::<Vec<_>>()
                };
                let source = &self.hir.text
                    [self.spans.exprs[id].start as usize..self.spans.exprs[id].end as usize];
                if let Some(close) = source.rfind('}') {
                    let at = self.spans.exprs[id].start + close as u32;
                    let additions = missing
                        .iter()
                        .map(|pattern| format!("\n  {pattern} => trap(\"not handled\"),"))
                        .collect::<String>();
                    diagnostic.fixes.push(fix(
                        self.file,
                        "Handle the missing cases",
                        false,
                        vec![(Span::new(at, at), format!("{additions}\n"))],
                    ));
                }
                self.diagnostics.push(diagnostic);
            }
            self.diagnostics.current = previous;
            self.diagnostics.suppressed = suppressed;
        }
    }
    pub(super) fn find_token(
        &self,
        start: u32,
        end: u32,
        kind: canoa_syntax::SyntaxKind,
    ) -> Option<Span> {
        let (tokens, _) = canoa_syntax::lex(&self.hir.text[start as usize..end as usize]);
        let index = tokens.kinds.iter().position(|token| *token == kind)?;
        Some(Span::new(
            start + tokens.starts[index],
            start + tokens.starts[index + 1],
        ))
    }
    fn unreachable_pattern(&mut self, at: Span, removal: Span, message: &str) {
        let mut diagnostic = diag("unreachable-arm", at, message);
        diagnostic.fixes.push(fix(
            self.file,
            "Remove the unreachable pattern",
            true,
            vec![(removal, String::new())],
        ));
        self.diagnostics.push(diagnostic);
    }
    fn check_alternatives(
        &mut self,
        root: &Pattern,
        path: &[usize],
        matrix: &Matrix,
        columns: &[Column],
    ) {
        match pattern_at(root, path).clone() {
            Pattern::Or(parts) => {
                let mut previous = matrix.clone();
                for (index, (source, part)) in parts.iter().enumerate() {
                    let mut selected = root.clone();
                    *pattern_at_mut(&mut selected, path) = part.clone();
                    if !part.bad()
                        && !self.useful(&previous, std::slice::from_ref(&selected), columns)
                    {
                        let at = self.spans.pats[*source];
                        let removal = if index > 0 {
                            let before = self.spans.pats[parts[index - 1].0].end;
                            let separator = self
                                .find_token(before, at.start, canoa_syntax::SyntaxKind::Pipe)
                                .map_or(at.start, |pipe| pipe.start);
                            Span::new(separator, at.end)
                        } else {
                            let after = self.spans.pats[parts[index + 1].0].start;
                            let end = self
                                .find_token(at.end, after, canoa_syntax::SyntaxKind::Pipe)
                                .map_or(at.end, |pipe| pipe.end);
                            Span::new(at.start, end)
                        };
                        self.unreachable_pattern(
                            at,
                            removal,
                            "This alternative is never reached; the preceding patterns cover it.",
                        );
                    } else {
                        self.check_alternatives(&selected, path, &previous, columns);
                    }
                    previous.push(vec![selected]);
                }
            }
            Pattern::Constructor(_, parts) => {
                for index in 0..parts.len() {
                    let mut path = path.to_vec();
                    path.push(index);
                    self.check_alternatives(root, &path, matrix, columns);
                }
            }
            _ => {}
        }
    }
}

fn pattern_at<'a>(mut pattern: &'a Pattern, path: &[usize]) -> &'a Pattern {
    for index in path {
        let Pattern::Constructor(_, parts) = pattern else {
            unreachable!("constructor path")
        };
        pattern = &parts[*index];
    }
    pattern
}
fn pattern_at_mut<'a>(pattern: &'a mut Pattern, path: &[usize]) -> &'a mut Pattern {
    if let Some((index, rest)) = path.split_first() {
        let Pattern::Constructor(_, parts) = pattern else {
            unreachable!("constructor path")
        };
        pattern_at_mut(&mut parts[*index], rest)
    } else {
        pattern
    }
}
fn heads<'a>(pattern: &'a Pattern, out: &mut Vec<&'a Pattern>) {
    if let Pattern::Or(parts) = pattern {
        for (_, part) in parts {
            heads(part, out);
        }
    } else {
        out.push(pattern);
    }
}
fn head_keys(matrix: &Matrix) -> canoa_base::FxHashSet<Key> {
    let mut keys = canoa_base::FxHashSet::default();
    for row in matrix {
        let mut expanded = Vec::new();
        heads(&row[0], &mut expanded);
        for pattern in expanded {
            if let Pattern::Constructor(key, _) = pattern {
                keys.insert(key.clone());
            }
        }
    }
    keys
}
fn specialize(matrix: &Matrix, key: &Key, arity: usize) -> Matrix {
    let mut found = Matrix::new();
    for row in matrix {
        let mut expanded = Vec::new();
        heads(&row[0], &mut expanded);
        for pattern in expanded {
            let mut next = match pattern {
                Pattern::Wild => vec![Pattern::Wild; arity],
                Pattern::Constructor(found, parts) if found == key => parts.clone(),
                _ => continue,
            };
            next.extend_from_slice(&row[1..]);
            found.push(next);
        }
    }
    found
}
fn defaults(matrix: &Matrix) -> Matrix {
    let mut found = Matrix::new();
    for row in matrix {
        let mut expanded = Vec::new();
        heads(&row[0], &mut expanded);
        for pattern in expanded {
            if matches!(pattern, Pattern::Wild) {
                found.push(row[1..].to_vec());
            }
        }
    }
    found
}

/// Both zeros match one literal.
fn float_key(value: f64) -> Key {
    Key::Float(if value == 0.0 { 0 } else { value.to_bits() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::tests::checked;

    fn errors(source: &str) -> Vec<Diagnostic> {
        let (_, signatures, typed) = checked(source);
        assert!(
            signatures.errors.is_empty(),
            "{source}: {:?}",
            signatures.errors
        );
        typed
            .diagnostics
            .into_iter()
            .filter(|diagnostic| diagnostic.severity == canoa_base::Severity::Error)
            .collect()
    }
    fn expect_codes(source: &str, names: &[&str]) -> Vec<Diagnostic> {
        let found = errors(source);
        let mut codes: Vec<_> = found.iter().map(|diagnostic| diagnostic.code).collect();
        codes.sort();
        let mut wanted: Vec<_> = names.iter().map(|name| crate::diag::row(name).0).collect();
        wanted.sort();
        assert_eq!(codes, wanted, "{source}: {found:?}");
        found
    }
    fn apply(source: &str, diagnostic: &Diagnostic) -> String {
        let mut result = source.to_string();
        let mut edits: Vec<_> = diagnostic.fixes[0].edits.iter().collect();
        edits.sort_by_key(|edit| std::cmp::Reverse(edit.span.start));
        for edit in edits {
            result.replace_range(edit.span.start as usize..edit.span.end as usize, &edit.text);
        }
        result
    }

    #[test]
    fn whole_value_execution_admits_supported_subject_types() {
        for pattern in ["_", "value"] {
            for ty in ["string", "int[]", "[int, bool]"] {
                expect_codes(
                    &format!(
                        "export fn f(n: {ty}): int {{ return match (n) {{ {pattern} => 1 }} }}"
                    ),
                    &[],
                );
            }
            for ty in ["bool", "int", "float", "int?", "bool?"] {
                expect_codes(
                    &format!(
                        "export fn f(n: {ty}): int {{ return match (n) {{ {pattern} => 1 }} }}"
                    ),
                    &[],
                );
            }
        }
    }

    #[test]
    fn payload_subjects_are_executable_through_containers() {
        for source in [
            "export enum E { A, B(n: int) }; export fn f(n: E): int { return match (n) { .A => 1, _ => 2 } }",
            "export enum E { A, B(n: int) }; export type R = { inner: E }; export fn f(n: R): int { return match (n) { {inner: .A} => 1, _ => 2 } }",
            "export enum E { A, B(n: int) }; export fn f(n: E[]): int { return match (n) { _ => 1 } }",
        ] {
            expect_codes(source, &[]);
        }
    }

    #[test]
    fn payload_matrix_finds_diagonal_holes_and_repairs_them() {
        let source = "export enum Pair { Both(a: bool, b: bool) }; export fn describe(p: Pair): int { return match (p) { .Both(true, true) => 1, .Both(false, false) => 0, } }";
        let found = expect_codes(source, &["non-exhaustive"]);
        assert!(
            found[0].message.contains(".Both(true, false)"),
            "{:?}",
            found[0]
        );
        assert!(found[0].message.contains(".Both(false, true)"));
        expect_codes(&apply(source, &found[0]), &[]);
    }
    #[test]
    fn malformed_tuple_subjects_do_not_report_secondary_inference_errors() {
        for subject in ["[]", "[null]", "[1, 2, 3, 4, 5, 6, []]", "[...[null], 1]"] {
            let source = format!("export fn f(): int {{ return match ({subject}) {{ _ => 1, }} }}");
            expect_codes(&source, &["tuple-size"]);
        }
    }

    #[test]
    fn tuple_matrix_agrees_with_all_subsets_of_a_small_finite_domain() {
        let patterns = [
            "[true, true]",
            "[true, false]",
            "[false, true]",
            "[false, false]",
        ];
        for mask in 0..16 {
            let arms: String = patterns
                .iter()
                .enumerate()
                .filter(|(index, _)| mask & (1 << index) != 0)
                .map(|(_, pattern)| format!("{pattern} => 1,"))
                .collect();
            if mask == 0 {
                continue;
            } // Syntax requires an arm.
            let source = format!(
                "export fn f(pair: [bool, bool]): int {{ return match (pair) {{ {arms} }} }}"
            );
            expect_codes(&source, if mask == 15 { &[] } else { &["non-exhaustive"] });
        }
        expect_codes(
            "export fn f(a: bool, b: bool): int { return match ([a, b]) { [true, _] => 1, [false, true] => 2, [false, false] => 3, } }",
            &[],
        );
    }
    #[test]
    fn records_optionals_and_infinite_domains_produce_witnesses() {
        for source in [
            "export type R = { first: bool, second: bool }; export fn f(r: R): int { return match (r) { { first: true, second: true } => 1, { first: false, second: false } => 0, } }",
            "export fn f(v: bool?): int { return match (v) { true => 1, false => 2, } }",
            "export enum E { Z, A }; export fn f(v: E?): int { return match (v) { .Z => 1, } }",
            "export fn f(v: int): int { return match (v) { 0 => 1, 1 => 2, } }",
        ] {
            let found = expect_codes(source, &["non-exhaustive"]);
            expect_codes(&apply(source, &found[0]), &[]);
        }
        let found = expect_codes(
            "export enum E { Z, A, B, C, D, F }; export fn f(v: E): int { return match (v) { .Z => 1, } }",
            &["non-exhaustive"],
        );
        assert!(
            found[0].message.contains(".A, .B, .C, and more"),
            "{:?}",
            found[0]
        );
        assert!(found[0].fixes[0].edits[0].text.contains("_ => trap"));
    }
    #[test]
    fn errors_in_patterns_suppress_coverage_cascades() {
        for (pattern, expected) in [
            ("5", "pattern-type"),
            (".Missing(x)", "pattern-type"),
            ("[x, y]", "pattern-type"),
        ] {
            let source = format!(
                "export fn f(v: bool): int {{ return match (v) {{ {pattern} => 1, true => 2, false => 3, }} }}"
            );
            expect_codes(&source, &[expected]);
        }
        for (pattern, expected) in [
            (".Both(x)", "variant-args"),
            (".Both()", "variant-args"),
            (".Missing(x)", "unknown-variant"),
            (".Both(true, 5)", "pattern-type"),
        ] {
            let source = format!(
                "export enum Pair {{ Both(a: bool, b: bool) }}; export fn f(v: Pair): int {{ return match (v) {{ {pattern} => 1, }} }}"
            );
            expect_codes(&source, &[expected]);
        }
        expect_codes(
            "export fn f(v: bool): int { return match (v) { 5 | true => 1, false => 2, } }",
            &["pattern-type"],
        );
        expect_codes(
            "export enum Pair { Both(a: bool, b: bool) }; export fn f(v: Pair): bool { return match (v) { .Missing(x) | .Both(x, _) => x, } }",
            &["unknown-variant"],
        );
        expect_codes(
            "export enum Pair { Both(a: bool, b: bool) }; export fn f(v: Pair): bool { return match (v) { .Both(x, _) | .Missing(x) => x, } }",
            &["unknown-variant"],
        );
        expect_codes(
            "export fn f(v: int[]): int { return match (v) { [a, b] => 1, } }",
            &["array-pattern"],
        );
    }
    #[test]
    fn guards_do_not_cover_later_arms_and_bindings_are_scoped_and_read_only() {
        expect_codes(
            "export fn f(v: bool): int { return match (v) { x if (x) => 1, } }",
            &["non-exhaustive"],
        );
        expect_codes(
            "export fn f(v: bool): int { return match (v) { x if (x) => 1, true => 2, false => 3, } }",
            &[],
        );
        expect_codes(
            "export enum E { A(n: int), B(n: int) }; export fn f(v: E): int { return match (v) { .A(x) | .B(x) if (x > 0) => x, _ => 0, } }",
            &[],
        );
        expect_codes(
            "export enum E { A(n: int), B(n: string) }; export fn f(v: E): int { return match (v) { .A(x) | .B(x) => 1, } }",
            &["alternative-bindings"],
        );
        expect_codes(
            "export enum E { A(n: int), B(n: int) }; export fn f(v: E): int { return match (v) { .A(x) | .B(y) => 1, } }",
            &["alternative-bindings"],
        );
        expect_codes(
            "export fn f(v: bool) { match (v) { x => { x = false } } }",
            &["assign-to-read-only"],
        );
        expect_codes(
            "export fn f(v: bool) { match (v) { x => print(x), }; print(x) }",
            &["use-before-declaration"],
        );
        expect_codes(
            "export fn f(v: bool): int { return match (v) { x if (1) => 1, _ => 2, } }",
            &["not-bool"],
        );
    }
    #[test]
    fn unreachable_arms_and_nested_alternatives_have_safe_removals() {
        for source in [
            "export fn f(v: bool): int { return match (v) { true => 1, true => 2, false => 3, } }",
            "export fn f(v: bool): int { return match (v) { true | true => 1, false => 3, } }",
            "export fn f(v: bool): int { return match (v) { true => 1, true => 2 /* , comment */, false => 3, } }",
            "export fn f(v: bool): int { return match (v) { true | /* | comment */ true => 1, false => 3, } }",
            "export fn f(v: bool): int { return match (v) { true => 1, true /* | comment */ | false => 3, } }",
            "export fn f(v: [bool, bool]): int { return match (v) { [true, _] => 1, [true | false, _] => 2, } }",
            "export enum E { A(flag: bool), B }; export fn f(v: E): int { return match (v) { .A(true) => 1, .A(true | false) => 2, .B => 3, } }",
        ] {
            let found = expect_codes(source, &["unreachable-arm"]);
            assert!(found[0].fixes[0].safe);
            expect_codes(&apply(source, &found[0]), &[]);
        }
    }
    #[test]
    fn match_results_join_with_context_and_block_arms_must_leave() {
        for arms in [
            "true => 1, false => 2.5,",
            "false => 2.5, true => 1,",
            "true => null, false => 2,",
            "false => 2, true => null,",
            "true => [], false => [1, 2],",
        ] {
            let source = format!(
                "export fn f(v: bool) {{ const result = match (v) {{ {arms} }}; _ = result }}"
            );
            expect_codes(&source, &[]);
        }
        expect_codes(
            "export fn f(v: bool): float { return match (v) { true => 9007199254740992, false => 1.5, } }",
            &[],
        );
        expect_codes(
            "export fn f(v: bool): int { return match (v) { true => { print(1) } false => 2, } }",
            &["arm-must-leave"],
        );
        expect_codes(
            "export fn f(v: bool): int { return match (v) { true => { return 1 } false => 2, } }",
            &[],
        );
        expect_codes(
            "export fn f(v: bool) { match (v) { true => 1, false => print(2), } }",
            &["dropped-value"],
        );
        for (arm, codes) in [
            ("await wait()", &[][..]),
            ("spawn wait()", &[]),
            ("try load()", &[]),
            ("try await fetch()", &[]),
            ("await fetch()", &["dropped-result"]),
            ("spawn fetch()", &["dropped-result"]),
        ] {
            let source = format!(
                "async fn wait() {{}}; fn load(): Result<int, Error> {{ return .Ok(1) }}
                 async fn fetch(): Result<int, Error> {{ return load() }}
                 export async fn f(v: bool): Result<void, Error> {{ match (v) {{ true => {arm}, false => {{}} }}; return .Ok() }}"
            );
            expect_codes(&source, codes);
        }
        expect_codes(
            "export fn f(v: bool): int { return match (v) { true => 1, false => false, } }",
            &["type-mismatch"],
        );
    }
    #[test]
    fn narrowing_keeps_declared_pattern_binding_types_and_field_domains() {
        expect_codes(
            "export type R = { flag: bool? }; export fn f(r: R): int { if (r.flag != null) { return match (r.flag) { true => 1, false => 2, } }; return 0 }",
            &[],
        );
        expect_codes(
            "export fn f(v: bool?): int { if (v != null) { return match (v) { bound => bound ? 1 : 0, } }; return 0 }",
            &["not-bool"],
        );
        expect_codes(
            "export enum E { A(n: int) }; export enum Other { A(n: int) }; export fn f(v: E): int { return match (v) { Other.A(x) => x, } }",
            &["pattern-type"],
        );
    }
    #[test]
    fn context_form_trials_use_the_join_of_all_standalone_arms() {
        for arms in ["true => .A, false => other,", "false => other, true => .A,"] {
            let source = format!(
                "export enum E {{ A, B }}; export fn f(flag: bool, other: E) {{ const result = match (flag) {{ {arms} }}; _ = result }}"
            );
            expect_codes(&source, &[]);
        }
        expect_codes(
            "export fn f(flag: bool) { const result = match (flag) { true => [], false => 1, }; _ = result }",
            &["empty-array-no-type"],
        );
        expect_codes(
            "export fn f(flag: bool) { const result = match (flag) { true => .A, false => 1, }; _ = result }",
            &["variant-no-type"],
        );
        expect_codes(
            "export fn f(flag: bool) { const result = match (flag) { true => null, false => [], }; _ = result }",
            &["null-no-type"],
        );
        expect_codes(
            "export fn f(flag: bool) { const result = match (flag) { true => [], false => null, }; _ = result }",
            &["empty-array-no-type"],
        );
        expect_codes(
            "export fn f(flag: bool, n: int?, x: float) { const result = match (flag) { true => n, false => x, }; _ = result }",
            &["branch-types"],
        );
    }

    /// Types 1.1: a lambda whose parameters all have a written type is a standalone form, and so is a named
    /// function. Arms of only such forms have a type.
    #[test]
    fn typed_lambdas_and_named_functions_are_standalone_arms() {
        for arms in [
            "true => (n: int) => n, false => (n: int) => n + 1,",
            "true => (n) => n, false => (n: int) => n + 1,",
            "true => null, false => (n: int) => n + 1,",
            "true => short, false => short,",
            "true => (n) => n, false => short,",
        ] {
            let source = format!(
                "fn short(n: int, by: int = 1): int {{ return n + by }}; export fn f(flag: bool) {{ const result = match (flag) {{ {arms} }}; _ = result }}"
            );
            expect_codes(&source, &[]);
            let (hir, _, typed) = checked(&source);
            for (body, content) in hir.bodies.iter() {
                for (local, data) in content.locals.iter() {
                    if hir.names.name(data.name) == "result" {
                        let ty = &typed.types[typed.bodies[body].locals[local]];
                        assert!(
                            matches!(ty, TypeData::Fn { .. } | TypeData::Optional(_)),
                            "{arms} {ty:?}"
                        );
                    }
                }
            }
        }
        for (arms, code) in [
            (
                "true => (n) => n, false => (n) => n + 1,",
                "lambda-parameter-type",
            ),
            (
                "true => (n: int) => n, false => (n: string) => n,",
                "branch-types",
            ),
        ] {
            let source = format!(
                "export fn f(flag: bool) {{ const result = match (flag) {{ {arms} }}; _ = result }}"
            );
            expect_codes(&source, &[code]);
        }
        // The order of the branches does not matter (types 5.3).
        for (left, right) in [
            ("(n: int) => n", "() => 1"),
            ("(n: int) => 2.5", "(n: int) => 2"),
        ] {
            for (then, otherwise) in [(left, right), (right, left)] {
                let source = format!(
                    "export fn f(flag: bool) {{ const result = flag ? {then} : {otherwise}; _ = result }}"
                );
                expect_codes(&source, &["branch-types"]);
            }
        }
    }

    #[test]
    fn guards_cannot_reapply_snapshot_facts_to_a_changed_subject() {
        expect_codes(
            "type R = { flag: bool }; let current: R? = { flag: true }; fn change(): bool { current = null; return false }; export fn f(): int { return match (current) { {} if (change()) => 1, {} => current.flag ? 2 : 3, null => 0, } }",
            &["optional-member"],
        );
    }
    #[test]
    fn inferred_multi_arm_numeric_results_apply_float_context_before_range_checks() {
        let source = "export enum E { A, B, C }; export fn f(v: E, n: int) { const result = match (v) { .A => n, .B => 9007199254740992, .C => 1.5, }; _ = result }";
        expect_codes(source, &[]);
        let (hir, _, typed) = checked(source);
        let (body_id, body) = hir.bodies.iter().next().unwrap();
        let local = body
            .locals
            .iter()
            .find(|(_, local)| hir.names.name(local.name) == "result")
            .unwrap()
            .0;
        assert!(matches!(
            typed.types[typed.bodies[body_id].locals[local]],
            TypeData::Float
        ));
    }

    #[test]
    fn numeric_patterns_compare_values_and_void_payloads_need_wildcards() {
        expect_codes(
            "export fn f(v: float): int { return match (v) { -0.0 => 1, 0 => 2, _ => 3, } }",
            &["unreachable-arm"],
        );
        expect_codes(
            "export fn f(v: int): int { return match (v) { 0x10 => 1, 16 => 2, _ => 3, } }",
            &["unreachable-arm"],
        );
        for (binding, expected) in [("_", vec![]), ("x", vec![crate::diag::row("void-value").0])] {
            let source = format!(
                "export enum E {{ A(empty: int) }}; export fn f(v: E): int {{ return match (v) {{ .A({binding}) => 1 }} }}"
            );
            let (hir, mut signatures, _) = checked(&source);
            // Simulate a generic payload instantiated with void; writing void
            // directly as a source field type is invalid (TYP4.11).
            let definition = signatures
                .defs
                .values_mut()
                .find(|def| def.name.as_ref() == "E")
                .unwrap();
            let DefKind::Enum { variants, .. } = &mut definition.kind else {
                unreachable!()
            };
            variants[0].fields[0].ty = Ty::Void;
            let typed = crate::check(hir.file, &hir, &signatures, &canoa_base::Configs::default());
            let found: Vec<_> = typed
                .diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.severity == canoa_base::Severity::Error)
                .map(|diagnostic| diagnostic.code)
                .collect();
            assert_eq!(found, expected, "{:?}", typed.diagnostics);
        }
    }
    #[test]
    fn wide_record_patterns_skip_unconstrained_fields_without_deep_recursion() {
        let fields = (0..2000)
            .map(|index| format!("f{index}: bool"))
            .collect::<Vec<_>>()
            .join(", ");
        let source = format!(
            "export type R = {{ {fields} }}; export fn f(v: R): int {{ return match (v) {{ {{ f1999: true }} => 1, {{ f1999: false }} => 2, }} }}"
        );
        expect_codes(&source, &[]);
    }

    #[test]
    fn possible_sets_exclude_only_the_subjects_remaining_cases() {
        expect_codes(
            "export fn f(v: bool?): int { if (v != null) { return match (v) { true => 1, false => 2, } }; return 0 }",
            &[],
        );
        expect_codes(
            "export enum E { A, B }; export fn f(v: E): int { return match (v) { .A => match (v) { .A => 1, }, .B => 0, } }",
            &[],
        );
        expect_codes(
            "export enum E { A, B }; export fn f(v: E): int { return match (v) { .A => match (v) { .A => 1, .B => 2, }, .B => 0, } }",
            &["unreachable-arm"],
        );
    }
}
