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
    /// Bodies the lowering can lift: the pure set plus calls (their effects are unknown).
    fn lambda_body_supported(&self, body: ExprId) -> bool {
        self.lambda_body_forms(body, true)
    }

    fn lambda_body_pure(&self, body: ExprId) -> bool {
        self.lambda_body_forms(body, false)
    }

    fn lambda_body_forms(&self, body: ExprId, calls: bool) -> bool {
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
                Expr::Call { .. } if calls => {
                    pending.extend(narrow::expression_children(&self.body.exprs[expression]));
                }
                _ => return false,
            }
        }
        true
    }

    /// Immutable scalar-bound locals are captured by value as hidden parameters.
    fn capturable(&self, local: LocalId) -> bool {
        self.body.locals[local].kind == crate::LocalKind::Const
            && !self.local_lambdas.contains_key(&local)
    }

    /// A name that stands for a function value: a noncapturing local lambda, a local that
    /// already holds a function value, or a plain nongeneric top-level function.
    pub(super) fn function_value_name(&self, id: ExprId) -> bool {
        if !matches!(self.body.exprs[id], Expr::Name(_)) {
            return false;
        }
        match self.out.res[id] {
            Some(Res::Local(local)) => match self.local_lambdas.get(&local) {
                Some(&lambda) => self.noncapturing(lambda),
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
        let Expr::Lambda { params, .. } = &self.body.exprs[lambda] else {
            return false;
        };
        let Some(params) = self.lambda_parameters(params) else {
            return false;
        };
        let range = self.spans.exprs[lambda];
        self.body.exprs.iter().all(|(id, expr)| {
            let inside =
                range.start <= self.spans.exprs[id].start && self.spans.exprs[id].end <= range.end;
            !(inside
                && matches!(expr, Expr::Name(_))
                && matches!(self.out.res[id], Some(Res::Local(local)) if !params.contains(&local)))
        })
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
        let expected_params = expected_type.and_then(|ty| {
            let ty = match self.table.values[ty] {
                TypeData::Optional(inner) => inner,
                _ => ty,
            };
            match &self.table.values[ty] {
                TypeData::Fn { params, .. } => Some(params.to_vec()),
                _ => None,
            }
        });
        let bound = self.local_lambdas.values().any(|&id| id == expression);
        let unsupported = if is_async {
            Some("An async lambda")
        } else if !self.type_parameters().is_empty() {
            Some("A lambda in a generic function")
        } else if !bound
            && self.body.stmts.iter().any(|(_, statement)| {
                matches!(statement, Stmt::Bind { init, .. } if *init == expression)
            })
        {
            Some("A lambda in a mutable or typed binding")
        } else if !self.lambda_body_supported(body) {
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
        let parameter_locals = match self.lambda_parameters(params) {
            Some(locals) => locals,
            None if malformed => canoa_base::FxHashSet::default(),
            None => {
                self.diagnostics.push(crate::diag::unsupported(
                    self.spans.exprs[expression],
                    "A lambda parameter pattern",
                ));
                return self.table.put(TypeData::Error);
            }
        };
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
                if !self.lambda_scalar(ty) && !malformed {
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
            if !self.lambda_scalar(ty)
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
        let outer_result = self.result;
        let outer_written = self.written_result;
        if malformed {
            self.result = expected.unwrap_or_else(|| self.table.put(TypeData::Error));
            self.written_result = true;
        }
        let found = if malformed && matches!(self.body.exprs[body], Expr::Block(_)) {
            let found = self.expr(body, expected);
            if expected.is_none() && matches!(self.table.values[found], TypeData::Never) {
                self.table.put(TypeData::Error)
            } else {
                found
            }
        } else if matches!(self.body.exprs[body], Expr::Call { .. }) {
            // A call may return nothing: `(k: string) => print(k)` has the result `void`.
            self.expr(body, expected)
        } else {
            self.value(body, expected)
        };
        self.result = outer_result;
        self.written_result = outer_written;
        if !self.lambda_scalar(found)
            && !matches!(self.table.values[found], TypeData::Void)
            && !malformed
        {
            self.diagnostics.push(crate::diag::unsupported(
                self.spans.exprs[body],
                "This lambda result type",
            ));
        }
        self.scopes.pop();
        let mut pending = vec![body];
        while let Some(id) = pending.pop() {
            if !malformed
                && matches!(self.body.exprs[id], Expr::Name(_))
                && self.out.res[id].is_some()
                && !matches!(self.out.res[id], Some(Res::Local(local)) if parameter_locals.contains(&local) || self.capturable(local))
                && !matches!(self.out.res[id], Some(Res::Def(def)) if matches!(self.sigs.defs[&def].kind, DefKind::Fn { .. }))
            {
                self.diagnostics.push(crate::diag::unsupported(
                    self.spans.exprs[id],
                    "A lambda capture or global reference",
                ));
            }
            if !malformed
                && matches!(self.body.exprs[id], Expr::Name(_))
                && let Some(Res::Local(local)) = self.out.res[id]
                && !parameter_locals.contains(&local)
                && self.capturable(local)
                && !bound
            {
                self.diagnostics.push(crate::diag::unsupported(
                    self.spans.exprs[id],
                    "A lambda value that captures a variable",
                ));
            }
            if !malformed
                && matches!(self.body.exprs[id], Expr::Name(_))
                && let Some(Res::Local(local)) = self.out.res[id]
                && !parameter_locals.contains(&local)
                && self.capturable(local)
                && !self.lambda_scalar(self.out.locals[local])
            {
                self.diagnostics.push(crate::diag::unsupported(
                    self.spans.exprs[id],
                    "A non-scalar lambda capture",
                ));
            }
            pending.extend(narrow::expression_children(&self.body.exprs[id]));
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
            result: expected.unwrap_or(found),
            is_async: false,
        })
    }

    fn lambda_scalar(&self, ty: TypeId) -> bool {
        matches!(
            self.table.values[ty],
            TypeData::Error | TypeData::Bool | TypeData::Int | TypeData::Float | TypeData::String
        )
    }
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
            "export fn run(value: int) { const f = (x: int) => x + value; print(f(1)) }",
            "const value: int = 3; export fn run() { const f = (x: int) => x + value; print(f(1)) }",
            "export fn run() { let f = (x: int) => x; print(f(1)) }",
            "export fn run() { const f = (x: int) => { return x }; print(f(1)) }",
            "export fn run<T>(value: T) { const f = (x: int) => x; print(f(1)); _ = value }",
            "export fn run() { const f = (x: int[]) => x; _ = f }",
            "export fn run() { const f = (x: int?) => x; print(f(1)) }",
            "type R = { n: int }; export fn run() { const f = (x: R) => x; _ = f }",
            "export fn run() { const f = (x: int) => null; _ = f }",
            "export fn run() { const f = (x: int) => 'a'; _ = f }",
        ] {
            let (_, _, typed) = checked(source);
            assert!(
                typed.diagnostics.iter().any(|d| d.code.0 == 2699),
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
    fn mapped_lambda_body_errors_remain_local_and_valid_unsupported_lambdas_stay_gated() {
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
        for source in [
            "export fn main(){const f=(value:int)=>({field:value});_ = f(1)}",
            "export fn main(){const f=()=>{return 1};_ = f()}",
            "export fn main(){const f=()=>((value:int)=>{field:value})(1);_ = f()}",
        ] {
            let (_, typed) = checked_mapped(source);
            assert!(
                typed.diagnostics.iter().any(|d| d.code.0 == 2699),
                "{source}: {:?}",
                typed.diagnostics
            );
        }
    }
}
