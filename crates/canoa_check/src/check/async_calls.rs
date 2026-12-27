//! `async` calls and `await` (types-and-checking, section 11.5; execution, section 7).
use super::*;

/// Where an `await` stands.
enum Place {
    Async,
    Default,
    Test,
    Other,
}

impl BodyCheck<'_, '_> {
    /// The lambda around a place; a node that is typed again stands in no lambda that is open.
    fn lambda_around(&self, place: Span) -> Option<ExprId> {
        if self.typing.replay.is_none() && !self.typing.again {
            return None;
        }
        let lambdas = &self.placed_lambdas;
        let after = lambdas.partition_point(|&(id, _)| self.spans.exprs[id].start <= place.start);
        std::iter::successors(after.checked_sub(1), |&index| lambdas[index].1)
            .map(|index| lambdas[index].0)
            .find(|&id| place.end <= self.spans.exprs[id].end)
    }

    fn await_place(&self, place: Span) -> Place {
        if let Some(lambda) = self.lambda.or_else(|| self.lambda_around(place)) {
            return match self.body.exprs[lambda] {
                Expr::Lambda { is_async: true, .. } => Place::Async,
                _ => Place::Other,
            };
        }
        match self.item.map(|item| &self.hir.items[item].kind) {
            Some(ItemKind::Fn { sig, body }) => {
                if !std::ptr::eq(self.body, &self.hir.bodies[*body]) {
                    Place::Default
                } else if sig.is_async {
                    Place::Async
                } else {
                    Place::Other
                }
            }
            Some(ItemKind::Record { .. }) => Place::Default,
            Some(ItemKind::Test { .. }) => Place::Test,
            _ => Place::Other,
        }
    }

    /// The fix of `ts-await-sync`: `async ` before the `fn` or the lambda that holds the `await`.
    fn async_fix(&self, place: Span) -> Option<canoa_base::Fix> {
        let at = match self.lambda.or_else(|| self.lambda_around(place)) {
            Some(lambda) => self.spans.exprs[lambda].start,
            None => {
                let item = self.item?;
                if !matches!(self.hir.items[item].kind, ItemKind::Fn { .. }) {
                    return None;
                }
                let span = self.hir.index.items[item];
                span.start + self.source(span).find("fn ")? as u32
            }
        };
        Some(fix(
            self.file,
            "Insert `async `",
            false,
            vec![(Span::new(at, at), "async ".into())],
        ))
    }

    pub(super) fn await_type(
        &mut self,
        id: ExprId,
        operand: ExprId,
        expected: Option<TypeId>,
    ) -> TypeId {
        let span = self.spans.exprs[id];
        match self.await_place(span) {
            Place::Async | Place::Test => {}
            Place::Default => self.error(
                "default-await",
                span,
                "A default value cannot wait: `await` stands in the body of an `async fn`.",
            ),
            Place::Other => {
                let mut diagnostic = diag(
                    "ts-await-sync",
                    span,
                    "`await` stands only in an `async fn`, an `async` lambda or a `test` block.",
                );
                diagnostic.fixes.extend(self.async_fix(span));
                self.diagnostics.push(diagnostic);
            }
        }
        self.waited.insert(operand, id);
        // The expected type belongs to the result of an async call; a `Task` holds it as its argument.
        let expected = expected.filter(|_| {
            matches!(self.body.exprs[operand], Expr::Call { callee, .. }
            if matches!(self.body.exprs[callee], Expr::Name(name)
                if self.user_function_for_value(self.name(name)).is_some_and(|def| {
                    matches!(self.sigs.defs[&def].kind, DefKind::Fn { is_async: true, .. })
                })))
        });
        let ty = self.expr(operand, expected);
        // A callback of the prelude leaves the result of its type open: the function that arrives gives it.
        let own = self.out.uncoerced[operand];
        if expected.is_some_and(|want| self.leaves_result_open(own, want)) {
            self.out.exprs[operand] = own;
            return own;
        }
        match &self.table.values[ty] {
            TypeData::Named(def, arguments)
                if self.sigs.prelude_task == Some(*def) && !self.is_async_call(operand) =>
            {
                // A `Task` with no argument has its error where the type is written.
                let result = arguments.first().copied();
                return result.unwrap_or_else(|| self.table.put(TypeData::Error));
            }
            TypeData::Error | TypeData::Foreign => return ty,
            _ if self.is_async_call(operand) => return ty,
            _ => {}
        }
        self.error(
            "await-operand",
            self.spans.exprs[operand],
            "`await` waits for an async call or a `Task`.",
        );
        self.table.put(TypeData::Error)
    }

    /// `spawn f(x)`: a `Task` of the result of the call (execution, section 7.3).
    pub(super) fn spawn_type(
        &mut self,
        id: ExprId,
        operand: ExprId,
        expected: Option<TypeId>,
    ) -> TypeId {
        if self.in_initializer_item() {
            self.initializer_spawns.insert(id);
        }
        self.waited.insert(operand, id);
        let expected = expected.and_then(|ty| match &self.table.values[ty] {
            TypeData::Named(def, arguments) if self.sigs.prelude_task == Some(*def) => {
                arguments.first().copied()
            }
            _ => None,
        });
        let ty = self.expr(operand, expected);
        if matches!(self.table.values[ty], TypeData::Error) {
            return ty;
        }
        if self.is_foreign(ty) {
            return self.needs_type(operand);
        }
        if !self.is_async_call(operand) {
            let name = match self.body.exprs[operand] {
                Expr::Call { callee, .. } => callee,
                _ => operand,
            };
            let message = format!(
                "`spawn` starts an async call; `{}` is not async.",
                self.source(self.spans.exprs[name])
            );
            self.error("spawn-operand", self.spans.exprs[operand], message);
            return self.table.put(TypeData::Error);
        }
        self.spawned = true;
        let task = self.sigs.prelude_task.expect("the prelude declares `Task`");
        self.table.put(TypeData::Named(task, Box::new([ty])))
    }

    /// The text of a top-level initializer, outside each lambda.
    /// In a top-level initializer, outside every lambda (typescript-forms, `ts-floating-call`).
    fn in_initializer(&self, place: Span) -> bool {
        self.lambda.is_none() && self.lambda_around(place).is_none() && self.in_initializer_item()
    }

    fn in_initializer_item(&self) -> bool {
        self.item.is_some_and(|item| {
            matches!(
                self.hir.items[item].kind,
                ItemKind::Const { .. } | ItemKind::Let { .. }
            )
        })
    }

    /// `spawn` in the text of a top-level initializer: outside the body of every lambda value in it, so
    /// also in the body of a direct lambda, which runs while the initializer runs (VAL8).
    pub(super) fn check_initializer_spawns(&mut self) {
        let mut spawns: Vec<_> = self.initializer_spawns.iter().copied().collect();
        spawns.sort_unstable_by_key(|id| self.spans.exprs[*id].start);
        for id in spawns {
            let span = self.spans.exprs[id];
            let in_value = self.body.exprs.iter().any(|(lambda, expr)| {
                let around = self.spans.exprs[lambda];
                matches!(expr, Expr::Lambda { .. })
                    && around.start <= span.start
                    && span.end <= around.end
                    && self.out.lambda_values.contains(&lambda)
            });
            if !in_value {
                self.error(
                    "initializer-spawn",
                    span,
                    "A top-level initializer cannot start a task. Start it in `main`.",
                );
            }
        }
    }

    fn is_async_call(&self, call: ExprId) -> bool {
        matches!(self.body.exprs[call], Expr::Call { callee, .. }
            if matches!(self.table.values[self.out.exprs[callee]], TypeData::Fn { is_async: true, .. }))
    }

    /// Marks the call before `.then`, `.catch` or `.finally`.
    pub(super) fn note_then(&mut self, callee: ExprId) {
        if let Expr::Member { receiver, name, .. } = self.body.exprs[callee]
            && matches!(self.name(name), "then" | "catch" | "finally")
        {
            self.chained.insert(receiver);
        }
    }

    /// An `async` call stands only under `await` and `spawn`. Gives the type of the callee, or the error type.
    pub(super) fn waited_call(&mut self, call: ExprId, callee: TypeId) -> TypeId {
        if !matches!(
            self.table.values[callee],
            TypeData::Fn { is_async: true, .. }
        ) || self.waited.contains_key(&call)
        {
            return callee;
        }
        let span = self.spans.exprs[call];
        if self.chained.contains(&call) {
            let message = format!(
                "Canoa has no `.then`. Wait for the result: `const r = await {}`.",
                self.source(span)
            );
            self.error("ts-then", span, message);
            return self.table.put(TypeData::Error);
        }
        let initializer = self.in_initializer(span);
        let mut message =
            "An async call needs `await`, or `spawn` to run it with no wait.".to_string();
        if initializer {
            message.push_str(
                " A top-level initializer cannot wait for a task or start one. Do it in `main`.",
            );
        }
        let mut diagnostic = diag("ts-floating-call", span, message);
        let at = Span::new(span.start, span.start);
        for (word, offered) in [
            (
                "await ",
                matches!(self.await_place(span), Place::Async | Place::Test),
            ),
            ("spawn ", !initializer),
        ] {
            if offered {
                diagnostic.fixes.push(fix(
                    self.file,
                    format!("Insert `{word}`"),
                    false,
                    vec![(at, word.into())],
                ));
            }
        }
        self.diagnostics.push(diagnostic);
        self.table.put(TypeData::Error)
    }

    /// `spawn f(x)` as a statement, when the task can fail.
    pub(super) fn dropped_task(&mut self, id: ExprId, ty: TypeId, arm: bool) {
        let Expr::Spawn(call) = self.body.exprs[id] else {
            return;
        };
        let TypeData::Named(_, arguments) = &self.table.values[ty] else {
            return;
        };
        if self.result_arguments(arguments[0]).is_none() {
            return;
        }
        let (words, discard) = self.discard(id, arm);
        let mut diagnostic = diag(
            "dropped-result",
            self.spans.exprs[id],
            format!(
                "The task of `{}` can fail, and nobody awaits it. Await the task, or drop it on purpose: `{words}`.",
                self.source(self.spans.exprs[call]),
            ),
        );
        diagnostic.fixes.push(discard);
        self.diagnostics.push(diagnostic);
    }

    fn is_shared(&self, root: Res) -> bool {
        match root {
            Res::Local(local) => self.out.shared.contains(&local),
            Res::Def(def) => matches!(self.sigs.defs[&def].kind, DefKind::Let(_)),
            _ => false,
        }
    }

    /// X4, forms 1 and 2: an `&` place of a call that a task runs or that can wait.
    pub(super) fn check_call_waits(&mut self, places: &[ExprId], callee: ExprId) {
        let Some((_, &outer)) = self.waited.iter().find(|(call, _)| {
            matches!(self.body.exprs[**call], Expr::Call { callee: found, .. } if found == callee)
        }) else {
            return;
        };
        let spawned = matches!(self.body.exprs[outer], Expr::Spawn(_));
        for &id in places {
            let Some(place) = self.loop_place(id) else {
                continue;
            };
            if spawned {
                let text = self.source(self.spans.exprs[id]).to_string();
                let text = text.trim_start_matches('&');
                self.wait_error(id, outer, format!("A task cannot hold `&{text}`."));
            } else if self.is_shared(place.root) {
                let name = self.place_name(&place);
                self.wait_error(id, outer, format!("`{name}` can change at an `await`."));
            }
        }
    }

    /// X4, form 3: `for (&x of shared)` with an `await` in its body.
    pub(super) fn check_loop_waits(&mut self, over: ExprId, body: &[StmtId]) {
        let Some(place) = self.loop_place(over) else {
            return;
        };
        if !self.is_shared(place.root) {
            return;
        }
        let wait = self
            .waited
            .values()
            .copied()
            .filter(|&wait| {
                let span = self.spans.exprs[wait];
                matches!(self.body.exprs[wait], Expr::Await(_))
                    && !self.in_lambda_of(body, span)
                    && body.iter().any(|&stmt| {
                        let whole = self.spans.stmts[stmt];
                        whole.start <= span.start && span.end <= whole.end
                    })
            })
            .min_by_key(|&wait| self.spans.exprs[wait].start);
        if let Some(wait) = wait {
            let name = self.place_name(&place);
            self.wait_error(over, wait, format!("`{name}` can change at an `await`."));
        }
    }

    /// Whether a lambda that stands in these statements holds the place.
    fn in_lambda_of(&self, body: &[StmtId], place: Span) -> bool {
        let within =
            |outer: Span, inner: Span| outer.start <= inner.start && inner.end <= outer.end;
        self.body.exprs.iter().any(|(id, expr)| {
            let span = self.spans.exprs[id];
            matches!(expr, Expr::Lambda { .. })
                && within(span, place)
                && body
                    .iter()
                    .any(|&stmt| within(self.spans.stmts[stmt], span))
        })
    }

    fn wait_error(&mut self, place: ExprId, wait: ExprId, message: String) {
        let mut diagnostic = diag("X4", self.spans.exprs[place], message);
        let text = match self.body.exprs[wait] {
            Expr::Spawn(_) => "the task starts here",
            _ => "the wait is here",
        };
        diagnostic
            .labels
            .push(label(self.file, self.spans.exprs[wait], text));
        diagnostic
            .notes
            .push("Pass the value and return the new value.".into());
        self.diagnostics.push(diagnostic);
    }

    /// A function where a function type of the other kind is expected (types 4.8, point 5).
    pub(super) fn async_mismatch(&mut self, id: ExprId, ty: TypeId, want: TypeId) -> bool {
        let target = match self.table.values[want] {
            TypeData::Optional(inner) => inner,
            _ => want,
        };
        let (
            TypeData::Fn { is_async, .. },
            TypeData::Fn {
                params,
                result,
                is_async: wanted,
            },
        ) = (&self.table.values[ty], &self.table.values[target])
        else {
            return false;
        };
        let wanted = *wanted;
        if *is_async == wanted {
            return false;
        }
        let span = self.spans.exprs[id];
        let text = |ty: TypeId| self.shown(ty);
        let params: Vec<_> = params.iter().map(|&param| text(param)).collect();
        let mut text = format!(
            "`{}({}) => {}`",
            if wanted { "async " } else { "" },
            params.join(", "),
            text(*result)
        );
        // The result of a callback can be known only from the function itself.
        if text.contains("{error}") {
            text = "The type here".into();
        }
        let mut diagnostic = diag(
            "async-mismatch",
            span,
            if wanted {
                format!("{text} is an `async` function type, and this function is not `async`.")
            } else {
                format!("{text} is not an `async` function type, and this function is `async`.")
            },
        );
        if matches!(self.body.exprs[id], Expr::Lambda { .. })
            && !self.body.adapters.contains_key(&id)
        {
            diagnostic.fixes.push(if wanted {
                fix(
                    self.file,
                    "Insert `async `",
                    false,
                    vec![(Span::new(span.start, span.start), "async ".into())],
                )
            } else {
                let rest = self.source(span)["async".len()..].trim_start().len() as u32;
                fix(
                    self.file,
                    "Remove `async`",
                    false,
                    vec![(Span::new(span.start, span.end - rest), "".into())],
                )
            });
        }
        self.diagnostics.push(diagnostic);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{checked, with_body_checker};
    use super::*;

    #[test]
    fn the_async_fix_stands_at_the_lambda_also_when_it_is_typed_again() {
        let source = "async fn load<T>(n: T): T { return n }
            fn one<T>(a: () => T): T { return a() }
            fn f(h: float?): float {
                const k = h
                if (k == null) { return 0.0 }
                const r = one(() => { const w = await load(k); return w })
                return 0.0
            }";
        let (_, _, typed) = checked(source);
        let places: Vec<_> = (typed.diagnostics.iter())
            .filter(|diagnostic| diagnostic.code == crate::diag::row("ts-await-sync").0)
            .map(|diagnostic| diagnostic.fixes[0].edits[0].span.start as usize)
            .collect();
        assert_eq!(places, [source.find("() => { const w").unwrap()]);
    }

    /// Four times the waits after a test take less than eight times as long.
    #[test]
    #[allow(clippy::disallowed_methods, clippy::disallowed_types)] // The test reads the clock.
    fn many_waits_that_are_typed_again_take_linear_time() {
        let time = |waits: usize| {
            let source = format!(
                "async fn load<T>(n: T): T {{ return n }}; fn show(n: float) {{}}; \
                 export async fn run(h: float?) {{ const k = h; if (k == null) {{ return }}; {} }}",
                "show(await load(k)); ".repeat(waits)
            );
            let start = std::time::Instant::now();
            let (_, _, typed) = checked(&source);
            assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
            start.elapsed()
        };
        let best = |waits| (0..3).map(|_| time(waits)).min().expect("three runs");
        let (short, long) = (best(1_000), best(4_000));
        assert!(long < short * 8, "{short:?} {long:?}");
    }

    #[test]
    fn the_lambda_around_a_place_is_the_innermost_one() {
        let source = "fn one<T>(a: () => T): T { return a() }
            export fn run(h: float) {
                one(() => one(() => h) + h + one(() => { const f = one; return f(() => h) }) + h)
                print(h)
                one(() => h)
                print(h)
            }";
        with_body_checker(source, |checker| {
            checker.typing.again = true;
            for (_, &place) in checker.spans.exprs.iter() {
                let innermost = (checker.body.exprs.iter())
                    .filter(|(_, expr)| matches!(expr, Expr::Lambda { .. }))
                    .map(|(id, _)| (id, checker.spans.exprs[id]))
                    .filter(|(_, span)| span.start <= place.start && place.end <= span.end)
                    .min_by_key(|(_, span)| span.end - span.start)
                    .map(|(id, _)| id);
                assert_eq!(checker.lambda_around(place), innermost, "{place:?}");
            }
        });
    }
}
