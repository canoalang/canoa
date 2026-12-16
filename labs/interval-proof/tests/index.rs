use canoa_ir::Proof;
use interval_proof_lab::{
    domain::{INT_MAX, IntOp, Interval},
    expression::{Evaluation, Expr, State},
};

fn local(name: &str) -> Expr {
    Expr::Local(name.into())
}
fn binary(id: &str, op: IntOp, a: Expr, b: Expr) -> Expr {
    Expr::Binary(id.into(), op, Box::new(a), Box::new(b))
}
fn positive() -> State {
    ["p", "q", "c", "n", "i", "k"]
        .map(|name| (name.into(), Interval::new(0, INT_MAX)))
        .into()
}

#[test]
fn sum_defers_only_its_integer_range_test() {
    let mut evaluation = Evaluation::default();
    evaluation.access(
        &binary("sum", IntOp::Add, local("p"), local("q")),
        &[],
        &mut positive(),
    );
    assert_eq!(evaluation.operations["sum"].mark.proof, Proof::Index);
    assert_eq!(evaluation.bounds_checks, 1);
}

#[test]
fn scaled_zero_cannot_hide_inner_overflow() {
    let index = binary(
        "scaled",
        IntOp::Mul,
        binary("inner", IntOp::Add, local("p"), local("q")),
        local("c"),
    );
    let mut evaluation = Evaluation::default();
    evaluation.access(&index, &[], &mut positive());
    assert_eq!(evaluation.operations["inner"].mark.proof, Proof::Checked);
    assert_eq!(evaluation.operations["scaled"].mark.proof, Proof::Index);
    let mut state = positive();
    state.insert("c".into(), Interval::new(1, INT_MAX));
    evaluation.access(&index, &[], &mut state);
    assert_eq!(evaluation.operations["inner"].mark.proof, Proof::Index);
}

#[test]
fn store_and_borrow_wait_for_the_remaining_evaluation() {
    let index = binary("put", IntOp::Mul, local("p"), local("q"));
    let mut evaluation = Evaluation::default();
    evaluation.access(&index, &[Expr::Barrier(vec![])], &mut positive());
    assert_eq!(evaluation.operations["put"].mark.proof, Proof::Checked);
    // Read/compound store checks before its RHS; a quiet plain RHS is allowed.
    evaluation.access(&index, &[Expr::Literal(1)], &mut positive());
    assert_eq!(evaluation.operations["put"].mark.proof, Proof::Index);
    assert_eq!(evaluation.bounds_checks, 2);
}

#[test]
fn only_steps_after_the_operation_can_block_it() {
    let index = binary("sum", IntOp::Add, Expr::Barrier(vec![]), local("q"));
    let mut state = positive();
    // The call's FULL result prevents nonnegative proof even though the call
    // itself has already run. Conversely a call in an earlier completed read
    // must not veto a later independent operation.
    let mut evaluation = Evaluation::default();
    evaluation.access(&index, &[], &mut state);
    assert_eq!(evaluation.operations["sum"].mark.proof, Proof::Checked);
    evaluation.value(&Expr::Barrier(vec![]), &mut state);
    evaluation.access(
        &binary("later", IntOp::Add, local("p"), local("q")),
        &[],
        &mut state,
    );
    assert_eq!(evaluation.operations["later"].mark.proof, Proof::Index);
}

#[test]
fn matrix_multiply_keeps_both_index_operations_and_all_bounds_checks() {
    let index = binary(
        "offset",
        IntOp::Add,
        binary("row", IntOp::Mul, local("i"), local("n")),
        local("k"),
    );
    let mut evaluation = Evaluation::default();
    evaluation.access(&index, &[], &mut positive());
    assert_eq!(evaluation.operations["row"].mark.proof, Proof::Index);
    assert_eq!(evaluation.operations["offset"].mark.proof, Proof::Index);
    assert!(
        evaluation
            .operations
            .values()
            .all(|operation| operation.mark.in_index)
    );
    assert_eq!(evaluation.bounds_checks, 1);
}

#[test]
fn successful_access_refines_index_but_never_a_saved_length() {
    let mut state = positive();
    state.insert("saved_length".into(), Interval::LEN);
    let mut evaluation = Evaluation::default();
    evaluation.access(&local("i"), &[], &mut state);
    assert_eq!(state["i"], Interval::IDX);
    assert_eq!(state["saved_length"], Interval::LEN);
    evaluation.access(&local("i"), &[Expr::Barrier(vec![])], &mut state);
    assert_eq!(evaluation.bounds_checks, 2);
}

#[test]
fn later_checked_arithmetic_and_nested_calls_block_index_promotion() {
    let index = binary("put", IntOp::Mul, local("p"), local("q"));
    let tails = [
        binary("rhs", IntOp::Add, local("p"), local("q")),
        Expr::Read(Box::new(Expr::Barrier(vec![]))),
    ];
    for tail in tails {
        let mut evaluation = Evaluation::default();
        evaluation.access(&index, &[tail], &mut positive());
        assert_eq!(evaluation.operations["put"].mark.proof, Proof::Checked);
    }
}
