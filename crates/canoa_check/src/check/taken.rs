//! A value takes a variant with the mark `from` (`language/types-and-checking.md`, section 5.4), and a record
//! literal is a list of variants (section 5.5). `from_variants.rs` writes the variants into the HIR.
use super::*;
use crate::from_variants::{Kind, kinds, nearest};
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

    fn nonoptional(&self, ty: TypeId) -> TypeId {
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
        let alone = Context {
            expected: None,
            ..as_written
        };
        if self.spreads.contains(&id)
            && let TypeData::Array(element) = self.table.values[want]
            && self.marks(element).is_some()
        {
            // The lambda of `rows.map((row) => ...)` gives the elements of the list.
            let gives_elements = match &self.body.exprs[id] {
                Expr::Array(_) => true,
                Expr::Call { callee, args, .. } => {
                    matches!(self.body.exprs[*callee], Expr::Member { .. })
                        && args.iter().any(|arg| {
                            matches!(self.body.exprs[arg_expr(arg)], Expr::Lambda { .. })
                        })
                }
                _ => false,
            };
            return if gives_elements { as_written } else { alone };
        }
        let Some(marks) = self.marks(want) else {
            return as_written;
        };
        let Some(kind) = self.form(id) else {
            return match self.body.exprs[id] {
                Expr::Cond { .. } | Expr::Match { .. } | Expr::Variant(_) => as_written,
                Expr::Call { callee, .. }
                    if matches!(self.body.exprs[callee], Expr::Variant(_)) =>
                {
                    as_written
                }
                _ => alone,
            };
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
            let DefKind::Enum { variants, .. } = &self.sigs.defs[&def].kind else {
                unreachable!("the marks of an enum")
            };
            let [a, b] = [mark, other].map(|mark| &variants[mark.variant as usize].name);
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
        let found = found.map_or_else(
            || format!("`{}`", self.text(id)),
            |found| format!("`{}`", self.shown(found)),
        );
        self.error(
            "type-mismatch",
            self.spans.exprs[id],
            format!(
                "`{}` takes {takes}, found {found}.",
                self.shown(self.nonoptional(want))
            ),
        );
    }

    /// Converts a value of the type `ty` to an enum by its marked variant, or a spread to a list of that enum.
    /// `None` when the conversion does not concern such an enum.
    pub(super) fn taken_value(&mut self, id: ExprId, ty: TypeId, want: TypeId) -> Option<TypeId> {
        if self.table.fits(ty, want) {
            return None;
        }
        let error = self.table.put(TypeData::Error);
        if self.spreads.contains(&id)
            && let TypeData::Array(target) = self.table.values[want]
            && let TypeData::Array(element) = self.table.values[ty]
            && let Some(marks) = self.marks(target)
        {
            let kind = self.kind(element);
            let Some(payload) = self.take(id, target, &marks, kind, Some(element)) else {
                return Some(error);
            };
            if self.table.fits(element, payload) {
                self.out.taken.get_mut(&id).expect("a variant").spread = true;
                return Some(want);
            }
            self.no_taker(id, target, &marks, Some(element));
            return Some(error);
        }
        let marks = self.marks(want)?;
        let kind = self.kind(ty);
        let Some(payload) = self.take(id, want, &marks, kind, Some(ty)) else {
            return Some(error);
        };
        // A record that is not a literal is no list of variants.
        if kind == Some(Kind::Record) && !self.table.fits(ty, payload) {
            self.no_taker(id, want, &marks, Some(ty));
            return Some(error);
        }
        // Only the parameters of a function value can differ (rule 3); a lambda converts its result.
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
            let call = format!("() => {}()", self.text(id));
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
            return Some(error);
        }
        let converted = self.convert(id, ty, payload);
        Some(if converted == error { error } else { want })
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
        self.table.fits(ty, mark.payload)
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
        for part in parts {
            let (name, value, quoted) = match *part {
                crate::RecordPart::Field {
                    name,
                    value,
                    quoted,
                } => (name, value, quoted),
                crate::RecordPart::Spread(value) => {
                    self.error(
                        "spread-not-record",
                        self.spans.exprs[value],
                        format!(
                            "These entries make a list of `{}`, which takes no record spread.",
                            self.shown(element)
                        ),
                    );
                    self.value(value, Some(error));
                    continue;
                }
                crate::RecordPart::Shorthand(_) => {
                    unreachable!("the HIR builder gives a shorthand its name expression")
                }
            };
            let hir = self.hir;
            let text = hir.names.name(name);
            let span = self.field_span(id, value);
            if !seen.insert(name) {
                self.error(
                    "duplicate-field",
                    span,
                    format!("Field `{text}` is written two times."),
                );
            }
            let field = if quoted {
                let open = variants.iter().find_map(|variant| variant.open_entry());
                if open.is_none() || variants.iter().any(|variant| &*variant.name == text) {
                    self.quoted_field(span, text);
                    None
                } else {
                    open
                }
            } else {
                self.entry_field(variants, element, text, span)
            };
            let payload = field.map_or(error, |field| {
                let ty = self.table.ty(&field.ty);
                self.substitute_type(ty, &args)
            });
            self.value(value, Some(payload));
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
    ) -> Option<&'s crate::FieldTy> {
        let shown = self.shown(element);
        let Some(variant) = variants.iter().find(|variant| &*variant.name == name) else {
            let names = (variants.iter())
                .filter(|variant| variant.fields.len() == 1)
                .map(|variant| &*variant.name);
            let near = nearest(name, names).map(str::to_string);
            let open = variants
                .iter()
                .any(|variant| variant.open_entry().is_some());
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
