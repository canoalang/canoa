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
        let success = (self.partial_context(partial.group, id))
            .unwrap_or_else(|| self.table.put(TypeData::Error));
        let error = (self.partial_types(partial.group).1).unwrap_or(partial.error);
        Some(
            self.table
                .put(TypeData::Named(def, vec![success, error].into())),
        )
    }
    /// Which of the values of a `try` operand decide the type: first those without a record literal, then a literal inside
    /// a call or a `try`, whose own type comes from there, and then a literal that the value holds itself. In each of
    /// these the variants of `Result` come after a named function.
    fn partial_rank(&self, id: ExprId) -> u8 {
        let open = u8::from(self.joins_context(id));
        let Expr::Call { args, .. } = &self.body.exprs[id] else {
            return open;
        };
        let literal = |arg: &Arg| self.typing.record_arguments[arg_expr(arg).index()];
        if !args.iter().any(literal) {
            return open;
        }
        let mut pending: Vec<_> = args.iter().map(arg_expr).collect();
        let mut direct = false;
        while let Some(id) = pending.pop() {
            direct |= matches!(self.body.exprs[id], Expr::Record(_));
            pending.extend(self.choices(id));
        }
        2 + 2 * u8::from(direct) + open
    }
    /// The success type that a value takes from the other values, because its own type does not convert to their join: a variant
    /// from the named functions, and a value with a record literal from the values of a lower rank, or from all when it has
    /// no type of its own, as `{ xs: [] }`. Two literals of one rank keep their types, so their order decides nothing.
    fn partial_context(&mut self, group: ExprId, id: ExprId) -> Option<TypeId> {
        let rank = self.partial_rank(id);
        if rank == 0 {
            return None;
        }
        let partials = self.partials.get(&group)?;
        let place = partials.place(rank, id).ok()?;
        let alone = partials.values[place].alone;
        let found = partials.below[usize::from(rank)];
        let all = partials.types.0;
        match alone {
            Some(alone) => {
                // The join of `int?` and `float?` is a `float?`, and an `int?` does not convert to it (section 5.1).
                return found.filter(|&found| {
                    (self.table.join(alone, found)).is_none_or(|ty| !self.table.fits(alone, ty))
                });
            }
            None if rank == 1 => return None,
            None => {}
        }
        let found = found.or(all)?;
        let record = self.part(found, |this, ty| match &this.table.values[ty] {
            TypeData::Shape(_) => true,
            TypeData::Named(def, _) => {
                matches!(this.sigs.defs[def].kind, DefKind::Record { .. })
            }
            _ => false,
        });
        record.map(|_| found)
    }
    /// The success type and the error type of the values of a `try` operand.
    pub(super) fn partial_types(&self, group: ExprId) -> (Option<TypeId>, Option<TypeId>) {
        (self.partials.get(&group)).map_or((None, None), |found| found.types)
    }
    /// Joins the types of the values again.
    fn join_partials(&mut self, group: ExprId) {
        let Some(found) = self.partials.get_mut(&group) else {
            return;
        };
        let table = &mut self.table;
        let mut join = |joined: &mut Option<TypeId>, next: Option<TypeId>| match (*joined, next) {
            (None, _) => *joined = next,
            // Most values of a long `match` have one type.
            (Some(before), Some(next)) if before != next => {
                *joined = table.join(before, next).or(*joined);
            }
            _ => {}
        };
        let mut types = (None, None);
        let mut below = [None; 6];
        let mut rank = 0;
        for part in &found.values {
            while rank < part.rank {
                rank += 1;
                below[usize::from(rank)] = types.0;
            }
            join(&mut types.0, part.success);
            join(&mut types.1, part.error);
        }
        // A value of a higher rank than all the values here has not been typed yet.
        for rank in rank + 1..6 {
            below[usize::from(rank)] = types.0;
        }
        (found.types, found.below) = (types, below);
    }
    /// Keeps the types that a value of a `try` operand has of its own. The values of the operand get their join.
    pub(super) fn observe_partial_result(&mut self, id: ExprId, ty: TypeId) {
        let own = self.partial_own.remove(&id);
        let Some(partial) = self.typing.contexts[id.index()].partial_result else {
            return;
        };
        // The values of a choice speak for themselves.
        if !self.choices(id).is_empty() {
            return;
        }
        let (mut success, mut error) = match (self.result_arguments(ty), own) {
            (None, _) => (None, None),
            (Some((success, error)), None) => (Some(success), Some(error)),
            (Some(_), Some(own)) => own,
        };
        error = error.filter(|&error| {
            self.is_core_error(partial.error)
                && !self.is_core_error(error)
                && !matches!(self.table.values[error], TypeData::Error | TypeData::Never)
        });
        // A part without a type has its own diagnostic, and an expected `{error}` would remove it. A record that takes the
        // type of the other values has none of its own.
        success = success.filter(|&success| {
            !matches!(self.table.values[success], TypeData::Never) && !self.holds_error(success)
        });
        let group = partial.group;
        let taken = self.partial_context(group, id);
        let rank = self.partial_rank(id);
        let partials = self.partials.entry(group).or_default();
        let place = partials.place(rank, id);
        let values = &mut partials.values;
        let alone = match place {
            Ok(index) if taken.is_some() => values[index].alone,
            _ => success,
        };
        let part = PartialPart {
            rank,
            value: id,
            success: success.filter(|_| taken.is_none()),
            alone,
            error,
        };
        let (Ok(index) | Err(index)) = place;
        match place {
            Ok(index) if values[index] == part => return,
            Ok(index) => values[index] = part,
            Err(index) => values.insert(index, part),
        }
        let before = (partials.types, partials.below);
        self.join_partials(group);
        // Its own type does not join with the one of the other values, or an earlier walk already found one that it takes.
        let context = self.partial_context(group, id);
        if context != taken {
            // Its place in the order, also in its first walk: else it waits behind the `match`, which each arm types again.
            self.typing.finish(id.index());
            self.typing.enqueue(id.index());
        }
        if context.is_some()
            && let Some(found) = self.partials.get_mut(&group)
            && found.values[index].success.take().is_some()
        {
            self.join_partials(group);
        }
        let Some(found) = self.partials.get(&group) else {
            unreachable!("the group has a value")
        };
        // The types of the lower ranks can change where the join of all values does not.
        if (found.types, found.below) != before {
            for part in &found.values {
                // Its own walk is not at its end yet, and it read the join from before.
                if part.value == id || self.typing.seen[part.value.index()] {
                    self.typing.enqueue(part.value.index());
                }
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
        if self.typing.replay.is_none() && !self.typing.again {
            // Each walk of a lambda argument finds the types of the operand again: the types of an earlier walk can
            // hold a parameter that had no type yet.
            self.partials.remove(&operand);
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
    /// An arm with a record that has no type of its own is typed again before the `match`, not after it.
    #[test]
    fn a_match_below_a_try_is_not_typed_again_for_each_arm() {
        let arms: String = (1..200)
            .map(|arm| format!("{arm} => .Ok({{ w: [] }}), "))
            .collect();
        let source = format!(
            "export fn f(n: int): Result<int, string> {{ const z = try match (n) {{ 0 => .Ok({{ w: [1] }}), {arms}_ => .Ok({{ w: [] }}) }}; return .Ok(z.w.length) }}"
        );
        crate::check::tests::with_body_checker(&source, |checker| {
            let most = checker.typing.visits.iter().max();
            assert!(most <= Some(&3), "{most:?} visits of one node");
        });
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
