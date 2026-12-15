//! Structured typed control flow, with explicit break/continue/exit edges.
//! The lab IR deliberately has no target-specific arithmetic decisions.
use std::collections::{BTreeMap, BTreeSet};

use canoa_ir::{CounterMark, Proof};

use crate::{
    domain::{INT_MAX, IntOp, Interval, LIMIT},
    expression::{Evaluation, Expr, State},
};

type Reachable = Option<State>;

#[derive(Clone, Copy, Debug)]
pub enum Comparison {
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
}

impl Comparison {
    fn mirror(self) -> Self {
        match self {
            Self::Lt => Self::Gt,
            Self::Le => Self::Ge,
            Self::Gt => Self::Lt,
            Self::Ge => Self::Le,
            other => other,
        }
    }
}

#[derive(Clone, Debug)]
pub enum Condition {
    Unknown,
    Compare(Comparison, Expr, Expr),
    Not(Box<Self>),
    And(Box<Self>, Box<Self>),
    Or(Box<Self>, Box<Self>),
}

#[derive(Clone, Debug)]
pub enum Statement {
    Assign(String, Expr),
    Update {
        id: String,
        target: String,
        op: IntOp,
        value: Expr,
    },
    Evaluate(Expr),
    Access {
        index: Expr,
        tail: Vec<Expr>,
    },
    If(Condition, Vec<Self>, Vec<Self>),
    Range {
        id: String,
        counter: String,
        start: Expr,
        end: Expr,
        inclusive: bool,
        body: Vec<Self>,
    },
    ForEach {
        id: String,
        binding: String,
        element: Interval,
        body: Vec<Self>,
    },
    While(String, Condition, Vec<Self>),
    Break,
    Continue,
    Exit,
}

#[derive(Default)]
struct Edges {
    next: Reachable,
    breaks: Reachable,
    continues: Reachable,
}

#[derive(Default)]
pub struct Analysis {
    pub evaluation: Evaluation,
    pub counters: BTreeMap<String, CounterMark>,
    pub loop_heads: BTreeMap<String, State>,
    pub exit: Reachable,
}

impl Analysis {
    /// `ineligible` is the ownership/binding prepass's set: bindings passed by
    /// reference, assigned by nested lambdas, and captured mutable bindings.
    /// Such names never enter the map, even when a local assignment is small.
    pub fn run(body: &[Statement], parameters: &[&str], ineligible: &[&str]) -> Self {
        let mut names = BTreeSet::new();
        bindings(body, &mut names);
        names.extend(parameters.iter().map(|name| (*name).into()));
        for name in ineligible {
            names.remove(*name);
        }
        let entry = names
            .into_iter()
            .map(|name| (name, Interval::FULL))
            .collect();
        let mut analysis = Self::default();
        analysis.exit = analysis.block(body, Some(entry)).next;
        analysis
    }

    fn value(&mut self, expr: &Expr, state: &mut Reachable) -> Interval {
        let result = if let Some(state) = state {
            self.evaluation.value(expr, state)
        } else {
            let mut evaluation = Evaluation::default();
            evaluation.value(expr, &mut State::new());
            for operation in evaluation.operations.values_mut() {
                operation.mark.proof = Proof::Checked;
            }
            self.evaluation.operations.extend(evaluation.operations);
            self.evaluation.bounds_checks += evaluation.bounds_checks;
            Interval::EMPTY
        };
        if result == Interval::EMPTY {
            *state = None;
        }
        result
    }

    fn access(&mut self, index: &Expr, tail: &[Expr], state: &mut Reachable) {
        if let Some(current) = state {
            if !self.evaluation.access(index, tail, current) {
                *state = None;
            }
        } else {
            let mut evaluation = Evaluation::default();
            evaluation.access(index, tail, &mut State::new());
            for operation in evaluation.operations.values_mut() {
                operation.mark.proof = Proof::Checked;
            }
            self.evaluation.operations.extend(evaluation.operations);
            self.evaluation.bounds_checks += evaluation.bounds_checks;
        }
        normalize(state);
    }

    fn block(&mut self, body: &[Statement], mut state: Reachable) -> Edges {
        let mut edges = Edges::default();
        for statement in body {
            match statement {
                Statement::Assign(name, expression) => {
                    let value = self.value(expression, &mut state);
                    assign(&mut state, name, value);
                }
                Statement::Update {
                    id,
                    target,
                    op,
                    value,
                } => {
                    let expression = Expr::Binary(
                        id.clone(),
                        *op,
                        Box::new(Expr::Local(target.clone())),
                        Box::new(value.clone()),
                    );
                    let value = self.value(&expression, &mut state);
                    assign(&mut state, target, value);
                }
                Statement::Evaluate(expression) => {
                    let value = self.value(expression, &mut state);
                    if value == Interval::EMPTY {
                        state = None;
                    }
                }
                Statement::Access { index, tail } => self.access(index, tail, &mut state),
                Statement::If(condition, yes, no) => {
                    let (yes_state, no_state) = self.branch(condition, state);
                    let yes = self.block(yes, yes_state);
                    let no = self.block(no, no_state);
                    state = join(yes.next, no.next);
                    edges.breaks = join(edges.breaks, join(yes.breaks, no.breaks));
                    edges.continues = join(edges.continues, join(yes.continues, no.continues));
                }
                Statement::Range {
                    id,
                    counter,
                    start,
                    end,
                    inclusive,
                    body,
                } => {
                    let a = self.value(start, &mut state);
                    let b = self.value(end, &mut state);
                    self.counters.insert(
                        id.clone(),
                        if a.is_subset(Interval::I32) && b.is_subset(Interval::I32) {
                            CounterMark::Counter32
                        } else {
                            CounterMark::Counter64
                        },
                    );
                    let trip = match (a.bounds(), b.bounds()) {
                        (Some((lo, _)), Some((_, hi))) => {
                            Some((hi - lo + i128::from(*inclusive)).max(0))
                        }
                        _ => Some(0),
                    };
                    let mut entry = state.clone();
                    let writes = assigned(body);
                    if let (Some((lo, _)), Some((_, hi))) = (a.bounds(), b.bounds()) {
                        assign(
                            &mut entry,
                            counter,
                            Interval::new(lo, hi - i128::from(!inclusive)),
                        );
                        if let Expr::Local(name) = end
                            && !writes.contains(name)
                        {
                            refine(
                                &mut entry,
                                name,
                                Interval::new(lo + i128::from(!inclusive), LIMIT),
                            );
                        }
                        if let Expr::Local(name) = start
                            && !writes.contains(name)
                        {
                            refine(
                                &mut entry,
                                name,
                                Interval::new(-LIMIT, hi - i128::from(!inclusive)),
                            );
                        }
                    } else {
                        entry = None;
                    }
                    // The body's nonempty-range facts must not escape along
                    // the zero-iteration path. Join with the pre-header state.
                    state = join(
                        state,
                        self.loop_body(id, body, entry, trip, Some(counter), None),
                    );
                }
                Statement::ForEach {
                    id,
                    binding,
                    element,
                    body,
                } => {
                    let mut entry = state.clone();
                    assign(&mut entry, binding, *element);
                    state = join(
                        state,
                        self.loop_body(id, body, entry, Some((1 << 31) - 1), Some(binding), None),
                    );
                }
                Statement::While(id, condition, body) => {
                    state = self.loop_body(id, body, state, None, None, Some(condition));
                }
                Statement::Break => {
                    edges.breaks = join(edges.breaks, state.take());
                }
                Statement::Continue => {
                    edges.continues = join(edges.continues, state.take());
                }
                Statement::Exit => {
                    state = None;
                }
            }
            normalize(&mut state);
        }
        edges.next = state;
        edges
    }

    fn loop_body(
        &mut self,
        id: &str,
        body: &[Statement],
        entry: Reachable,
        trip: Option<i128>,
        binding: Option<&String>,
        condition: Option<&Condition>,
    ) -> Reachable {
        let mut head = entry.clone();
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        let accumulators = accumulators(body);
        loop {
            let mut scratch = Self::default();
            let input =
                condition.map_or_else(|| head.clone(), |c| scratch.branch(c, head.clone()).0);
            let edges = scratch.block(body, input);
            let back = join(edges.next, edges.continues);
            let mut next = head.clone();
            if let (Some(entry), Some(head), Some(next)) = (&entry, &head, &mut next) {
                for (name, interval) in head {
                    if binding == Some(name) {
                        continue;
                    }
                    let (candidate, accumulator) = if let (Some(trip), Some(updates)) =
                        (trip, accumulators.get(name))
                    {
                        let mut delta = Interval::point(0);
                        for (id, subtract) in updates {
                            let mut step = scratch.evaluation.operations[id].right;
                            if *subtract {
                                step = step.negated();
                            }
                            if let Some((lo, hi)) = step.bounds() {
                                delta =
                                    IntOp::Add.exact(delta, Interval::new(lo.min(0), hi.max(0)));
                            }
                        }
                        (
                            IntOp::Add
                                .exact(entry[name], IntOp::Mul.exact(Interval::point(trip), delta))
                                .intersect(Interval::FULL),
                            true,
                        )
                    } else {
                        (
                            entry[name]
                                .hull(back.as_ref().map_or(Interval::EMPTY, |state| state[name])),
                            false,
                        )
                    };
                    if candidate.is_subset(*interval) {
                        continue;
                    }
                    let count = counts.entry(name.clone()).or_default();
                    let value = if accumulator && *count < 2 {
                        *count += 1;
                        interval.hull(candidate)
                    } else {
                        let (lo, hi) = interval.bounds().unwrap();
                        let (a, b) = candidate.bounds().unwrap();
                        Interval::new(
                            if a < lo { -INT_MAX } else { lo },
                            if b > hi { INT_MAX } else { hi },
                        )
                    };
                    next.insert(name.clone(), value);
                }
            }
            if next == head {
                break;
            }
            head = next;
        }
        if let Some(state) = &head {
            self.loop_heads.insert(id.into(), state.clone());
        }
        let (input, exit) = match condition {
            Some(condition) => self.branch(condition, head),
            None => (head.clone(), head),
        };
        let edges = self.block(body, input);
        join(exit, edges.breaks)
    }

    fn branch(&mut self, condition: &Condition, mut state: Reachable) -> (Reachable, Reachable) {
        match condition {
            Condition::Unknown => (state.clone(), state),
            Condition::Not(condition) => {
                let (yes, no) = self.branch(condition, state);
                (no, yes)
            }
            Condition::And(a, b) => {
                let (yes, no) = self.branch(a, state);
                let (yes, other_no) = self.branch(b, yes);
                (yes, join(no, other_no))
            }
            Condition::Or(a, b) => {
                let (yes, no) = self.branch(a, state);
                let (other_yes, no) = self.branch(b, no);
                (join(yes, other_yes), no)
            }
            Condition::Compare(op, a, b) => {
                let av = self.value(a, &mut state);
                let bv = self.value(b, &mut state);
                let mut yes = state.clone();
                let mut no = state;
                if let Expr::Local(name) = a {
                    comparison(&mut yes, &mut no, name, *op, bv, bv);
                }
                if let Expr::Local(name) = b {
                    let yes_value = match a {
                        Expr::Local(name) => yes
                            .as_ref()
                            .and_then(|s| s.get(name))
                            .copied()
                            .unwrap_or(av),
                        _ => av,
                    };
                    let no_value = match a {
                        Expr::Local(name) => {
                            no.as_ref().and_then(|s| s.get(name)).copied().unwrap_or(av)
                        }
                        _ => av,
                    };
                    comparison(&mut yes, &mut no, name, op.mirror(), yes_value, no_value);
                }
                (yes, no)
            }
        }
    }
}

fn comparison(
    yes: &mut Reachable,
    no: &mut Reachable,
    name: &str,
    op: Comparison,
    y: Interval,
    n: Interval,
) {
    use Comparison::*;
    let limit = |interval: Interval, truth: bool| {
        let Some((lo, hi)) = interval.bounds() else {
            return Interval::EMPTY;
        };
        match (op, truth) {
            (Lt, true) | (Ge, false) => Interval::new(-LIMIT, hi - 1),
            (Lt, false) | (Ge, true) => Interval::new(lo, LIMIT),
            (Le, true) | (Gt, false) => Interval::new(-LIMIT, hi),
            (Le, false) | (Gt, true) => Interval::new(lo + 1, LIMIT),
            (Eq, true) | (Ne, false) => interval,
            _ => Interval::FULL,
        }
    };
    refine(yes, name, limit(y, true));
    refine(no, name, limit(n, false));
}

fn normalize(state: &mut Reachable) {
    if state
        .as_ref()
        .is_some_and(|state| state.values().any(|value| *value == Interval::EMPTY))
    {
        *state = None;
    }
}
fn assign(state: &mut Reachable, name: &str, value: Interval) {
    if value == Interval::EMPTY {
        *state = None;
        return;
    }
    if let Some(state) = state
        && state.contains_key(name)
    {
        state.insert(name.into(), value);
    }
    normalize(state);
}
fn refine(state: &mut Reachable, name: &str, value: Interval) {
    if let Some(state) = state
        && let Some(current) = state.get_mut(name)
    {
        *current = current.intersect(value);
    }
    normalize(state);
}
fn join(a: Reachable, b: Reachable) -> Reachable {
    match (a, b) {
        (Some(mut a), Some(b)) => {
            for (name, value) in b {
                a.entry(name)
                    .and_modify(|old| *old = old.hull(value))
                    .or_insert(value);
            }
            Some(a)
        }
        (a, None) | (None, a) => a,
    }
}

fn bindings(body: &[Statement], names: &mut BTreeSet<String>) {
    for statement in body {
        match statement {
            Statement::Assign(name, _) | Statement::Update { target: name, .. } => {
                names.insert(name.clone());
            }
            Statement::If(_, a, b) => {
                bindings(a, names);
                bindings(b, names);
            }
            Statement::Range { counter, body, .. }
            | Statement::ForEach {
                binding: counter,
                body,
                ..
            } => {
                names.insert(counter.clone());
                bindings(body, names);
            }
            Statement::While(_, _, body) => bindings(body, names),
            _ => {}
        }
    }
}
fn assigned(body: &[Statement]) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    bindings(body, &mut names);
    names
}
fn accumulators(body: &[Statement]) -> BTreeMap<String, Vec<(String, bool)>> {
    fn visit(
        body: &[Statement],
        nested: bool,
        updates: &mut BTreeMap<String, Vec<(String, bool)>>,
        rejected: &mut BTreeSet<String>,
    ) {
        for statement in body {
            match statement {
                Statement::Update { id, target, op, .. }
                    if !nested && matches!(op, IntOp::Add | IntOp::Sub) =>
                {
                    updates
                        .entry(target.clone())
                        .or_default()
                        .push((id.clone(), *op == IntOp::Sub));
                }
                Statement::Update { target, .. } | Statement::Assign(target, _) => {
                    rejected.insert(target.clone());
                }
                Statement::If(_, a, b) => {
                    visit(a, nested, updates, rejected);
                    visit(b, nested, updates, rejected);
                }
                Statement::Range { body, .. }
                | Statement::ForEach { body, .. }
                | Statement::While(_, _, body) => visit(body, true, updates, rejected),
                _ => {}
            }
        }
    }
    let mut updates = BTreeMap::new();
    let mut rejected = BTreeSet::new();
    visit(body, false, &mut updates, &mut rejected);
    updates.retain(|name, _| !rejected.contains(name));
    updates
}
