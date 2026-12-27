//! A value takes a variant with the mark `from` (`language/types-and-checking.md`, section 5.4), and a record
//! literal is a list of variants (section 5.5). `from_variants.rs` writes the variants into the HIR.
use super::*;
use crate::from_variants::{Kind, both_take, kinds, nearest};
use std::rc::Rc;

/// A variant with the mark `from`, of an enum with its type arguments.
pub(super) struct Mark {
    variant: u32,
    payload: TypeId,
    kinds: Vec<Kind>,
}

/// The types with which an expression is checked.
pub(super) struct Context {
    /// The type that the expression sees.
    pub expected: Option<TypeId>,
    /// The type to which its own type converts.
    pub wanted: Option<TypeId>,
    /// The enum of the variant that takes the value, when the form of the expression chose it.
    pub made: Option<TypeId>,
}

impl BodyCheck<'_, '_> {
    /// The marked variants of an enum, or of an optional enum; `None` when it has none.
    fn marks(&mut self, ty: TypeId) -> Option<Rc<[Mark]>> {
        let ty = self.nonoptional(ty);
        let TypeData::Named(def, ref args) = self.table.values[ty] else {
            return None;
        };
        let DefKind::Enum { variants, .. } = &self.sigs.defs[&def].kind else {
            return None;
        };
        if let Some(known) = self.table.marks.get(&ty) {
            return known.clone();
        }
        let args = args.clone();
        let marks: Vec<_> = (variants.iter().enumerate())
            .filter_map(|(index, variant)| {
                let payload = self.table.ty(&variant.taker()?.ty);
                let payload = self.substitute_type(payload, &args);
                Some(Mark {
                    variant: index as u32,
                    payload,
                    kinds: kinds(&self.table.signature(payload), self.sigs),
                })
            })
            .collect();
        let marks = (!marks.is_empty()).then(|| marks.into());
        self.table.marks.insert(ty, marks.clone());
        marks
    }

    /// Whether a value without a variant can stand where this type is expected.
    pub(super) fn takes_values(&mut self, ty: TypeId) -> bool {
        self.marks(ty).is_some()
    }

    /// Whether `null` can stand where this type is expected.
    pub(super) fn takes_null(&mut self, ty: TypeId) -> bool {
        matches!(self.table.values[ty], TypeData::Optional(_))
            || self
                .marks(ty)
                .is_some_and(|marks| (marks.iter()).any(|mark| mark.kinds.contains(&Kind::Null)))
    }

    pub(super) fn nonoptional(&self, ty: TypeId) -> TypeId {
        match self.table.values[ty] {
            TypeData::Optional(inner) => inner,
            _ => ty,
        }
    }

    /// The kind that the form of an expression shows without a type.
    fn form(&self, id: ExprId) -> Option<Kind> {
        Some(match &self.body.exprs[id] {
            Expr::Lit(Lit::Null) => Kind::Null,
            Expr::Lit(Lit::Bool(_)) => Kind::Bool,
            Expr::Lit(Lit::Char(_)) => Kind::Char,
            Expr::Lit(Lit::Str(_)) | Expr::Template(_) => Kind::String,
            Expr::Lambda { .. } => Kind::Function,
            Expr::Record(_) => Kind::Record,
            Expr::Array(_) => Kind::List,
            Expr::Call { callee, .. } if self.empty_collection(id) => {
                if self.prelude_name(*callee, &["Map"]) {
                    Kind::Map
                } else {
                    Kind::Set
                }
            }
            _ => {
                collections::numeric_literal(self.body, id)?;
                Kind::Number
            }
        })
    }

    /// The types with which an expression is checked in a place of the type `expected`.
    pub(super) fn context(&mut self, id: ExprId, expected: Option<TypeId>) -> Context {
        // An expression can be checked again with another type.
        self.out.taken.remove(&id);
        self.out.entries.remove(&id);
        let as_written = Context {
            expected,
            wanted: expected,
            made: None,
        };
        let Some(want) = expected else {
            return as_written;
        };
        // The value of `await f()` converts, and not the call.
        if let Some(wait) = self.waited.get(&id)
            && (self.spreads.contains(wait) || self.marks(want).is_some())
        {
            return Context {
                wanted: None,
                ..as_written
            };
        }
        // Each value that a choice gives to a spread is a spread itself.
        if self.spreads.contains(&id) && self.elements(want).is_some() {
            self.spreads.extend(self.choices(id));
            return as_written;
        }
        let Some(marks) = self.marks(want) else {
            return as_written;
        };
        let Some(kind) = self.form(id) else {
            return as_written;
        };
        if kind == Kind::Null && matches!(self.table.values[want], TypeData::Optional(_)) {
            return as_written;
        }
        let payload = self.take(id, want, &marks, Some(kind), None);
        let error = self.table.put(TypeData::Error);
        Context {
            expected: Some(payload.unwrap_or(error)),
            wanted: Some(payload.unwrap_or(error)),
            made: Some(payload.map_or(error, |_| want)),
        }
    }

    /// The element type of an array, or of an optional one.
    fn elements(&self, ty: TypeId) -> Option<TypeId> {
        match self.table.values[self.nonoptional(ty)] {
            TypeData::Array(element) => Some(element),
            _ => None,
        }
    }

    /// Settles the type parameter `T` of a call that gives a `T`, `T?` or `T[]` where a marked enum stands. The enum
    /// binds it as every expected type does, but an argument of a type that does not fit the enum binds it instead,
    /// and the result then takes its variant. With an argument `.V`, only the enum can bind it.
    pub(super) fn settle_marked(
        &mut self,
        call: ExprId,
        (mut result, mut expected): (TypeId, TypeId),
        (args, params): (&[Arg], &[TypeId]),
        candidates: &mut [Vec<generics::Candidate>],
    ) {
        let value = self.waited.get(&call).unwrap_or(&call);
        if !self.spreads.contains(value) && self.marks(expected).is_none() {
            return;
        }
        let slot = loop {
            result = self.nonoptional(result);
            match (&self.table.values[result], self.elements(expected)) {
                (&TypeData::Param(slot), _) => break slot,
                (&TypeData::Array(inner), Some(element)) => (result, expected) = (inner, element),
                _ => return,
            }
        };
        if self.marks(expected).is_none() {
            return;
        }
        let slot_of = |this: &Self, ty| match this.table.values[this.nonoptional(ty)] {
            TypeData::Param(slot) => Some(slot),
            _ => None,
        };
        let other = (args.iter().zip(params)).any(|(arg, &pattern)| {
            collections::numeric_literal(self.body, arg_expr(arg)).is_some()
                && slot_of(self, pattern) == Some(slot)
        });
        let Some(candidates) = candidates.get_mut(slot as usize) else {
            return;
        };
        let Some(wanted) = candidates.iter().find(|of| of.expected).map(|of| of.ty) else {
            return;
        };
        if other || !(candidates.iter()).all(|of| self.table.fits(of.ty, wanted)) {
            let dot = args.iter().any(|arg| self.gives_dot(arg_expr(arg)));
            candidates.retain(|of| of.expected == dot);
        }
    }

    /// Whether the callback of the spread `...xs.map(f)` takes its result type from the expected `E[]`. With marked
    /// variants it is a lambda, which converts its result, or a generic function that needs the enum: it gives an
    /// `E<T>`, or a `T` that no parameter names. Any other function has its own type, and the spread converts.
    pub(super) fn enum_reaches(&mut self, callback: ExprId, list: TypeId, flat: bool) -> bool {
        let Some(target) = self.elements(list) else {
            return true;
        };
        if self.marks(target).is_none() {
            return true;
        }
        let owner = self.kind(target);
        let reaches = |&id: &ExprId| {
            let Some((function, _)) = self.body.adapters.get(&id) else {
                return matches!(self.body.exprs[id], Expr::Lambda { .. });
            };
            let DefKind::Fn { params, result, .. } = &self.sigs.defs[function].kind else {
                return false;
            };
            let mut given = result;
            if flat && let Ty::Array(element) = given {
                given = element;
            }
            if let Ty::Optional(inner) = given {
                given = inner;
            }
            let Ty::Param(parameter) = given else {
                return kinds(given, self.sigs).first().copied() == owner;
            };
            let mut named = Vec::new();
            for param in params {
                crate::resolve::named_parameters(&param.ty, &mut named);
            }
            !named.contains(parameter)
        };
        reaches(&callback) || self.choices(callback).iter().any(reaches)
    }

    /// Whether a value, or the result of a lambda, is a leading dot that needs its enum from outside.
    fn gives_dot(&self, id: ExprId) -> bool {
        match self.body.exprs[id] {
            Expr::Lambda { body, .. } => self.gives_dot(body),
            _ => self.needs_variant_context(id),
        }
    }

    /// What takes the `null` of a value of the type `T?`, when the payload does not.
    fn null_taker(&self, want: TypeId, payload: TypeId, marks: &[Mark]) -> Option<TakenNull> {
        if matches!(self.table.values[want], TypeData::Optional(_)) {
            return Some(TakenNull::Place);
        }
        if matches!(self.table.values[payload], TypeData::Optional(_)) {
            return None;
        }
        let mark = marks.iter().find(|mark| mark.kinds.contains(&Kind::Null))?;
        Some(TakenNull::Variant(mark.variant))
    }

    /// Finds the variant that takes a value of this kind, and gives the type of its payload.
    fn take(
        &mut self,
        id: ExprId,
        want: TypeId,
        marks: &[Mark],
        kind: Option<Kind>,
        found: Option<TypeId>,
    ) -> Option<TypeId> {
        let mut takers =
            (marks.iter()).filter(|mark| kind.is_some_and(|kind| mark.kinds.contains(&kind)));
        let owner = self.nonoptional(want);
        let TypeData::Named(def, _) = self.table.values[owner] else {
            unreachable!("the marks of an enum")
        };
        let Some(mark) = takers.next() else {
            self.no_taker(id, want, marks, found);
            return None;
        };
        if let Some(other) = takers.next() {
            let DefKind::Enum {
                variants,
                type_params,
                ..
            } = &self.sigs.defs[&def].kind
            else {
                unreachable!("the marks of an enum")
            };
            let [a, b] = [mark, other].map(|mark| &variants[mark.variant as usize]);
            // The declaration has the error `from-variant`.
            if let (Some(a), Some(b)) = (a.taker(), b.taker())
                && both_take(&a.ty, &b.ty, type_params, self.sigs).is_some()
            {
                return None;
            }
            let (a, b) = (&a.name, &b.name);
            self.error(
                "variant-ambiguous",
                self.spans.exprs[id],
                format!(
                    "`.{a}` and `.{b}` of `{}` both take this value. Write the variant.",
                    self.shown(owner)
                ),
            );
            return None;
        }
        self.out.taken.insert(
            id,
            Taken {
                owner: def,
                variant: mark.variant,
                spread: false,
                optional: false,
                null: None,
            },
        );
        Some(mark.payload)
    }

    fn no_taker(&mut self, id: ExprId, want: TypeId, marks: &[Mark], found: Option<TypeId>) {
        let mut takes: Vec<_> = (marks.iter())
            .map(|mark| format!("`{}`", self.shown(mark.payload)))
            .collect();
        let last = takes.pop().expect("an enum with marks");
        let takes = if takes.is_empty() {
            last
        } else {
            format!("{} or {last}", takes.join(", "))
        };
        let shown = match (found, self.form(id)) {
            (Some(found), _) => format!("`{}`", self.shown(found)),
            (None, Some(kind @ (Kind::List | Kind::Record | Kind::Function))) => {
                kind.text(self.sigs)
            }
            _ => format!("`{}`", self.source(self.spans.exprs[id])),
        };
        let enumeration = self.nonoptional(want);
        let mut message = format!(
            "`{}` takes {takes}, found {shown}.",
            self.shown(enumeration)
        );
        if let Some(found) = found
            && let found = self.nonoptional(found)
            && matches!(self.table.values[found], TypeData::Param(_))
        {
            message += " A type parameter has no kind. Write the variant";
            if !self.spreads.contains(&id)
                && let Some(mark) = marks.iter().find(|mark| mark.payload == found)
                && let TypeData::Named(def, _) = self.table.values[enumeration]
                && let DefKind::Enum { variants, .. } = &self.sigs.defs[&def].kind
            {
                let name = &variants[mark.variant as usize].name;
                message += &format!(": `.{name}({})`", self.source(self.spans.exprs[id]));
            }
            message += ".";
        }
        // Single quotes are the string of another language.
        if let Expr::Lit(Lit::Char(c)) = self.body.exprs[id]
            && marks.iter().any(|mark| mark.kinds.contains(&Kind::String))
        {
            message += &format!(" Write a string: `{:?}`.", c.to_string());
        }
        self.error("type-mismatch", self.spans.exprs[id], message);
    }

    /// Converts a value of the type `ty` to an enum by its marked variant, or a spread to a list of that enum.
    /// `None` when the conversion does not concern such an enum.
    pub(super) fn taken_value(&mut self, id: ExprId, ty: TypeId, want: TypeId) -> Option<TypeId> {
        if self.table.fits(ty, want) {
            return None;
        }
        let error = self.table.put(TypeData::Error);
        let optional = matches!(self.table.values[ty], TypeData::Optional(_));
        if self.spreads.contains(&id)
            && (!optional || matches!(self.table.values[want], TypeData::Optional(_)))
            && let Some(target) = self.elements(want)
            && let Some(element) = self.elements(ty)
            && let Some(marks) = self.marks(target)
        {
            let kind = self.kind(element);
            let Some(payload) = self.take(id, target, &marks, kind, Some(element)) else {
                return Some(error);
            };
            let mut given = element;
            let mut null = None;
            if let TypeData::Optional(inner) = self.table.values[element] {
                null = self.null_taker(target, payload, &marks);
                given = if null.is_some() { inner } else { element };
            }
            if self.table.fits(given, payload) {
                let taken = self.out.taken.get_mut(&id).expect("a variant");
                (taken.spread, taken.optional, taken.null) = (true, optional, null);
                return Some(want);
            }
            self.no_taker(id, target, &marks, Some(element));
            return Some(error);
        }
        if self.list_without_spread(id, ty, want) {
            return Some(error);
        }
        let marks = self.marks(want)?;
        let kind = self.kind(ty);
        let Some(payload) = self.take(id, want, &marks, kind, Some(ty)) else {
            return Some(error);
        };
        let mut ty = ty;
        if let TypeData::Optional(inner) = self.table.values[ty]
            && let Some(null) = self.null_taker(want, payload, &marks)
        {
            self.out.taken.get_mut(&id).expect("a variant").null = Some(null);
            ty = inner;
        }
        // A record that is not a literal is no list of variants.
        if kind == Some(Kind::Record) && !self.table.fits(ty, payload) {
            self.no_taker(id, want, &marks, Some(ty));
            return Some(error);
        }
        if self.lambda_advice(id, ty, payload) {
            return Some(error);
        }
        let converted = self.convert(id, ty, payload);
        Some(if converted == error { error } else { want })
    }

    /// Only the parameters of a function value can differ (section 5.1, rule 3). A lambda converts the result, so
    /// the error of a function without parameters shows it.
    pub(super) fn lambda_advice(&mut self, id: ExprId, ty: TypeId, payload: TypeId) -> bool {
        if let TypeData::Fn {
            params,
            result,
            is_async: false,
        } = &self.table.values[ty]
            && let TypeData::Fn {
                result: wanted,
                is_async: false,
                ..
            } = self.table.values[self.nonoptional(payload)]
            && params.is_empty()
            && !self.table.fits(ty, payload)
            && !self.shorter_function_value(ty, payload)
            && let result = *result
            && self.fits_place(result, wanted)
        {
            let source = self.source(self.spans.exprs[id]);
            let call = match self.body.exprs[self.body.as_written(id)] {
                Expr::Name(_) | Expr::Member { .. } | Expr::Call { .. } => {
                    format!("() => {source}()")
                }
                _ => format!("() => ({source})()"),
            };
            let mut diagnostic = diag(
                "type-mismatch",
                self.spans.exprs[id],
                format!(
                    "Expected `{}`, found `{}`. Write a lambda: `{call}`.",
                    self.shown(payload),
                    self.shown(ty)
                ),
            );
            let edit = vec![(self.spans.exprs[id], call)];
            (diagnostic.fixes).push(fix(self.file, "Write a lambda", false, edit));
            self.diagnostics.push(diagnostic);
            return true;
        }
        false
    }

    /// Whether a value of the type `ty` can stand where `want` is expected, also through a marked variant.
    pub(super) fn fits_place(&mut self, ty: TypeId, want: TypeId) -> bool {
        if matches!(self.table.values[want], TypeData::Void) || self.table.fits(ty, want) {
            return true;
        }
        let (Some(marks), Some(kind)) = (self.marks(want), self.kind(ty)) else {
            return false;
        };
        let mut takers = marks.iter().filter(|mark| mark.kinds.contains(&kind));
        let (Some(mark), None) = (takers.next(), takers.next()) else {
            return false;
        };
        let given = match self.null_taker(want, mark.payload, &marks) {
            Some(_) => self.nonoptional(ty),
            None => ty,
        };
        self.table.fits(given, mark.payload)
    }

    /// The error of `rows` where `...rows` stands: a list whose elements each take a variant. It shows the `...`.
    fn list_without_spread(&mut self, id: ExprId, ty: TypeId, want: TypeId) -> bool {
        let TypeData::Array(element) = self.table.values[ty] else {
            return false;
        };
        let list = self.elements(want);
        let target = match list {
            Some(target) => target,
            None if self.parts.contains(&id) => want,
            None => return false,
        };
        let Some(marks) = self.marks(target) else {
            return false;
        };
        if !self.fits_place(element, target)
            || marks.iter().any(|mark| self.table.fits(ty, mark.payload))
        {
            return false;
        }
        let span = self.spans.exprs[id];
        let at = |at| Span::new(at, at);
        let (start, end) = (at(span.start), at(span.end));
        let (want, found) = (self.shown(self.nonoptional(want)), self.shown(ty));
        let (message, title, edit) = if list.is_some() {
            let source = self.source(span);
            let source = if source.contains('\n') {
                "list"
            } else {
                source
            };
            (
                format!("Expected `{want}`, found `{found}`. Write `[...{source}]`."),
                "Write `[...]`",
                vec![(start, "[...".to_owned()), (end, "]".to_owned())],
            )
        } else {
            (
                format!("`{want}` takes no `{found}`. Write `...` in front of the list."),
                "Write `...`",
                // In front of its parentheses too.
                vec![(at(self.spans.whole(id).start), "...".to_owned())],
            )
        };
        let mut diagnostic = diag("type-mismatch", span, message);
        (diagnostic.fixes).push(fix(self.file, title, false, edit));
        self.diagnostics.push(diagnostic);
        true
    }

    /// The kind of the values of a type, but `null`.
    fn kind(&self, ty: TypeId) -> Option<Kind> {
        let ty = self.table.signature(self.nonoptional(ty));
        kinds(&ty, self.sigs).first().copied()
    }

    /// The enum whose variants a record literal lists in a place of this type.
    pub(super) fn entry_enum(&self, expected: Option<TypeId>) -> Option<(TypeId, DefId)> {
        let list = self.nonoptional(expected?);
        let TypeData::Array(element) = self.table.values[list] else {
            return None;
        };
        let TypeData::Named(def, _) = self.table.values[element] else {
            return None;
        };
        matches!(self.sigs.defs[&def].kind, DefKind::Enum { .. }).then_some((list, def))
    }

    /// A record literal in the place of a list of an enum: `{ id: "a" }` is `[.id("a")]`.
    pub(super) fn entries(
        &mut self,
        parts: &[crate::RecordPart],
        id: ExprId,
        list: TypeId,
        def: DefId,
    ) -> TypeId {
        let sigs = self.sigs;
        let DefKind::Enum { variants, .. } = &sigs.defs[&def].kind else {
            unreachable!("the enum of the entries")
        };
        let TypeData::Array(element) = self.table.values[list] else {
            unreachable!("the list of the entries")
        };
        let TypeData::Named(_, args) = self.table.values[element].clone() else {
            unreachable!("the enum of the entries")
        };
        let error = self.table.put(TypeData::Error);
        let mut seen = canoa_base::FxHashSet::default();
        let mut malformed = false;
        for part in parts {
            let (name, value, quoted) = match *part {
                crate::RecordPart::Field {
                    name,
                    value,
                    quoted,
                } => (name, value, quoted),
                crate::RecordPart::Spread(value) => {
                    self.value(value, Some(list));
                    continue;
                }
                crate::RecordPart::Shorthand(_) => {
                    unreachable!("the HIR builder gives a shorthand its name expression")
                }
            };
            let hir = self.hir;
            let text = hir.names.name(name);
            let span = self.field_span(id, value);
            // `[key]: value` and `_: value` have an error of the syntax, so no variant is written for them.
            if !quoted && !canoa_syntax::is_plain_word(text) {
                self.value(value, Some(error));
                malformed = true;
                continue;
            }
            if !seen.insert(name) {
                self.error(
                    "duplicate-field",
                    span,
                    format!("Field `{text}` is written two times."),
                );
            }
            let declared = variants.iter().any(|variant| &*variant.name == text);
            let field = if quoted && !declared {
                let open = variants.iter().find_map(|variant| variant.open_entry());
                if open.is_none() {
                    self.quoted_field(span, text);
                }
                open
            } else {
                let block = matches!(self.body.exprs[value], Expr::Record(_));
                self.entry_field(variants, element, text, span, block)
            };
            let payload = field.map_or(error, |field| {
                let ty = self.table.ty(&field.ty);
                self.substitute_type(ty, &args)
            });
            self.value(value, Some(payload));
        }
        if malformed {
            return error;
        }
        self.out.entries.insert(id, def);
        list
    }

    fn entry_field<'s>(
        &mut self,
        variants: &'s [crate::VariantTy],
        element: TypeId,
        name: &str,
        span: Span,
        block: bool,
    ) -> Option<&'s crate::FieldTy> {
        let shown = self.shown(element);
        let Some(variant) = variants.iter().find(|variant| &*variant.name == name) else {
            let names = (variants.iter())
                .filter(|variant| variant.fields.len() == 1)
                .map(|variant| &*variant.name);
            let near = nearest(name, names).map(str::to_string);
            // A block with an unknown name is a mistake more often than a name of its own.
            let open = !block && (variants.iter()).any(|variant| variant.open_entry().is_some());
            let (hint, text) = match near {
                Some(near) => (format!(" Did you mean `{near}`?"), Some(near)),
                None if open => (
                    format!(" A name that it does not declare has quotes: `\"{name}\"`."),
                    Some(format!("\"{name}\"")),
                ),
                None => (String::new(), None),
            };
            let mut diagnostic = diag(
                "unknown-variant",
                span,
                format!("`{shown}` has no variant `{name}`.{hint}"),
            );
            if let Some(text) = text {
                let title = format!("Write `{text}`");
                (diagnostic.fixes).push(fix(self.file, title, false, vec![(span, text)]));
            }
            self.diagnostics.push(diagnostic);
            return None;
        };
        if let [field] = &variant.fields[..] {
            return Some(field);
        }
        self.error(
            "variant-args",
            span,
            format!(
                "`{shown}.{name}` takes {} values, and an entry gives one. Write the list: `[.{name}{}]`.",
                variant.fields.len(),
                if variant.fields.is_empty() { "" } else { "(...)" }
            ),
        );
        None
    }

    /// The error of a field name that is a string (`language/grammar.md`, section 5.8, rule 8).
    pub(super) fn quoted_field(&mut self, span: Span, name: &str) {
        let mut diagnostic = diag(
            "quoted-field",
            span,
            "A field name is a name, not a string.",
        );
        if canoa_syntax::is_plain_word(name) {
            diagnostic.fixes.push(fix(
                self.file,
                "Remove the quotes",
                true,
                vec![(span, name.to_string())],
            ));
        }
        self.diagnostics.push(diagnostic);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::checked;

    #[test]
    fn a_value_that_takes_no_variant_shows_the_way() {
        let head = r#"
            type Todo = { title: string }
            enum View { Tag(name: string) }
            enum Child { from Words(text: string?), from Part(view: View), Same(text: string) }
            enum Only { from Words(text: string) }
            enum Opt<T> { from Some(value: T), None }
            enum Part { from Shown(view: View), Idle }
            enum Lazy { from Late(read: () => Only) }
            fn draw(...children: Child[]) {}
            fn list(children: Child[]) {}
            fn parts(...parts: Part[]) {}
            fn partList(parts: Part[]) {}
            fn only(value: Only) {}
            fn take(value: string?) {}
            fn lazy(value: Lazy) {}
            fn name(): string { return "a" }
            fn count(): int { return 1 }
            impl Todo { fn label(): string { return "a" } }
            fn run(todo: Todo, views: View[], view: View?, on: bool) "#;
        for (body, message) in [
            (
                "{ draw(todo) }",
                "`Child` takes `string?` or `View`, found `Todo`.",
            ),
            (
                "{ draw(views) }",
                "`Child` takes no `View[]`. Write `...` in front of the list.",
            ),
            (
                "{ list(views) }",
                "Expected `Child[]`, found `View[]`. Write `[...views]`.",
            ),
            ("{ only(null) }", "`Only` takes `string`, found `null`."),
            ("{ only([1]) }", "`Only` takes `string`, found a list."),
            (
                "{}; fn wrap<T>(x: T): Opt<T> { return x }",
                "`Opt<T>` takes `T`, found `T`. A type parameter has no kind. Write the variant: `.Some(x)`.",
            ),
            (
                "{ draw(on && todo.title) }",
                "`&&` gives a `bool`. Write `on ? todo.title : null`.",
            ),
            (
                "{ take(on && todo.title) }",
                "`&&` gives a `bool`. Write `on ? todo.title : null`.",
            ),
            (
                "{ draw(on /* a && b */ && todo.title) }",
                "`&&` gives a `bool`. Write `on /* a && b */ ? todo.title : null`.",
            ),
            (
                "{ draw(on && null) }",
                "`&&` takes two `bool` values, and `null` is not one.",
            ),
            ("{ draw(on && 'c') }", "`'c'` is a `char`, not a `bool`."),
            (
                "{ lazy(name) }",
                "Expected `() => Only`, found `() => string`. Write a lambda: `() => name()`.",
            ),
            (
                "{ lazy(count) }",
                "Expected `() => Only`, found `() => int`.",
            ),
            (
                "{ lazy(Todo.label) }",
                "Expected `() => Only`, found `() => string`. Write a lambda: `() => Todo.label()`.",
            ),
            (
                "{ let only: Only = \"a\"; only += \"b\" }",
                "`+` does not take `Only` and `string`.",
            ),
            (
                "{ parts([view].slice(0)) }",
                "`Part` takes `View`, found `View?[]`.",
            ),
            (
                "{ partList([view].slice(0)) }",
                "Expected `Part[]`, found `View?[]`.",
            ),
            (
                "{ parts([todo].slice(0)) }",
                "`Part` takes `View`, found `Todo[]`.",
            ),
            (
                "{}; fn both(on: bool, n: int): bool? { return on && n }",
                "`n` is an `int`, not a `bool`.",
            ),
        ] {
            let (_, sigs, typed) = checked(&format!("{head}{body}"));
            assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
            let errors = (typed.diagnostics.iter())
                .filter(|found| found.severity == canoa_base::Severity::Error);
            let errors: Vec<_> = errors.map(|found| found.message.as_str()).collect();
            assert_eq!(errors, [message], "{body}");
        }
    }
}
