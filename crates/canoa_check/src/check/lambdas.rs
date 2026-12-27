//! The statically bound, noncapturing expression-lambda subset.
use super::*;

pub(super) fn placed_names(body: &Body, spans: &BodySpans) -> Vec<ExprId> {
    let is_lambda = |expr: &Expr| matches!(expr, Expr::Lambda { .. });
    if !body.exprs.iter().any(|(_, expr)| is_lambda(expr)) {
        return Vec::new();
    }
    let mut names: Vec<_> = (body.exprs.iter())
        .filter(|(_, expr)| matches!(expr, Expr::Name(_)))
        .map(|(id, _)| id)
        .collect();
    names.sort_by_key(|&id| spans.exprs[id].start);
    names
}

/// The lambdas of the body in the order of their places, each with the index of the lambda around it.
pub(super) fn placed_lambdas(body: &Body, spans: &BodySpans) -> Vec<(ExprId, Option<usize>)> {
    let mut lambdas: Vec<_> = (body.exprs.iter())
        .filter(|(_, expr)| matches!(expr, Expr::Lambda { .. }))
        .map(|(id, _)| (id, None))
        .collect();
    lambdas.sort_by_key(|&(id, _)| {
        let span = spans.exprs[id];
        (span.start, std::cmp::Reverse((span.end, id)))
    });
    let mut open: Vec<usize> = Vec::new();
    for index in 0..lambdas.len() {
        let end = spans.exprs[lambdas[index].0].end;
        while open
            .pop_if(|outer| spans.exprs[lambdas[*outer].0].end < end)
            .is_some()
        {}
        lambdas[index].1 = open.last().copied();
        open.push(index);
    }
    lambdas
}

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

    /// The names of the body that start in the range.
    fn names_from(&self, range: Span) -> &[ExprId] {
        let start = |id: ExprId| self.spans.exprs[id].start;
        let names = &self.placed_names;
        let first = names.partition_point(|&id| start(id) < range.start);
        &names[first..names.partition_point(|&id| start(id) <= range.end)]
    }

    /// The names in a lambda that stand for a local of an enclosing body.
    pub(super) fn captured_names(&self, lambda: ExprId) -> Vec<(ExprId, LocalId)> {
        let range = self.spans.exprs[lambda];
        let inside = |span: Span| range.start <= span.start && span.end <= range.end;
        let mut captured: Vec<_> = (self.names_from(range).iter())
            .filter(|&&id| inside(self.spans.exprs[id]))
            .filter_map(|&id| match self.out.res[id] {
                Some(Res::Local(local)) if !inside(self.spans.locals[local]) => Some((id, local)),
                _ => None,
            })
            .collect();
        captured.sort_unstable_by_key(|&(id, _)| id);
        captured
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
        let inferred = (self.typing.replay.is_some() || self.typing.again)
            && self
                .lambda_returns
                .values()
                .any(|returns| returns.contains(&(value.unwrap_or(id), value.is_some())));
        if inferred && let Some(value) = value {
            self.value(value, None);
        }
        inferred
    }

    /// The join of the returned values (types 5.3), or `void` when none has a value.
    fn returned_type(&mut self, lambda: ExprId) -> TypeId {
        let Some(returns) = self.lambda_returns.get(&lambda).cloned() else {
            // The walk had a result type, and an error of the call took it away: the lambda keeps it.
            return match self.table.values[self.out.exprs[lambda]] {
                TypeData::Fn { result, .. } => result,
                _ => self.table.put(TypeData::Error),
            };
        };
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
            // An `int?` joins a `float` to `float?`, but it does not convert to it.
            joined = self.table.join(before, ty);
            joined = joined
                .filter(|&joined| self.table.fits(before, joined) && self.table.fits(ty, joined));
            if joined.is_none() {
                self.error(
                    "branch-types",
                    self.spans.exprs[id],
                    format!(
                        "The lambda returns `{}` and `{}`.",
                        self.shown(before),
                        self.shown(ty)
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

    /// The type that the body of a lambda gives it, before `convert_lambda`.
    pub(super) fn own_lambda_type(&self, lambda: ExprId) -> TypeId {
        let converted = self.typing.converted.get(&lambda).copied();
        converted.unwrap_or(self.out.uncoerced[lambda])
    }

    /// The body of a lambda that got no expected result from its expected type `context`.
    pub(super) fn open_body(&self, lambda: ExprId, context: Option<TypeId>) -> Option<ExprId> {
        let (&Expr::Lambda { body, .. }, TypeData::Fn { result, .. }) =
            (&self.body.exprs[lambda], &self.table.values[context?])
        else {
            return None;
        };
        self.holds_error(*result).then_some(body)
    }

    /// The result type of `want`, when each value that the lambda returns converts to it and `want` differs from the own
    /// type of the lambda in nothing else. `context` is the expected type that the body had.
    pub(super) fn converted_result(
        &self,
        lambda: ExprId,
        context: Option<TypeId>,
        want: TypeId,
    ) -> Option<TypeId> {
        let kind = |ty: TypeId| match &self.table.values[ty] {
            TypeData::Fn {
                params,
                result,
                is_async,
            } => Some((params, *is_async, *result)),
            _ => None,
        };
        let (params, is_async, found) = kind(self.own_lambda_type(lambda))?;
        let (wanted, wanted_async, result) = kind(want)?;
        // The body had an expected result, and a written parameter type made another one of it: the body gets that one,
        // as in `fold(xs, 0, (sum: float, x) => sum + x)`.
        let known = self.open_body(lambda, context).is_none();
        let whole = matches!(self.table.values[found], TypeData::Int);
        if known && whole && !matches!(self.table.values[self.nonoptional(result)], TypeData::Int) {
            return None;
        }
        // A number literal takes the type itself (types 5.2).
        let literal = |&value: &ExprId| collections::numeric_literal(self.body, value).is_some();
        if !known && found != result && self.returned_values(lambda).iter().all(literal) {
            return None;
        }
        ((params, is_async) == (wanted, wanted_async)
            && self.table.fits(found, result)
            // The adapter of a named function converts nothing (types 10.6).
            && (found == result || !self.body.adapters.contains_key(&lambda))
            && !self.holds_error(found))
        .then_some(result)
    }

    /// The values that a lambda returns.
    fn returned_values(&self, lambda: ExprId) -> Vec<ExprId> {
        match (self.lambda_returns.get(&lambda), &self.body.exprs[lambda]) {
            (Some(returns), _) => (returns.iter())
                .filter_map(|&(id, value)| value.then_some(id))
                .collect(),
            (None, &Expr::Lambda { body, .. }) => vec![body],
            (None, _) => unreachable!("a lambda argument"),
        }
    }

    /// Gives a lambda the function type `want` that the call found, and converts each value that it returns to the
    /// result type of it (types 6.4, step 8).
    pub(super) fn convert_lambda(&mut self, lambda: ExprId, want: TypeId, result: TypeId) {
        self.typing
            .converted
            .insert(lambda, self.own_lambda_type(lambda));
        self.out.uncoerced[lambda] = want;
        self.out.exprs[lambda] = want;
        for value in self.returned_values(lambda) {
            let found = self.out.uncoerced[value];
            if !matches!(self.table.values[found], TypeData::Void) {
                self.out.exprs[value] = self.coerce(value, found, result);
            }
        }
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
                (Expr::Lambda { .. }, _) | (_, Some(Res::Variant(..))) => None,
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
        self.typing.converted.remove(&expression);
        let malformed = self.malformed_mapped_lambda(expression);
        let foreign_place = self.foreign_place(expected_type);
        // Types 6.5, point 3: the parameter types of an expected function type.
        let expected_fn = expected_type.and_then(|ty| {
            let ty = match self.table.values[ty] {
                TypeData::Optional(inner) => inner,
                _ => ty,
            };
            match &self.table.values[ty] {
                TypeData::Fn { params, result, .. } => Some((ty, params.to_vec(), *result)),
                _ => None,
            }
        });
        if let (false, Some((target, ..))) = (malformed, &expected_fn) {
            let own = self.table.put(TypeData::Fn {
                params: Box::new([]),
                result: *target,
                is_async,
            });
            if self.async_mismatch(expression, own, *target) {
                return self.table.put(TypeData::Error);
            }
        }
        let expected_result = expected_fn
            .as_ref()
            .map(|(_, _, result)| *result)
            .filter(|result| !matches!(self.table.values[*result], TypeData::Error));
        let target = expected_fn.as_ref().map(|(ty, ..)| *ty);
        let expected_params = expected_fn.map(|(_, params, _)| params);
        let adapter = self.body.adapters.get(&expression).copied();
        if let Some(expected) = &expected_params
            && params.len() > expected.len()
            && !malformed
        {
            if let (Some((function, _)), Some(target)) = (adapter, target) {
                if !self.function_mismatch(expression, function, &[], target) {
                    // The type arguments of a generic function are not known here.
                    let message = format!(
                        "Expected `{}`, and `{}` takes {} argument(s).",
                        self.shown(target),
                        self.sigs.defs[&function].name,
                        params.len()
                    );
                    self.error("type-mismatch", self.spans.exprs[expression], message);
                }
                return self.table.put(TypeData::Error);
            }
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
        self.scopes.push();
        let outer_retyped = self.typing.retyped_local;
        let mut types = Vec::new();
        for (index, &param) in params.iter().enumerate() {
            let ty = if let Some(written) = param_types.get(index).copied().flatten() {
                let ty = self.local_type(written);
                if foreign_place {
                    self.convertible(self.hir.index.types[written], ty)
                } else {
                    ty
                }
            } else if foreign_place {
                self.foreign()
            } else if let Some(&inferred) = expected_params
                .as_ref()
                .and_then(|expected| expected.get(index))
            {
                inferred
            } else if let Some((function, _)) = adapter {
                let (own, type_params) = self.adapted_type(function);
                if type_params == 0
                    && let TypeData::Fn { params, .. } = &self.table.values[own]
                {
                    params[index]
                } else {
                    if index == 0
                        && !expected_type
                            .is_some_and(|ty| matches!(self.table.values[ty], TypeData::Error))
                    {
                        self.generic_value(expression);
                    }
                    self.table.put(TypeData::Error)
                }
            } else {
                // The call that holds the lambda has an error of its own. A missing body has no place.
                let end = self.spans.pats[param].end;
                if !expected_type.is_some_and(|ty| matches!(self.table.values[ty], TypeData::Error))
                    && !self.malformed(Span::new(end, self.spans.exprs[body].start.max(end)))
                {
                    self.error(
                        "lambda-parameter-type",
                        self.spans.pats[param],
                        "Write the type of this lambda parameter: `(x: int) => ...`.",
                    );
                }
                self.table.put(TypeData::Error)
            };
            self.bind(param, ty, None);
            types.push(ty);
        }
        let expected = result.map(|written| self.local_type(written));
        let result = expected.or(expected_result);
        let block = matches!(self.body.exprs[body], Expr::Block(_));
        let outer_result = self.result;
        let outer_written = self.written_result;
        let outer_lambda = self.lambda.replace(expression);
        let outer_loops = std::mem::take(&mut self.loops);
        self.written_result = true;
        self.result = result.unwrap_or_else(|| self.table.put(TypeData::Error));
        let found = if block {
            if self.typing.replay.is_none() {
                // `Map(...)` types its argument again when it knows the pairs.
                self.lambda_returns.remove(&expression);
                if result.is_none() && !malformed {
                    self.lambda_returns.insert(expression, Vec::new());
                }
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
                let ty = self.shown(found);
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
                    | Expr::Await(_)
                    | Expr::Spawn(_)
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
        } else if result.is_none()
            && matches!(self.body.exprs[body], Expr::Call { .. } | Expr::Await(_))
        {
            // A call may return nothing: `(k: string) => print(k)` has the result `void`.
            self.expr(body, None)
        } else {
            let found = self.value(body, result);
            result.unwrap_or(found)
        };
        self.typing.retyped_local = outer_retyped;
        self.loops = outer_loops;
        self.lambda = outer_lambda;
        self.result = outer_result;
        self.written_result = outer_written;
        if foreign_place && !self.is_foreign(found) {
            let returns = self.lambda_returns.get(&expression);
            let values: Vec<_> = match returns {
                Some(returns) => returns.iter().map(|(id, _)| *id).collect(),
                None => vec![body],
            };
            for value in values {
                self.given(value, found, true);
            }
        }
        self.scopes.pop();
        if let Some((function, callee)) = adapter {
            self.out.res[expression] = self.out.res[callee];
            let call = match self.body.exprs[body] {
                Expr::Await(call) => call,
                _ => body,
            };
            let arguments = self.out.type_args.get(&call).cloned().unwrap_or_default();
            let target = self.table.put(TypeData::Fn {
                params: types.clone().into(),
                result: found,
                is_async,
            });
            let unknown = types
                .iter()
                .any(|ty| matches!(self.table.values[*ty], TypeData::Error));
            if unknown || self.function_mismatch(expression, function, &arguments, target) {
                return self.table.put(TypeData::Error);
            }
        }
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
            is_async,
        })
    }

    /// The type of a function with all its parameters, and the number of its type parameters.
    fn adapted_type(&mut self, function: crate::DefId) -> (TypeId, usize) {
        match &self.sigs.defs[&function].kind {
            DefKind::Fn {
                params,
                result,
                is_async,
                type_params,
                ..
            } => (
                self.table.function(params, result, *is_async),
                type_params.len(),
            ),
            DefKind::Enum { raw: Some(raw), .. } => {
                let raw = self.table.ty(raw);
                let value = self.table.ty(&crate::Ty::Named(function, Box::new([])));
                let result = self.table.optional(value);
                let ty = self.table.put(TypeData::Fn {
                    params: Box::new([raw]),
                    result,
                    is_async: false,
                });
                (ty, 0)
            }
            _ => unreachable!("an adapter calls a function"),
        }
    }

    /// A named function fits an expected type only when its own types are the same (types 10.6): the adapter
    /// converts nothing.
    fn function_mismatch(
        &mut self,
        id: ExprId,
        function: crate::DefId,
        arguments: &[TypeId],
        target: TypeId,
    ) -> bool {
        let (own, type_params) = self.adapted_type(function);
        let number;
        let arguments = match (&self.sigs.defs[&function].kind, &self.table.values[target]) {
            // `Math.abs`, `sign`, `min` and `max` have one number type, and the call records no type argument.
            (
                DefKind::Fn {
                    intrinsic: Some(key),
                    ..
                },
                TypeData::Fn { result, .. },
            ) if key.starts_with("math.") && arguments.is_empty() => {
                number = vec![*result; type_params];
                &number
            }
            _ => arguments,
        };
        if type_params != arguments.len() {
            // The call has an error of its own.
            return false;
        }
        let own = self.substitute_type(own, arguments);
        let (
            TypeData::Fn {
                params: own_params,
                result: own_result,
                ..
            },
            TypeData::Fn {
                params: wanted,
                result: wanted_result,
                ..
            },
        ) = (&self.table.values[own], &self.table.values[target])
        else {
            return false;
        };
        let error = |ty: &TypeId| matches!(self.table.values[*ty], TypeData::Error);
        let fits = own_params.len() <= wanted.len()
            && own_params
                .iter()
                .zip(wanted)
                .all(|(own, wanted)| own == wanted || error(wanted) || error(own))
            && (own_result == wanted_result
                || matches!(self.table.values[*wanted_result], TypeData::Void)
                || error(wanted_result)
                || error(own_result));
        if !fits && !(self.out.taken.contains_key(&id) && self.lambda_advice(id, own, target)) {
            let message = format!(
                "Expected `{}`, found `{}`.",
                self.shown(target),
                self.shown(own)
            );
            self.error("type-mismatch", self.spans.exprs[id], message);
        }
        !fits
    }

    /// Whether the body holds `try`, which an inlined lambda cannot leave with yet.
    /// The lambdas that the lowering keeps as a value. A lambda that only calls reach is written
    /// where it is called.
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
                (Expr::Lambda { .. }, _) => Some(id),
                (Expr::Name(_), Some(Res::Local(local))) => self.local_lambdas.get(&local).copied(),
                _ => None,
            };
            // An `async` lambda is a function of its own also where only calls reach it, and so is
            // a lambda bound to a name: only a lambda written at a `@called` argument is direct (VAL7).
            let waits = matches!(expr, Expr::Lambda { is_async: true, .. });
            if let Some(lambda) = lambda
                && (waits
                    || bound.contains(&id)
                    || !callees.contains(&id)
                        && (!self.called.contains(&id) || self.comparators.contains(&id)))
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
            let compared = matches!(self.name(name), "sort" | "toSorted") && !args.is_empty();
            if compared && let [Arg::Value(comparator)] = args[..] {
                self.comparators.insert(comparator);
                called.push(comparator);
            } else if let DefKind::Fn { params, .. } = &self.sigs.defs[&def].kind {
                for (param, arg) in params.iter().zip(args) {
                    if let (true, Arg::Value(callback)) = (param.marks.0 & 1 != 0, arg) {
                        called.push(*callback);
                    }
                }
            }
        }
        self.called.extend(called);
    }

    /// The errors of VAL7 and VAL13 for captures.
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
                // The sort calls a comparator only while the place is lent.
                let kept = value && !self.comparators.contains(&lambda);
                if in_place(kind) && (kept || !self.called.contains(&lambda)) {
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
                if (value || !self.called.contains(&lambda))
                    && self.out.shared.contains(&local)
                    && !shared.contains(&local)
                {
                    shared.push(local);
                    self.shared_type(local, lambda);
                }
            }
        }
    }

    /// The no-cycle rule (values-and-ownership 8.9): no lambda is reachable from a shared variable.
    fn shared_type(&mut self, local: LocalId, lambda: ExprId) {
        let ty = self.out.locals[local];
        let what = if self.is_foreign(ty) {
            "so it cannot hold a TypeScript value".to_string()
        } else if let Some(part) = self.part(ty, |this, ty| {
            matches!(this.table.values[ty], TypeData::Fn { .. })
        }) {
            let part = self.shown(part);
            format!("so its type cannot hold a function type: `{part}`")
        } else {
            return;
        };
        let name = self.name(self.body.locals[local].name).to_string();
        let mut diagnostic = crate::diag::diag(
            "shared-variable-type",
            self.spans.locals[local],
            format!("`{name}` is shared by a lambda, {what}."),
        );
        let line = self.hir.text[..self.spans.exprs[lambda].start as usize]
            .matches('\n')
            .count()
            + 1;
        diagnostic
            .notes
            .push(format!("The lambda on line {line} captures `{name}`."));
        diagnostic.notes.push(if self.is_foreign(ty) {
            "Give the variable a Canoa type, or make it a top-level `let`.".into()
        } else {
            "Keep the functions out of the shared variable, or make it a top-level `let`.".into()
        });
        self.diagnostics.push(diagnostic);
    }

    /// The first type that a value of this type can hold and that fits `test`.
    pub(super) fn part(
        &mut self,
        ty: TypeId,
        mut test: impl FnMut(&mut Self, TypeId) -> bool,
    ) -> Option<TypeId> {
        let mut seen = canoa_base::FxHashSet::default();
        let mut pending = vec![ty];
        while let Some(ty) = pending.pop() {
            if !seen.insert(ty) {
                continue;
            }
            if test(self, ty) {
                return Some(ty);
            }
            match self.table.values[ty].clone() {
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
    fn a_lambda_parameter_is_a_name_or_a_pattern() {
        for params in ["x?: int", "x: int = 1", "...x: int[]", "&x: int", "self"] {
            let source = format!("export fn run() {{ const f = ({params}) => x; print(f(1)) }}");
            let parse = canoa_syntax::parse(&source);
            assert!(!parse.errors.is_empty(), "{source}");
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
            // A lambda bound to a name is a function value (VAL7): its call is a cause of ASY3 ("Known cost").
            (
                "export fn run(): int { const f = (x: int) => x; return f(1) }",
                false,
            ),
            (
                "export fn run(xs: int[]): int[] { return xs.map((x) => x + 1) }",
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
                    .any(|d| matches!(d.code.0, 2003 | 2303)),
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
        }
        // The parser already reported the body of the inner lambda.
        let (syntax, typed) =
            checked_mapped("export fn main(){const f=()=>((value:int)=>{field:value})(1);_ = f()}");
        assert!(syntax.contains(&1540), "{syntax:?}");
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
    }

    #[test]
    fn a_lambda_reads_only_the_names_at_its_place() {
        for lambdas in [10, 100] {
            let source = format!(
                "fn one(f: (v: int) => int): int {{ return f(1) }}; \
                 export fn run(n: int) {{ let t = 0; {} print(t) }}",
                "t += one((x) => x + n); ".repeat(lambdas)
            );
            crate::check::tests::with_body_checker(&source, |checker| {
                let mut found = 0;
                for (id, expression) in checker.body.exprs.iter() {
                    if matches!(expression, Expr::Lambda { .. }) {
                        assert_eq!(checker.captured_names(id).len(), 1);
                        found += checker.names_from(checker.spans.exprs[id]).len();
                    }
                }
                assert_eq!(found, 2 * lambdas);
            });
        }
    }

    /// Four times the lambdas take less than eight times as long.
    #[test]
    #[allow(clippy::disallowed_methods, clippy::disallowed_types)] // The test reads the clock.
    fn many_lambdas_take_linear_time() {
        let time = |lambdas: usize| {
            let mut source = String::from(
                "fn one(f: (v: int) => int): int { return f(1) }; export fn run(n: int) { let t = 0; ",
            );
            for index in 0..lambdas {
                source += &format!(
                    "const f{index} = (x: int) => x + n; t += one((x) => x + f{index}(n)); print(t); "
                );
            }
            source += "}";
            let start = std::time::Instant::now();
            let (_, _, typed) = checked(&source);
            assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
            start.elapsed()
        };
        let best = |lambdas| (0..3).map(|_| time(lambdas)).min().expect("three runs");
        let (short, long) = (best(300), best(1200));
        assert!(long < short * 8, "{short:?} {long:?}");
    }

    /// The call finds the result type of the lambda and loses it again, because another argument has an error.
    #[test]
    fn a_lambda_that_loses_its_expected_result_keeps_the_result() {
        let (_, _, typed) = checked(
            r#"
            fn all<T, U>(x: T, f: (v: T) => U): U[] { return [f(x)] }
            fn or<T>(x: T?, y: T): T { return x ?? y }
            fn same<T>(x: T, y: T): T { return x }
            export fn go(n: int, f: float, o: int?, given: int[]) {
                let xs = given
                const r: float = big({ v: match (o ?? 1) { 1 => com((a) => 1, (b) => { xs = xs; return f })(n), _ => 1 } }, all(same(or("a", xs), n), (v) => { if (1) { return 1 }; return 1 })[0])
            }
        "#,
        );
        let codes: Vec<_> = typed.diagnostics.iter().map(|d| d.code.0).collect();
        assert!(codes.contains(&2306), "{:?}", typed.diagnostics);
    }
}
