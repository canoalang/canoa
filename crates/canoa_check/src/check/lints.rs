//! Lints that need only the types of one body (STR2, VAL9).
use super::*;

impl BodyCheck<'_, '_> {
    pub(super) fn check_lints(&mut self) {
        let mut found = Vec::new();
        for (call, expr) in self.body.exprs.iter() {
            let Expr::Call { callee, args, .. } = expr else {
                continue;
            };
            if let Expr::Member { receiver, name, .. } = self.body.exprs[*callee]
                && matches!(self.name(name), "at" | "slice")
                && matches!(
                    self.table.values[self.out.exprs[receiver]],
                    TypeData::String
                )
                && let Some(Arg::Value(index)) = args.first()
                && let Some(Res::Local(local)) = self.out.res[*index]
                && matches!(self.body.exprs[*index], Expr::Name(_))
                && self.index_loop(call, local)
            {
                let s = self.text(receiver);
                found.push(diag(
                    "text-index-loop",
                    self.spans.exprs[call],
                    format!("Every position is counted from the start of the text. Write `for (const c of {s})`, or keep `{s}.chars()` and index the list."),
                ));
            }
        }
        for (length, expr) in self.body.exprs.iter() {
            if let Expr::Member { receiver, name, .. } = *expr
                && self.name(name) == "length"
                && let Expr::Call { callee, .. } = self.body.exprs[receiver]
                && let Expr::Member {
                    receiver: source,
                    name,
                    optional: false,
                } = self.body.exprs[callee]
                && self.name(name) == "filter"
                && matches!(
                    self.table.values[self.out.exprs[source]],
                    TypeData::Array(_)
                )
            {
                let name = Span::new(
                    self.spans.exprs[callee].end - "filter".len() as u32,
                    self.spans.exprs[callee].end,
                );
                let suffix =
                    Span::new(self.spans.exprs[receiver].end, self.spans.exprs[length].end);
                let mut lint = diag(
                    "filter-length",
                    self.spans.exprs[length],
                    "This counts the elements: write `count` in place of `filter` and `.length`.",
                );
                lint.fixes.push(fix(
                    self.file,
                    "Write `count`",
                    true,
                    vec![(name, "count".into()), (suffix, String::new())],
                ));
                found.push(lint);
            }
        }
        for lint in found {
            self.diagnostics.push(lint);
        }
    }

    /// Whether `local` is the index of a loop around `call`, with no lambda between (CD-numtext-23).
    fn index_loop(&self, call: ExprId, local: LocalId) -> bool {
        let call = self.spans.exprs[call];
        let holds = |outer: Span, inner: Span| outer.start <= inner.start && inner.end <= outer.end;
        self.body.stmts.iter().any(|(_, statement)| {
            let (body, range) = match statement {
                Stmt::For {
                    pat, over, body, ..
                } if matches!(self.body.exprs[*over], Expr::Range { .. })
                    && matches!(self.body.pats[*pat], Pat::Bind(counter) if counter == local) =>
                {
                    (body, true)
                }
                Stmt::While { body, .. } => (body, false),
                _ => return false,
            };
            let (Some(first), Some(last)) = (body.first(), body.last()) else {
                return false;
            };
            let body = Span::new(self.spans.stmts[*first].start, self.spans.stmts[*last].end);
            holds(body, call)
                && !self.body.exprs.iter().any(|(id, expr)| {
                    matches!(expr, Expr::Lambda { .. })
                        && holds(body, self.spans.exprs[id])
                        && holds(self.spans.exprs[id], call)
                })
                && (range || self.steps_by_one(body, local))
        })
    }

    fn steps_by_one(&self, body: Span, local: LocalId) -> bool {
        let is_index = |place: ExprId| self.out.res[place] == Some(Res::Local(local));
        let mut steps = self
            .body
            .stmts
            .iter()
            .filter(|(id, _)| {
                let span = self.spans.stmts[*id];
                body.start <= span.start && span.end <= body.end
            })
            .filter_map(|(_, statement)| match *statement {
                Stmt::Step { place, .. } if is_index(place) => Some(true),
                Stmt::Assign { place, op, value } if is_index(place) => Some(
                    matches!(op, Some(BinOp::Add | BinOp::Sub))
                        && self.literal_int(value) == Some(1),
                ),
                _ => None,
            })
            .peekable();
        self.body.locals[local].kind == crate::LocalKind::Let
            && steps.peek().is_some()
            && steps.all(|step| step)
    }
}
