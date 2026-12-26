//! The variables that Kotlin knows to be `null` where the code unwraps them (`targets/kotlin.md`, section 7.7).

use canoa_base::FxHashMap;
use canoa_ir::{
    Arg, ArmValue, BinOp, Block, Expr, ExprKind, LabelId, Lit, LocalId, Pattern, Place, Root, Step,
    Stmt, StmtKind, UnOp, walk,
};

/// The roots of the places that `body` unwraps after a test or an assignment proved that they are `null`.
///
/// It follows the smart casts of Kotlin and may name a root too many, which costs a cast that does nothing.
pub(super) fn known_null(body: &Block) -> Vec<Root> {
    let mut nulls = Nulls::default();
    nulls.block(body, Some(Set::default()));
    nulls.found
}

/// A set of places, by their numbers in `Nulls::places`.
#[derive(Clone, Default)]
struct Set(Vec<u64>);

impl Set {
    fn has(&self, id: usize) -> bool {
        (self.0.get(id / 64)).is_some_and(|word| word & (1 << (id % 64)) != 0)
    }

    /// Whether `id` is new in the set.
    fn insert(&mut self, id: usize) -> bool {
        let new = !self.has(id);
        if self.0.len() <= id / 64 {
            self.0.resize(id / 64 + 1, 0);
        }
        self.0[id / 64] |= 1 << (id % 64);
        new
    }

    fn remove(&mut self, id: usize) {
        if let Some(word) = self.0.get_mut(id / 64) {
            *word &= !(1 << (id % 64));
        }
    }

    fn all(&self) -> impl Iterator<Item = usize> {
        (self.0.iter().enumerate()).flat_map(|(index, &word)| {
            let rest = std::iter::successors(Some(word), |word| Some(word & word.wrapping_sub(1)));
            (rest.take_while(|word| *word != 0))
                .map(move |word| index * 64 + word.trailing_zeros() as usize)
        })
    }

    fn with(mut self, other: &Self) -> Self {
        if self.0.len() < other.0.len() {
            self.0.resize(other.0.len(), 0);
        }
        self.0.iter_mut().zip(&other.0).for_each(|(a, b)| *a |= b);
        self
    }

    fn both(mut self, other: &Self) -> Self {
        self.0.truncate(other.0.len());
        self.0.iter_mut().zip(&other.0).for_each(|(a, b)| *a &= b);
        self
    }
}

/// The places that are `null` here; `None` where no execution comes.
type State = Option<Set>;

/// The places that a test proves `null`.
#[derive(Clone, Default)]
struct Facts {
    yes: Set,
    no: Set,
}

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
}

fn join(a: State, b: State) -> State {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.both(&b)),
        (a, b) => a.or(b),
    }
}

#[derive(Default)]
struct Nulls<'a> {
    found: Vec<Root>,
    places: Vec<Known<'a>>,
    /// The numbers of the places of each root.
    of_root: FxHashMap<Root, Vec<usize>>,
    /// For each place, the places that hold the same value: a local, and the place that its `Let` read.
    links: Vec<Vec<usize>>,
    /// What each local with the result of a test proves.
    tests: FxHashMap<LocalId, Facts>,
    /// The states at the breaks; no label is the loop around the break.
    breaks: Vec<(Option<LabelId>, State)>,
}

impl<'a> Nulls<'a> {
    fn block(&mut self, block: &'a Block, state: State) -> State {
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
    fn stmt(&mut self, stmt: &'a Stmt, known: &mut Set) -> bool {
        let after = match &stmt.kind {
            StmtKind::Let {
                local,
                init: Some(value),
            } => {
                if let Some(place) = Known::read(value) {
                    let (place, local) = (self.id(place), self.id(Known::local(*local)));
                    self.links[place].push(local);
                    self.links[local].push(place);
                    if known.has(place) {
                        known.insert(local);
                    }
                } else if matches!(
                    value.kind,
                    ExprKind::Binary { .. }
                        | ExprKind::Unary { .. }
                        | ExprKind::And(..)
                        | ExprKind::Or(..)
                ) {
                    let facts = self.facts(value);
                    self.tests.insert(*local, facts);
                }
                return true;
            }
            StmtKind::Assign { place, value, .. } => {
                self.place(place, known);
                let place = Known::of(place);
                let null = matches!(value.kind, ExprKind::Lit(Lit::Null))
                    || Known::read(value).is_some_and(|value| known.has(self.id(value)));
                self.change(place, known);
                if null {
                    known.insert(self.id(place));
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
        after: State,
        own: impl Fn(Option<LabelId>) -> bool,
    ) -> State {
        let (own, outer) = (self.breaks.drain(start..)).partition::<Vec<_>, _>(|(to, _)| own(*to));
        self.breaks.extend(outer);
        own.into_iter()
            .fold(after, |after, (_, state)| join(after, state))
    }

    /// The state in an arm of a match on `subject`.
    fn arm(&mut self, subject: &'a Expr, pattern: &'a Pattern, known: &Set) -> Set {
        let mut state = known.clone();
        if let Some(place) = Known::read(subject) {
            let place = self.id(place);
            match pattern {
                Pattern::Null => self.add(place, &mut state),
                Pattern::Bind { local, .. } if known.has(place) => {
                    state.insert(self.id(Known::local(*local)));
                }
                _ => {}
            }
        }
        state
    }

    /// Takes away what the new value of `place` changes.
    fn change(&mut self, place: Known<'a>, known: &mut Set) {
        for &id in self.of_root.get(&place.root).into_iter().flatten() {
            if place.starts(&self.places[id]) {
                known.remove(id);
                for other in std::mem::take(&mut self.links[id]) {
                    self.links[other].retain(|link| *link != id);
                }
            }
        }
        if let Root::Local(changed) = place.root {
            self.tests.remove(&changed);
        }
    }

    fn changes(&mut self, body: &'a Block, known: &mut Set) {
        for stmt in &body.stmts {
            if let StmtKind::Assign { place, .. } = &stmt.kind {
                self.change(Known::of(place), known);
            }
            for block in walk::child_blocks(stmt) {
                self.changes(block, known);
            }
        }
    }

    fn id(&mut self, place: Known<'a>) -> usize {
        let same = |id: &&usize| {
            let other = &self.places[**id];
            other.steps.len() == place.steps.len() && other.starts(&place)
        };
        let found = (self.of_root.get(&place.root)).and_then(|ids| ids.iter().find(same).copied());
        found.unwrap_or_else(|| {
            let id = self.places.len();
            self.places.push(place);
            self.links.push(Vec::new());
            self.of_root.entry(place.root).or_default().push(id);
            id
        })
    }

    /// Adds `place` and each name of the same value.
    fn add(&self, place: usize, known: &mut Set) {
        let mut pending = vec![place];
        while let Some(place) = pending.pop() {
            if known.insert(place) {
                pending.extend(&self.links[place]);
            }
        }
    }

    /// The state after `cond` gave `truth`.
    fn when(&mut self, cond: &'a Expr, truth: bool, known: &Set) -> Set {
        let facts = self.facts(cond);
        let mut state = known.clone();
        for place in if truth { &facts.yes } else { &facts.no }.all() {
            self.add(place, &mut state);
        }
        state
    }

    fn facts(&mut self, cond: &'a Expr) -> Facts {
        let mut facts = Facts::default();
        match &cond.kind {
            ExprKind::Binary { op, lhs, rhs, .. } if matches!(op, BinOp::Eq | BinOp::Ne) => {
                let null = |value: &Expr| matches!(value.kind, ExprKind::Lit(Lit::Null));
                let value = if null(rhs) {
                    lhs
                } else if null(lhs) {
                    rhs
                } else {
                    return facts;
                };
                if let Some(place) = Known::read(value) {
                    let place = self.id(place);
                    let side = match op {
                        BinOp::Eq => &mut facts.yes,
                        _ => &mut facts.no,
                    };
                    self.add(place, side);
                }
            }
            ExprKind::Unary {
                op: UnOp::Not,
                operand,
                ..
            } => {
                let Facts { yes, no } = self.facts(operand);
                return Facts { yes: no, no: yes };
            }
            ExprKind::And(lhs, rhs) => {
                let (lhs, rhs) = (self.facts(lhs), self.facts(rhs));
                facts.no = lhs.yes.clone().with(&rhs.no).both(&lhs.no);
                facts.yes = lhs.yes.with(&rhs.yes);
            }
            ExprKind::Or(lhs, rhs) => {
                let (lhs, rhs) = (self.facts(lhs), self.facts(rhs));
                facts.yes = lhs.no.clone().with(&rhs.yes).both(&lhs.yes);
                facts.no = lhs.no.with(&rhs.no);
            }
            ExprKind::Use { .. } => {
                if let Some(Known {
                    root: Root::Local(local),
                    steps: [],
                }) = Known::read(cond)
                    && let Some(test) = self.tests.get(&local)
                {
                    return test.clone();
                }
            }
            _ => {}
        }
        facts
    }

    fn find(&mut self, place: Known<'a>, known: &Set) {
        if known.has(self.id(place)) && !self.found.contains(&place.root) {
            self.found.push(place.root);
        }
    }

    fn place(&mut self, place: &'a Place, known: &Set) {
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

    fn expr(&mut self, value: &'a Expr, known: &Set) {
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
                let mut state = known.clone();
                if let Some(place) = Known::read(lhs) {
                    let place = self.id(place);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::build::{BOOL, Body, INT, and, at, bin, block, if_else, let_init, or, run};

    /// Each of 64 names of a test uses the one before it two times. One walk for each use never ends.
    #[test]
    fn a_chain_of_tests_is_read_one_time() {
        let mut body = Body::default();
        let (p, q) = (body.param("p", INT), body.param("q", INT));
        let node = |kind| Expr {
            kind,
            ty: INT,
            origin: at(),
        };
        let is_null = |place| bin(BinOp::Eq, place, node(ExprKind::Lit(Lit::Null)));
        let mut last = body.val("t0", BOOL);
        let mut stmts = vec![let_init(last, is_null(body.get(p)))];
        for index in 1..64 {
            let next = body.val(&format!("t{index}"), BOOL);
            let first = and(body.get(last), is_null(body.get(q)));
            let second = and(body.get(last), is_null(body.get(p)));
            stmts.push(let_init(next, or(first, second)));
            last = next;
        }
        let unwrap = |local| {
            run(node(ExprKind::Unwrap {
                operand: Box::new(body.get(local)),
                proved: false,
            }))
        };
        stmts.push(if_else(
            body.get(last),
            vec![unwrap(p), unwrap(q)],
            vec![unwrap(q)],
        ));
        assert_eq!(known_null(&block(stmts)), [Root::Local(p)]);
    }
}
