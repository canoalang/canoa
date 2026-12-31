//! The samples: programs of the M1 language as hand-made IR, with what they print and how they end. The snapshot
//! test prints each one; the target test compiles and runs each one.

use canoa_ir::{AssignOp, BinOp, CounterMark, FileIr, Intrinsic, ItemKind, Proof, Root, Vis};

use super::build::Piece::{H, T};
use super::build::*;

/// How a sample ends: the exit status, or a trap with its first line (status 70).
#[derive(Clone, Copy)]
pub(crate) enum End {
    Status(i32),
    Trap(&'static str),
}

pub(crate) struct Sample {
    pub(crate) name: &'static str,
    pub(crate) modules: fn() -> Vec<FileIr>,
    pub(crate) stdout: &'static str,
    pub(crate) end: End,
}

pub(crate) const SAMPLES: [Sample; 17] = [
    Sample {
        name: "hello",
        modules: hello,
        stdout: "hello, world\ntab\tquote\"back\\dollar$ \u{e9} \u{1f600}\n42\n-7\n0.5\ntrue\nx = 1 f = 2.5 b = false\n3\n12\n\n",
        end: End::Status(0),
    },
    Sample {
        name: "int_checked",
        modules: int_checked,
        stdout: "4\n10\n-21\n-2\n1\n1024\n-7\n3.5\nfalse\ntrue\ntrue\n9007199254740991\n-9007199254740991\n4\n-21\n10\n4\n4\n-21\n2147483648\n3\n1\n5\n7\n-9007199254740991\n",
        end: End::Status(0),
    },
    Sample {
        name: "float_ops",
        modules: float_ops,
        stdout: "1.25\n1.75\n-0.375\n-6\n0.29999999999999993\n2.25\n-1.5\nfalse\ntrue\n4.5\n4.5\ntrue\n3\n1.5\n-3\n2\n-2\n-2\n3\n1.4142135623730951\n1.7320508075688772\n0.30000000000000004\nInfinity\n-Infinity\nNaN\nNaN\nInfinity\n-Infinity\n0\n1e+21\n1e-7\n123456789012345680000\n5e-324\nNaN\n-Infinity\n2.5\n2.75\n2.25\n0.25\n3\n",
        end: End::Status(0),
    },
    Sample {
        name: "strings",
        modules: strings,
        stdout: "true\nfalse\ntrue\ntrue\ntrue\nabcabd\nxy1.5!\nnested in abc end\na0.30000000000000004b\nctl\u{1}bidi\u{202e}end$\nprice: $5\nx\ntrue\n0.5!\nconabccat\n\u{e9}\u{1f600} abc\ntrue\n",
        end: End::Status(0),
    },
    Sample {
        name: "control",
        modules: control,
        stdout: "1\n3\n5\n7\nj=0\nj=1\n-1\n0\n1\nzero\none\nmany\nmany\ntrue\ntrue\nfalse\ntrue\nfalse\n-1\n0\n1\n",
        end: End::Status(0),
    },
    Sample {
        name: "locals",
        modules: locals,
        stdout: "-1.25\n14\n16\n1\n10\n5\n11\n4\n10\n",
        end: End::Status(0),
    },
    Sample {
        name: "module_state",
        modules: module_state,
        stdout: "100\n3\n10\nhi $\n0.5\ntrue\nbefore\ninit table\n300\n300\n8\nt100\n",
        end: End::Status(0),
    },
    Sample {
        name: "calls_public",
        modules: calls_public,
        stdout: "3628800\n1.5\nhello canoa\n6\n",
        end: End::Status(0),
    },
    Sample {
        name: "imports",
        modules: imports,
        stdout: "15\n3\n2\nu3\nhey!\n",
        end: End::Status(0),
    },
    Sample {
        name: "main_int",
        modules: main_int,
        stdout: "exiting\n",
        end: End::Status(3),
    },
    Sample {
        name: "trap_overflow",
        modules: trap_overflow,
        stdout: "before\n",
        end: End::Trap("canoa: trap: integer overflow"),
    },
    Sample {
        name: "trap_division",
        modules: trap_division,
        stdout: "before\n",
        end: End::Trap("canoa: trap: division by zero"),
    },
    Sample {
        name: "trap_assert",
        modules: trap_assert,
        stdout: "before\n",
        end: End::Trap("canoa: trap: assertion failed"),
    },
    Sample {
        name: "trap_message",
        modules: trap_message,
        stdout: "before\n",
        end: End::Trap("canoa: trap: custom"),
    },
    Sample {
        name: "trap_status",
        modules: trap_status,
        stdout: "before\n",
        end: End::Trap("canoa: trap: conversion out of range"),
    },
    Sample {
        name: "trap_cycle",
        modules: trap_cycle,
        stdout: "before\n",
        end: End::Trap("canoa: trap: a is used while it is being initialized"),
    },
    Sample {
        name: "new_m1_forms",
        modules: new_m1_forms,
        stdout: "3\nright\n",
        end: End::Status(0),
    },
];

/// A module whose `main` is the given function body.
fn program(main: Body, returns: bool, stmts: Vec<canoa_ir::Stmt>) -> Vec<FileIr> {
    let result = if returns { INT } else { VOID };
    let main = main.func("main", Vis::Export, result, stmts);
    vec![module(
        "main",
        vec![ItemKind::Fn(main), main_item(0, returns)],
    )]
}

fn hello() -> Vec<FileIr> {
    let stmts = vec![
        print(text("hello, world")),
        print(text("tab\tquote\"back\\dollar$ \u{e9} \u{1f600}")),
        print(int(42)),
        print(int(-7)),
        print(float(0.5)),
        print(boolean(true)),
        print(template(vec![
            T("x = "),
            H(int(1)),
            T(" f = "),
            H(float(2.5)),
            T(" b = "),
            H(boolean(false)),
        ])),
        print(intrinsic(Intrinsic::StringConstruct, vec![float(3.0)])),
        print(intrinsic(Intrinsic::StringConstruct, vec![int(12)])),
        print(template(Vec::new())),
    ];
    program(Body::default(), false, stmts)
}

fn int_checked() -> Vec<FileIr> {
    let mut body = Body::default();
    let a = body.val("a", INT);
    let b = body.val("b", INT);
    let get = |id| body.get(id);
    let proved = |proof| mark(proof, false, false);
    let index = |proof| mark(proof, false, true);
    let stmts = vec![
        let_init(a, int(7)),
        let_init(b, int(-3)),
        print(bin(BinOp::Add, get(a), get(b))),
        print(bin(BinOp::Sub, get(a), get(b))),
        print(bin(BinOp::Mul, get(a), get(b))),
        print(div(get(a), get(b), true)),
        print(bin(BinOp::Rem, get(a), get(b))),
        print(bin(BinOp::Pow, int(2), int(10))),
        print(neg(get(a))),
        print(bin(BinOp::Div, get(a), int(2))),
        print(bin(BinOp::Lt, get(a), get(b))),
        print(bin(BinOp::Eq, get(a), int(7))),
        print(bin(BinOp::Ne, get(a), get(b))),
        print(intrinsic(Intrinsic::IntMAX, Vec::new())),
        print(int(-9_007_199_254_740_991)),
        print(bin_marked(BinOp::Add, get(a), get(b), proved(Proof::In53))),
        print(bin_marked(BinOp::Mul, get(a), get(b), proved(Proof::In32))),
        print(bin_marked(BinOp::Sub, get(a), get(b), proved(Proof::In53))),
        print(bin_marked(
            BinOp::Add,
            get(a),
            get(b),
            index(Proof::Checked),
        )),
        print(bin_marked(BinOp::Add, get(a), get(b), index(Proof::Index))),
        print(bin_marked(
            BinOp::Mul,
            get(a),
            get(b),
            index(Proof::Checked),
        )),
        print(bin_marked(BinOp::Mul, get(a), get(b), index(Proof::Index))),
        print(div(get(a), int(2), false)),
        print(bin_marked(
            BinOp::Rem,
            get(a),
            int(2),
            proved(Proof::NoCheck),
        )),
        print(neg(int(-5))),
        print(intrinsic(Intrinsic::IntConstruct, vec![get(a)])),
        print(intrinsic(Intrinsic::IntMIN, Vec::new())),
    ];
    program(body, false, stmts)
}

fn float_ops() -> Vec<FileIr> {
    let mut body = Body::default();
    let x = body.val("x", FLOAT);
    let y = body.val("y", FLOAT);
    let n = body.val("n", INT);
    let get = |id| body.get(id);
    let call1 = |key, value| intrinsic(key, vec![value]);
    let stmts = vec![
        let_init(x, float(1.5)),
        let_init(y, float(-0.25)),
        let_init(n, int(3)),
        print(bin(BinOp::Add, get(x), get(y))),
        print(bin(BinOp::Sub, get(x), get(y))),
        print(bin(BinOp::Mul, get(x), get(y))),
        print(bin(BinOp::Div, get(x), get(y))),
        print(bin(BinOp::Rem, get(x), float(0.4))),
        print(bin(BinOp::Pow, get(x), float(2.0))),
        print(neg(get(x))),
        print(bin(BinOp::Lt, get(x), get(y))),
        print(bin(BinOp::Eq, get(x), float(1.5))),
        print(bin(BinOp::Add, get(n), get(x))),
        print(bin(BinOp::Mul, get(x), get(n))),
        print(bin(BinOp::Ge, get(n), get(x))),
        print(call1(Intrinsic::FloatConstruct, get(n))),
        print(call1(Intrinsic::FloatConstruct, get(x))),
        print(call1(Intrinsic::MathFloor, float(-2.5))),
        print(call1(Intrinsic::MathCeil, get(x))),
        print(call1(Intrinsic::MathTrunc, float(-2.7))),
        print(call1(Intrinsic::MathRound, float(-2.5))),
        print(call1(Intrinsic::MathRound, float(2.5))),
        print(call1(Intrinsic::MathSqrt, float(2.0))),
        print(call1(Intrinsic::MathSqrt, get(n))),
        print(bin(BinOp::Add, float(0.1), float(0.2))),
        print(bin(BinOp::Div, float(1.0), float(0.0))),
        print(bin(BinOp::Div, float(-1.0), float(0.0))),
        print(bin(BinOp::Div, float(0.0), float(0.0))),
        print(intrinsic(Intrinsic::FloatNaN, Vec::new())),
        print(intrinsic(Intrinsic::FloatInfinity, Vec::new())),
        print(neg(intrinsic(Intrinsic::FloatInfinity, Vec::new()))),
        print(float(-0.0)),
        print(float(1e21)),
        print(float(1e-7)),
        print(float(123_456_789_012_345_680_000.0)),
        print(float(5e-324)),
        print(float(f64::NAN)),
        print(float(f64::NEG_INFINITY)),
        print(bin(BinOp::Mul, bin(BinOp::Add, get(x), get(y)), float(2.0))),
        print(bin(BinOp::Sub, get(x), bin(BinOp::Sub, get(y), float(1.0)))),
        print(bin(BinOp::Add, bin(BinOp::Add, get(x), get(y)), float(1.0))),
        print(bin(BinOp::Rem, bin(BinOp::Add, get(x), get(y)), float(1.0))),
        print(call1(Intrinsic::MathFloor, get(n))),
    ];
    program(body, false, stmts)
}

fn strings() -> Vec<FileIr> {
    // fn shout(s: string): string { return `${s}!` }
    let mut shout = Body::default();
    let s = shout.param("s", STRING);
    let stmts = vec![ret(Some(template(vec![H(shout.get(s)), T("!")])))];
    let shout = shout.func("shout", Vis::Private, STRING, stmts);

    let mut body = Body::default();
    let s = body.val("s", STRING);
    let t = body.val("t", STRING);
    let u = body.val("u", STRING);
    let w = body.var("w", STRING);
    let v = body.val("v", STRING);
    let get = |id| body.get(id);
    let stmts = vec![
        let_init(s, text("abc")),
        let_init(t, text("abd")),
        print(bin(BinOp::Lt, get(s), get(t))),
        print(bin(BinOp::Ge, get(s), get(t))),
        print(bin(BinOp::Eq, get(s), text("abc"))),
        print(bin(BinOp::Ne, get(s), get(t))),
        print(bin(BinOp::Lt, text("\u{ff5e}"), text("\u{1f600}"))),
        let_init(u, bin(BinOp::Add, get(s), get(t))),
        print(get(u)),
        let_init(w, text("x")),
        assign(Root::Local(w), Some(AssignOp::Add), text("y")),
        assign(
            Root::Local(w),
            Some(AssignOp::Add),
            template(vec![H(float(1.5)), T("!")]),
        ),
        print(get(w)),
        print(template(vec![
            T("nested "),
            H(template(vec![T("in "), H(get(s))])),
            T(" end"),
        ])),
        let_init(
            v,
            template(vec![
                T("a"),
                H(bin(BinOp::Add, float(0.1), float(0.2))),
                T("b"),
            ]),
        ),
        print(get(v)),
        print(text("ctl\u{1}bidi\u{202e}end$")),
        print(template(vec![T("price: $"), H(int(5))])),
        print(intrinsic(Intrinsic::StringConstruct, vec![text("x")])),
        print(intrinsic(Intrinsic::StringConstruct, vec![boolean(true)])),
        print(call(own(0), vec![template(vec![H(float(0.5))])], STRING)),
        print(bin(
            BinOp::Add,
            text("con"),
            bin(BinOp::Add, get(s), text("cat")),
        )),
        print(template(vec![T("\u{e9}\u{1f600} "), H(get(s))])),
        print(bin(
            BinOp::Eq,
            template(vec![T("a"), H(get(s))]),
            text("aabc"),
        )),
    ];
    let main = body.func("main", Vis::Export, VOID, stmts);
    vec![module(
        "main",
        vec![ItemKind::Fn(shout), ItemKind::Fn(main), main_item(1, false)],
    )]
}

fn control() -> Vec<FileIr> {
    // fn sign(n: int): int { if (n < 0) { return -1 } else if (n == 0) { return 0 } else { return 1 } }
    let mut sign = Body::default();
    let n = sign.param("n", INT);
    let stmts = vec![
        if_else(
            bin(BinOp::Lt, sign.get(n), int(0)),
            vec![ret(Some(int(-1)))],
            vec![if_else(
                bin(BinOp::Eq, sign.get(n), int(0)),
                vec![ret(Some(int(0)))],
                vec![ret(Some(int(1)))],
            )],
        ),
        unreachable_point(),
    ];
    let sign = sign.func("sign", Vis::Private, INT, stmts);

    let mut body = Body::default();
    let i = body.var("i", INT);
    let j = body.counter("j", CounterMark::Counter32);
    let k = body.counter("k", CounterMark::Counter64);
    let m = body.counter("m", CounterMark::Counter64);
    let p = body.val("p", BOOL);
    let q = body.val("q", BOOL);
    let outer = body.label(1);
    let get = |id| body.get(id);
    let is = |id, value| bin(BinOp::Eq, get(id), int(value));
    let stmts = vec![
        let_init(i, int(0)),
        while_loop(
            None,
            bin(BinOp::Lt, get(i), int(10)),
            vec![
                assign(Root::Local(i), Some(AssignOp::Add), int(1)),
                if_else(
                    bin(BinOp::Eq, bin(BinOp::Rem, get(i), int(2)), int(0)),
                    vec![cont(None)],
                    Vec::new(),
                ),
                if_else(bin(BinOp::Gt, get(i), int(7)), vec![brk(None)], Vec::new()),
                print(get(i)),
            ],
        ),
        while_loop(
            Some(outer),
            boolean(true),
            vec![for_range(
                None,
                j,
                (int(0), int(3), false),
                vec![
                    if_else(is(j, 2), vec![brk(Some(outer))], Vec::new()),
                    print(template(vec![T("j="), H(get(j))])),
                ],
            )],
        ),
        for_range(None, k, (int(-1), int(1), true), vec![print(get(k))]),
        for_range(
            None,
            m,
            (int(0), int(4), false),
            vec![if_else(
                is(m, 0),
                vec![print(text("zero"))],
                vec![if_else(
                    is(m, 1),
                    vec![print(text("one"))],
                    vec![print(text("many"))],
                )],
            )],
        ),
        let_init(p, boolean(true)),
        let_init(q, boolean(false)),
        print(and(get(p), not(get(q)))),
        print(or(get(p), and(get(q), get(q)))),
        print(and(or(get(p), get(q)), get(q))),
        print(not(and(get(p), get(q)))),
        print(not(is(i, 9))),
        print(call(own(0), vec![int(-5)], INT)),
        print(call(own(0), vec![int(0)], INT)),
        print(call(own(0), vec![int(9)], INT)),
    ];
    let main = body.func("main", Vis::Export, VOID, stmts);
    vec![module(
        "main",
        vec![ItemKind::Fn(sign), ItemKind::Fn(main), main_item(1, false)],
    )]
}

fn locals() -> Vec<FileIr> {
    // fn bump(x: int, by: int): int { x += by; x *= 2; return x }
    let mut bump = Body::default();
    let x = bump.param_changed("x", INT);
    let by = bump.param("by", INT);
    let stmts = vec![
        assign(Root::Local(x), Some(AssignOp::Add), bump.get(by)),
        assign(Root::Local(x), Some(AssignOp::Mul), int(2)),
        ret(Some(bump.get(x))),
    ];
    let bump = bump.func("bump", Vis::Private, INT, stmts);
    // fn half(v: float): float { return v / 2.0 }
    let mut half = Body::default();
    let v = half.param("v", FLOAT);
    let stmts = vec![ret(Some(bin(BinOp::Div, half.get(v), float(2.0))))];
    let half = half.func("half", Vis::Private, FLOAT, stmts);
    let nothing = Body::default().func("nothing", Vis::Private, VOID, Vec::new());

    let mut body = Body::default();
    let a = body.val("a", INT);
    let f = body.var("f", FLOAT);
    let m = body.var("m", INT);
    let r = body.val("r", INT);
    let g = body.val("g", FLOAT);
    let t1 = body.temp(1, INT);
    let keyword = body.val("object", INT);
    let get = |id| body.get(id);
    let in53 = mark(Proof::In53, false, false);
    let stmts = vec![
        let_init(a, int(10)),
        let_init(f, float(2.0)),
        assign(Root::Local(f), Some(AssignOp::Add), float(1.5)),
        assign(Root::Local(f), Some(AssignOp::Sub), get(a)),
        assign(Root::Local(f), Some(AssignOp::Mul), float(2.0)),
        assign(Root::Local(f), Some(AssignOp::Div), float(4.0)),
        assign(Root::Local(f), Some(AssignOp::Rem), float(2.0)),
        print(get(f)),
        let_init(m, int(17)),
        assign(Root::Local(m), Some(AssignOp::Rem), int(5)),
        assign(Root::Local(m), Some(AssignOp::Sub), int(7)),
        assign(Root::Local(m), Some(AssignOp::Mul), int(-3)),
        assign_marked(Root::Local(m), Some(AssignOp::Add), int(1), in53),
        assign_marked(Root::Local(m), Some(AssignOp::Sub), int(2), in53),
        print(get(m)),
        print(call(own(0), vec![int(5), int(3)], INT)),
        let_none(r),
        if_else(
            bin(BinOp::Gt, get(a), int(5)),
            vec![assign(Root::Local(r), None, int(1))],
            vec![assign(Root::Local(r), None, int(2))],
        ),
        print(get(r)),
        run(call(own(0), vec![int(1), int(1)], INT)),
        run(div(get(a), int(3), false)),
        let_init(g, get(a)),
        print(get(g)),
        print(call(own(1), vec![get(a)], FLOAT)),
        let_init(t1, bin(BinOp::Add, get(a), int(1))),
        print(get(t1)),
        let_init(keyword, int(4)),
        print(get(keyword)),
        run(call(own(2), Vec::new(), VOID)),
        assign(Root::Local(f), None, get(a)),
        print(get(f)),
    ];
    let main = body.func("main", Vis::Export, VOID, stmts);
    vec![module(
        "main",
        vec![
            ItemKind::Fn(bump),
            ItemKind::Fn(half),
            ItemKind::Fn(nothing),
            ItemKind::Fn(main),
            main_item(3, false),
        ],
    )]
}

fn module_state() -> Vec<FileIr> {
    let limit = || state(own(0), INT);
    // let table = { const base = LIMIT; print("init table"); return base * 3 }, a lazy cell
    let mut table = Body::default();
    let base = table.val("base", INT);
    let stmts = vec![
        let_init(base, limit()),
        print(text("init table")),
        ret(Some(bin(BinOp::Mul, table.get(base), int(3)))),
    ];
    let table = lazy_state("table", Vis::Private, INT, true, table, stmts);
    let lazy_text = lazy_state(
        "lazyText",
        Vis::Export,
        STRING,
        false,
        Body::default(),
        vec![ret(Some(template(vec![T("t"), H(limit())])))],
    );
    let counter = Root::State(own(2));
    let stmts = vec![
        print(limit()),
        print(state(own(1), INT)),
        assign(counter, Some(AssignOp::Add), int(5)),
        assign(counter, None, bin(BinOp::Mul, state(own(2), INT), int(2))),
        print(state(own(2), INT)),
        print(state(own(3), STRING)),
        print(state(own(4), FLOAT)),
        print(state(own(5), BOOL)),
        print(text("before")),
        print(state(own(6), INT)),
        print(state(own(6), INT)),
        assign(Root::State(own(6)), None, int(7)),
        assign(Root::State(own(6)), Some(AssignOp::Add), int(1)),
        print(state(own(6), INT)),
        print(state(own(7), STRING)),
    ];
    let main = Body::default().func("main", Vis::Export, VOID, stmts);
    vec![module(
        "main",
        vec![
            plain_state("LIMIT", Vis::Private, INT, false, int(100)),
            plain_state(
                "THREE",
                Vis::Private,
                INT,
                false,
                bin(BinOp::Add, int(1), int(2)),
            ),
            plain_state("counter", Vis::Private, INT, true, int(0)),
            plain_state("GREETING", Vis::Private, STRING, false, text("hi $")),
            plain_state("RATIO", Vis::Export, FLOAT, false, float(0.5)),
            plain_state("FLAG", Vis::Private, BOOL, false, boolean(true)),
            table,
            lazy_text,
            ItemKind::Fn(main),
            main_item(8, false),
        ],
    )]
}

fn calls_public() -> Vec<FileIr> {
    // fn fact(n: int): int { if (n <= 1) { return 1 } return n * fact(n - 1) }
    let mut fact = Body::default();
    let n = fact.param("n", INT);
    let stmts = vec![
        if_else(
            bin(BinOp::Le, fact.get(n), int(1)),
            vec![ret(Some(int(1)))],
            Vec::new(),
        ),
        ret(Some(bin(
            BinOp::Mul,
            fact.get(n),
            call(own(0), vec![bin(BinOp::Sub, fact.get(n), int(1))], INT),
        ))),
    ];
    let fact = fact.func("fact", Vis::Private, INT, stmts);
    // public fn add_twice(a: int, b: float): float { return a + b + b }
    let mut add = Body::default();
    let a = add.param("a", INT);
    let b = add.param("b", FLOAT);
    let stmts = vec![ret(Some(bin(
        BinOp::Add,
        bin(BinOp::Add, add.get(a), add.get(b)),
        add.get(b),
    )))];
    let add = add.func("add_twice", Vis::Public, FLOAT, stmts);
    // public fn greet(name: string) { print(`hello ${name}`) }
    let mut greet = Body::default();
    let name = greet.param("name", STRING);
    let stmts = vec![print(template(vec![T("hello "), H(greet.get(name))]))];
    let greet = greet.func("greet", Vis::Public, VOID, stmts);
    // export fn twice(x: float): float { return x * 2.0 }
    let mut twice = Body::default();
    let x = twice.param("x", FLOAT);
    let stmts = vec![ret(Some(bin(BinOp::Mul, twice.get(x), float(2.0))))];
    let twice = twice.func("twice", Vis::Export, FLOAT, stmts);
    // public fn fail(message: string): never { trap(message) }
    let mut fail = Body::default();
    let message = fail.param("message", STRING);
    let stmts = vec![run(intrinsic(Intrinsic::CoreTrap, vec![fail.get(message)]))];
    let fail = fail.func("fail", Vis::Public, NEVER, stmts);

    let stmts = vec![
        print(call(own(0), vec![int(10)], INT)),
        print(call(own(1), vec![int(1), float(0.25)], FLOAT)),
        run(call(own(2), vec![text("canoa")], VOID)),
        print(call(own(3), vec![int(3)], FLOAT)),
        if_else(
            boolean(false),
            vec![run(call(own(4), vec![text("never")], NEVER))],
            Vec::new(),
        ),
    ];
    let main = Body::default().func("main", Vis::Export, VOID, stmts);
    vec![module(
        "main",
        vec![
            ItemKind::Fn(fact),
            ItemKind::Fn(add),
            ItemKind::Fn(greet),
            ItemKind::Fn(twice),
            ItemKind::Fn(fail),
            ItemKind::Fn(main),
            main_item(5, false),
        ],
    )]
}

fn imports() -> Vec<FileIr> {
    const UTIL: &str = "lib/util";
    // export fn scale(x: int): int { return x * FACTOR }
    let mut scale = Body::default();
    let x = scale.param("x", INT);
    let stmts = vec![ret(Some(bin(BinOp::Mul, scale.get(x), state(own(1), INT))))];
    let scale = scale.func("scale", Vis::Export, INT, stmts);
    // public fn shout(s: string): string { return `${s}!` }
    let mut shout = Body::default();
    let s = shout.param("s", STRING);
    let stmts = vec![ret(Some(template(vec![H(shout.get(s)), T("!")])))];
    let shout = shout.func("shout", Vis::Public, STRING, stmts);
    let util = module(
        UTIL,
        vec![
            ItemKind::Fn(scale),
            plain_state("FACTOR", Vis::Export, INT, false, int(3)),
            plain_state("hits", Vis::Export, INT, true, int(0)),
            lazy_state(
                "lazy_name",
                Vis::Export,
                STRING,
                false,
                Body::default(),
                vec![ret(Some(template(vec![T("u"), H(state(own(1), INT))])))],
            ),
            ItemKind::Fn(shout),
        ],
    );
    let others = vec![
        other_fn(UTIL, "scale", Vis::Export, &[("x", INT)], INT),
        other_state(UTIL, "FACTOR", INT, false, true),
        other_state(UTIL, "hits", INT, true, true),
        other_state(UTIL, "lazy_name", STRING, false, false),
        other_fn(UTIL, "shout", Vis::Public, &[("s", STRING)], STRING),
    ];
    let stmts = vec![
        print(call(other(0), vec![int(5)], INT)),
        print(state(other(1), INT)),
        assign(Root::State(other(2)), Some(AssignOp::Add), int(2)),
        print(state(other(2), INT)),
        print(state(other(3), STRING)),
        print(call(other(4), vec![text("hey")], STRING)),
    ];
    let main = Body::default().func("main", Vis::Export, VOID, stmts);
    let main = module_with(
        "main",
        others,
        vec![ItemKind::Fn(main), main_item(0, false)],
    );
    vec![util, main]
}

fn main_int() -> Vec<FileIr> {
    program(
        Body::default(),
        true,
        vec![print(text("exiting")), ret(Some(int(3)))],
    )
}

fn trap_overflow() -> Vec<FileIr> {
    let mut body = Body::default();
    let big = body.val("big", INT);
    let stmts = vec![
        let_init(big, int(9_007_199_254_740_991)),
        print(text("before")),
        print(bin(BinOp::Add, body.get(big), int(1))),
    ];
    program(body, false, stmts)
}

fn trap_division() -> Vec<FileIr> {
    let mut body = Body::default();
    let zero = body.val("zero", INT);
    let stmts = vec![
        let_init(zero, int(0)),
        print(text("before")),
        print(div(int(7), body.get(zero), true)),
    ];
    program(body, false, stmts)
}

fn trap_assert() -> Vec<FileIr> {
    let mut body = Body::default();
    let one = body.val("one", INT);
    let stmts = vec![
        let_init(one, int(1)),
        print(text("before")),
        run(intrinsic(
            Intrinsic::CoreAssert,
            vec![bin(BinOp::Gt, body.get(one), int(2)), text("not written")],
        )),
        print(text("after")),
    ];
    program(body, false, stmts)
}

fn trap_message() -> Vec<FileIr> {
    let stmts = vec![
        print(text("before")),
        run(intrinsic(
            Intrinsic::CoreTrap,
            vec![text("custom\nsecond line")],
        )),
    ];
    program(Body::default(), false, stmts)
}

fn trap_status() -> Vec<FileIr> {
    program(
        Body::default(),
        true,
        vec![print(text("before")), ret(Some(int(256)))],
    )
}

fn trap_cycle() -> Vec<FileIr> {
    // const a = b + 1; const b = a + 1, two lazy cells
    let cell = |name, other_cell| {
        lazy_state(
            name,
            Vis::Private,
            INT,
            false,
            Body::default(),
            vec![ret(Some(bin(
                BinOp::Add,
                state(own(other_cell), INT),
                int(1),
            )))],
        )
    };
    let stmts = vec![print(text("before")), print(state(own(0), INT))];
    let main = Body::default().func("main", Vis::Export, VOID, stmts);
    vec![module(
        "main",
        vec![
            cell("a", 1),
            cell("b", 0),
            ItemKind::Fn(main),
            main_item(2, false),
        ],
    )]
}

fn new_m1_forms() -> Vec<FileIr> {
    let conditional = canoa_ir::Expr {
        kind: canoa_ir::ExprKind::Cond {
            cond: Box::new(boolean(false)),
            then: Box::new(text("wrong")),
            els: Box::new(text("right")),
        },
        ..text("")
    };
    let scope = canoa_ir::Stmt {
        split: false,
        origin: at(),
        kind: canoa_ir::StmtKind::Scope(canoa_ir::Block {
            stmts: vec![
                canoa_ir::Stmt {
                    split: false,
                    origin: at(),
                    kind: canoa_ir::StmtKind::Drop(text("ignored")),
                },
                print(intrinsic(Intrinsic::StringCount, vec![text("a😀é")])),
                print(conditional),
            ],
        }),
    };
    program(Body::default(), false, vec![scope])
}
