//! The function values of a generic declaration that the Rust output cannot give another form
//! (`targets/rust.md`, section 4.1).
use super::*;

const LENT: &str = "Target `rust` cannot change this value in place here: a function in it takes a value of a type parameter, and has another Rust type in the generic declaration than outside it. Return the new value, or give `&` to the whole generic record.";

impl Checker<'_> {
    pub(super) fn rust_functions(&mut self, found: Vec<(Span, String)>) {
        use canoa_base::{CfgExpr, CfgName, Target};
        let other = CfgExpr::Not(Box::new(CfgExpr::Name(CfgName::Target(Target::Rust))));
        for (span, message) in found {
            if self.missing_in(self.configs, span, &other).is_some() {
                self.diagnostics
                    .push(diag("rust-generic-function", span, message));
            }
        }
    }
}

impl BodyCheck<'_, '_> {
    /// The places where a function value has to change its form in a value that Rust cannot rebuild.
    pub(super) fn find_rust_functions(&mut self) -> Vec<(Span, String)> {
        let mut found = Vec::new();
        for (_, stmt) in self.body.stmts.iter() {
            if let Stmt::For {
                over,
                in_place: true,
                ..
            } = stmt
                && self.generic_place(*over)
            {
                found.push((self.spans.exprs[*over], LENT.into()));
            }
        }
        for (id, expr) in self.body.exprs.iter() {
            if self.holds_named_function(self.out.exprs[id]) {
                found.push((self.spans.exprs[id], self.named_text(self.out.exprs[id])));
            }
            let Expr::Call { callee, args, .. } = expr else {
                continue;
            };
            let signature = match self.out.res[*callee] {
                Some(Res::Def(def)) => match &self.sigs.defs[&def].kind {
                    DefKind::Fn {
                        intrinsic: None,
                        params,
                        result,
                        ..
                    } => Some((params, result)),
                    _ => None,
                },
                _ => None,
            };
            let arguments = self.out.type_args.get(&id).cloned().unwrap_or_default();
            for (index, arg) in args.iter().enumerate() {
                let value = arg_expr(arg);
                let param = signature.and_then(|(params, _)| params.get(index).or(params.last()));
                let (mut lent, mut named) = (false, false);
                if let Some(param) = param.filter(|_| !arguments.is_empty()) {
                    let formal = self.table.ty(&param.ty);
                    let actual = self.substitute_type(formal, &arguments);
                    lent = self.other_form(formal, actual);
                    named = self.unformed(formal, actual);
                }
                if matches!(arg, Arg::Mut(_)) && (lent || self.generic_place(value)) {
                    found.push((self.spans.exprs[value], LENT.into()));
                } else if named {
                    found.push((
                        self.spans.exprs[value],
                        self.named_text(self.out.exprs[value]),
                    ));
                }
            }
            if let Some((_, result)) = signature.filter(|_| !arguments.is_empty()) {
                let formal = self.table.ty(result);
                let actual = self.substitute_type(formal, &arguments);
                if self.unformed(formal, actual) {
                    found.push((self.spans.exprs[id], self.named_text(actual)));
                }
            }
        }
        // One mistake gives one message: the first and smallest value that has it.
        found.sort_by_key(|(span, _)| (span.end, std::cmp::Reverse(span.start)));
        let mut last: Option<Span> = None;
        found.retain(|(span, _)| {
            let inside = last.is_some_and(|last| span.start <= last.start);
            if !inside {
                last = Some(*span);
            }
            !inside
        });
        found
    }

    fn named_text(&self, ty: TypeId) -> String {
        format!(
            "Target `rust` cannot use a `{}` here: a function in it takes a value of a type parameter, and has another Rust type in the generic declaration than outside it. Put the function in a list, a map, a tuple or a record with no name.",
            self.table.text(ty, self.sigs)
        )
    }

    /// Whether `ty` is a generic type with concrete arguments that declares a field with an `unformed` type.
    fn holds_named_function(&mut self, ty: TypeId) -> bool {
        let TypeData::Named(def, arguments) = self.table.values[ty].clone() else {
            return false;
        };
        if arguments.is_empty() {
            return false;
        }
        let parts: Vec<_> = match &self.sigs.defs[&def].kind {
            DefKind::Record { fields, .. } if !self.sigs.is_headers(def) => {
                fields.iter().map(|field| &field.ty).collect()
            }
            DefKind::Enum { variants, .. } => (variants.iter())
                .flat_map(|variant| variant.fields.iter().map(|field| &field.ty))
                .collect(),
            _ => return false,
        };
        parts.into_iter().any(|part| {
            let formal = self.table.ty(part);
            let actual = self.substitute_type(formal, &arguments);
            self.unformed(formal, actual)
        })
    }

    /// Whether `place` holds a function in a field of a generic type, in the form of its declaration.
    fn generic_place(&mut self, place: ExprId) -> bool {
        if !self.holds_function(self.out.exprs[place]) {
            return false;
        }
        let mut next = Some(place);
        while let Some(id) = next {
            next = match self.body.exprs[id] {
                Expr::Member { receiver, .. } | Expr::Index { receiver, .. } => Some(receiver),
                _ => None,
            };
            let field = match (next, self.out.res[id]) {
                (Some(_), Some(Res::Field(def, field))) => match &self.sigs.defs[&def].kind {
                    DefKind::Record { fields, .. } => Some(&fields[field as usize].ty),
                    _ => None,
                },
                (Some(_), Some(Res::Payload(def, variant, field))) => {
                    match &self.sigs.defs[&def].kind {
                        DefKind::Enum { variants, .. } => {
                            Some(&variants[variant as usize].fields[field as usize].ty)
                        }
                        _ => None,
                    }
                }
                _ => None,
            };
            if let (Some(receiver), Some(field)) = (next, field) {
                let holder = match self.table.values[self.out.exprs[receiver]] {
                    TypeData::Optional(inner) => inner,
                    _ => self.out.exprs[receiver],
                };
                if let TypeData::Named(_, arguments) = self.table.values[holder].clone() {
                    let formal = self.table.ty(field);
                    let actual = self.substitute_type(formal, &arguments);
                    if self.other_form(formal, actual) {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Whether both types hold a function at one place, and the generic one takes a `T` where the other takes a
    /// concrete type.
    fn other_form(&self, formal: TypeId, actual: TypeId) -> bool {
        self.differs(formal, actual, false)
    }

    /// The same for a function in the arguments of a named type, whose value Rust cannot rebuild.
    fn unformed(&self, formal: TypeId, actual: TypeId) -> bool {
        self.differs(formal, actual, true)
    }

    fn differs(&self, formal: TypeId, actual: TypeId, named: bool) -> bool {
        let each = |formal: &[TypeId], actual: &[TypeId], named: bool| {
            (formal.iter().zip(actual))
                .any(|(&formal, &actual)| self.differs(formal, actual, named))
        };
        match (&self.table.values[formal], &self.table.values[actual]) {
            (TypeData::Optional(formal), TypeData::Optional(actual))
            | (TypeData::Array(formal), TypeData::Array(actual))
            | (TypeData::Map(_, formal), TypeData::Map(_, actual)) => {
                self.differs(*formal, *actual, named)
            }
            (TypeData::Tuple(formal), TypeData::Tuple(actual)) => each(formal, actual, named),
            (TypeData::Named(_, formal), TypeData::Named(_, actual)) => each(formal, actual, false),
            (TypeData::Shape(formal), TypeData::Shape(actual)) => (formal.iter().zip(actual))
                .any(|((_, formal), (_, actual))| self.differs(*formal, *actual, named)),
            (
                TypeData::Fn { params, result, .. },
                TypeData::Fn {
                    params: actual,
                    result: actual_result,
                    ..
                },
            ) => {
                self.differs(*result, *actual_result, named)
                    || (params.iter().zip(actual)).any(|(&formal, &actual)| {
                        if named || self.holds_function(formal) {
                            self.differs(formal, actual, named)
                        } else {
                            self.unbound_type(formal, &[])
                                && !matches!(self.table.values[actual], TypeData::Param(_))
                        }
                    })
            }
            _ => false,
        }
    }

    fn holds_function(&self, ty: TypeId) -> bool {
        match &self.table.values[ty] {
            TypeData::Fn { .. } => true,
            TypeData::Optional(inner) | TypeData::Array(inner) | TypeData::Map(_, inner) => {
                self.holds_function(*inner)
            }
            TypeData::Tuple(parts) | TypeData::Named(_, parts) => {
                parts.iter().any(|&part| self.holds_function(part))
            }
            TypeData::Shape(fields) => fields.iter().any(|(_, part)| self.holds_function(*part)),
            _ => false,
        }
    }
}
