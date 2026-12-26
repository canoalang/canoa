//! Canonical Result identity, scoped inference and synchronous propagation.
use super::*;
impl BodyCheck<'_, '_> {
    pub(super) fn result_arguments(&self, ty: TypeId) -> Option<(TypeId, TypeId)> {
        match &self.table.values[ty] {
            TypeData::Named(def, args)
                if self.sigs.prelude_result == Some(*def) && args.len() == 2 =>
            {
                Some((args[0], args[1]))
            }
            _ => None,
        }
    }
    pub(super) fn expect_result_error(&mut self, id: ExprId, error: TypeId) {
        self.expect_partial_result(id, PartialResult { error, group: id });
    }
    pub(super) fn expect_partial_result(&mut self, id: ExprId, partial: PartialResult) {
        let context = &mut self.typing.contexts[id.index()];
        if context.partial_result != Some(partial) {
            context.partial_result = Some(partial);
            if self.typing.seen[id.index()] {
                self.typing.enqueue(id.index());
            }
        }
    }
    pub(super) fn partial_result_type(&mut self, id: ExprId) -> Option<TypeId> {
        let partial = self.typing.contexts[id.index()].partial_result?;
        let def = self.sigs.prelude_result?;
        let record_context = matches!(&self.body.exprs[id], Expr::Call {args,..} if args.iter().any(|arg| self.typing.record_arguments[arg_expr(arg).index()]));
        let success = (if record_context {
            self.partial_success.get(&partial.group).copied()
        } else {
            None
        })
        .unwrap_or_else(|| self.table.put(TypeData::Error));
        Some(
            self.table.put(TypeData::Named(
                def,
                vec![
                    success,
                    self.partial_error
                        .get(&partial.group)
                        .copied()
                        .unwrap_or(partial.error),
                ]
                .into(),
            )),
        )
    }
    pub(super) fn observe_partial_result(&mut self, id: ExprId, ty: TypeId) {
        let Some(partial) = self.typing.contexts[id.index()].partial_result else {
            return;
        };
        let Some((success, error)) = self.result_arguments(ty) else {
            return;
        };
        if self.is_core_error(partial.error)
            && !self.is_core_error(error)
            && !matches!(self.table.values[error], TypeData::Error | TypeData::Never)
        {
            let previous = self.partial_error.get(&partial.group).copied();
            let next = previous.map_or(Some(error), |previous| self.table.join(previous, error));
            if let Some(next) = next
                && previous != Some(next)
            {
                self.partial_error.insert(partial.group, next);
                let slots: Vec<_> = self
                    .typing
                    .contexts
                    .iter()
                    .enumerate()
                    .filter_map(|(slot, context)| {
                        (context.partial_result == Some(partial) && self.typing.seen[slot])
                            .then_some(slot)
                    })
                    .collect();
                for slot in slots {
                    self.typing.enqueue(slot);
                }
            }
        }
        // A part without a type has its own diagnostic, and an expected `{error}` would remove it.
        if matches!(self.table.values[success], TypeData::Never) || self.holds_error(success) {
            return;
        }
        let previous = self.partial_success.get(&partial.group).copied();
        let next = previous.map_or(Some(success), |previous| self.table.join(previous, success));
        if let Some(next) = next
            && previous != Some(next)
        {
            self.partial_success.insert(partial.group, next);
            let slots: Vec<_> = self
                .typing
                .contexts
                .iter()
                .enumerate()
                .filter_map(|(slot, context)| {
                    (context.partial_result == Some(partial) && self.typing.seen[slot])
                        .then_some(slot)
                })
                .collect();
            for slot in slots {
                self.typing.enqueue(slot);
            }
        }
    }
    pub(super) fn try_result(&mut self, id: ExprId, operand: ExprId) -> TypeId {
        let enclosing = self
            .item
            .filter(|item| matches!(self.hir.items[*item].kind, ItemKind::Fn { .. }))
            .and_then(|_| self.result_arguments(self.result));
        let Some((_, expected_error)) = enclosing else {
            self.expr(operand, None);
            self.error(
                "try-outside-result",
                self.spans.exprs[id],
                "`try` returns the error from this function, so the function must return `Result`.",
            );
            return self.table.put(TypeData::Error);
        };
        if self.typing.replay.is_none() {
            // Each walk of a lambda argument finds the types of the operand again: the types of an earlier walk can
            // hold a parameter that had no type yet.
            self.partial_success.remove(&operand);
            self.partial_error.remove(&operand);
        }
        self.expect_result_error(operand, expected_error);
        let found = self.expr(operand, None);
        if self.is_foreign(found) {
            return self.needs_type(operand);
        }
        if matches!(self.table.values[found], TypeData::Optional(_)) {
            self.error(
                "try-on-optional",
                self.spans.exprs[id],
                "`try` unwraps a Result, not an optional. Use `?? return` to leave on `null`.",
            );
            return self.table.put(TypeData::Error);
        }
        let Some((success, error)) = self.result_arguments(found) else {
            if !matches!(self.table.values[found], TypeData::Error | TypeData::Never) {
                self.error(
                    "type-mismatch",
                    self.spans.exprs[operand],
                    "The operand of `try` must be a `Result`.",
                );
            }
            return self
                .table
                .put(if matches!(self.table.values[found], TypeData::Never) {
                    TypeData::Never
                } else {
                    TypeData::Error
                });
        };
        if error != expected_error
            && !matches!(self.table.values[error], TypeData::Error)
            && !matches!(self.table.values[expected_error], TypeData::Error)
        {
            // The operand before `.mapErr` of a fix, with parentheses by rule 1 of typescript-forms 2.6.
            let span = self.spans.exprs[operand];
            let text = self.source(span);
            let postfix = matches!(
                self.body.exprs[operand],
                Expr::Call { .. } | Expr::Name(_) | Expr::Member { .. } | Expr::Index { .. }
            ) || self.body.parenthesized.contains(&operand);
            let receiver = if postfix {
                text.to_owned()
            } else {
                format!("({text})")
            };
            if self.is_core_error(expected_error) && self.display_argument_problem(error).is_none()
            {
                // ERR1: a converting `try` needs a known error type (execution 6.1, check 6).
                if crate::closed_error_type_name(&self.table.signature(error), self.sigs).is_none()
                {
                    let error = self.table.text_in(error, self.sigs, self.type_parameters());
                    let mut diagnostic = diag(
                        "try-generic-error",
                        self.spans.exprs[id],
                        format!(
                            "`try` cannot convert `{error}` to `Error`: the type name of `{error}` is known only at run time. Make the `Error` before `try`: `{receiver}.mapErr((e) => Error(...))`."
                        ),
                    );
                    diagnostic.fixes.push(fix(
                        self.file,
                        "Make the `Error` before `try`",
                        false,
                        vec![(span, format!("{receiver}.mapErr((e) => Error(`${{e}}`))"))],
                    ));
                    self.diagnostics.push(diagnostic);
                }
                return success;
            }
            let mut diagnostic = diag(
                "try-error-type",
                self.spans.exprs[id],
                self.try_error_message(operand, error, expected_error),
            );
            diagnostic.fixes.push(fix(
                self.file,
                "Convert the error explicitly",
                false,
                vec![(span, format!("{receiver}.mapErr((e) => e)"))],
            ));
            self.diagnostics.push(diagnostic);
            return self.table.put(TypeData::Error);
        }
        success
    }
    /// The message of the row `ts-try-error`.
    fn try_error_message(&self, operand: ExprId, error: TypeId, expected: TypeId) -> String {
        let short = |span: Span, bare: &str| {
            let words: Vec<_> = self.source(span).split_whitespace().collect();
            let text = words.join(" ");
            if text.chars().count() > 40 {
                bare.to_owned()
            } else {
                text
            }
        };
        let whole = self.spans.exprs[operand];
        let function = match self.body.exprs[operand] {
            Expr::Call { callee, .. } => self.spans.exprs[callee],
            _ => whole,
        };
        crate::ts_rows::templates("ts-try-error")[0]
            .replace("<f>", &short(function, "f"))
            .replace("<E2>", &self.shown(error))
            .replace("<E>", &self.shown(expected))
            .replace("<call>", &short(whole, "call"))
    }
    /// The words and the fix that drop the value of a statement on purpose. An arm of a `match` needs a block for it.
    pub(super) fn discard(&self, id: ExprId, arm: bool) -> (String, canoa_base::Fix) {
        let whole = self.spans.whole(id);
        let at = |place, text: &str| (Span::new(place, place), text.to_owned());
        let text = self.source(whole);
        let (words, title, edits) = if arm {
            let words = format!("{{ _ = {text} }}");
            let edits = vec![at(whole.start, "{ _ = "), at(whole.end, " }")];
            (words, "Drop the result in a block", edits)
        } else {
            let edits = vec![at(whole.start, "_ = ")];
            (format!("_ = {text}"), "Insert `_ = `", edits)
        };
        (words, fix(self.file, title, false, edits))
    }
    pub(super) fn dropped_result(&mut self, id: ExprId, arm: bool) {
        let span = self.spans.exprs[id];
        let text = self.source(span);
        let mut diagnostic = diag(
            "dropped-result",
            span,
            "This call can fail and its result is dropped. Write `try`, handle it with `match`, or discard it explicitly with `_ =`.",
        );
        for (title, replacement) in [
            ("Propagate the error", format!("try {text}")),
            (
                "Handle both variants",
                format!("match ({text}) {{ .Ok(_) => {{}}, .Err(_) => {{}} }}"),
            ),
        ] {
            diagnostic
                .fixes
                .push(fix(self.file, title, false, vec![(span, replacement)]));
        }
        diagnostic.fixes.push(self.discard(id, arm).1);
        self.diagnostics.push(diagnostic);
    }
}

#[cfg(test)]
mod tests {
    use crate::check::tests::checked;
    #[test]
    fn real_result_and_same_error_try_preserve_success_and_infer_inline_variants() {
        let (hir, sigs, typed) = checked(
            r#"
            fn value(): Result<int, string> { return .Ok(7) }
            fn identity<T,E>(value: Result<T,E>): Result<T,E> { return value }
            fn load(): Result<string, string> {
                const number = try identity(value())
                const inline: int = try .Ok(3)
                if (number < 0) { try .Err("negative") }
                return .Ok(`${number + inline}`)
            }
            export fn main() { _ = load() }
        "#,
        );
        assert!(sigs.prelude_result.is_some());
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
    }
    #[test]
    fn scoped_error_inference_joins_success_without_changing_error_identity() {
        let (_, sigs, typed) = checked(
            r#"
            export fn first(flag:bool):Result<float,string> {
                const number = try (flag ? .Ok(1) : .Ok(2.5))
                return .Ok(number)
            }
            export fn last(flag:bool):Result<int,string> {
                const number = try (flag ? .Err("failed") : .Ok(2))
                return .Ok(number)
            }
            export fn arms(flag:bool):Result<int,string> {
                const number = try match(flag) { true => .Ok(1), false => .Err("failed") }
                return .Ok(number)
            }
        "#,
        );
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
    }
    #[test]
    fn propagation_has_an_error_exit_in_the_source_control_graph() {
        let (_, _, typed) = checked(
            "export fn forward(value:Result<int,string>):Result<int,string> { const result = try value; return .Ok(result) }",
        );
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        let body = typed.bodies.iter().next().unwrap().1;
        assert!(
            body.cfg
                .blocks
                .iter()
                .any(|(_, block)| block.succ.len() == 2)
        );
        let (_, _, typed) =
            checked("fn stop():Result<int,string> { try .Err(\"stop\"); print(1) }");
        assert!(
            typed.diagnostics.iter().any(|d| d.code.0 == 2613),
            "{:?}",
            typed.diagnostics
        );
    }
    #[test]
    fn void_success_constructors_patterns_and_statement_try_keep_the_unit_boundary() {
        let (hir, sigs, typed) = checked(
            r#"
            export fn unit():Result<void,string> { return .Ok() }
            export fn explicit():Result<void,string> { return Result.Ok<void,string>() }
            export fn forward(value:Result<void,string>):Result<int,string> { try value; return .Ok(1) }
            export fn inspect(value:Result<void,string>):int { return match(value) { .Ok => 1, .Err(_) => 2 } }
            export fn ignored(value:Result<void,string>):int { return match(value) { .Ok(_) => 1, .Err(_) => 2 } }
            export fn same(left:Result<void,string>,right:Result<void,string>):bool { assertEqual(left,right); return left==right }
        "#,
        );
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        for (_, body) in typed.bodies.iter() {
            for (expr, res) in body.res.iter() {
                if matches!(res,Some(super::Res::Variant(def,0)) if Some(*def)==sigs.prelude_result)
                    && let super::TypeData::Fn { params, result, .. } =
                        &typed.types[body.exprs[expr]]
                    && let super::TypeData::Named(_, args) = &typed.types[*result]
                    && matches!(typed.types[args[0]], super::TypeData::Void)
                {
                    assert!(params.is_empty());
                }
            }
        }
    }
    #[test]
    fn unit_success_cannot_be_used_as_a_value_or_an_ordinary_type_argument() {
        for body in [
            "const item = try value",
            "const item:int = try value",
            "print(try value)",
            "return try value",
            "_ = try value",
            "if(value is .Ok) { _ = value.value }",
            "match(value) { .Ok(item) => {}, .Err(_) => {} }",
            "assertEqual(try value,try value)",
        ] {
            let source = format!(
                "export fn invalid(value:Result<void,string>):Result<int,string> {{ {body}; return .Ok(1) }}"
            );
            let (_, _, typed) = checked(&source);
            assert!(
                typed.diagnostics.iter().any(|d| d.code.0 == 2120),
                "{body}: {:?}",
                typed.diagnostics
            );
        }
        for source in [
            "type Box<T>={value:T}; export fn invalid(value:Box<void>) {}",
            "export fn invalid(value:Result<int,void>) {}",
            "export fn invalid(value:Result<void[],string>) {}",
            "export fn invalid(value:Result<void?,string>) {}",
            "fn identity<T>(value:T):T{return value}; export fn invalid(value:Result<void,string>):Result<void,string>{return identity<void>(try value)}",
        ] {
            let (_, sigs, typed) = checked(source);
            assert!(
                sigs.errors.iter().any(|d| d.diagnostic.code.0 == 2120)
                    || typed.diagnostics.iter().any(|d| d.code.0 == 2120),
                "{source}: {:?} {:?}",
                sigs.errors,
                typed.diagnostics
            );
        }
    }
    #[test]
    fn try_errors_and_dropped_results_have_canonical_codes() {
        for (source, code) in [
            (
                "fn f(): Result<int,string> { return .Ok(1) }; export fn main() { _ = try f() }",
                2619,
            ),
            (
                "fn f(): Result<int,string> { return .Ok(1) }; const number = try f()",
                2619,
            ),
            (
                "fn f(): Result<int,string> { return .Ok(1) }; test \"outside\" { _ = try f() }",
                2619,
            ),
            (
                "fn f(value: Result<int,string>?): Result<int,string> { return .Ok(try value) }",
                2620,
            ),
            (
                "fn f(value: Result<int,int>): Result<int,float> { return .Ok(try value) }",
                2621,
            ),
            (
                "fn f(): Result<int,string> { return .Ok(1) }; export fn main() { f() }",
                2615,
            ),
            (
                "fn f(value: Result<Result<int,string>,string>): Result<int,string> { try value; return .Ok(1) }",
                2615,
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
    fn a_user_result_is_not_the_canonical_propagation_or_drop_type() {
        let (hir, sigs, typed) = checked(
            "enum Result<T,E> { Ok(value:T), Err(error:E) }; fn fake():Result<int,string> { return .Ok(1) }; export fn main() { fake() }",
        );
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        let (_, _, typed) = checked(
            "enum Result<T,E> { Ok(value:T), Err(error:E) }; fn fake(value:Result<int,string>):Result<int,string> { return .Ok(try value) }",
        );
        assert!(typed.diagnostics.iter().any(|d| d.code.0 == 2619));
    }
}
