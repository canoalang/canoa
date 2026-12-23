//! Explicit overlapping uses during an in-place array loop (VAL6, X3).
use super::*;

#[derive(PartialEq, Eq)]
pub(super) enum Step {
    Field(u32),
    Payload(u32, u32),
    Index,
}
/// The `&` places of one call or one loop, checked when the shared variables are known.
pub(super) enum Accesses {
    Call {
        places: Vec<ExprId>,
        args: Vec<ExprId>,
        callee: ExprId,
    },
    Loop {
        over: ExprId,
        pat: PatId,
        body: Vec<StmtId>,
    },
}
pub(super) struct LoopPlace {
    pub(super) root: Res,
    steps: Vec<Step>,
}
impl LoopPlace {
    fn push(&mut self, step: Step) {
        // Collection indices overlap regardless of the index or later fields.
        if !self.steps.contains(&Step::Index) {
            self.steps.push(step);
        }
    }
    fn overlaps(&self, other: &Self) -> bool {
        self.root == other.root
            && (self.steps.starts_with(&other.steps) || other.steps.starts_with(&self.steps))
    }
}
impl BodyCheck<'_, '_> {
    pub(super) fn loop_place(&self, id: ExprId) -> Option<LoopPlace> {
        match self.body.exprs[id] {
            Expr::Name(_) => match self.out.res[id]? {
                root @ (Res::Local(_) | Res::Def(_)) => Some(LoopPlace {
                    root,
                    steps: Vec::new(),
                }),
                _ => None,
            },
            Expr::Member { receiver, .. } => {
                if let Some(root @ Res::Def(def)) = self.out.res[id]
                    && matches!(
                        self.sigs.defs[&def].kind,
                        DefKind::Const(_) | DefKind::Let(_)
                    )
                {
                    return Some(LoopPlace {
                        root,
                        steps: Vec::new(),
                    });
                }
                let mut place = self.loop_place(receiver)?;
                match self.out.res[id] {
                    Some(Res::Field(_, index) | Res::ShapeField(index)) => {
                        place.push(Step::Field(index))
                    }
                    Some(Res::Payload(_, variant, field)) => {
                        place.push(Step::Payload(variant, field))
                    }
                    _ => {}
                }
                Some(place)
            }
            Expr::Index {
                receiver, index, ..
            } => {
                let mut place = self.loop_place(receiver)?;
                if matches!(
                    self.table.values[self.out.exprs[receiver]],
                    TypeData::Tuple(_)
                ) {
                    let Expr::Lit(crate::Lit::Int(ref value)) = self.body.exprs[index] else {
                        return None;
                    };
                    place.push(Step::Field(value.replace('_', "").parse().ok()?));
                } else {
                    place.push(Step::Index);
                }
                Some(place)
            }
            Expr::Force(value) => self.loop_place(value),
            // An entry of a map (values-and-ownership 4.1).
            Expr::Call { callee, .. }
                if matches!(self.out.res[callee], Some(Res::Def(def))
                    if matches!(&self.sigs.defs[&def].kind, DefKind::Fn { intrinsic: Some(key), .. } if key.as_ref() == "map.get")) =>
            {
                let Expr::Member { receiver, .. } = self.body.exprs[callee] else {
                    return None;
                };
                let mut place = self.loop_place(receiver)?;
                place.push(Step::Index);
                Some(place)
            }
            _ => None,
        }
    }
    fn check_loop_uses(&mut self, over: ExprId, pat: PatId, body: &[StmtId]) {
        let Some(place) = self.loop_place(over) else {
            return;
        };
        let name = self.place_name(&place);
        let variable = match self.body.pats[pat] {
            Pat::Bind(local) => self.name(self.body.locals[local].name).to_string(),
            _ => return,
        };
        for id in self.overlapping_uses(&place, body.to_vec(), Vec::new()) {
            let mut diagnostic = diag(
                "X3",
                self.spans.exprs[id],
                format!("`{name}` is in use by this loop."),
            );
            diagnostic.labels.push(label(
                self.file,
                self.spans.exprs[over],
                format!("the loop changes `{name}` here"),
            ));
            diagnostic.notes.push(format!(
                "Use `{variable}`, or loop over `0..<{name}.length`."
            ));
            self.diagnostics.push(diagnostic);
        }
    }

    /// The expressions of some code that use a place which overlaps `place`.
    fn overlapping_uses(
        &self,
        place: &LoopPlace,
        mut statements: Vec<StmtId>,
        mut expressions: Vec<ExprId>,
    ) -> Vec<ExprId> {
        let mut found = Vec::new();
        while !statements.is_empty() || !expressions.is_empty() {
            while let Some(id) = statements.pop() {
                match &self.body.stmts[id] {
                    Stmt::Bind { init, .. } | Stmt::Expr(init) | Stmt::Drop(init) => {
                        expressions.push(*init)
                    }
                    Stmt::Assign { place, value, .. } => expressions.extend([*place, *value]),
                    Stmt::Step { place, .. } => expressions.push(*place),
                    Stmt::If {
                        cond,
                        then,
                        otherwise,
                    } => {
                        expressions.push(*cond);
                        statements.extend(then);
                        statements.extend(otherwise.iter().flatten());
                    }
                    Stmt::While { cond, body, .. } => {
                        expressions.push(*cond);
                        statements.extend(body);
                    }
                    Stmt::For { over, body, .. } => {
                        expressions.push(*over);
                        statements.extend(body);
                    }
                    Stmt::CfgIf {
                        then, otherwise, ..
                    } => {
                        statements.extend(then);
                        statements.extend(otherwise);
                    }
                }
            }
            if let Some(id) = expressions.pop() {
                if let Some(used) = self.loop_place(id) {
                    if self.overlap(place, &used) {
                        found.push(id);
                    }
                    // Receiver prefixes are not independent uses: box.other may
                    // be disjoint from box.items. Index operands still are uses.
                    let mut receiver = id;
                    loop {
                        match self.body.exprs[receiver] {
                            Expr::Index {
                                receiver: base,
                                index,
                                ..
                            } => {
                                expressions.push(index);
                                receiver = base;
                            }
                            Expr::Member { receiver: base, .. } | Expr::Force(base) => {
                                receiver = base
                            }
                            _ => break,
                        }
                    }
                } else if let Expr::Block(ref body) = self.body.exprs[id] {
                    statements.extend(body);
                } else {
                    expressions.extend(narrow::expression_children(&self.body.exprs[id]));
                }
            }
        }
        found
    }

    /// `overlap` of values-and-ownership 4.3: a shared variable overlaps itself at every part.
    fn overlap(&self, a: &LoopPlace, b: &LoopPlace) -> bool {
        a.overlaps(b)
            || a.root == b.root
                && match a.root {
                    Res::Def(def) => matches!(self.sigs.defs[&def].kind, DefKind::Let(_)),
                    Res::Local(local) => self.out.shared.contains(&local),
                    _ => false,
                }
    }

    /// The error of an argument with `&` or `...` where the parameter takes one value.
    pub(super) fn argument_form(&mut self, argument: &Arg) {
        let (code, message) = if matches!(argument, Arg::Mut(_)) {
            ("amp-not-expected", "This argument is a value, without `&`.")
        } else {
            (
                "spread-argument",
                "This parameter takes one value, without a spread.",
            )
        };
        self.error(code, self.spans.exprs[arg_expr(argument)], message);
    }

    /// The argument of an `&` parameter: a place of exactly the type of the parameter (types 6.4, 7.3).
    pub(super) fn mut_argument(&mut self, argument: &Arg, parameter: &str, want: TypeId) {
        let value = arg_expr(argument);
        let span = self.spans.exprs[value];
        let got = self.typed(value, None);
        if !matches!(argument, Arg::Mut(_)) {
            let mut root = value;
            while let Expr::Member { receiver, .. } | Expr::Index { receiver, .. } =
                self.body.exprs[root]
            {
                root = receiver;
            }
            let root_changes = match self.out.res[root] {
                Some(Res::Local(local)) => matches!(
                    self.body.locals[local].kind,
                    crate::LocalKind::Let
                        | crate::LocalKind::Param(crate::Written::Mut)
                        | crate::LocalKind::LoopVar { in_place: true }
                ),
                Some(Res::Def(def)) => matches!(self.sigs.defs[&def].kind, DefKind::Let(_)),
                _ => false,
            };
            let mut diagnostic = diag(
                "amp-missing",
                span,
                format!(
                    "`{parameter}` is an `&` parameter. Write `&{}`.",
                    self.source(span)
                ),
            );
            diagnostic.fixes.push(fix(
                self.file,
                "Write `&`",
                root_changes,
                vec![(Span::new(span.start, span.start), "&".into())],
            ));
            self.diagnostics.push(diagnostic);
            // With the `&`, the call changes the variable.
            if let Some(Res::Local(local)) = self.out.res[root] {
                self.changed[local.index()] = true;
            }
            return;
        }
        // A test of the place does not change the type that the variable has.
        if got != want && self.out.narrowed[value] && self.table.optional(got) == want {
            self.out.exprs[value] = want;
            self.out.uncoerced[value] = want;
        } else if got != want
            && !matches!(self.table.values[got], TypeData::Error)
            && !matches!(self.table.values[want], TypeData::Error)
        {
            let (got, want) = (self.shown(got), self.shown(want));
            self.error(
                "type-mismatch",
                span,
                format!(
                    "`{parameter}` has the type `{want}`, and this place has the type `{got}`."
                ),
            );
            return;
        }
        self.write_place(value, true);
    }

    /// Keeps the `&` places of a call for the checks that need the shared variables.
    pub(super) fn call_accesses(
        &mut self,
        callee: ExprId,
        args: &[Arg],
        params: &[crate::ParamTy],
        changes_receiver: bool,
    ) {
        let receiver = match self.body.exprs[callee] {
            Expr::Member { receiver, .. } if changes_receiver => Some(receiver),
            _ => None,
        };
        let places: Vec<_> = receiver
            .into_iter()
            .chain(
                args.iter()
                    .zip(params)
                    .filter_map(|(arg, param)| match arg {
                        Arg::Mut(value) if param.written == crate::Written::Mut => Some(*value),
                        _ => None,
                    }),
            )
            .collect();
        if !places.is_empty() {
            self.accesses.push(Accesses::Call {
                places,
                args: args.iter().map(arg_expr).collect(),
                callee,
            });
        }
    }

    pub(super) fn check_accesses(&mut self) {
        for accesses in std::mem::take(&mut self.accesses) {
            match accesses {
                Accesses::Loop { over, pat, body } => {
                    self.check_loop_waits(over, &body);
                    self.check_loop_uses(over, pat, &body);
                }
                Accesses::Call {
                    places,
                    args,
                    callee,
                } => {
                    self.check_call_waits(&places, callee);
                    self.check_call_uses(places, &args);
                }
            }
        }
    }

    /// X1 and X2: the `&` places of one call are apart, and no lambda of the call uses one.
    fn check_call_uses(&mut self, places: Vec<ExprId>, args: &[ExprId]) {
        let mut accesses: Vec<(ExprId, LoopPlace)> = Vec::new();
        for id in places {
            let Some(place) = self.loop_place(id) else {
                continue;
            };
            if let Some((first, other)) = accesses
                .iter()
                .find(|(_, other)| self.overlap(other, &place))
            {
                let name = self.place_name(&place);
                let mut diagnostic = diag(
                    "X1",
                    self.spans.exprs[id],
                    format!("`{name}` is passed with `&` twice in one call."),
                );
                diagnostic.labels.push(label(
                    self.file,
                    self.spans.exprs[*first],
                    format!("first `&` access to `{name}`"),
                ));
                if place.steps.contains(&Step::Index) && other.steps.contains(&Step::Index) {
                    diagnostic.notes.push(format!("Two elements of `{name}` count as one place; the check does not compare indexes."));
                }
                diagnostic
                    .notes
                    .push("Split the call into two statements.".into());
                self.diagnostics.push(diagnostic);
            }
            accesses.push((id, place));
        }
        if accesses.is_empty() {
            return;
        }
        for &lambda in args {
            let Expr::Lambda { body, .. } = self.body.exprs[lambda] else {
                continue;
            };
            for (access, place) in &accesses {
                for id in self.overlapping_uses(place, Vec::new(), vec![body]) {
                    let name = self.place_name(place);
                    let mut diagnostic = diag(
                        "X2",
                        self.spans.exprs[id],
                        format!("This lambda uses `{name}` while `{name}` is passed with `&`."),
                    );
                    diagnostic.labels.push(label(
                        self.file,
                        self.spans.exprs[*access],
                        format!("`{name}` is passed with `&` here"),
                    ));
                    diagnostic
                        .notes
                        .push("Read it into a `const` before the call.".into());
                    self.diagnostics.push(diagnostic);
                }
            }
        }
    }

    pub(super) fn place_name(&self, place: &LoopPlace) -> String {
        match place.root {
            Res::Local(local) => self.name(self.body.locals[local].name).to_string(),
            Res::Def(def) => self.sigs.defs[&def].name.to_string(),
            _ => unreachable!("the root of a place"),
        }
    }
}
