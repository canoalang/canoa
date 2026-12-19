//! The statically bound, noncapturing expression-lambda subset.
use super::*;

impl BodyCheck<'_, '_> {
    fn malformed_mapped_lambda(&self, expression: ExprId) -> bool {
        let span = self.spans.exprs[expression];
        self.hir.syntax_diagnostics.iter().any(|(code, error)| {
            matches!(code.0, 1136 | 1503 | 1539 | 1540)
                && span.start <= error.start
                && error.end <= span.end
                && self
                    .body
                    .exprs
                    .iter()
                    .filter(|(_, expr)| matches!(expr, Expr::Lambda { .. }))
                    .map(|(id, _)| self.spans.exprs[id])
                    .filter(|candidate| {
                        candidate.start <= error.start && error.end <= candidate.end
                    })
                    .min_by_key(|candidate| candidate.end - candidate.start)
                    == Some(span)
        })
    }
    /// Whether the lowering can lift the body: it holds no task and changes no capture.
    fn lambda_body_supported(&self, lambda: ExprId) -> bool {
        let range = self.spans.exprs[lambda];
        let inside = |span: Span| range.start <= span.start && span.end <= range.end;
        self.body.exprs.iter().all(|(id, expr)| {
            !inside(self.spans.exprs[id])
                || !matches!(
                    expr,
                    Expr::Await(_) | Expr::Spawn(_) | Expr::New { .. } | Expr::As { .. }
                )
        })
    }

    fn lambda_body_pure(&self, body: ExprId) -> bool {
        let mut pending = vec![body];
        while let Some(expression) = pending.pop() {
            match &self.body.exprs[expression] {
                Expr::Lit(Lit::Bool(_) | Lit::Int(_) | Lit::Float(_) | Lit::Str(_))
                | Expr::Name(_) => {}
                Expr::Unary(_, _)
                | Expr::Binary(_, _, _)
                | Expr::Cond { .. }
                | Expr::Template(_) => {
                    pending.extend(narrow::expression_children(&self.body.exprs[expression]));
                }
                _ => return false,
            }
        }
        true
    }

    /// The names in a lambda that stand for a local of an enclosing body.
    pub(super) fn captured_names(&self, lambda: ExprId) -> Vec<(ExprId, LocalId)> {
        let range = self.spans.exprs[lambda];
        let inside = |span: Span| range.start <= span.start && span.end <= range.end;
        self.body
            .exprs
            .iter()
            .filter(|(id, expr)| matches!(expr, Expr::Name(_)) && inside(self.spans.exprs[*id]))
            .filter_map(|(id, _)| match self.out.res[id] {
                Some(Res::Local(local)) if !inside(self.spans.locals[local]) => Some((id, local)),
                _ => None,
            })
            .collect()
    }

    /// Starts an exit of a lambda body: its result type is the one of the lambda, also when
    /// the node is typed again. Returns the result type to restore.
    pub(super) fn enter_exit(&mut self, id: ExprId) -> TypeId {
        let outer = self.result;
        if self.lambda.is_some() {
            self.lambda_exits.insert(id, outer);
        } else if let Some(&result) = self.lambda_exits.get(&id) {
            self.result = result;
        }
        outer
    }

    /// `return` in a lambda whose result type comes from its returned values.
    pub(super) fn inferred_return(&mut self, id: ExprId, value: Option<ExprId>) -> bool {
        if let Some(lambda) = self.lambda
            && let Some(returns) = self.lambda_returns.get_mut(&lambda)
        {
            returns.push((value.unwrap_or(id), value.is_some()));
            if let Some(value) = value {
                self.value(value, None);
                self.typing.depend(Some(lambda.index()), value.index());
            }
            return true;
        }
        self.typing.replay.is_some()
            && self
                .lambda_returns
                .values()
                .any(|returns| returns.contains(&(value.unwrap_or(id), value.is_some())))
    }

    /// The join of the returned values (types 5.3), or `void` when none has a value.
    fn returned_type(&mut self, lambda: ExprId) -> TypeId {
        let returns = self.lambda_returns[&lambda].clone();
        let mut joined = None;
        for &(id, value) in &returns {
            let ty = if value {
                self.out.uncoerced[id]
            } else {
                self.table.put(TypeData::Void)
            };
            let Some(before) = joined else {
                joined = Some(ty);
                continue;
            };
            joined = self.table.join(before, ty);
            if joined.is_none() {
                self.error(
                    "branch-types",
                    self.spans.exprs[id],
                    format!(
                        "The lambda returns `{}` and `{}`.",
                        self.table.text(before, self.sigs),
                        self.table.text(ty, self.sigs)
                    ),
                );
                return self.table.put(TypeData::Error);
            }
        }
        let joined = joined.unwrap_or_else(|| self.table.put(TypeData::Void));
        for (id, value) in returns {
            if value {
                self.out.exprs[id] = self.coerce(id, self.out.uncoerced[id], joined);
            }
        }
        joined
    }

    /// Locals that never change are captured by value as hidden parameters.
    fn capturable(&self, local: LocalId) -> bool {
        matches!(
            self.body.locals[local].kind,
            crate::LocalKind::Const
                | crate::LocalKind::Bind
                | crate::LocalKind::Param(crate::Written::Plain)
                | crate::LocalKind::LoopVar { in_place: false }
        ) && !self.local_lambdas.contains_key(&local)
    }

    /// A name that stands for a function value: a noncapturing local lambda, a local that
    /// already holds a function value, or a plain nongeneric top-level function.
    pub(super) fn function_value_name(&self, id: ExprId) -> bool {
        if !matches!(self.body.exprs[id], Expr::Name(_)) {
            return false;
        }
        match self.out.res[id] {
            Some(Res::Local(local)) => match self.local_lambdas.get(&local) {
                Some(_) => self.called.contains(&id) || self.type_parameters().is_empty(),
                None => matches!(
                    self.table.values[self.out.locals[local]],
                    TypeData::Fn { .. }
                ),
            },
            Some(Res::Def(def)) => matches!(
                &self.sigs.defs[&def].kind,
                DefKind::Fn {
                    type_params,
                    receiver: None,
                    params,
                    is_async: false,
                    intrinsic: None,
                    ..
                } if type_params.is_empty()
                    && params.iter().all(|param| {
                        param.written == crate::Written::Plain
                            && !param.optional
                            && !param.has_default
                            && !param.rest
                    })
            ),
            _ => false,
        }
    }

    fn lambda_parameters(&self, params: &[PatId]) -> Option<canoa_base::FxHashSet<LocalId>> {
        params
            .iter()
            .map(|&pat| match self.body.pats[pat] {
                Pat::Bind(local) => Some(local),
                _ => None,
            })
            .collect()
    }

    /// Available before typing: the control graph must not depend on inferred types.
    /// The function values that the body calls or passes to a call, each with its variable if it has one.
    pub(super) fn find_called_values(&mut self) {
        let exprs = &self.body.exprs;
        let used = exprs.iter().flat_map(|(_, expr)| match expr {
            Expr::Call { callee, args, .. } => std::iter::once(*callee)
                .chain(args.iter().map(arg_expr))
                .collect(),
            _ => Vec::new(),
        });
        self.out.called_values = used
            .filter(|&id| self.function_type(self.out.exprs[id]))
            .filter_map(|id| match (&exprs[id], self.out.res[id]) {
                (Expr::Lambda { .. }, _) => None,
                (Expr::Name(_), Some(Res::Local(local))) => match self.local_lambdas.get(&local) {
                    Some(lambda) if !self.out.lambda_values.contains(lambda) => None,
                    _ => Some((id, Some(local))),
                },
                (Expr::Name(_) | Expr::Member { .. }, Some(Res::Def(def)))
                    if !matches!(
                        self.sigs.defs[&def].kind,
                        DefKind::Let(_) | DefKind::Const(_)
                    ) =>
                {
                    None
                }
                _ => Some((id, None)),
            })
            .collect();
    }

    /// A function type or an optional one, which a test for `null` narrows only later.
    pub(super) fn function_type(&self, ty: TypeId) -> bool {
        let ty = match self.table.values[ty] {
            TypeData::Optional(inner) => inner,
            _ => ty,
        };
        matches!(self.table.values[ty], TypeData::Fn { .. })
    }

    pub(super) fn pure_local_lambda(&self, callee: ExprId) -> bool {
        let Some(Res::Local(local)) = self.out.res[callee] else {
            return false;
        };
        let Some(&lambda) = self.local_lambdas.get(&local) else {
            return false;
        };
        let Expr::Lambda {
            params,
            body,
            is_async: false,
            ..
        } = &self.body.exprs[lambda]
        else {
            return false;
        };
        let Some(params) = self.lambda_parameters(params) else {
            return false;
        };
        if !self.lambda_body_pure(*body) {
            return false;
        }
        let mut pending = vec![*body];
        while let Some(expression) = pending.pop() {
            if matches!(self.body.exprs[expression], Expr::Name(_))
                && !matches!(self.out.res[expression], Some(Res::Local(local)) if params.contains(&local) || self.capturable(local))
            {
                return false;
            }
            pending.extend(narrow::expression_children(&self.body.exprs[expression]));
        }
        true
    }

    #[allow(clippy::too_many_arguments)] // the parts of one `Expr::Lambda` and its expected type
    pub(super) fn lambda_type(
        &mut self,
        expression: ExprId,
        params: &[PatId],
        param_types: &[Option<crate::TypeExprId>],
        result: Option<crate::TypeExprId>,
        body: ExprId,
        is_async: bool,
        expected_type: Option<TypeId>,
    ) -> TypeId {
        let malformed = self.malformed_mapped_lambda(expression);
        // Types 6.5, point 3: the parameter types of an expected function type.
        let expected_fn = expected_type.and_then(|ty| {
            let ty = match self.table.values[ty] {
                TypeData::Optional(inner) => inner,
                _ => ty,
            };
            match &self.table.values[ty] {
                TypeData::Fn { params, result, .. } => Some((params.to_vec(), *result)),
                _ => None,
            }
        });
        let expected_result = expected_fn
            .as_ref()
            .map(|(_, result)| *result)
            .filter(|result| !matches!(self.table.values[*result], TypeData::Error));
        let expected_params = expected_fn.map(|(params, _)| params);
        let unsupported = if is_async {
            Some("An async lambda")
        } else if !self.lambda_body_supported(expression) {
            Some("This lambda body")
        } else {
            None
        };
        if let Some(what) = unsupported
            && !malformed
        {
            self.diagnostics
                .push(crate::diag::unsupported(self.spans.exprs[expression], what));
            return self.table.put(TypeData::Error);
        }
        if let Some(expected) = &expected_params
            && params.len() > expected.len()
            && !malformed
        {
            self.error(
                "lambda-parameter-count",
                self.spans.exprs[expression],
                format!(
                    "This function type passes {} argument(s); the lambda takes {}.",
                    expected.len(),
                    params.len()
                ),
            );
            return self.table.put(TypeData::Error);
        }
        self.scopes.push(FxHashMap::default());
        let mut types = Vec::new();
        for (index, &param) in params.iter().enumerate() {
            let ty = if let Some(written) = param_types.get(index).copied().flatten() {
                let ty = self.local_type(written);
                if !self.lambda_value(ty) && !malformed {
                    self.diagnostics.push(crate::diag::unsupported(
                        self.hir.index.types[written],
                        "This lambda parameter type",
                    ));
                }
                ty
            } else if let Some(&inferred) = expected_params
                .as_ref()
                .and_then(|expected| expected.get(index))
            {
                inferred
            } else {
                self.error(
                    "lambda-parameter-type",
                    self.spans.pats[param],
                    "Write the type of this lambda parameter: `(x: int) => ...`.",
                );
                self.table.put(TypeData::Error)
            };
            self.bind(param, ty, None);
            types.push(ty);
        }
        let expected = result.map(|written| {
            let ty = self.local_type(written);
            if !self.lambda_value(ty)
                && !matches!(self.table.values[ty], TypeData::Void)
                && !malformed
            {
                self.diagnostics.push(crate::diag::unsupported(
                    self.hir.index.types[written],
                    "This lambda result type",
                ));
            }
            ty
        });
        let result = expected.or(expected_result);
        let block = matches!(self.body.exprs[body], Expr::Block(_));
        let outer_result = self.result;
        let outer_written = self.written_result;
        let outer_lambda = self.lambda.replace(expression);
        let outer_loops = std::mem::take(&mut self.loops);
        self.written_result = true;
        self.result = result.unwrap_or_else(|| self.table.put(TypeData::Error));
        let found = if block {
            if result.is_none() && !malformed && self.typing.replay.is_none() {
                self.lambda_returns.insert(expression, Vec::new());
            }
            let end = self.expr(body, None);
            let leaves = matches!(self.table.values[end], TypeData::Never);
            let found = if malformed {
                result.unwrap_or_else(|| self.table.put(TypeData::Error))
            } else if let Some(result) = result {
                result
            } else {
                self.returned_type(expression)
            };
            if !leaves
                && !malformed
                && !matches!(self.table.values[found], TypeData::Void | TypeData::Error)
            {
                let ty = self.table.text(found, self.sigs);
                self.error(
                    "missing-return",
                    self.spans.exprs[body],
                    format!(
                        "This lambda must return a `{ty}` on every path, and the end of its body is reached."
                    ),
                );
            }
            found
        } else if result.is_some_and(|ty| matches!(self.table.values[ty], TypeData::Void)) {
            // The body is a statement, and its value is dropped (types 6.5, point 3.4).
            let found = self.expr(body, None);
            if !matches!(
                self.body.exprs[body],
                Expr::Call { .. }
                    | Expr::Return(_)
                    | Expr::Try(_)
                    | Expr::Match { .. }
                    | Expr::Missing
            ) && !matches!(self.table.values[found], TypeData::Error)
            {
                self.error(
                    "dropped-value",
                    self.spans.exprs[body],
                    "This function type returns nothing, and the lambda computes a value.",
                );
            }
            result.expect("void result")
        } else if result.is_none() && matches!(self.body.exprs[body], Expr::Call { .. }) {
            // A call may return nothing: `(k: string) => print(k)` has the result `void`.
            self.expr(body, None)
        } else {
            let found = self.value(body, result);
            result.unwrap_or(found)
        };
        self.loops = outer_loops;
        self.lambda = outer_lambda;
        self.result = outer_result;
        self.written_result = outer_written;
        if !self.lambda_value(found) && !malformed {
            self.diagnostics.push(crate::diag::unsupported(
                self.spans.exprs[body],
                "This lambda result type",
            ));
        }
        self.scopes.pop();
        // A lambda may leave out trailing parameters: its type is then the expected one
        // (types 6.5, point 3.6; the lowering passes only the arguments it takes).
        if let Some(wanted) = &expected_params
            && types.len() < wanted.len()
            && types.iter().zip(wanted).all(|(own, want)| own == want)
        {
            types.extend_from_slice(&wanted[types.len()..]);
        }
        self.table.put(TypeData::Fn {
            params: types.into_boxed_slice(),
            result: found,
            is_async: false,
        })
    }

    /// Whether the body holds `try`, which an inlined lambda cannot leave with yet.
    fn lambda_exits_early(&self, lambda: ExprId) -> bool {
        let range = self.spans.exprs[lambda];
        self.body.exprs.iter().any(|(id, expr)| {
            let span = self.spans.exprs[id];
            matches!(expr, Expr::Try(_)) && range.start <= span.start && span.end <= range.end
        })
    }

    /// The lambdas that the lowering keeps as a value. A lambda that only calls reach is written
    /// where it is called, unless its `try` has to leave it.
    pub(super) fn find_lambda_values(&mut self) {
        self.out.lambda_values.clear();
        let callees: canoa_base::FxHashSet<_> = self
            .body
            .exprs
            .iter()
            .filter_map(|(_, expr)| match expr {
                Expr::Call { callee, .. } => Some(*callee),
                _ => None,
            })
            .collect();
        let bound: canoa_base::FxHashSet<_> = self.local_lambdas.values().copied().collect();
        let mut values = Vec::new();
        for (id, expr) in self.body.exprs.iter() {
            let lambda = match (expr, self.out.res[id]) {
                (Expr::Lambda { .. }, _) => {
                    if self.lambda_exits_early(id)
                        && self.captured_names(id).iter().any(|(_, local)| {
                            !self.capturable(*local) && !in_place(self.body.locals[*local].kind)
                        })
                    {
                        values.push(id);
                    }
                    (!bound.contains(&id)).then_some(id)
                }
                (Expr::Name(_), Some(Res::Local(local))) => self.local_lambdas.get(&local).copied(),
                _ => None,
            };
            if let Some(lambda) = lambda
                && !callees.contains(&id)
                && !self.called.contains(&id)
            {
                values.push(lambda);
            }
        }
        while let Some(lambda) = values.pop() {
            if self.out.lambda_values.insert(lambda) {
                values.extend(
                    self.captured_names(lambda)
                        .iter()
                        .filter_map(|(_, local)| self.local_lambdas.get(local)),
                );
            }
        }
    }

    /// Before narrowing, a method of an optional receiver is not resolved, so its `@called` marks are
    /// read from the type inside the optional: a test for `null` may prove the receiver later.
    pub(super) fn mark_called_on_optionals(&mut self) {
        let mut called = Vec::new();
        for (_, expr) in self.body.exprs.iter() {
            let Expr::Call { callee, args, .. } = expr else {
                continue;
            };
            let Expr::Member { receiver, name, .. } = self.body.exprs[*callee] else {
                continue;
            };
            let TypeData::Optional(inner) = self.table.values[self.out.exprs[receiver]] else {
                continue;
            };
            let owner = match self.table.values[inner] {
                TypeData::Array(_) => "Array",
                TypeData::Map(..) => "Map",
                TypeData::Set(_) => "Set",
                TypeData::Named(def, _) if self.sigs.prelude_result == Some(def) => "Result",
                _ => continue,
            };
            let Some(def) = self.prelude_member(owner, self.name(name)) else {
                continue;
            };
            if let DefKind::Fn { params, .. } = &self.sigs.defs[&def].kind {
                for (param, arg) in params.iter().zip(args) {
                    if let (true, Arg::Value(callback)) = (param.marks.0 & 1 != 0, arg) {
                        called.push(*callback);
                    }
                }
            }
        }
        self.called.extend(called);
    }

    /// The errors of VAL7 and VAL13 for captures, and the captures that have no lowering yet.
    pub(super) fn check_lambda_names(&mut self) {
        let lambdas: Vec<_> = self
            .body
            .exprs
            .iter()
            .filter(|(id, expr)| {
                matches!(expr, Expr::Lambda { .. })
                    && matches!(
                        self.table.values[self.out.uncoerced[*id]],
                        TypeData::Fn { .. }
                    )
                    && !self.malformed_mapped_lambda(*id)
            })
            .map(|(id, _)| id)
            .collect();
        let mut shared = Vec::new();
        for lambda in lambdas {
            let value = self.out.lambda_values.contains(&lambda);
            for (id, local) in self.captured_names(lambda) {
                let kind = self.body.locals[local].kind;
                if in_place(kind) && (value || !self.called.contains(&lambda)) {
                    let name = self.name(self.body.locals[local].name).to_string();
                    let mut diagnostic = crate::diag::diag(
                        "X5",
                        self.spans.exprs[id],
                        format!(
                            "This lambda can outlive the call, and `{name}` belongs to the caller."
                        ),
                    );
                    diagnostic.notes.push(format!(
                        "Copy `{name}` to a local `let` and assign it back."
                    ));
                    self.diagnostics.push(diagnostic);
                    continue;
                }
                let what = if in_place(kind) && self.lambda_exits_early(lambda) {
                    "A `try` in a lambda that names a place of the caller"
                } else if self.local_lambdas.get(&local) == Some(&lambda) {
                    "A lambda that calls itself"
                } else if matches!(self.table.values[self.out.locals[local]], TypeData::Foreign) {
                    "A lambda capture of a foreign value"
                } else {
                    if (value || !self.called.contains(&lambda))
                        && self.out.shared.contains(&local)
                        && !shared.contains(&local)
                    {
                        shared.push(local);
                        self.shared_type(local, lambda);
                    }
                    continue;
                };
                self.diagnostics
                    .push(crate::diag::unsupported(self.spans.exprs[id], what));
            }
        }
    }

    /// The no-cycle rule (values-and-ownership 8.9): no lambda is reachable from a shared variable.
    fn shared_type(&mut self, local: LocalId, lambda: ExprId) {
        let Some(part) = self.function_part(self.out.locals[local]) else {
            return;
        };
        let name = self.name(self.body.locals[local].name).to_string();
        let mut diagnostic = crate::diag::diag(
            "shared-variable-type",
            self.spans.locals[local],
            format!(
                "`{name}` is shared by a lambda, so its type cannot hold a function type: `{}`.",
                self.table.text(part, self.sigs)
            ),
        );
        let line = self.hir.text[..self.spans.exprs[lambda].start as usize]
            .matches('\n')
            .count()
            + 1;
        diagnostic
            .notes
            .push(format!("The lambda on line {line} captures `{name}`."));
        diagnostic.notes.push(
            "Keep the functions out of the shared variable, or make it a top-level `let`.".into(),
        );
        self.diagnostics.push(diagnostic);
    }

    /// The first function type that a value of this type can hold.
    fn function_part(&mut self, ty: TypeId) -> Option<TypeId> {
        let mut seen = canoa_base::FxHashSet::default();
        let mut pending = vec![ty];
        while let Some(ty) = pending.pop() {
            if !seen.insert(ty) {
                continue;
            }
            match self.table.values[ty].clone() {
                TypeData::Fn { .. } => return Some(ty),
                TypeData::Optional(inner) | TypeData::Array(inner) | TypeData::Set(inner) => {
                    pending.push(inner);
                }
                TypeData::Map(key, value) => pending.extend([value, key]),
                TypeData::Tuple(parts) => pending.extend(parts.iter().rev()),
                TypeData::Named(def, arguments)
                    if matches!(self.sigs.defs[&def].kind, DefKind::Enum { .. }) =>
                {
                    let DefKind::Enum { variants, .. } = &self.sigs.defs[&def].kind else {
                        unreachable!()
                    };
                    for field in variants.iter().flat_map(|variant| &variant.fields) {
                        let template = self.table.ty(&field.ty);
                        pending.push(self.substitute_type(template, &arguments));
                    }
                }
                TypeData::Shape(_) | TypeData::Named(..) => pending.extend(
                    self.record_fields(ty)
                        .unwrap_or_default()
                        .into_iter()
                        .map(|(_, ty, _)| ty),
                ),
                _ => {}
            }
        }
        None
    }

    /// A foreign type inside a lambda signature has no lowering yet.
    fn lambda_value(&self, ty: TypeId) -> bool {
        !matches!(self.table.values[ty], TypeData::Foreign)
    }
}

/// A name for a place of the caller, or for an element of the collection of a loop.
fn in_place(kind: crate::LocalKind) -> bool {
    matches!(
        kind,
        crate::LocalKind::Param(crate::Written::Mut) | crate::LocalKind::LoopVar { in_place: true }
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::tests::checked;

    #[test]
    fn local_expression_lambdas_keep_scalar_function_types_and_lexical_shadowing() {
        let (hir, sigs, typed) = checked(
            r#"
            export fn run(x: int) {
                const step = (x: int) => x + 1
                print(step(2))
                if (x > 0) { const step = (x: int) => x + 2; print(step(3)) }
                print(step(x))
                const text = (value: string) => `Hello, ${value}`
                print(text("Ada"))
                const choose = (value: bool) => value ? 1.0 : 2.0
                print(choose(true))
            }
        "#,
        );
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        let (_, item) = hir.items.iter().last().unwrap();
        let ItemKind::Fn { body, .. } = item.kind else {
            panic!("function");
        };
        let body_types = &typed.bodies[body];
        for (id, expression) in hir.bodies[body].exprs.iter() {
            if let Expr::Lambda {
                params,
                param_types,
                ..
            } = expression
            {
                assert_eq!(params.len(), param_types.len());
                let TypeData::Fn {
                    params: types,
                    result,
                    is_async: false,
                } = &typed.types[body_types.exprs[id]]
                else {
                    panic!("lambda function type");
                };
                assert_eq!(types.len(), 1);
                assert!(matches!(
                    typed.types[*result],
                    TypeData::Int | TypeData::Float | TypeData::String
                ));
                let Pat::Bind(local) = hir.bodies[body].pats[params[0]] else {
                    panic!("parameter");
                };
                assert_eq!(body_types.locals[local], types[0]);
            }
        }
    }

    #[test]
    fn pure_lambda_calls_preserve_optional_narrowing() {
        let (_, _, typed) = checked(
            r#"
            export fn run(value: int?) {
                const step = (x: int) => x + 1
                if (value != null) {
                    print(step(value))
                    const result: int = value
                    print(result)
                }
            }
        "#,
        );
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
    }

    #[test]
    fn lambda_call_and_parameter_errors_use_normal_type_diagnostics() {
        for (source, code) in [
            (
                "export fn run() { const f = (x: int) => x + 1; print(f(1, 2)) }",
                2303,
            ),
            (
                "export fn run() { const f = (x: int) => x + 1; print(f(\"wrong\")) }",
                2121,
            ),
            ("export fn run() { const f = (x) => x; print(f(1)) }", 2310),
            (
                "export fn run() { const f = (x: int, x: int) => x; print(f(1, 2)) }",
                2001,
            ),
            (
                "export fn run() { const f = (x: int) => missing; print(f(1)) }",
                2003,
            ),
        ] {
            let (_, _, typed) = checked(source);
            assert!(
                typed.diagnostics.iter().any(|d| d.code.0 == code),
                "{source}: {:?}",
                typed.diagnostics
            );
        }
    }

    #[test]
    fn lambda_optional_default_rest_and_mutable_parameters_stay_gated() {
        for params in ["x?: int", "x: int = 1", "...x: int[]", "&x: int"] {
            let source = format!("export fn run() {{ const f = ({params}) => x; print(f(1)) }}");
            let parse = canoa_syntax::parse(&source);
            let hir = crate::build::build(canoa_base::FileId(10), &source, &parse);
            assert!(
                !parse.errors.is_empty() || hir.diagnostics.iter().any(|d| d.code.0 == 2699),
                "{source}"
            );
        }
    }

    #[test]
    fn lambda_values_without_a_lowering_stay_gated() {
        for source in [
            "fn g(): Result<int, string> { return .Ok(1) }; fn run(&n: int): Result<int, string> { [1].forEach((x) => { n += try g() }); return .Ok(n) }",
            "fn wrap<T>(fs: ((x: T) => T)[], value: T): T { return fs[0](value) }; export fn run() { print(wrap([(x: int) => x], 2)) }",
        ] {
            let (_, _, typed) = checked(source);
            assert!(
                typed.diagnostics.iter().any(|d| d.code.0 == 2699),
                "{source}: {:?}",
                typed.diagnostics
            );
        }
    }
    #[test]
    fn lambda_values_share_and_keep_their_captures() {
        for (source, shared) in [
            (
                "export fn run() { let value = 1; run2((x: int) => { value += x }); print(value) }; fn run2(f: (x: int) => void) { f(1) }",
                1,
            ),
            (
                "fn g(): Result<int, string> { return .Ok(1) }; export fn run(): Result<int, string> { let n = 0; const f: (x: int) => Result<int, string> = (x) => { n += try g(); return .Ok(n) }; return f(1) }",
                1,
            ),
            (
                "export fn run() { let f = (x: int) => x; print(f(1)); f = (x: int) => x + 1; print(f(1)) }",
                0,
            ),
            (
                "fn make(n: int): () => int { return () => n }; export fn run() { print(make(2)()) }",
                0,
            ),
        ] {
            let (_, _, typed) = checked(source);
            assert!(
                typed.diagnostics.is_empty(),
                "{source}: {:?}",
                typed.diagnostics
            );
            assert_eq!(
                typed
                    .bodies
                    .iter()
                    .map(|(_, body)| body.shared.len())
                    .sum::<usize>(),
                shared,
                "{source}"
            );
        }
    }
    #[test]
    fn a_function_that_calls_a_function_value_is_not_free() {
        for (source, free) in [
            (
                "export fn run(f: (x: int) => int): int { return f(1) }",
                false,
            ),
            (
                "fn make(): (x: int) => int { return (x) => x }; export fn run(): int { return make()(1) }",
                false,
            ),
            (
                "fn make(): (x: int) => int { return (x) => x }; export fn run(xs: int[]): int[] { const f = make(); return xs.map(f) }",
                false,
            ),
            (
                "export fn run(): int { const f = (x: int) => x; return f(1) }",
                true,
            ),
            (
                "export fn run(): () => int { let n = 0; return () => { n += 1; return n } }",
                true,
            ),
        ] {
            let (hir, _, typed) = checked(source);
            assert!(
                typed.diagnostics.is_empty(),
                "{source}: {:?}",
                typed.diagnostics
            );
            let facts = crate::solve_facts(
                &[(canoa_base::FileId(10), &typed.local_facts)],
                crate::FactsMode::Inferred,
            );
            let (_, item) = hir.items.iter().last().unwrap();
            let key = crate::FnKey::Def(crate::DefId {
                file: canoa_base::FileId(10),
                decl: item.decl.unwrap(),
            });
            assert_eq!(facts.free.contains(&key), free, "{source}");
        }
    }
    #[test]
    fn called_lambdas_share_variables_module_state_and_generic_bodies() {
        for source in [
            "export fn run() { let value = 1; value += 1; const f = (x: int) => x + value; print(f(1)) }",
            "export fn run(xs: int[]) { let sum = 0; xs.forEach((x) => { sum += x }); print(sum) }",
            "const value: int = 3; export fn run() { const f = (x: int) => x + value; print(f(1)) }",
            "export fn run<T>(value: T) { const f = (x: int) => x; print(f(1)); _ = value }",
            "export fn run() { const a = (x: int) => x; const b = (x: int) => a(x); print(b(1)) }",
        ] {
            let (_, _, typed) = checked(source);
            assert!(
                typed.diagnostics.is_empty(),
                "{source}: {:?}",
                typed.diagnostics
            );
        }
    }

    #[test]
    fn a_call_ends_the_facts_of_a_shared_local() {
        for (body, narrowed) in [
            (
                "const f = () => { x = null }; if (x != null) { f(); print(x + 1) }",
                false,
            ),
            (
                "const f = () => { print(x ?? 0) }; if (x != null) { f(); print(x + 1) }; x = 2",
                false,
            ),
            (
                "const f = () => { print(x ?? 0) }; if (x != null) { f(); print(x + 1) }",
                true,
            ),
            (
                "[1].forEach((v) => { x = v }); if (x != null) { print(1); print(x + 1) }",
                true,
            ),
        ] {
            let source = format!("export fn run(start: int?) {{ let x: int? = start; {body} }}");
            let (_, _, typed) = checked(&source);
            let found: Vec<_> = typed
                .diagnostics
                .iter()
                .map(|d| d.code.0)
                .filter(|code| *code < 9000)
                .collect();
            assert_eq!(
                found,
                if narrowed { vec![] } else { vec![2316] },
                "{source}"
            );
        }
    }

    #[test]
    fn read_only_captures_block_bodies_and_aggregate_values_are_accepted() {
        for source in [
            "export fn run(value: int) { const f = (x: int) => x + value; print(f(1)) }",
            "export fn run() { const f = (x: int) => { return x }; print(f(1)) }",
            "export fn run() { const f = (x: int[]) => x; print(f([1]).length) }",
            "export fn run() { const f = (x: int?) => x; print(f(1) ?? 0) }",
            "type R = { n: int }\nexport fn run() { const f = (x: R) => x; print(f({ n: 1 }).n) }",
            "export fn run(xs: int[]) { xs.forEach((x) => { if (x > 1) { return }; print(x) }) }",
            "export fn run(xs: int[]) { print(xs.map((x) => { if (x > 1) { return 0.5 }; return x })[0]) }",
        ] {
            let (_, _, typed) = checked(source);
            assert!(
                typed.diagnostics.is_empty(),
                "{source}: {:?}",
                typed.diagnostics
            );
        }
    }

    #[test]
    fn lambda_bodies_report_missing_and_mixed_results_and_dropped_values() {
        for (source, name) in [
            (
                "export fn run(xs: int[]) { print(xs.map((x) => { if (x > 1) { return x } }).length) }",
                "missing-return",
            ),
            (
                "export fn run(xs: int[]) { print(xs.some((x) => { if (x > 1) { return true } })) }",
                "missing-return",
            ),
            (
                "export fn run(xs: int[]) { print(xs.map((x) => { if (x > 1) { return x }; return \"a\" }).length) }",
                "branch-types",
            ),
            (
                "export fn run(xs: int[]) { xs.forEach((x) => x + 1) }",
                "dropped-value",
            ),
            (
                "export fn run(xs: int[]) { for (const n of xs) { xs.forEach((x) => { if (x > n) { break } }) } }",
                "break-outside-loop",
            ),
        ] {
            let (_, _, typed) = checked(source);
            let code = crate::diag::row(name).0;
            assert!(
                typed.diagnostics.iter().any(|d| d.code == code),
                "{source}: {:?}",
                typed.diagnostics
            );
        }
    }
    fn checked_mapped(source: &str) -> (Vec<u16>, FileTypes) {
        let mut files: Vec<_> = crate::declaration_files()
            .iter()
            .enumerate()
            .map(|(index, (_, text))| {
                crate::lower_hir(FileId(index as u32), text, &canoa_syntax::parse(text))
            })
            .collect();
        let parse = canoa_syntax::parse(source);
        files.push(crate::lower_hir(FileId(10), source, &parse));
        let configs = Configs::default();
        let inputs: Vec<_> = files
            .iter()
            .map(|hir| crate::ResolveInput {
                file: hir.file,
                path: "main.cn",
                entry: hir.file == FileId(10),
                twin: None,
                summary: &hir.summary,
                imports: &[],
            })
            .collect();
        let sigs = crate::resolve(&inputs, &configs);
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        let hir = files.pop().unwrap();
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        let typed = crate::check(hir.file, &hir, &sigs, &configs);
        (
            parse.errors.iter().map(|error| error.code.0).collect(),
            typed,
        )
    }
    #[test]
    fn mapped_lambda_errors_do_not_gain_implementation_or_binding_cascades() {
        for (source, code) in [
            (
                "export fn main(){const f=function(){return 1};print(f())}",
                1503,
            ),
            (
                "export fn main(){const f=(value:int)=>{field:value};_ = f(1)}",
                1540,
            ),
            ("export fn main(){const f=value=>value*2;_ = f(1)}", 1539),
        ] {
            let (syntax, typed) = checked_mapped(source);
            assert!(syntax.contains(&code), "{source}: {syntax:?}");
            assert!(
                !typed
                    .diagnostics
                    .iter()
                    .any(|d| matches!(d.code.0, 2699 | 2003 | 2303)),
                "{source}: {:?}",
                typed.diagnostics
            );
        }
    }
    #[test]
    fn mapped_lambda_body_errors_remain_local() {
        for (source, code) in [
            (
                "export fn main(){const f=function(){return missing};_ = f()}",
                2003,
            ),
            (
                "export fn main(){const f=function(){const count:int=\"wrong\";return count};_ = f()}",
                2121,
            ),
        ] {
            let (_, typed) = checked_mapped(source);
            assert!(
                typed.diagnostics.iter().any(|d| d.code.0 == code),
                "{:?}",
                typed.diagnostics
            );
            assert!(
                !typed.diagnostics.iter().any(|d| d.code.0 == 2699),
                "{:?}",
                typed.diagnostics
            );
        }
        // The parser already reported the body of the inner lambda.
        let (syntax, typed) =
            checked_mapped("export fn main(){const f=()=>((value:int)=>{field:value})(1);_ = f()}");
        assert!(syntax.contains(&1540), "{syntax:?}");
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
    }
}
