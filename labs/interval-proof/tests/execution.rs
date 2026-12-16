//! Independent concrete oracle: proof decisions are inputs, never recomputed.
//! Native ports must reproduce these values, traps and effect traces too.
use std::collections::BTreeMap;

use canoa_ir::Proof;
use interval_proof_lab::{
    domain::{INT_MAX, IntOp, Interval},
    expression::{Evaluation, Expr, Math, State},
};

#[derive(Debug, PartialEq, Eq)]
struct Outcome {
    result: Result<i128, &'static str>,
    trace: Vec<&'static str>,
}

struct Machine<'a> {
    facts: &'a Evaluation,
    locals: BTreeMap<String, i128>,
    proof: bool,
    trace: Vec<&'static str>,
}

impl Machine<'_> {
    fn value(&mut self, expr: &Expr) -> Result<i128, &'static str> {
        match expr {
            Expr::Literal(n) => Ok(*n),
            Expr::Local(name) => Ok(self.locals[name]),
            Expr::Source(_) => panic!("concrete fixture requires a value"),
            Expr::Math(op, a, b) => {
                let a = self.value(a)?;
                let b = b.as_ref().map(|b| self.value(b)).transpose()?;
                Ok(match op {
                    Math::Abs => a.abs(),
                    Math::Sign => a.signum(),
                    Math::Min => a.min(b.unwrap()),
                    Math::Max => a.max(b.unwrap()),
                })
            }
            Expr::Barrier(arguments) => {
                for argument in arguments {
                    self.value(argument)?;
                }
                self.trace.push("f ran");
                Ok(1)
            }
            Expr::Read(index) => self.access(index, &[]),
            Expr::Binary(id, op, a, b) => {
                let a = self.value(a)?;
                let b = self.value(b)?;
                let mark = &self.facts.operations[id].mark;
                let proof = if self.proof {
                    mark.proof
                } else {
                    Proof::Checked
                };
                if matches!(op, IntOp::WholeDiv | IntOp::Rem) && b == 0 {
                    assert!(!self.proof || mark.zero_test, "removed possible zero trap");
                    return Err("division by zero");
                }
                let exact = match op {
                    IntOp::Add => a.checked_add(b),
                    IntOp::Sub => a.checked_sub(b),
                    IntOp::Mul => a.checked_mul(b),
                    IntOp::WholeDiv => a.checked_div(b),
                    IntOp::Rem => a.checked_rem(b),
                    IntOp::Pow => panic!("not used in these fixtures"),
                };
                let trap = if mark.in_index {
                    "index out of range"
                } else {
                    "integer overflow"
                };
                let exact = exact.ok_or(trap)?;
                match proof {
                    Proof::Checked
                        if matches!(op, IntOp::Add | IntOp::Sub | IntOp::Mul | IntOp::Pow)
                            && !(-INT_MAX..=INT_MAX).contains(&exact) =>
                    {
                        return Err(trap);
                    }
                    Proof::Index if i64::try_from(exact).is_err() => {
                        return Err("index out of range");
                    }
                    Proof::In32 => {
                        assert!(i32::try_from(exact).is_ok(), "invalid In32 proof: {id}")
                    }
                    Proof::In53 => assert!(
                        (-INT_MAX..=INT_MAX).contains(&exact),
                        "invalid In53 proof: {id}"
                    ),
                    _ => {}
                }
                Ok(exact)
            }
        }
    }

    fn access(&mut self, index: &Expr, tail: &[Expr]) -> Result<i128, &'static str> {
        let index = self.value(index)?;
        for expression in tail {
            self.value(expression)?;
        }
        // Independently chosen concrete length, retained for both forms.
        if !(0..8).contains(&index) {
            return Err("index out of range");
        }
        Ok(index + 100)
    }
}

fn outcome(
    facts: &Evaluation,
    index: &Expr,
    tail: &[Expr],
    p: i128,
    q: i128,
    c: i128,
    proof: bool,
) -> Outcome {
    let mut machine = Machine {
        facts,
        locals: [("p".into(), p), ("q".into(), q), ("c".into(), c)].into(),
        proof,
        trace: vec![],
    };
    let result = machine.access(index, tail);
    Outcome {
        result,
        trace: machine.trace,
    }
}

fn local(name: &str) -> Expr {
    Expr::Local(name.into())
}
fn binary(id: &str, op: IntOp, a: Expr, b: Expr) -> Expr {
    Expr::Binary(id.into(), op, Box::new(a), Box::new(b))
}
fn facts(index: &Expr, tail: &[Expr]) -> Evaluation {
    let mut analysis = Evaluation::default();
    let mut state: State = ["p", "q", "c"]
        .map(|name| (name.into(), Interval::new(0, INT_MAX)))
        .into();
    analysis.access(index, tail, &mut state);
    analysis
}

#[test]
fn checked_and_proved_match_for_boundary_values_effects_and_machine_overflow() {
    let cases = [
        (binary("sum", IntOp::Add, local("p"), local("q")), vec![]),
        (
            binary(
                "scaled",
                IntOp::Mul,
                binary("inner", IntOp::Add, local("p"), local("q")),
                local("c"),
            ),
            vec![],
        ),
        (
            binary("put", IntOp::Mul, local("p"), local("q")),
            vec![Expr::Barrier(vec![])],
        ),
        (
            binary(
                "matrix",
                IntOp::Add,
                binary("row", IntOp::Mul, local("p"), local("q")),
                local("c"),
            ),
            vec![],
        ),
    ];
    let values = [
        0,
        1,
        2,
        7,
        8,
        (1 << 31) - 2,
        (1 << 31) - 1,
        1 << 30,
        1 << 32,
        INT_MAX - 1,
        INT_MAX,
    ];
    for (index, tail) in cases {
        let facts = facts(&index, &tail);
        for p in values {
            for q in values {
                for c in values {
                    assert_eq!(
                        outcome(&facts, &index, &tail, p, q, c, false),
                        outcome(&facts, &index, &tail, p, q, c, true),
                        "p={p} q={q} c={c} {index:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn scaled_counterexample_detects_an_illegal_removed_check() {
    let index = binary(
        "scaled",
        IntOp::Mul,
        binary("inner", IntOp::Add, local("p"), local("q")),
        local("c"),
    );
    let mut facts = facts(&index, &[]);
    facts.operations.get_mut("inner").unwrap().mark.proof = Proof::Index;
    assert_ne!(
        outcome(&facts, &index, &[], INT_MAX, 1, 0, false),
        outcome(&facts, &index, &[], INT_MAX, 1, 0, true)
    );
}

#[test]
fn put_counterexample_detects_a_changed_effect_trace_even_when_both_trap() {
    let index = binary("put", IntOp::Mul, local("p"), local("q"));
    let tail = [Expr::Barrier(vec![])];
    let mut facts = facts(&index, &tail);
    facts.operations.get_mut("put").unwrap().mark.proof = Proof::Index;
    let plain = outcome(&facts, &index, &tail, 1 << 30, 1 << 30, 0, false);
    let wrong = outcome(&facts, &index, &tail, 1 << 30, 1 << 30, 0, true);
    assert_eq!(plain.result, wrong.result);
    assert!(plain.trace.is_empty());
    assert_eq!(wrong.trace, ["f ran"]);
}

#[test]
fn stale_length_never_eliminates_the_current_access_check() {
    let index = local("p");
    let mut evaluation = Evaluation::default();
    let mut state = [("p".into(), Interval::IDX), ("saved".into(), Interval::LEN)].into();
    assert!(evaluation.access(&index, &[], &mut state));
    // Even after a prior successful access and a saved length, a smaller
    // current array still rejects this index in either execution mode.
    for proof in [false, true] {
        assert_eq!(
            outcome(&evaluation, &index, &[], 8, 0, 0, proof).result,
            Err("index out of range")
        );
    }
    assert_eq!(evaluation.bounds_checks, 1);
}
