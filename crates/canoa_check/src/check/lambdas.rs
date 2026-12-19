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
                Some(&lambda) => {
                    self.called.contains(&id)
                        || self.type_parameters().is_empty() && self.noncapturing(lambda)
                }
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

    fn noncapturing(&self, lambda: ExprId) -> bool {
        self.captured_names(lambda).is_empty()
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
        let bound = self.local_lambdas.values().any(|&id| id == expression);
        let unsupported = if is_async {
            Some("An async lambda")
        } else if !self.type_parameters().is_empty()
            && (!bound && !self.called.contains(&expression) || self.lambda_exits_early(expression))
        {
            Some("This lambda in a generic function")
        } else if !bound
            && self.body.stmts.iter().any(|(_, statement)| {
                matches!(statement, Stmt::Bind { init, .. } if *init == expression)
            })
        {
            Some("A lambda in a mutable or typed binding")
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
        if !malformed && self.lambda_parameters(params).is_none() {
            self.diagnostics.push(crate::diag::unsupported(
                self.spans.exprs[expression],
                "A lambda parameter pattern",
            ));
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
        if !malformed {
            self.lambda_names(expression, bound);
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

    /// The captures of a body that have no lowering yet. The lowering writes a lambda that
    /// names a variable that can change, or another lambda, where it is called.
    fn lambda_names(&mut self, lambda: ExprId, bound: bool) {
        let captured = self.captured_names(lambda);
        let called = bound || self.called.contains(&lambda);
        let exits = self.lambda_exits_early(lambda);
        for &(id, local) in &captured {
            let inlined = called
                && !exits
                && match self.local_lambdas.get(&local) {
                    Some(&named) => named != lambda,
                    None => {
                        let kind = self.body.locals[local].kind;
                        kind == crate::LocalKind::Let
                            || in_place(kind)
                            || !self.lambda_value(self.out.locals[local]) && self.capturable(local)
                    }
                };
            if in_place(self.body.locals[local].kind) && !self.called.contains(&lambda) {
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
            let what = if inlined && self.local_lambdas.contains_key(&local) {
                continue;
            } else if !inlined && !self.capturable(local) {
                "A lambda capture of a variable that can change"
            } else if !inlined && !self.lambda_value(self.out.locals[local]) {
                "A lambda capture of a function value"
            } else if !bound && !self.called.contains(&lambda) {
                "A lambda value that captures a variable"
            } else {
                continue;
            };
            self.diagnostics
                .push(crate::diag::unsupported(self.spans.exprs[id], what));
        }
    }

    /// A function type inside a lambda signature or capture has no lowering yet.
    fn lambda_value(&self, ty: TypeId) -> bool {
        !matches!(
            self.table.values[ty],
            TypeData::Fn { .. } | TypeData::Foreign
        )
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
    fn lambda_captures_and_function_value_escape_stay_gated() {
        for source in [
            "export fn run() { let value = 1; run2((x: int) => { value += x }); print(value) }; fn run2(f: (x: int) => void) { f(1) }",
            "fn g(): Result<int, string> { return .Ok(1) }; export fn run(): Result<int, string> { let n = 0; const f = (x: int) => { n += try g(); return .Ok(n) }; return f(1) }",
            "export fn run() { let f = (x: int) => x; print(f(1)) }",
            "fn use2(f: (x: int) => int) { print(f(1)) }; export fn run<T>(value: T) { use2((x: int) => x); _ = value }",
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
