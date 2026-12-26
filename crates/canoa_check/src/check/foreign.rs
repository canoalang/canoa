//! Foreign TypeScript values (interop, section 6; types 4.10).
use super::*;
use crate::ArrayPart;

/// The types that a search looked into, each with its place.
type Seen = canoa_base::FxHashSet<(TypeId, bool)>;

impl BodyCheck<'_, '_> {
    pub(super) fn foreign(&mut self) -> TypeId {
        self.table.put(TypeData::Foreign)
    }

    /// Whether an expression stands in a foreign argument position (interop 6.2, rule 10).
    pub(super) fn foreign_place(&self, expected: Option<TypeId>) -> bool {
        expected.is_some_and(|ty| self.is_foreign(ty))
    }

    pub(super) fn is_foreign(&self, ty: TypeId) -> bool {
        matches!(self.table.values[ty], TypeData::Foreign)
    }

    /// The operand of an operation whose code depends on the type (interop 6.3).
    pub(super) fn typed(&mut self, id: ExprId, expected: Option<TypeId>) -> TypeId {
        let ty = self.value(id, expected);
        if self.is_foreign(self.out.uncoerced[id]) {
            self.needs_type(id)
        } else {
            ty
        }
    }

    /// `foreign-needs-type` on a foreign value, which then has no type.
    pub(super) fn needs_type(&mut self, id: ExprId) -> TypeId {
        let text = self.source(self.spans.exprs[id]);
        let name = match self.body.exprs[id] {
            Expr::Member { name, .. } => self.name(name),
            _ => "value",
        };
        let message = format!(
            "`{text}` is a TypeScript value with no Canoa type. Give it one first: `const {name}: string = {text}`."
        );
        self.error("foreign-needs-type", self.spans.exprs[id], message);
        let error = self.table.put(TypeData::Error);
        self.out.exprs[id] = error;
        error
    }

    /// The type of a `null` branch: the other type made optional, except of a foreign value.
    pub(super) fn null_beside(&mut self, null: ExprId, other: TypeId) -> TypeId {
        if self.is_foreign(other) {
            let error = self.table.put(TypeData::Error);
            self.value(null, Some(error));
            let never = self.table.put(TypeData::Never);
            self.table.optional(never)
        } else {
            let context = self.table.optional(other);
            self.value(null, Some(context))
        }
    }

    /// A foreign branch beside a Canoa one (interop 6.2, rule 8).
    pub(super) fn foreign_branches(&mut self, id: ExprId, left: ExprId, right: ExprId) -> TypeId {
        let canoa = if self.is_foreign(self.out.uncoerced[left]) {
            right
        } else {
            left
        };
        let text = if matches!(self.body.exprs[canoa], Expr::Lit(Lit::Null)) {
            "null".into()
        } else {
            self.shown(self.out.uncoerced[canoa])
        };
        self.foreign_beside(id, &text)
    }

    pub(super) fn foreign_beside(&mut self, id: ExprId, canoa: &str) -> TypeId {
        self.error(
            "branch-types",
            self.spans.exprs[id],
            format!(
                "The branches give a TypeScript value and `{canoa}`. Give the TypeScript value a Canoa type first."
            ),
        );
        self.table.put(TypeData::Error)
    }

    /// An operation that can run TypeScript code (interop 6.2, rule 13).
    pub(super) fn foreign_effect(&mut self, id: ExprId) {
        self.out.res[id] = Some(Res::Foreign);
        self.event(id, EventKind::Call);
    }

    /// Whether an expression runs TypeScript code by itself, after its operands.
    pub(super) fn runs_foreign(&self, id: ExprId) -> bool {
        let object = match self.body.exprs[id] {
            Expr::Member { receiver, .. } | Expr::Index { receiver, .. } => receiver,
            _ => return self.converts(id),
        };
        self.is_foreign(self.out.exprs[object]) || self.converts(id)
    }

    /// A foreign value that stands where a Canoa type is written.
    fn converts(&self, id: ExprId) -> bool {
        self.is_foreign(self.out.uncoerced[id]) && !self.is_foreign(self.out.exprs[id])
    }

    /// The arguments of a foreign call or `new`: each one is a foreign argument position.
    pub(super) fn foreign_arguments(&mut self, args: &[Arg]) {
        let foreign = self.foreign();
        for (index, arg) in args.iter().enumerate() {
            let (error, value) = match arg {
                Arg::Value(value) => (None, *value),
                Arg::Mut(value) => (
                    Some(("amp-not-expected", "This argument is a value, without `&`.")),
                    *value,
                ),
                Arg::Spread(value) => {
                    let ty = self.value(*value, None);
                    let last = index + 1 == args.len();
                    if !last
                        || !matches!(
                            self.table.values[ty],
                            TypeData::Array(_) | TypeData::Foreign | TypeData::Error
                        )
                    {
                        self.error(
                            "spread-argument",
                            self.spans.exprs[*value],
                            if last {
                                "A spread argument is an array."
                            } else {
                                "A spread argument stands last, for a rest parameter."
                            },
                        );
                    }
                    continue;
                }
            };
            self.value(value, Some(foreign));
            if let Some((key, message)) = error {
                self.error(key, self.spans.exprs[value], message);
            }
        }
    }

    pub(super) fn foreign_call(
        &mut self,
        id: ExprId,
        args: &[Arg],
        type_args: &[crate::TypeExprId],
    ) -> TypeId {
        let mut types = Vec::new();
        for written in type_args {
            let ty = self.local_type(*written);
            types.push(ty);
            if self.holds_parameter(ty) {
                self.error(
                    "foreign-needs-type",
                    self.hir.index.types[*written],
                    "A type argument of a TypeScript call holds no type parameter of this function.",
                );
            }
        }
        if !types.is_empty() {
            self.out.type_args.insert(id, types);
        }
        self.foreign_arguments(args);
        self.foreign_effect(id);
        self.foreign()
    }

    pub(super) fn new_type(
        &mut self,
        id: ExprId,
        class: ExprId,
        args: &[Arg],
        type_args: &[crate::TypeExprId],
    ) -> TypeId {
        if let Expr::Name(name) = self.body.exprs[class]
            && self.foreign_binding(self.name(name)).is_none()
            && !self.scopes.contains(name)
        {
            let name = self.name(name).to_owned();
            let error = self.table.put(TypeData::Error);
            self.out.exprs[class] = error;
            self.new_on_canoa(id, class, &name, args);
            for arg in args {
                self.value(arg_expr(arg), Some(error));
            }
            return error;
        }
        let ty = self.value(class, None);
        if matches!(self.table.values[ty], TypeData::Error) {
            for arg in args {
                self.value(arg_expr(arg), Some(ty));
            }
            return ty;
        }
        if !self.is_foreign(ty) {
            let name = self.text(class);
            self.new_on_canoa(id, class, &name, args);
            let error = self.table.put(TypeData::Error);
            for arg in args {
                self.value(arg_expr(arg), Some(error));
            }
            return error;
        }
        self.foreign_call(id, args, type_args)
    }

    /// The rows `ts-new` and `ts-array-new` of typescript-forms.
    fn new_on_canoa(&mut self, id: ExprId, class: ExprId, name: &str, args: &[Arg]) {
        let span = self.spans.exprs[id];
        let message = if name == "Array" {
            let count = args
                .first()
                .map_or("n".into(), |arg| self.text(arg_expr(arg)));
            format!("An array of `n` copies of a value is `Array.filled({count}, 0)`.")
        } else {
            format!(
                "`new` is for TypeScript values. A Canoa value is built without it: `{name}(...)`, and a record with a literal `{{ ... }}`."
            )
        };
        let mut error = diag("new-on-canoa-value", span, message);
        if matches!(name, "Map" | "Set" | "Error") {
            error.fixes.push(fix(
                self.file,
                "Remove `new`",
                true,
                vec![(
                    Span::new(span.start, self.spans.exprs[class].start),
                    String::new(),
                )],
            ));
        }
        self.diagnostics.push(error);
    }

    /// The TypeScript import that gives a name or the first part of `ns.Name`.
    pub(super) fn foreign_binding(&self, name: &str) -> Option<&Binding> {
        let first = name.split_once('.').map_or(name, |(first, _)| first);
        self.sigs
            .scopes
            .get(&self.file)?
            .get(first)?
            .first()
            .filter(|binding| {
                matches!(
                    binding,
                    Binding::Foreign {
                        target: canoa_base::Target::Ts,
                        ..
                    }
                )
            })
    }

    fn foreign_type_name(&self, ty: crate::TypeExprId) -> bool {
        matches!(&self.hir.types[ty], crate::TypeExpr::Named { path, args }
            if args.is_empty()
                && (path.first()).is_some_and(|first| self.foreign_binding(self.name(*first)).is_some()))
    }

    pub(super) fn as_type(&mut self, id: ExprId, value: ExprId, ty: crate::TypeExprId) -> TypeId {
        let found = self.value(value, None);
        if matches!(self.table.values[found], TypeData::Error) {
            return found;
        }
        let span = self.spans.exprs[id];
        if !self.is_foreign(found) {
            let mut error = diag(
                "as-on-canoa-value",
                span,
                "`as` does not convert a Canoa value. Convert with a call: `int(x)`, `float(x)`, `string(x)`; from `float` to `int` write `Math.floor`, `Math.ceil`, `Math.round` or `Math.trunc`.",
            );
            if !self.foreign_type_name(ty) && self.local_type(ty) == found {
                error.fixes.push(fix(
                    self.file,
                    "Remove `as`",
                    true,
                    vec![(
                        Span::new(self.spans.exprs[value].end, span.end),
                        String::new(),
                    )],
                ));
            }
            self.diagnostics.push(error);
            return self.table.put(TypeData::Error);
        }
        if self.foreign_type_name(ty) {
            return self.foreign();
        }
        self.error(
            "as-operand",
            self.hir.index.types[ty],
            "`as` takes a TypeScript type name. To make a Canoa value, write `const s: string = ...`.",
        );
        self.table.put(TypeData::Error)
    }

    /// `f.name = v` and `f[k] = v`; the place is checked already.
    pub(super) fn foreign_assignment(&mut self, place: ExprId, op: Option<BinOp>, value: ExprId) {
        let member = match self.body.exprs[place] {
            Expr::Member { optional, .. } | Expr::Index { optional, .. } => Some(optional),
            _ => None,
        };
        if op.is_some() {
            self.needs_type(place);
            self.value(value, None);
        } else if let Some(optional) = member {
            if optional || self.foreign_optional(place) {
                self.error(
                    "assign-through-optional-chain",
                    self.spans.exprs[place],
                    "Test the receiver for `null` before assigning its field.",
                );
            }
            let foreign = self.foreign();
            self.value(value, Some(foreign));
            self.foreign_effect(place);
        } else if self.out.res[place] == Some(Res::Foreign) {
            let message = format!("`{}` is read-only.", self.source(self.spans.exprs[place]));
            self.error("assign-to-read-only", self.spans.exprs[place], message);
            self.value(value, None);
        } else {
            self.write(place);
            let found = self.value(value, None);
            if !self.is_foreign(found)
                && !matches!(self.table.values[found], TypeData::Error | TypeData::Never)
            {
                let message = format!(
                    "`{}` holds a TypeScript value; give the binding a Canoa type, or assign a TypeScript value.",
                    self.source(self.spans.exprs[place])
                );
                self.error("foreign-let-assignment", self.spans.exprs[value], message);
            }
        }
    }

    /// Whether the chain of a foreign expression holds a `?.` before its last part.
    fn foreign_optional(&self, id: ExprId) -> bool {
        let receiver = match self.body.exprs[id] {
            Expr::Member { receiver, .. } | Expr::Index { receiver, .. } => receiver,
            Expr::Call { callee, .. } => callee,
            Expr::Force(value) => value,
            _ => return false,
        };
        if self.body.parenthesized.contains(&receiver) {
            return false;
        }
        matches!(
            self.body.exprs[receiver],
            Expr::Member { optional: true, .. }
                | Expr::Index { optional: true, .. }
                | Expr::Call { optional: true, .. }
        ) || self.foreign_optional(receiver)
    }

    /// An object literal in a foreign argument position.
    pub(super) fn foreign_object(&mut self, id: ExprId, parts: &[crate::RecordPart]) -> TypeId {
        let foreign = self.foreign();
        let mut seen = canoa_base::FxHashSet::default();
        for part in parts {
            match part {
                crate::RecordPart::Field {
                    name,
                    value,
                    quoted,
                } => {
                    if *quoted {
                        let hir = self.hir;
                        self.quoted_field(self.field_span(id, *value), hir.names.name(*name));
                    }
                    if !seen.insert(*name) {
                        self.error(
                            "duplicate-field",
                            self.spans.exprs[*value],
                            format!("Field `{}` is written two times.", self.name(*name)),
                        );
                    }
                    self.value(*value, Some(foreign));
                }
                crate::RecordPart::Spread(value) => self.foreign_spread(*value),
                crate::RecordPart::Shorthand(_) => {
                    unreachable!("the HIR builder gives a shorthand its name expression")
                }
            }
        }
        foreign
    }

    /// An array literal in a foreign argument position.
    pub(super) fn foreign_array(&mut self, parts: &[ArrayPart]) -> TypeId {
        let foreign = self.foreign();
        for part in parts {
            match part {
                ArrayPart::Item(value) => {
                    self.value(*value, Some(foreign));
                }
                ArrayPart::Spread(value) => self.foreign_spread(*value),
            }
        }
        foreign
    }

    /// The operand of a spread is printed as written, so a function in it would reach TypeScript with no wrapper.
    fn foreign_spread(&mut self, value: ExprId) {
        let ty = self.value(value, None);
        if !self.is_foreign(ty) {
            self.given(value, ty, false);
        }
    }

    /// A Canoa value given to TypeScript code (interop 6.5). `top` is false for a value printed as written.
    pub(super) fn given(&mut self, id: ExprId, ty: TypeId, top: bool) {
        // The lambda checks its own parameters and result.
        if matches!(self.body.exprs[id], Expr::Lambda { .. }) {
            return;
        }
        let unwrapped = self.unwrapped(ty, top, &mut canoa_base::FxHashSet::default());
        self.unwrapped_function(self.spans.exprs[id], ty, unwrapped);
    }

    fn unwrapped_function(&mut self, span: Span, ty: TypeId, function: Option<TypeId>) {
        if let Some(function) = function {
            let message = format!(
                "TypeScript code would call a function of type `{}` here without the conversion of its arguments. It stands in a value of type `{}`. Give it at the top of a value given to TypeScript code, for example as a field of an object literal in the call.",
                self.table
                    .text_in(function, self.sigs, self.type_parameters()),
                self.table.text_in(ty, self.sigs, self.type_parameters()),
            );
            self.error("foreign-unwrapped-function", span, message);
        }
    }

    /// The first function that TypeScript code would call with no conversion of its arguments, when it gets a value
    /// of type `ty` (interop 6.5, rule 6). A function at the `top` has a wrapper.
    fn unwrapped(&mut self, ty: TypeId, top: bool, seen: &mut Seen) -> Option<TypeId> {
        if !seen.insert((ty, top)) {
            return None;
        }
        let inner = match self.table.values[ty] {
            TypeData::Optional(inner) => inner,
            _ => ty,
        };
        let TypeData::Fn { params, result, .. } = self.table.values[inner].clone() else {
            let mut found = None;
            self.part(ty, |this, part| {
                if matches!(this.table.values[part], TypeData::Fn { .. }) {
                    found = this.unwrapped(part, false, seen);
                }
                found.is_some()
            });
            return found;
        };
        let wraps = self.wraps(inner);
        if wraps && !top || params.iter().any(|ty| self.holds_parameter(*ty)) {
            return Some(inner);
        }
        for param in params.into_iter().filter(|_| wraps) {
            if let Some(found) = self.unwrapped_argument(param, seen) {
                return Some(found);
            }
        }
        self.unwrapped(result, top, seen)
    }

    /// The same for the arguments of each function in a TypeScript value that becomes a `ty`.
    fn unwrapped_argument(&mut self, ty: TypeId, seen: &mut Seen) -> Option<TypeId> {
        let mut found = None;
        self.part(ty, |this, part| {
            if let TypeData::Fn { params, result, .. } = this.table.values[part].clone() {
                found = params
                    .into_iter()
                    .find_map(|param| this.unwrapped(param, false, seen))
                    .or_else(|| this.unwrapped_argument(result, seen));
            }
            found.is_some()
        });
        found
    }

    /// Whether a function value needs a conversion of its arguments (interop 6.5, rule 4).
    fn wraps(&self, function: TypeId) -> bool {
        match &self.table.values[function] {
            TypeData::Fn { params, result, .. } => {
                params.iter().any(|ty| !self.known_row(*ty)) || self.wraps(*result)
            }
            _ => false,
        }
    }

    /// The first row of the printed conversions of interop 6.4.
    fn known_row(&self, ty: TypeId) -> bool {
        match &self.table.values[ty] {
            TypeData::Bool | TypeData::Float | TypeData::String | TypeData::Foreign => true,
            TypeData::Named(def, _) => match &self.sigs.defs[def].kind {
                DefKind::ExternType { .. } => true,
                DefKind::Enum { variants, .. } => {
                    variants.iter().all(|variant| variant.fields.is_empty())
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// A value at a foreign argument position, or a foreign value where a Canoa type is expected.
    pub(super) fn foreign_coercion(
        &mut self,
        id: ExprId,
        ty: TypeId,
        want: TypeId,
    ) -> Option<TypeId> {
        if matches!(self.table.values[ty], TypeData::Error | TypeData::Never)
            || matches!(self.table.values[want], TypeData::Error)
        {
            return None;
        }
        match (self.is_foreign(ty), self.is_foreign(want)) {
            (false, false) => None,
            (true, true) => Some(want),
            (false, true) => {
                self.given(id, ty, true);
                Some(want)
            }
            (true, false) => Some(self.conversion_to(id, want)),
        }
    }

    fn conversion_to(&mut self, id: ExprId, want: TypeId) -> TypeId {
        if self.holds_parameter(want) {
            return self.needs_type(id);
        }
        let found = self.convertible(self.spans.exprs[id], want);
        if found == want {
            self.event(id, EventKind::Call);
        }
        found
    }

    /// The type itself, or an error when no TypeScript value can become one of it.
    pub(super) fn convertible(&mut self, span: Span, want: TypeId) -> TypeId {
        if self.holds_parameter(want) {
            let message = format!(
                "A TypeScript value cannot become a `{}`, because the type has a type parameter.",
                self.table.text_in(want, self.sigs, self.type_parameters())
            );
            self.error("foreign-needs-type", span, message);
            return self.table.put(TypeData::Error);
        }
        match self.unconvertible(want, &mut canoa_base::FxHashSet::default()) {
            Some(Some(name)) => {
                let message = format!("A `{name}` cannot be made from a TypeScript value.");
                self.error("foreign-task", span, message);
            }
            Some(None) => {}
            None => {
                let function = self.unwrapped_argument(want, &mut canoa_base::FxHashSet::default());
                self.unwrapped_function(span, want, function);
                return want;
            }
        }
        self.table.put(TypeData::Error)
    }

    /// The first type in `ty` that no conversion makes; it has no name when it is an error.
    fn unconvertible(&mut self, ty: TypeId, seen: &mut Seen) -> Option<Option<String>> {
        let mut found = None;
        self.part(ty, |this, part| {
            found = match this.table.values[part].clone() {
                TypeData::Error => Some(None),
                TypeData::TextWriter => Some(Some("TextWriter".to_owned())),
                TypeData::Range => Some(Some("Range".to_owned())),
                TypeData::Named(def, _)
                    if this.sigs.prelude_task == Some(def)
                        || def.file == FileId(9)
                            && this.sigs.defs[&def].name.as_ref() == "Headers" =>
                {
                    Some(Some(this.sigs.defs[&def].name.to_string()))
                }
                TypeData::Fn { params, result, .. } if seen.insert((part, true)) => params
                    .into_iter()
                    .chain([result])
                    .find_map(|ty| this.unconvertible(ty, seen)),
                _ => None,
            };
            found.is_some()
        });
        found
    }

    fn holds_parameter(&self, ty: TypeId) -> bool {
        self.holds(ty, |data| matches!(data, TypeData::Param(_)))
    }

    /// Whether a type other than a foreign value holds a foreign value: no type does (types 4.10, point 5).
    pub(super) fn foreign_inside(&self, ty: TypeId) -> bool {
        !self.is_foreign(ty) && self.holds(ty, |data| matches!(data, TypeData::Foreign))
    }

    fn holds(&self, ty: TypeId, test: impl Fn(&TypeData) -> bool) -> bool {
        let mut pending = vec![ty];
        while let Some(ty) = pending.pop() {
            let data = &self.table.values[ty];
            if test(data) {
                return true;
            }
            match data {
                TypeData::Optional(inner) | TypeData::Array(inner) | TypeData::Set(inner) => {
                    pending.push(*inner);
                }
                TypeData::Map(key, value) => pending.extend([*key, *value]),
                TypeData::Tuple(parts) | TypeData::Named(_, parts) => pending.extend(parts),
                TypeData::Shape(fields) => pending.extend(fields.iter().map(|(_, ty)| *ty)),
                TypeData::Fn { params, result, .. } => {
                    pending.extend(params);
                    pending.push(*result);
                }
                _ => {}
            }
        }
        false
    }
}
