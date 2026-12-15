//! Evaluation-order model for integer expressions and element accesses.
//! Names identify typed local bindings; eligibility is decided by the flow pass.
use std::collections::BTreeMap;

use canoa_ir::{OpMark, Proof};

use crate::domain::{IntOp, Interval};

pub type State = BTreeMap<String, Interval>;

#[derive(Clone, Debug)]
pub enum Expr {
    Literal(i128),
    Local(String),
    Source(Interval),
    Math(Math, Box<Expr>, Option<Box<Expr>>),
    Binary(String, IntOp, Box<Expr>, Box<Expr>),
    /// A call, lazy state read, await, unproved unwrap or checked conversion.
    /// Each has FULL and prevents moving an index trap past it.
    Barrier(Vec<Expr>),
    Read(Box<Expr>),
}

#[derive(Clone, Copy, Debug)]
pub enum Math {
    Abs,
    Sign,
    Min,
    Max,
}

#[derive(Clone, Debug)]
pub struct Operation {
    pub op: IntOp,
    pub left: Interval,
    pub right: Interval,
    pub mark: OpMark,
}

#[derive(Debug)]
pub struct Evaluation {
    pub operations: BTreeMap<String, Operation>,
    /// Every access remains a bounds check, independent of its arithmetic mark.
    pub bounds_checks: usize,
    reachable: bool,
}

impl Default for Evaluation {
    fn default() -> Self {
        Self {
            operations: BTreeMap::new(),
            bounds_checks: 0,
            reachable: true,
        }
    }
}

enum Event {
    Operation(String),
    Barrier,
    Bounds,
}

impl Evaluation {
    pub fn value(&mut self, expr: &Expr, state: &mut State) -> Interval {
        self.reachable = true;
        self.eval(expr, state, false, &mut Vec::new())
    }

    /// A plain store or borrowed argument delays its bounds check until `tail`.
    /// A read/compound store supplies an empty tail (RHS runs after its check).
    pub fn access(&mut self, index: &Expr, tail: &[Expr], state: &mut State) -> bool {
        self.reachable = true;
        self.access_inner(index, tail, state)
    }

    fn access_inner(&mut self, index: &Expr, tail: &[Expr], state: &mut State) -> bool {
        let mut events = Vec::new();
        let index_value = self.eval(index, state, true, &mut events);
        let mut reachable = index_value.intersect(Interval::IDX) != Interval::EMPTY;
        let index_end = events.len();
        for expression in tail {
            reachable &= self.eval(expression, state, false, &mut events) != Interval::EMPTY;
        }
        let mut candidates = Vec::new();
        self.candidates(index, true, &mut candidates);
        for (position, event) in events.iter().enumerate().take(index_end).rev() {
            let Event::Operation(id) = event else {
                continue;
            };
            if candidates.contains(id)
                && events[position + 1..]
                    .iter()
                    .all(|event| self.allowed(event))
            {
                let operation = self.operations.get_mut(id).unwrap();
                if operation.mark.proof == Proof::Checked
                    && operation.left != Interval::EMPTY
                    && nonnegative(operation.left)
                    && nonnegative(operation.right)
                {
                    operation.mark.proof = Proof::Index;
                }
            }
        }
        self.bounds_checks += 1;
        if let Expr::Local(name) = index
            && let Some(value) = state.get_mut(name)
        {
            *value = value.intersect(Interval::IDX);
        }
        self.reachable &= reachable;
        self.reachable
    }

    fn eval(
        &mut self,
        expr: &Expr,
        state: &mut State,
        in_index: bool,
        events: &mut Vec<Event>,
    ) -> Interval {
        let reachable = self.reachable;
        let result = self.eval_inner(expr, state, in_index, events);
        self.reachable &= result != Interval::EMPTY;
        if reachable { result } else { Interval::EMPTY }
    }

    fn eval_inner(
        &mut self,
        expr: &Expr,
        state: &mut State,
        in_index: bool,
        events: &mut Vec<Event>,
    ) -> Interval {
        match expr {
            Expr::Literal(n) => Interval::point(*n),
            Expr::Local(name) => state.get(name).copied().unwrap_or(Interval::FULL),
            Expr::Source(interval) => *interval,
            Expr::Math(op, left, right) => {
                let left = self.eval(left, state, false, events);
                let right = right
                    .as_ref()
                    .map(|right| self.eval(right, state, false, events));
                match op {
                    Math::Abs => left.absolute(),
                    Math::Sign => left.sign(),
                    Math::Min => left.minimum(right.expect("binary Math.min")),
                    Math::Max => left.maximum(right.expect("binary Math.max")),
                }
            }
            Expr::Binary(id, op, left, right) => {
                let in_index = in_index && matches!(op, IntOp::Add | IntOp::Mul);
                let left = self.eval(left, state, in_index, events);
                let right = self.eval(right, state, in_index, events);
                self.operations.insert(
                    id.clone(),
                    Operation {
                        op: *op,
                        left,
                        right,
                        mark: op.mark(left, right, in_index),
                    },
                );
                events.push(Event::Operation(id.clone()));
                if matches!(op, IntOp::WholeDiv | IntOp::Rem) && right == Interval::point(0) {
                    Interval::EMPTY
                } else {
                    op.value(left, right)
                }
            }
            Expr::Barrier(arguments) => {
                let mut reachable = true;
                for argument in arguments {
                    reachable &= self.eval(argument, state, false, events) != Interval::EMPTY;
                }
                events.push(Event::Barrier);
                if reachable {
                    Interval::FULL
                } else {
                    Interval::EMPTY
                }
            }
            Expr::Read(index) => {
                let reachable = self.access_inner(index, &[], state);
                // Its internal steps still matter to an enclosing access. A
                // read is allowed only when every part meets the closed list.
                self.append_events(index, events);
                events.push(Event::Bounds);
                if reachable {
                    Interval::FULL
                } else {
                    Interval::EMPTY
                }
            }
        }
    }

    fn append_events(&self, expr: &Expr, events: &mut Vec<Event>) {
        match expr {
            Expr::Math(_, a, b) => {
                self.append_events(a, events);
                if let Some(b) = b {
                    self.append_events(b, events);
                }
            }
            Expr::Binary(id, _, a, b) => {
                self.append_events(a, events);
                self.append_events(b, events);
                events.push(Event::Operation(id.clone()));
            }
            Expr::Barrier(arguments) => {
                for argument in arguments {
                    self.append_events(argument, events);
                }
                events.push(Event::Barrier);
            }
            Expr::Read(index) => {
                self.append_events(index, events);
                events.push(Event::Bounds);
            }
            _ => {}
        }
    }

    fn allowed(&self, event: &Event) -> bool {
        match event {
            Event::Bounds => true,
            Event::Barrier => false,
            Event::Operation(id) => {
                let mark = &self.operations[id].mark;
                (mark.in_index && matches!(self.operations[id].op, IntOp::Add | IntOp::Mul))
                    || (!mark.zero_test && !matches!(mark.proof, Proof::Checked | Proof::Index))
            }
        }
    }

    /// Propagate the monotonic-ancestor condition from the access downwards.
    fn candidates(&self, expr: &Expr, ancestors_ok: bool, out: &mut Vec<String>) {
        if let Expr::Binary(id, op @ (IntOp::Add | IntOp::Mul), a, b) = expr {
            let operation = &self.operations[id];
            if ancestors_ok {
                out.push(id.clone());
            }
            let nonnegative = nonnegative(operation.left) && nonnegative(operation.right);
            let minimum = if *op == IntOp::Mul { 1 } else { 0 };
            let left_ok = operation
                .right
                .bounds()
                .is_some_and(|(lo, _)| lo >= minimum);
            let right_ok = operation.left.bounds().is_some_and(|(lo, _)| lo >= minimum);
            self.candidates(a, ancestors_ok && nonnegative && left_ok, out);
            self.candidates(b, ancestors_ok && nonnegative && right_ok, out);
        }
    }
}

fn nonnegative(interval: Interval) -> bool {
    interval.bounds().is_some_and(|(lo, _)| lo >= 0)
}
