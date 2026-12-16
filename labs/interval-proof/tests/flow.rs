use canoa_ir::{CounterMark, Proof};
use interval_proof_lab::{
    domain::{INT_MAX, IntOp, Interval},
    expression::Expr,
    flow::{Analysis, Comparison, Condition, Statement},
};

fn local(name: &str) -> Expr {
    Expr::Local(name.into())
}
fn literal(n: i128) -> Expr {
    Expr::Literal(n)
}
fn binary(id: &str, op: IntOp, a: Expr, b: Expr) -> Expr {
    Expr::Binary(id.into(), op, Box::new(a), Box::new(b))
}
fn assign(name: &str, value: Expr) -> Statement {
    Statement::Assign(name.into(), value)
}
fn update(id: &str, target: &str, value: Expr) -> Statement {
    Statement::Update {
        id: id.into(),
        target: target.into(),
        op: IntOp::Add,
        value,
    }
}
fn compare(op: Comparison, a: Expr, b: Expr) -> Condition {
    Condition::Compare(op, a, b)
}
fn range(body: Vec<Statement>) -> Statement {
    Statement::Range {
        id: "range".into(),
        counter: "i".into(),
        start: literal(0),
        end: local("n"),
        inclusive: false,
        body,
    }
}
fn proof(analysis: &Analysis, id: &str) -> Proof {
    analysis.evaluation.operations[id].mark.proof
}

#[test]
fn guarded_sum_uses_short_circuit_false_edge() {
    let condition = Condition::Or(
        Box::new(compare(Comparison::Lt, local("p"), literal(0))),
        Box::new(compare(Comparison::Lt, local("q"), literal(0))),
    );
    let body = [
        Statement::If(condition, vec![Statement::Exit], vec![]),
        Statement::Access {
            index: binary("sum", IntOp::Add, local("p"), local("q")),
            tail: vec![],
        },
    ];
    let analysis = Analysis::run(&body, &["p", "q"], &[]);
    assert_eq!(proof(&analysis, "sum"), Proof::Index);
}

#[test]
fn fib_early_return_refines_both_recursive_arguments() {
    let body = [
        Statement::If(
            compare(Comparison::Lt, local("n"), literal(2)),
            vec![Statement::Exit],
            vec![],
        ),
        Statement::Evaluate(binary(
            "result",
            IntOp::Add,
            Expr::Barrier(vec![binary("n1", IntOp::Sub, local("n"), literal(1))]),
            Expr::Barrier(vec![binary("n2", IntOp::Sub, local("n"), literal(2))]),
        )),
    ];
    let analysis = Analysis::run(&body, &["n"], &[]);
    assert_eq!(proof(&analysis, "n1"), Proof::In53);
    assert_eq!(proof(&analysis, "n2"), Proof::In53);
    assert_eq!(proof(&analysis, "result"), Proof::Checked);
}

#[test]
fn bounded_byte_accumulator_is_proved_from_the_full_trip_bound() {
    let body = [
        assign("s", literal(0)),
        Statement::ForEach {
            id: "bytes".into(),
            binding: "x".into(),
            element: Interval::new(0, 255),
            body: vec![update("add", "s", local("x"))],
        },
    ];
    let analysis = Analysis::run(&body, &[], &[]);
    assert_eq!(
        analysis.loop_heads["bytes"]["s"],
        Interval::new(0, 255 * ((1_i128 << 31) - 1))
    );
    assert_eq!(proof(&analysis, "add"), Proof::In53);
    assert_eq!(
        analysis.exit.unwrap()["s"],
        Interval::new(0, 255 * ((1_i128 << 31) - 1))
    );
}

#[test]
fn full_integer_accumulator_keeps_its_overflow_check() {
    let body = [
        assign("s", literal(0)),
        Statement::ForEach {
            id: "sum".into(),
            binding: "x".into(),
            element: Interval::FULL,
            body: vec![update("add", "s", local("x"))],
        },
    ];
    let analysis = Analysis::run(&body, &[], &[]);
    assert_eq!(analysis.loop_heads["sum"]["s"], Interval::FULL);
    assert_eq!(proof(&analysis, "add"), Proof::Checked);
}

#[test]
fn range_refinements_hold_inside_but_preserve_zero_iteration_path() {
    let body = [range(vec![Statement::Access {
        index: binary(
            "offset",
            IntOp::Add,
            binary("row", IntOp::Mul, local("i"), local("n")),
            local("i"),
        ),
        tail: vec![],
    }])];
    let analysis = Analysis::run(&body, &["n"], &[]);
    assert_eq!(proof(&analysis, "row"), Proof::Index);
    assert_eq!(proof(&analysis, "offset"), Proof::Index);
    assert_eq!(analysis.exit.unwrap()["n"], Interval::FULL);
    assert_eq!(analysis.counters["range"], CounterMark::Counter64);
    assert_eq!(analysis.evaluation.bounds_checks, 1);
}

#[test]
fn length_range_gets_counter32_and_body_index_below_length_max() {
    let body = [
        assign("n", Expr::Source(Interval::LEN)),
        range(vec![Statement::Evaluate(binary(
            "increment",
            IntOp::Add,
            local("i"),
            literal(1),
        ))]),
    ];
    let analysis = Analysis::run(&body, &[], &[]);
    assert_eq!(analysis.counters["range"], CounterMark::Counter32);
    assert_eq!(proof(&analysis, "increment"), Proof::In32);
}

#[test]
fn ineligible_bindings_never_gain_local_facts() {
    let body = [
        assign("captured", literal(0)),
        Statement::Evaluate(binary("add", IntOp::Add, local("captured"), literal(1))),
    ];
    let analysis = Analysis::run(&body, &[], &["captured"]);
    assert_eq!(proof(&analysis, "add"), Proof::Checked);
    assert!(!analysis.exit.unwrap().contains_key("captured"));
}

#[test]
fn while_widens_and_access_refines_the_following_increment() {
    let body = [
        assign("i", literal(0)),
        Statement::While(
            "scan".into(),
            Condition::Unknown,
            vec![
                Statement::Access {
                    index: local("i"),
                    tail: vec![],
                },
                update("increment", "i", literal(1)),
            ],
        ),
    ];
    let analysis = Analysis::run(&body, &[], &[]);
    assert_eq!(analysis.loop_heads["scan"]["i"], Interval::new(0, INT_MAX));
    assert_eq!(proof(&analysis, "increment"), Proof::In32);
    assert_eq!(analysis.evaluation.bounds_checks, 1);
}

#[test]
fn break_and_continue_have_separate_edges() {
    let body = [
        assign("s", literal(0)),
        assign("n", literal(5)),
        range(vec![
            Statement::If(
                Condition::Unknown,
                vec![update("first", "s", literal(1)), Statement::Continue],
                vec![Statement::If(
                    Condition::Unknown,
                    vec![Statement::Break],
                    vec![],
                )],
            ),
            update("second", "s", literal(2)),
        ]),
    ];
    let analysis = Analysis::run(&body, &[], &[]);
    // D sums both syntactic assignments even though one branch continues.
    assert_eq!(analysis.loop_heads["range"]["s"], Interval::new(0, 15));
    assert_eq!(proof(&analysis, "first"), Proof::In32);
    assert_eq!(proof(&analysis, "second"), Proof::In32);
}

#[test]
fn all_operations_after_an_exit_or_definite_trap_are_checked() {
    let triggers = [
        Statement::Exit,
        Statement::Evaluate(binary("overflow", IntOp::Add, literal(INT_MAX), literal(1))),
        Statement::Evaluate(Expr::Barrier(vec![binary(
            "arg",
            IntOp::WholeDiv,
            literal(1),
            literal(0),
        )])),
        Statement::Access {
            index: literal(-1),
            tail: vec![],
        },
    ];
    for trigger in triggers {
        let analysis = Analysis::run(
            &[
                trigger,
                Statement::Evaluate(binary("dead", IntOp::Add, literal(1), literal(2))),
            ],
            &[],
            &[],
        );
        assert_eq!(proof(&analysis, "dead"), Proof::Checked);
        assert!(analysis.exit.is_none());
    }
}

#[test]
fn nested_loop_assignments_are_not_outer_accumulators() {
    let inner = Statement::ForEach {
        id: "inner".into(),
        binding: "x".into(),
        element: Interval::new(0, 255),
        body: vec![update("add", "s", local("x"))],
    };
    let body = [
        assign("s", literal(0)),
        assign("n", literal(2)),
        range(vec![inner]),
    ];
    let analysis = Analysis::run(&body, &[], &[]);
    assert_eq!(analysis.loop_heads["range"]["s"], Interval::new(0, INT_MAX));
    assert_eq!(proof(&analysis, "add"), Proof::Checked);
}

#[test]
fn tracked_comparison_refines_left_before_right() {
    let body = [
        assign("a", Expr::Source(Interval::new(0, 10))),
        assign("b", Expr::Source(Interval::new(0, 5))),
        Statement::If(
            compare(Comparison::Lt, local("a"), local("b")),
            vec![],
            vec![Statement::Exit],
        ),
    ];
    let analysis = Analysis::run(&body, &[], &[]);
    let state = analysis.exit.unwrap();
    assert_eq!(state["a"], Interval::new(0, 4));
    assert_eq!(state["b"], Interval::new(1, 5));
}
