//! Typed integer/control-flow projections of the eight L2 kernels. Arrays and
//! strings have no interval; only their integer reads, lengths and indices do.
//! Floating matrix arithmetic therefore creates no integer operation mark.
use crate::{
    domain::{IntOp, Interval},
    expression::{Expr, Math},
    flow::{Analysis, Comparison, Condition, Statement},
};
use std::fmt::Write;

pub fn snapshot() -> String {
    let mut output = String::new();
    for kernel in all().into_iter().chain([bsearch_driver()]) {
        let analysis = kernel.analyze();
        writeln!(
            output,
            "kernel {} bounds={}",
            kernel.name, analysis.evaluation.bounds_checks
        )
        .unwrap();
        for (id, operation) in analysis.evaluation.operations {
            writeln!(output, "{id} {:?} left={:?} right={:?} proof={:?} zero_test={} non_negative={} in_index={}",
                operation.op, operation.left.bounds(), operation.right.bounds(), operation.mark.proof,
                operation.mark.zero_test, operation.mark.non_negative, operation.mark.in_index).unwrap();
        }
        for (id, counter) in analysis.counters {
            writeln!(output, "{id} {counter:?}").unwrap();
        }
    }
    output
}

/// The L2 workload's driver is a separate function body. The call result is
/// FULL; its counter proof comes solely from its own collection trip bound.
pub fn bsearch_driver() -> Kernel {
    Kernel {
        name: "bsearchAll",
        parameters: vec![],
        body: vec![
            set("hits", n(0)),
            each(
                "bsearch.keys",
                "key",
                Interval::FULL,
                vec![Statement::If(
                    cmp(Comparison::Ge, Expr::Barrier(vec![v("key")]), n(0)),
                    vec![add("bsearch.hits", "hits", n(1))],
                    vec![],
                )],
            ),
        ],
    }
}

pub struct Kernel {
    pub name: &'static str,
    pub parameters: Vec<&'static str>,
    pub body: Vec<Statement>,
}

impl Kernel {
    pub fn analyze(&self) -> Analysis {
        Analysis::run(&self.body, &self.parameters, &[])
    }
}

fn v(name: &str) -> Expr {
    Expr::Local(name.into())
}
fn n(value: i128) -> Expr {
    Expr::Literal(value)
}
fn bin(id: &str, op: IntOp, a: Expr, b: Expr) -> Expr {
    Expr::Binary(id.into(), op, Box::new(a), Box::new(b))
}
fn set(name: &str, value: Expr) -> Statement {
    Statement::Assign(name.into(), value)
}
fn add(id: &str, name: &str, value: Expr) -> Statement {
    Statement::Update {
        id: id.into(),
        target: name.into(),
        op: IntOp::Add,
        value,
    }
}
fn cmp(op: Comparison, a: Expr, b: Expr) -> Condition {
    Condition::Compare(op, a, b)
}
fn read(index: Expr) -> Expr {
    Expr::Read(Box::new(index))
}
fn access(index: Expr) -> Statement {
    Statement::Access {
        index,
        tail: vec![],
    }
}
fn range(
    id: &str,
    counter: &str,
    start: Expr,
    end: Expr,
    inclusive: bool,
    body: Vec<Statement>,
) -> Statement {
    Statement::Range {
        id: id.into(),
        counter: counter.into(),
        start,
        end,
        inclusive,
        body,
    }
}
fn each(id: &str, binding: &str, element: Interval, body: Vec<Statement>) -> Statement {
    Statement::ForEach {
        id: id.into(),
        binding: binding.into(),
        element,
        body,
    }
}
fn offset(prefix: &str, row: &str, col: &str) -> Expr {
    bin(
        &format!("{prefix}.add"),
        IntOp::Add,
        bin(&format!("{prefix}.mul"), IntOp::Mul, v(row), v("n")),
        v(col),
    )
}

pub fn all() -> Vec<Kernel> {
    use Comparison::*;
    use IntOp::*;
    vec![
        Kernel {
            name: "sum",
            parameters: vec![],
            body: vec![
                set("s", n(0)),
                each(
                    "values",
                    "x",
                    Interval::FULL,
                    vec![add("sum.add", "s", v("x"))],
                ),
            ],
        },
        Kernel {
            name: "sumBytes",
            parameters: vec![],
            body: vec![
                set("s", n(0)),
                each(
                    "bytes",
                    "x",
                    Interval::new(0, 255),
                    vec![add("sumBytes.add", "s", v("x"))],
                ),
            ],
        },
        Kernel {
            name: "dot",
            parameters: vec![],
            body: vec![
                set(
                    "n",
                    Expr::Math(
                        Math::Min,
                        Box::new(Expr::Source(Interval::LEN)),
                        Some(Box::new(Expr::Source(Interval::LEN))),
                    ),
                ),
                set("s", n(0)),
                range(
                    "dot.range",
                    "i",
                    n(0),
                    v("n"),
                    false,
                    vec![add(
                        "dot.add",
                        "s",
                        bin("dot.mul", Mul, read(v("i")), read(v("i"))),
                    )],
                ),
            ],
        },
        Kernel {
            name: "fib",
            parameters: vec!["n"],
            body: vec![
                Statement::If(cmp(Lt, v("n"), n(2)), vec![Statement::Exit], vec![]),
                Statement::Evaluate(bin(
                    "fib.add",
                    Add,
                    Expr::Barrier(vec![bin("fib.n1", Sub, v("n"), n(1))]),
                    Expr::Barrier(vec![bin("fib.n2", Sub, v("n"), n(2))]),
                )),
            ],
        },
        Kernel {
            name: "sieve",
            parameters: vec!["n"],
            body: vec![
                // Array.filled evaluates its length before allocation; the call
                // does not promise that n itself becomes a valid array index.
                Statement::Evaluate(Expr::Barrier(vec![bin("sieve.length", Add, v("n"), n(1))])),
                set("i", n(2)),
                Statement::While(
                    "sieve.outer".into(),
                    cmp(Le, bin("sieve.test", Mul, v("i"), v("i")), v("n")),
                    vec![
                        Statement::Evaluate(read(v("i"))),
                        Statement::If(
                            Condition::Unknown,
                            vec![
                                set("j", bin("sieve.square", Mul, v("i"), v("i"))),
                                Statement::While(
                                    "sieve.inner".into(),
                                    cmp(Le, v("j"), v("n")),
                                    vec![access(v("j")), add("sieve.j", "j", v("i"))],
                                ),
                            ],
                            vec![],
                        ),
                        add("sieve.i", "i", n(1)),
                    ],
                ),
                set("count", n(0)),
                range(
                    "sieve.count",
                    "k",
                    n(2),
                    v("n"),
                    true,
                    vec![
                        Statement::Evaluate(read(v("k"))),
                        Statement::If(
                            Condition::Unknown,
                            vec![add("sieve.count.add", "count", n(1))],
                            vec![],
                        ),
                    ],
                ),
            ],
        },
        Kernel {
            name: "format",
            parameters: vec!["n", "base"],
            body: vec![range(
                "format.range",
                "i",
                n(0),
                v("n"),
                false,
                vec![
                    set(
                        "value",
                        bin(
                            "format.add",
                            Add,
                            v("base"),
                            bin(
                                "format.rem",
                                Rem,
                                bin("format.mul", Mul, v("i"), n(7919)),
                                n(1000003),
                            ),
                        ),
                    ),
                    // Formatting/appending is active; integer inputs above have
                    // already been evaluated in the specified order.
                    Statement::Evaluate(Expr::Barrier(vec![v("value")])),
                ],
            )],
        },
        Kernel {
            name: "bsearch",
            parameters: vec!["key"],
            body: vec![
                set("lo", n(0)),
                set("hi", Expr::Source(Interval::LEN)),
                Statement::While(
                    "bsearch.loop".into(),
                    cmp(Lt, v("lo"), v("hi")),
                    vec![
                        set(
                            "mid",
                            bin(
                                "bsearch.mid",
                                Add,
                                v("lo"),
                                bin(
                                    "bsearch.div",
                                    WholeDiv,
                                    bin("bsearch.sub", Sub, v("hi"), v("lo")),
                                    n(2),
                                ),
                            ),
                        ),
                        Statement::If(
                            cmp(Lt, read(v("mid")), v("key")),
                            vec![set("lo", bin("bsearch.next", Add, v("mid"), n(1)))],
                            vec![set("hi", v("mid"))],
                        ),
                    ],
                ),
                Statement::If(
                    Condition::And(
                        Box::new(cmp(Lt, v("lo"), Expr::Source(Interval::LEN))),
                        Box::new(cmp(Eq, read(v("lo")), v("key"))),
                    ),
                    vec![],
                    vec![],
                ),
            ],
        },
        Kernel {
            name: "matmul",
            parameters: vec!["n"],
            body: vec![range(
                "matrix.i",
                "i",
                n(0),
                v("n"),
                false,
                vec![range(
                    "matrix.k",
                    "k",
                    n(0),
                    v("n"),
                    false,
                    vec![
                        Statement::Evaluate(read(offset("matrix.a", "i", "k"))),
                        range(
                            "matrix.j",
                            "j",
                            n(0),
                            v("n"),
                            false,
                            vec![
                                // Compound store checks c's index before the RHS.
                                // The saved index retains its in_index marks.
                                access(offset("matrix.c", "i", "j")),
                                Statement::Evaluate(read(offset("matrix.b", "k", "j"))),
                            ],
                        ),
                    ],
                )],
            )],
        },
    ]
}
