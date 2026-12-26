//! The variables that Kotlin knows to be `null` where the code unwraps them (`targets/kotlin.md`, section 7.7).

use canoa_ir::{
    Arg, ArmValue, BinOp, Block, Expr, ExprKind, LabelId, Lit, LocalId, Pattern, Place, Root, Step,
    Stmt, StmtKind, UnOp, walk,
};

/// The roots of the places that `body` unwraps after a test or an assignment proved that they are `null`.
///
/// It follows the smart casts of Kotlin and may name a root too many, which costs a cast that does nothing.
pub(super) fn known_null(body: &Block) -> Vec<Root> {
    let mut nulls = Nulls::default();
    nulls.block(body, Some(Vec::new()));
    nulls.found
}

/// The places that are `null` here; `None` where no execution comes.
type State<'a> = Option<Vec<Known<'a>>>;

#[derive(Clone, Copy)]
struct Known<'a> {
    root: Root,
    steps: &'a [Step],
}

impl<'a> Known<'a> {
    fn of(place: &'a Place) -> Self {
        Self {
            root: place.root,
            steps: &place.steps,
        }
    }

    fn local(local: LocalId) -> Self {
        Self {
            root: Root::Local(local),
            steps: &[],
        }
    }

    /// The place that `value` reads, when Kotlin follows the value of it.
    fn read(value: &'a Expr) -> Option<Self> {
        match &value.kind {
            ExprKind::Use { place, .. }
                if !place.steps.iter().any(|step| {
                    matches!(step, Step::Index { .. } | Step::Entry { .. } | Step::Cell)
                }) =>
            {
                Some(Self::of(place))
            }
            _ => None,
        }
    }

    fn starts(&self, other: &Self) -> bool {
        self.root == other.root
            && self.steps.len() <= other.steps.len()
            && (self.steps.iter().zip(other.steps)).all(|(a, b)| a.same_part(b))
    }

    fn same(&self, other: &Self) -> bool {
        self.steps.len() == other.steps.len() && self.starts(other)
    }
}

fn has(known: &[Known<'_>], place: &Known<'_>) -> bool {
    known.iter().any(|item| item.same(place))
}

fn both<'a>(a: Vec<Known<'a>>, b: &[Known<'a>]) -> Vec<Known<'a>> {
    a.into_iter().filter(|item| has(b, item)).collect()
}

fn join<'a>(a: State<'a>, b: State<'a>) -> State<'a> {
    match (a, b) {
        (Some(a), Some(b)) => Some(both(a, &b)),
        (a, b) => a.or(b),
    }
}

#[derive(Default)]
struct Nulls<'a> {
    found: Vec<Root>,
    /// Each constant local that has the value of a place.
    names: Vec<(LocalId, Known<'a>)>,
    /// Each constant local that has the result of a test.
    tests: Vec<(LocalId, &'a Expr)>,
    /// The states at the breaks; no label is the loop around the break.
    breaks: Vec<(Option<LabelId>, State<'a>)>,
}

impl<'a> Nulls<'a> {
    fn block(&mut self, block: &'a Block, state: State<'a>) -> State<'a> {
        block.stmts.iter().fold(state, |state, stmt| {
            // Code that no execution reaches keeps nothing.
            let mut known = state?;
            for value in walk::statement_values(stmt) {
                self.expr(value, &known);
            }
            self.stmt(stmt, &mut known).then_some(known)
        })
    }

    /// Whether the next statement can run.
    fn stmt(&mut self, stmt: &'a Stmt, known: &mut Vec<Known<'a>>) -> bool {
        let after = match &stmt.kind {
            StmtKind::Let {
                local,
                init: Some(value),
            } => {
                if let Some(place) = Known::read(value) {
                    self.names.push((*local, place));
                    if has(known, &place) {
                        known.push(Known::local(*local));
                    }
                } else if matches!(
                    value.kind,
                    ExprKind::Binary { .. }
                        | ExprKind::Unary { .. }
                        | ExprKind::And(..)
                        | ExprKind::Or(..)
                ) {
                    self.tests.push((*local, value));
                }
                return true;
            }
            StmtKind::Assign { place, value, .. } => {
                self.place(place, known);
                let place = Known::of(place);
                let null = matches!(value.kind, ExprKind::Lit(Lit::Null))
                    || Known::read(value).is_some_and(|value| has(known, &value));
                self.change(place, known);
                if null {
                    known.push(place);
                }
                return true;
            }
            StmtKind::Scope(body) => self.block(body, Some(known.clone())),
            StmtKind::Labeled { label, body } => {
                let start = self.breaks.len();
                let after = self.block(body, Some(known.clone()));
                self.broken(start, after, |to| to == Some(*label))
            }
            StmtKind::If { cond, then, els } => {
                let yes = self.when(cond, true, known);
                let no = self.when(cond, false, known);
                let yes = self.block(then, Some(yes));
                let no = self.block(els, Some(no));
                join(yes, no)
            }
            StmtKind::Match { subject, arms, .. } => {
                let mut after = None;
                for arm in arms {
                    let state = self.arm(subject, &arm.pattern, known);
                    if let Some(guard) = &arm.guard {
                        self.expr(guard, &state);
                    }
                    let end = self.block(&arm.body, Some(state));
                    after = join(after, end);
                }
                after
            }
            StmtKind::While { label, cond, body } => {
                self.changes(body, known);
                let start = self.breaks.len();
                let state = self.when(cond, true, known);
                self.block(body, Some(state));
                let after = (!matches!(cond.kind, ExprKind::Lit(Lit::Bool(true))))
                    .then(|| self.when(cond, false, known));
                self.broken(start, after, |to| to.is_none() || to == *label)
            }
            StmtKind::ForRange { label, body, .. } | StmtKind::ForEach { label, body, .. } => {
                self.changes(body, known);
                let start = self.breaks.len();
                self.block(body, Some(known.clone()));
                self.broken(start, Some(known.clone()), |to| {
                    to.is_none() || to == *label
                })
            }
            StmtKind::Break(label) => {
                self.breaks.push((*label, Some(known.clone())));
                None
            }
            StmtKind::Continue(_) | StmtKind::Return(_) | StmtKind::Unreachable => None,
            StmtKind::Let { init: None, .. }
            | StmtKind::Expr(_)
            | StmtKind::Drop(_)
            | StmtKind::NativeIf { .. } => return true,
        };
        match after {
            Some(after) => {
                *known = after;
                true
            }
            None => false,
        }
    }

    /// The state after a loop or a labeled block: `after`, and each break since `start` whose target is `own`.
    fn broken(
        &mut self,
        start: usize,
        after: State<'a>,
        own: impl Fn(Option<LabelId>) -> bool,
    ) -> State<'a> {
        let (own, outer) = (self.breaks.drain(start..)).partition::<Vec<_>, _>(|(to, _)| own(*to));
        self.breaks.extend(outer);
        own.into_iter()
            .fold(after, |after, (_, state)| join(after, state))
    }

    /// The state in an arm of a match on `subject`.
    fn arm(&self, subject: &'a Expr, pattern: &'a Pattern, known: &[Known<'a>]) -> Vec<Known<'a>> {
        let mut state = known.to_vec();
        if let Some(place) = Known::read(subject) {
            match pattern {
                Pattern::Null => self.add(place, &mut state),
                Pattern::Bind { local, .. } if has(known, &place) => {
                    state.push(Known::local(*local));
                }
                _ => {}
            }
        }
        state
    }

    /// Takes away what the new value of `place` changes.
    fn change(&mut self, place: Known<'a>, known: &mut Vec<Known<'a>>) {
        known.retain(|item| !place.starts(item));
        self.names.retain(|(local, value)| {
            !place.starts(value) && !(place.steps.is_empty() && place.root == Root::Local(*local))
        });
        if let Root::Local(changed) = place.root {
            self.tests.retain(|(local, _)| *local != changed);
        }
    }

    fn changes(&mut self, body: &'a Block, known: &mut Vec<Known<'a>>) {
        for stmt in &body.stmts {
            if let StmtKind::Assign { place, .. } = &stmt.kind {
                self.change(Known::of(place), known);
            }
            for block in walk::child_blocks(stmt) {
                self.changes(block, known);
            }
        }
    }

    /// Adds `place` and each name of the same value.
    fn add(&self, place: Known<'a>, known: &mut Vec<Known<'a>>) {
        if has(known, &place) {
            return;
        }
        known.push(place);
        for (local, value) in &self.names {
            if value.same(&place) {
                self.add(Known::local(*local), known);
            } else if Known::local(*local).same(&place) {
                self.add(*value, known);
            }
        }
    }

    /// The state after `cond` gave `truth`.
    fn when(&self, cond: &'a Expr, truth: bool, known: &[Known<'a>]) -> Vec<Known<'a>> {
        let mut state = known.to_vec();
        match &cond.kind {
            ExprKind::Binary { op, lhs, rhs, .. }
                if *op == if truth { BinOp::Eq } else { BinOp::Ne } =>
            {
                let null = |value: &Expr| matches!(value.kind, ExprKind::Lit(Lit::Null));
                let value = if null(rhs) {
                    lhs
                } else if null(lhs) {
                    rhs
                } else {
                    return state;
                };
                if let Some(place) = Known::read(value) {
                    self.add(place, &mut state);
                }
            }
            ExprKind::Unary {
                op: UnOp::Not,
                operand,
                ..
            } => return self.when(operand, !truth, known),
            ExprKind::And(lhs, rhs) | ExprKind::Or(lhs, rhs) => {
                let all = matches!(cond.kind, ExprKind::And(..));
                let second = self.when(lhs, all, known);
                let second = self.when(rhs, truth, &second);
                if all == truth {
                    return second;
                }
                return both(self.when(lhs, truth, known), &second);
            }
            ExprKind::Use { .. } => {
                if let Some(Known {
                    root: Root::Local(local),
                    steps: [],
                }) = Known::read(cond)
                    && let Some((_, test)) = self.tests.iter().find(|(test, _)| *test == local)
                {
                    return self.when(test, truth, known);
                }
            }
            _ => {}
        }
        state
    }

    fn find(&mut self, place: Known<'a>, known: &[Known<'a>]) {
        if has(known, &place) && !self.found.contains(&place.root) {
            self.found.push(place.root);
        }
    }

    fn place(&mut self, place: &'a Place, known: &[Known<'a>]) {
        for (index, step) in place.steps.iter().enumerate() {
            if matches!(step, Step::Unwrap { .. }) {
                let value = Known {
                    root: place.root,
                    steps: &place.steps[..index],
                };
                self.find(value, known);
            }
        }
    }

    fn expr(&mut self, value: &'a Expr, known: &[Known<'a>]) {
        match &value.kind {
            ExprKind::Use { place, .. } => self.place(place, known),
            ExprKind::Unwrap { operand, .. } => {
                if let Some(place) = Known::read(operand) {
                    self.find(place, known);
                }
            }
            ExprKind::Call(call) => {
                for arg in &call.args {
                    if let Arg::Mut(place, _) = arg {
                        self.place(place, known);
                    }
                }
            }
            ExprKind::And(lhs, rhs) | ExprKind::Or(lhs, rhs) => {
                self.expr(lhs, known);
                let all = matches!(value.kind, ExprKind::And(..));
                let state = self.when(lhs, all, known);
                return self.expr(rhs, &state);
            }
            ExprKind::Cond { cond, then, els } => {
                self.expr(cond, known);
                let yes = self.when(cond, true, known);
                self.expr(then, &yes);
                let no = self.when(cond, false, known);
                return self.expr(els, &no);
            }
            ExprKind::Coalesce(lhs, rhs) => {
                self.expr(lhs, known);
                let mut state = known.to_vec();
                if let Some(place) = Known::read(lhs) {
                    self.add(place, &mut state);
                }
                return self.expr(rhs, &state);
            }
            ExprKind::Match { subject, arms, .. } => {
                self.expr(subject, known);
                for arm in arms {
                    let state = self.arm(subject, &arm.pattern, known);
                    if let Some(guard) = &arm.guard {
                        self.expr(guard, &state);
                    }
                    match &arm.value {
                        ArmValue::Expr(value) => self.expr(value, &state),
                        ArmValue::Leave(body) => {
                            self.block(body, Some(state));
                        }
                    }
                }
                return;
            }
            _ => {}
        }
        for child in walk::children(value, true) {
            self.expr(child, known);
        }
    }
}
