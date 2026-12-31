//! Snapshot tests of the printer (TEST2). Each case is the IR of one construct, made by hand after `legalize` for
//! Swift, with a `main` that prints what the construct gives; `target_tests` compiles and runs every case.

use canoa_base::{IdVec, Span, Target};
use canoa_ir::{
    Arg, AssignOp, BinOp, Block, Call, Callee, EmitOptions, Expr, ExprKind, FileIr, Func,
    Intrinsic, Isolation, Item, ItemId, ItemKind, ItemRef, LabelId, Lit, Local, LocalId, LocalKind,
    LocalRepr, LowerOptions, MainFn, MapKind, Name, OpMark, Origin, Param, ParamMode, Place, Proof,
    RangeExpr, Root, Scratch, SourceInfo, StateCell, StateInit, Stmt, StmtKind, StoreMark,
    TempPrefix, Template, TemplatePart, Type, TypeClass, TypeId, UnOp, Use, Vis,
};
use expect_test::{Expect, expect};

use crate::{emit, print_api, project_files};

pub(crate) const VOID: TypeId = TypeId(0);
pub(crate) const NEVER: TypeId = TypeId(1);
pub(crate) const BOOL: TypeId = TypeId(2);
pub(crate) const INT: TypeId = TypeId(3);
pub(crate) const FLOAT: TypeId = TypeId(4);
pub(crate) const STRING: TypeId = TypeId(5);

const AT: Origin = Origin::Source(Span { start: 0, end: 1 });

/// The marks of an operation that needs no check, and of a checked one.
const PLAIN: OpMark = OpMark {
    proof: Proof::NoCheck,
    zero_test: false,
    non_negative: false,
    in_index: false,
};
const CHECKED: OpMark = OpMark {
    proof: Proof::Checked,
    zero_test: true,
    non_negative: false,
    in_index: false,
};

fn proof(proof: Proof) -> OpMark {
    OpMark { proof, ..PLAIN }
}

/// A module in the making. Item `n` stands on source line `n + 1`.
struct Module {
    ir: FileIr,
}

impl Module {
    fn new(module: &str) -> Module {
        let mut types = IdVec::new();
        let mut classes = IdVec::new();
        for ty in [
            Type::Void,
            Type::Never,
            Type::Bool,
            Type::Int,
            Type::Float,
            Type::String,
        ] {
            types.push(ty);
            classes.push(TypeClass::Plain);
        }
        let off = false;
        Module {
            ir: FileIr {
                foreign_imports: Vec::new(),
                raw: Vec::new(),
                spawns: false,
                tests: Vec::new(),
                module: module.into(),
                source: SourceInfo {
                    file: format!("src/{module}.cn").into(),
                    line_starts: (0..100).map(|line| line * 10).collect(),
                },
                options: LowerOptions {
                    ownership: off,
                    conservative_facts: off,
                    interval_proof: off,
                    chain_nodes: off,
                    builders: off,
                    append_forms: off,
                    primitive_lists: off,
                    kotlin_inline: off,
                    tests: off,
                    probe: off,
                },
                types,
                classes,
                decls: Default::default(),
                shapes: Default::default(),
                others: IdVec::new(),
                imports: Vec::new(),
                reexports: Vec::new(),
                items: Vec::new(),
                copies: Vec::new(),
                copy_fns: Vec::new(),
                proved_by_facts: Default::default(),
                counted_results: Default::default(),
                place_changes: Default::default(),
                unchanged: Default::default(),
                warnings: Vec::new(),
                legal_for: Some(Target::Swift),
            },
        }
    }

    fn item(&mut self, kind: ItemKind) -> ItemId {
        let n = u32::try_from(self.ir.items.len()).expect("a small module");
        self.ir.items.push(Item {
            attrs: Vec::new(),
            cfg: None,
            kind,
            origin: Origin::Source(Span::new(n * 10, n * 10 + 5)),
        });
        ItemId(n)
    }

    fn func(&mut self, f: Func) -> ItemId {
        self.item(ItemKind::Fn(f))
    }

    fn state(&mut self, name: &str, vis: Vis, ty: TypeId, is_let: bool, init: Expr) -> ItemId {
        self.item(ItemKind::State(StateCell {
            name: user(name),
            vis,
            ty,
            is_let,
            init: StateInit::Constant(init),
            owner: None,
            locals: IdVec::new(),
            labels: Default::default(),
        }))
    }

    /// `main` and the start function of MOD3.
    fn main(mut self, f: Func) -> FileIr {
        let returns_int = f.result == INT;
        let is_async = f.is_async;
        let main = self.func(f);
        self.item(ItemKind::Main(MainFn {
            main,
            takes_args: false,
            returns_int,
            is_async,
        }));
        self.ir
    }
}

fn user(name: &str) -> Name {
    Name::User(name.into())
}

/// A function in the making.
struct FnB {
    locals: IdVec<LocalId, Local>,
    labels: IdVec<LabelId, Name>,
    params: Vec<Param>,
}

impl FnB {
    fn new() -> FnB {
        FnB {
            locals: IdVec::new(),
            labels: IdVec::new(),
            params: Vec::new(),
        }
    }

    fn local(&mut self, name: Name, ty: TypeId, kind: LocalKind) -> LocalId {
        self.locals.push(Local {
            name,
            ty,
            kind,
            repr: LocalRepr::Plain,
            changed: false,
            unused: false,
            counter: None,
            origin: AT,
        })
    }

    fn param(&mut self, name: &str, ty: TypeId) -> LocalId {
        let local = self.local(user(name), ty, LocalKind::Param);
        self.params.push(Param {
            local,
            mode: ParamMode::Read,
        });
        local
    }

    fn var(&mut self, name: &str, ty: TypeId) -> LocalId {
        self.local(user(name), ty, LocalKind::Let)
    }

    fn changed(&mut self, name: &str, ty: TypeId) -> LocalId {
        let local = self.var(name, ty);
        self.locals[local].changed = true;
        local
    }

    /// The writer of a template value on Swift (row 18): `cn_w<n>`.
    fn writer(&mut self, n: u32) -> LocalId {
        let local = self.local(
            Name::Temp {
                prefix: TempPrefix::W,
                n,
            },
            STRING,
            LocalKind::Temp,
        );
        self.locals[local].changed = true;
        self.locals[local].repr = LocalRepr::Builder;
        local
    }

    fn label(&mut self, n: u32) -> LabelId {
        self.labels.push(Name::Label(n))
    }

    fn get(&self, local: LocalId) -> Expr {
        ex(
            ExprKind::Use {
                place: place(local),
                how: Use::Read,
            },
            self.locals[local].ty,
        )
    }

    fn moved(&self, local: LocalId) -> Expr {
        ex(
            ExprKind::Use {
                place: place(local),
                how: Use::Store(StoreMark::Move),
            },
            self.locals[local].ty,
        )
    }

    fn build(
        self,
        name: &str,
        vis: Vis,
        isolation: Isolation,
        result: TypeId,
        body: Vec<Stmt>,
    ) -> Func {
        Func {
            type_params: Vec::new(),
            name: user(name),
            vis,
            params: self.params,
            result,
            is_async: false,
            isolation,
            kotlin_inline: false,
            recursive: false,
            entry: Default::default(),
            native: None,
            owner: None,
            method: false,
            locals: self.locals,
            labels: self.labels,
            body: Block { stmts: body },
        }
    }

    /// `export fn main()` on the main actor.
    fn main(self, body: Vec<Stmt>) -> Func {
        self.build("main", Vis::Export, Isolation::MainActor, VOID, body)
    }

    /// The statements of row 18 for a template value: `let cn_w<n> = ""` and `cn_w<n> += <template>`.
    fn hoist(&mut self, n: u32, template: Expr) -> (LocalId, [Stmt; 2]) {
        let w = self.writer(n);
        let stmts = [
            st(StmtKind::Let {
                local: w,
                init: Some(text("")),
            }),
            update(w, AssignOp::Add, template, PLAIN),
        ];
        (w, stmts)
    }
}

fn place(local: LocalId) -> Place {
    Place {
        steps: Vec::new(),
        root: Root::Local(local),
    }
}

fn ex(kind: ExprKind, ty: TypeId) -> Expr {
    Expr {
        kind,
        ty,
        origin: AT,
    }
}

fn int(n: i64) -> Expr {
    ex(ExprKind::Lit(Lit::Int(n.into())), INT)
}

fn float(x: f64) -> Expr {
    ex(ExprKind::Lit(Lit::Float(x)), FLOAT)
}

fn text(s: &str) -> Expr {
    ex(ExprKind::Lit(Lit::Str(s.into())), STRING)
}

fn boolean(b: bool) -> Expr {
    ex(ExprKind::Lit(Lit::Bool(b)), BOOL)
}

fn bin(op: BinOp, lhs: Expr, rhs: Expr, mark: OpMark) -> Expr {
    let ty = match op {
        BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => BOOL,
        BinOp::Div if lhs.ty == INT => FLOAT,
        _ => lhs.ty,
    };
    let kind = ExprKind::Binary {
        op,
        lhs: Box::new(lhs),
        rhs: Box::new(rhs),
        mark,
        scratch: Scratch::default(),
    };
    ex(kind, ty)
}

fn unary(op: UnOp, operand: Expr) -> Expr {
    let ty = operand.ty;
    let kind = ExprKind::Unary {
        op,
        operand: Box::new(operand),
        mark: PLAIN,
        scratch: Scratch::default(),
    };
    ex(kind, ty)
}

fn calls(callee: Callee, args: Vec<Expr>, ty: TypeId, mark: OpMark) -> Expr {
    let call = Call {
        callee,
        type_args: Vec::new(),
        hidden: Vec::new(),
        args: args.into_iter().map(Arg::Value).collect(),
        mark,
        fit_test: false,
        scratch: Scratch::default(),
    };
    ex(ExprKind::call(call), ty)
}

fn call(item: ItemId, args: Vec<Expr>, ty: TypeId) -> Expr {
    calls(Callee::Fn(ItemRef::Own(item)), args, ty, PLAIN)
}

fn key(key: Intrinsic, args: Vec<Expr>, ty: TypeId) -> Expr {
    calls(Callee::Intrinsic(key), args, ty, PLAIN)
}

fn template(parts: Vec<TemplatePart>) -> Expr {
    let template = Template {
        parts,
        scratch: Scratch::default(),
    };
    ex(ExprKind::template(template), STRING)
}

fn part(s: &str) -> TemplatePart {
    TemplatePart::Text(s.into())
}

fn hole(e: Expr) -> TemplatePart {
    TemplatePart::Hole(e)
}

fn st(kind: StmtKind) -> Stmt {
    Stmt {
        kind,
        origin: AT,
        split: false,
    }
}

fn print(e: Expr) -> Stmt {
    st(StmtKind::Expr(key(Intrinsic::CorePrint, vec![e], VOID)))
}

fn let_(local: LocalId, init: Expr) -> Stmt {
    st(StmtKind::Let {
        local,
        init: Some(init),
    })
}

fn set(local: LocalId, value: Expr) -> Stmt {
    st(StmtKind::Assign {
        place: place(local),
        op: None,
        value,
        mark: PLAIN,
        scratch: Scratch::default(),
    })
}

fn update(local: LocalId, op: AssignOp, value: Expr, mark: OpMark) -> Stmt {
    st(StmtKind::Assign {
        place: place(local),
        op: Some(op),
        value,
        mark,
        scratch: Scratch::default(),
    })
}

fn ret(value: Expr) -> Stmt {
    st(StmtKind::Return(Some(value)))
}

fn if_(cond: Expr, then: Vec<Stmt>, els: Vec<Stmt>) -> Stmt {
    st(StmtKind::If {
        cond,
        then: Block { stmts: then },
        els: Block { stmts: els },
    })
}

/// A case: the IR, and what the compiled program writes and returns.
pub(crate) struct Case {
    pub(crate) name: &'static str,
    pub(crate) ir: fn() -> FileIr,
    pub(crate) stdout: &'static str,
    pub(crate) status: i32,
    /// The first line of standard error; empty when the program writes none.
    pub(crate) stderr: &'static str,
}

pub(crate) const CASES: &[Case] = &[
    Case {
        name: "aligned_forms",
        ir: aligned_forms,
        stdout: "3\n7\n42\nleft\nright\ntrue\n",
        status: 0,
        stderr: "",
    },
    Case {
        name: "hello",
        ir: hello,
        stdout: "hello, \"world\"\n42\n0.30000000000000004\ntrue\n",
        status: 0,
        stderr: "",
    },
    Case {
        name: "int_forms",
        ir: int_forms,
        stdout: "5\n9\n-14\n5\n9\n-14\n5\n-14\n5\n-14\n-7\n-3.5\n-3\n-3\n1\n1\n343\n-9007199254740991\n\
                 9007199254740991\n15\n45\n",
        status: 0,
        stderr: "",
    },
    Case {
        name: "comparisons",
        ir: comparisons,
        stdout: "false\ntrue\ntrue\ntrue\nfalse\nfalse\nfalse\nfalse\nfalse\ntrue\nfalse\ntrue\ntrue\nfalse\ntrue\n\
                 true\nfalse\n",
        status: 0,
        stderr: "",
    },
    Case {
        name: "floats",
        ir: floats,
        stdout: "9.5\n0.875\n1.5\n-1.5\n30.25\n2.345207879911715\nNaN\nNaN\nInfinity\n-Infinity\n-Infinity\n\
                 5e-324\n1e+21\n1e-7\n123456789012345680000\n3.5\nfalse\ntrue\n",
        status: 0,
        stderr: "",
    },
    Case {
        name: "rounding",
        ir: rounding,
        stdout: "-3\n-2\n-2\n-2\n2\n3\n2\n3\n0\n1\n0\n0\n",
        status: 0,
        stderr: "",
    },
    Case {
        name: "strings",
        ir: strings,
        stdout: "tab\there \"q\" back\\slash\nbell\u{7}|nul\0|del\u{7f}|bidi\u{202e}x\u{202c}|\u{e9}\u{1F600}|\u{301}x\n\
                 abtab\there \"q\" back\\slash\n42\n1.5\ntrue\nx\n",
        status: 0,
        stderr: "",
    },
    Case {
        name: "templates",
        ir: templates,
        stdout: "sold 3 of tea: 0.5 true (nested 4)\na 1 b 2.5 c false d\nno holes\njust text\nok=true\nok=true again\n",
        status: 0,
        stderr: "",
    },
    Case {
        name: "interpolation",
        ir: interpolation,
        stdout: "#-3 \"q\" \\(n)\ttea (nested -2)\n42\n",
        status: 0,
        stderr: "",
    },
    Case {
        name: "control",
        ir: control,
        stdout: "negative\nzero\npositive\n1\n3\n5\n7\n0\n1\n2\ntick\ntick\n10\n",
        status: 0,
        stderr: "",
    },
    Case {
        name: "locals",
        ir: locals,
        stdout: "hey!\nside\n13\n5\n",
        status: 0,
        stderr: "",
    },
    Case {
        name: "public_fn",
        ir: public_fn,
        stdout: "12\n64\n",
        status: 0,
        stderr: "",
    },
    Case {
        name: "state",
        ir: state,
        stdout: "true\ntrue\ntrue\nfalse\n3\n42\n",
        status: 0,
        stderr: "",
    },
    Case {
        name: "keywords",
        ir: keywords,
        stdout: "5\n",
        status: 0,
        stderr: "",
    },
    Case {
        name: "main_int",
        ir: main_int,
        stdout: "exit with 3\n",
        status: 3,
        stderr: "",
    },
    Case {
        name: "trap_overflow",
        ir: trap_overflow,
        stdout: "before\n",
        status: 70,
        stderr: "canoa: trap: integer overflow",
    },
    Case {
        name: "trap_division",
        ir: trap_division,
        stdout: "before\n",
        status: 70,
        stderr: "canoa: trap: division by zero",
    },
    Case {
        name: "trap_assert",
        ir: trap_assert,
        stdout: "before\n",
        status: 70,
        stderr: "canoa: trap: assertion failed",
    },
    Case {
        name: "trap_message",
        ir: trap_message,
        stdout: "before\n",
        status: 70,
        stderr: "canoa: trap: the message",
    },
    Case {
        name: "trap_conversion",
        ir: trap_conversion,
        stdout: "before\n",
        status: 70,
        stderr: "canoa: trap: conversion out of range",
    },
    Case {
        name: "trap_status",
        ir: trap_status,
        stdout: "before\n",
        status: 70,
        stderr: "canoa: trap: conversion out of range",
    },
    Case {
        name: "unreachable",
        ir: unreachable,
        stdout: "5\n",
        status: 0,
        stderr: "",
    },
];

fn hello() -> FileIr {
    let m = Module::new("hello");
    let main = FnB::new().main(vec![
        print(text("hello, \"world\"")),
        print(int(42)),
        print(bin(BinOp::Add, float(0.1), float(0.2), PLAIN)),
        print(boolean(true)),
    ]);
    m.main(main)
}

fn int_forms() -> FileIr {
    let mut m = Module::new("int_forms");
    let mut f = FnB::new();
    let (a, b) = (f.param("a", INT), f.param("b", INT));
    let index = |p: Proof| OpMark {
        in_index: true,
        ..proof(p)
    };
    let zero_test = OpMark {
        zero_test: true,
        ..PLAIN
    };
    let body = vec![
        print(bin(BinOp::Add, f.get(a), f.get(b), CHECKED)),
        print(bin(BinOp::Sub, f.get(a), f.get(b), CHECKED)),
        print(bin(BinOp::Mul, f.get(a), f.get(b), CHECKED)),
        print(bin(BinOp::Add, f.get(a), f.get(b), proof(Proof::In53))),
        print(bin(BinOp::Sub, f.get(a), f.get(b), proof(Proof::In32))),
        print(bin(BinOp::Mul, f.get(a), f.get(b), proof(Proof::In53))),
        print(bin(BinOp::Add, f.get(a), f.get(b), index(Proof::Index))),
        print(bin(BinOp::Mul, f.get(a), f.get(b), index(Proof::Index))),
        print(bin(BinOp::Add, f.get(a), f.get(b), index(Proof::Checked))),
        print(bin(BinOp::Mul, f.get(a), f.get(b), index(Proof::Checked))),
        print(unary(UnOp::Neg, f.get(a))),
        print(bin(BinOp::Div, f.get(a), f.get(b), PLAIN)),
        print(calls(
            Callee::Intrinsic(Intrinsic::IntDiv),
            vec![f.get(a), f.get(b)],
            INT,
            zero_test,
        )),
        print(key(Intrinsic::IntDiv, vec![f.get(a), f.get(b)], INT)),
        print(bin(BinOp::Rem, f.get(a), f.get(b), zero_test)),
        print(bin(BinOp::Rem, f.get(a), f.get(b), PLAIN)),
        print(bin(BinOp::Pow, f.get(a), int(3), CHECKED)),
        print(key(Intrinsic::IntMIN, vec![], INT)),
        print(key(Intrinsic::IntMAX, vec![], INT)),
        print(bin(
            BinOp::Mul,
            unary(UnOp::Neg, bin(BinOp::Add, f.get(a), f.get(b), CHECKED)),
            int(-3),
            CHECKED,
        )),
        print(bin(
            BinOp::Mul,
            bin(BinOp::Add, f.get(a), f.get(b), proof(Proof::In53)),
            bin(BinOp::Sub, f.get(a), f.get(b), proof(Proof::In53)),
            proof(Proof::In53),
        )),
    ];
    let forms = m.func(f.build("forms", Vis::Private, Isolation::Nonisolated, VOID, body));
    let main = FnB::new().main(vec![st(StmtKind::Expr(call(
        forms,
        vec![int(7), int(-2)],
        VOID,
    )))]);
    m.main(main)
}

fn comparisons() -> FileIr {
    let mut m = Module::new("comparisons");
    let mut f = FnB::new();
    let (a, b) = (f.param("a", INT), f.param("b", INT));
    let x = f.param("x", FLOAT);
    let (s, t) = (f.param("s", STRING), f.param("t", STRING));
    let p = f.param("p", BOOL);
    let mut body: Vec<Stmt> = [
        BinOp::Eq,
        BinOp::Ne,
        BinOp::Lt,
        BinOp::Le,
        BinOp::Gt,
        BinOp::Ge,
    ]
    .into_iter()
    .map(|op| print(bin(op, f.get(a), f.get(b), PLAIN)))
    .collect();
    body.extend([
        print(bin(BinOp::Eq, f.get(x), f.get(x), PLAIN)),
        print(bin(BinOp::Lt, f.get(x), float(1.5), PLAIN)),
        print(bin(BinOp::Eq, f.get(s), f.get(t), PLAIN)),
        print(bin(BinOp::Ne, f.get(s), f.get(t), PLAIN)),
        print(bin(BinOp::Lt, f.get(s), f.get(t), PLAIN)),
        print(bin(BinOp::Ge, f.get(s), f.get(t), PLAIN)),
        print(bin(BinOp::Eq, f.get(p), boolean(true), PLAIN)),
        print(unary(UnOp::Not, f.get(p))),
        print(ex(
            ExprKind::And(
                Box::new(f.get(p)),
                Box::new(bin(BinOp::Lt, f.get(a), f.get(b), PLAIN)),
            ),
            BOOL,
        )),
        print(ex(
            ExprKind::Or(Box::new(f.get(p)), Box::new(unary(UnOp::Not, f.get(p)))),
            BOOL,
        )),
        print(unary(UnOp::Not, bin(BinOp::Lt, f.get(a), f.get(b), PLAIN))),
    ]);
    let compare = m.func(f.build("compare", Vis::Private, Isolation::Nonisolated, VOID, body));
    let args = vec![
        int(1),
        int(2),
        key(Intrinsic::FloatNaN, vec![], FLOAT),
        text("\u{e9}"),
        text("e\u{301}"),
        boolean(true),
    ];
    let main = FnB::new().main(vec![st(StmtKind::Expr(call(compare, args, VOID)))]);
    m.main(main)
}

fn floats() -> FileIr {
    let mut m = Module::new("floats");
    let mut f = FnB::new();
    let (x, y) = (f.param("x", FLOAT), f.param("y", FLOAT));
    let body = vec![
        print(bin(
            BinOp::Add,
            f.get(x),
            bin(BinOp::Mul, f.get(y), float(2.0), PLAIN),
            PLAIN,
        )),
        print(bin(
            BinOp::Div,
            bin(BinOp::Sub, f.get(x), f.get(y), PLAIN),
            float(4.0),
            PLAIN,
        )),
        print(bin(BinOp::Rem, f.get(x), f.get(y), PLAIN)),
        print(bin(BinOp::Rem, unary(UnOp::Neg, f.get(x)), f.get(y), PLAIN)),
        print(bin(BinOp::Pow, f.get(x), f.get(y), PLAIN)),
        print(key(Intrinsic::MathSqrt, vec![f.get(x)], FLOAT)),
        print(key(Intrinsic::MathSqrt, vec![float(-4.0)], FLOAT)),
        print(key(Intrinsic::FloatNaN, vec![], FLOAT)),
        print(key(Intrinsic::FloatInfinity, vec![], FLOAT)),
        print(unary(
            UnOp::Neg,
            key(Intrinsic::FloatInfinity, vec![], FLOAT),
        )),
        print(bin(BinOp::Div, float(1.0), float(-0.0), PLAIN)),
        print(float(5e-324)),
        print(float(1e21)),
        print(float(1e-7)),
        print(float(123_456_789_012_345_680_000.0)),
        print(bin(
            BinOp::Div,
            key(Intrinsic::FloatConstruct, vec![int(7)], FLOAT),
            float(2.0),
            PLAIN,
        )),
        print(bin(BinOp::Eq, f.get(x), f.get(y), PLAIN)),
        print(bin(BinOp::Ne, f.get(x), f.get(y), PLAIN)),
    ];
    let forms = m.func(f.build("forms", Vis::Private, Isolation::Nonisolated, VOID, body));
    let main = FnB::new().main(vec![st(StmtKind::Expr(call(
        forms,
        vec![float(5.5), float(2.0)],
        VOID,
    )))]);
    m.main(main)
}

fn rounding() -> FileIr {
    let mut m = Module::new("rounding");
    let mut f = FnB::new();
    let x = f.param("x", FLOAT);
    let body = [
        Intrinsic::MathFloor,
        Intrinsic::MathCeil,
        Intrinsic::MathTrunc,
        Intrinsic::MathRound,
    ]
    .into_iter()
    .map(|k| print(key(k, vec![f.get(x)], INT)))
    .collect();
    let round = m.func(f.build("round", Vis::Private, Isolation::Nonisolated, VOID, body));
    let main = FnB::new().main(
        [-2.5, 2.5, 0.499_999_999_999_999_94]
            .into_iter()
            .map(|x| st(StmtKind::Expr(call(round, vec![float(x)], VOID))))
            .collect(),
    );
    m.main(main)
}

fn strings() -> FileIr {
    let mut f = FnB::new();
    let s = f.var("s", STRING);
    let t = f.changed("t", STRING);
    let body = vec![
        let_(s, text("tab\there \"q\" back\\slash")),
        print(f.get(s)),
        print(text(
            "bell\u{7}|nul\0|del\u{7f}|bidi\u{202e}x\u{202c}|\u{e9}\u{1F600}|\u{301}x",
        )),
        let_(t, text("a")),
        update(t, AssignOp::Add, text("b"), PLAIN),
        update(t, AssignOp::Add, f.get(s), PLAIN),
        print(f.get(t)),
        print(key(Intrinsic::StringConstruct, vec![int(42)], STRING)),
        print(key(Intrinsic::StringConstruct, vec![float(1.5)], STRING)),
        print(key(Intrinsic::StringConstruct, vec![boolean(true)], STRING)),
        print(key(Intrinsic::StringConstruct, vec![text("x")], STRING)),
    ];
    Module::new("strings").main(f.main(body))
}

fn templates() -> FileIr {
    let mut m = Module::new("templates");
    let mut f = FnB::new();
    let n = f.param("n", INT);
    let x = f.param("x", FLOAT);
    let ok = f.param("ok", BOOL);
    let name = f.param("name", STRING);
    let nested = template(vec![
        part("nested "),
        hole(bin(BinOp::Add, f.get(n), int(1), CHECKED)),
    ]);
    let value = template(vec![
        part("sold "),
        hole(f.get(n)),
        part(" of "),
        hole(f.get(name)),
        part(": "),
        hole(f.get(x)),
        part(" "),
        hole(f.get(ok)),
        part(" ("),
        hole(nested),
        part(")"),
    ]);
    let (w, hoisted) = f.hoist(1, value);
    let mut body = Vec::from(hoisted);
    body.push(ret(f.moved(w)));
    let describe = m.func(f.build(
        "describe",
        Vis::Private,
        Isolation::Nonisolated,
        STRING,
        body,
    ));

    let mut f = FnB::new();
    let plain = f.var("plain", STRING);
    let ok = f.var("ok", BOOL);
    let (w, hoisted) = f.hoist(1, template(vec![part("ok="), hole(f.get(ok))]));
    let args = vec![int(3), float(0.5), boolean(true), text("tea")];
    let mut body = vec![
        print(call(describe, args, STRING)),
        print(template(vec![
            part("a "),
            hole(int(1)),
            part(" b "),
            hole(float(2.5)),
            part(" c "),
            hole(boolean(false)),
            part(" d"),
        ])),
        print(template(vec![part("no holes")])),
        let_(plain, template(vec![part("just "), part("text")])),
        print(f.get(plain)),
        let_(ok, boolean(true)),
    ];
    body.extend(hoisted);
    body.push(print(f.get(w)));
    body.push(print(template(vec![hole(f.get(w)), part(" again")])));
    m.main(f.main(body))
}

/// Template values whose holes are all `string` and `int` stay values after row 18 (C22).
fn interpolation() -> FileIr {
    let mut m = Module::new("interpolation");
    let mut f = FnB::new();
    let n = f.param("n", INT);
    let name = f.param("name", STRING);
    let nested = template(vec![
        part("nested "),
        hole(bin(BinOp::Add, f.get(n), int(1), CHECKED)),
    ]);
    let value = template(vec![
        part("#"),
        hole(f.get(n)),
        part(" \"q\" \\(n)\t"),
        hole(f.get(name)),
        part(" ("),
        hole(nested),
        part(")"),
    ]);
    let label = m.func(f.build(
        "label",
        Vis::Private,
        Isolation::Nonisolated,
        STRING,
        vec![ret(value)],
    ));

    let mut f = FnB::new();
    let line = f.var("line", STRING);
    let alone = f.var("alone", STRING);
    let body = vec![
        let_(line, call(label, vec![int(-3), text("tea")], STRING)),
        print(f.get(line)),
        let_(alone, template(vec![hole(int(42))])),
        print(f.get(alone)),
    ];
    m.main(f.main(body))
}

fn control() -> FileIr {
    let mut m = Module::new("control");
    let mut f = FnB::new();
    let n = f.param("n", INT);
    let body = vec![if_(
        bin(BinOp::Lt, f.get(n), int(0), PLAIN),
        vec![ret(text("negative"))],
        vec![if_(
            bin(BinOp::Eq, f.get(n), int(0), PLAIN),
            vec![ret(text("zero"))],
            vec![ret(text("positive"))],
        )],
    )];
    let classify = m.func(f.build(
        "classify",
        Vis::Private,
        Isolation::Nonisolated,
        STRING,
        body,
    ));

    let mut f = FnB::new();
    let i = f.changed("i", INT);
    let outer = f.label(1);
    let k = f.var("k", INT);
    let tick = f.var("k", INT);
    f.locals[tick].unused = true;
    let total = f.changed("total", INT);
    let range = |from: i64, to: i64, closed: bool| RangeExpr {
        from: Box::new(int(from)),
        to: Box::new(int(to)),
        closed,
    };
    let body = vec![
        let_(i, int(0)),
        st(StmtKind::While {
            label: Some(outer),
            cond: boolean(true),
            body: Block {
                stmts: vec![
                    update(i, AssignOp::Add, int(1), CHECKED),
                    if_(
                        bin(
                            BinOp::Eq,
                            bin(BinOp::Rem, f.get(i), int(2), PLAIN),
                            int(0),
                            PLAIN,
                        ),
                        vec![st(StmtKind::Continue(Some(outer)))],
                        vec![],
                    ),
                    if_(
                        bin(BinOp::Gt, f.get(i), int(7), PLAIN),
                        vec![st(StmtKind::Break(Some(outer)))],
                        vec![],
                    ),
                    print(f.get(i)),
                ],
            },
        }),
        st(StmtKind::ForRange {
            label: None,
            counter: k,
            range: range(0, 3, false),
            body: Block {
                stmts: vec![print(f.get(k))],
            },
        }),
        st(StmtKind::ForRange {
            label: None,
            counter: k,
            range: range(3, 1, true),
            body: Block {
                stmts: vec![print(f.get(k))],
            },
        }),
        st(StmtKind::ForRange {
            label: None,
            counter: tick,
            range: range(0, 2, false),
            body: Block {
                stmts: vec![print(text("tick"))],
            },
        }),
        let_(total, int(0)),
        st(StmtKind::ForRange {
            label: None,
            counter: k,
            range: range(1, 4, true),
            body: Block {
                stmts: vec![update(total, AssignOp::Add, f.get(k), proof(Proof::In53))],
            },
        }),
        print(f.get(total)),
    ];
    let loops = m.func(f.build("loops", Vis::Private, Isolation::Nonisolated, VOID, body));
    let mut body: Vec<Stmt> = [-5, 0, 9]
        .into_iter()
        .map(|n| print(call(classify, vec![int(n)], STRING)))
        .collect();
    body.push(st(StmtKind::Expr(call(loops, vec![], VOID))));
    m.main(FnB::new().main(body))
}

fn locals() -> FileIr {
    let mut m = Module::new("locals");
    let mut f = FnB::new();
    let n = f.param("n", INT);
    let body = vec![print(text("side")), ret(f.get(n))];
    let side = m.func(f.build("side", Vis::Private, Isolation::Nonisolated, INT, body));

    let mut f = FnB::new();
    let a = f.param("a", INT);
    f.locals[a].changed = true;
    let s = f.param("s", STRING);
    f.locals[s].changed = true;
    f.params[1].mode = ParamMode::Owned;
    let late = f.var("late", INT);
    let unused = f.var("unused", INT);
    f.locals[unused].unused = true;
    let body = vec![
        set(a, bin(BinOp::Mul, f.get(a), int(2), CHECKED)),
        update(s, AssignOp::Add, text("!"), PLAIN),
        print(f.get(s)),
        st(StmtKind::Let {
            local: late,
            init: None,
        }),
        if_(
            bin(BinOp::Gt, f.get(a), int(10), PLAIN),
            vec![set(late, int(1))],
            vec![set(late, int(2))],
        ),
        let_(unused, int(5)),
        st(StmtKind::Expr(call(side, vec![int(3)], INT))),
        ret(bin(BinOp::Add, f.get(a), f.get(late), CHECKED)),
    ];
    let work = m.func(f.build("work", Vis::Private, Isolation::Nonisolated, INT, body));
    let main = FnB::new().main(vec![
        print(call(work, vec![int(6), text("hey")], INT)),
        st(StmtKind::Expr(bin(BinOp::Add, int(2), int(3), CHECKED))),
        print(bin(BinOp::Add, int(2), int(3), CHECKED)),
    ]);
    m.main(main)
}

fn public_fn() -> FileIr {
    let mut m = Module::new("public_fn");
    let mut f = FnB::new();
    let (w, h) = (f.param("w", INT), f.param("h", INT));
    let body = vec![ret(bin(BinOp::Mul, f.get(w), f.get(h), CHECKED))];
    let area = m.func(f.build("area_of", Vis::Public, Isolation::Nonisolated, INT, body));
    let size = m.state("max_size", Vis::Public, INT, false, int(64));
    let read_size = ex(
        ExprKind::Use {
            place: Place {
                steps: Vec::new(),
                root: Root::State(ItemRef::Own(size)),
            },
            how: Use::Read,
        },
        INT,
    );
    let main = FnB::new().main(vec![
        print(call(area, vec![int(3), int(4)], INT)),
        print(read_size),
    ]);
    m.main(main)
}

fn state() -> FileIr {
    let mut m = Module::new("state");
    let limit = m.state("limit", Vis::Private, INT, false, int(3));
    let hits = m.state("hits", Vis::Export, INT, true, int(0));
    let state_place = |item: ItemId| Place {
        steps: Vec::new(),
        root: Root::State(ItemRef::Own(item)),
    };
    let read = |item: ItemId| {
        ex(
            ExprKind::Use {
                place: state_place(item),
                how: Use::Read,
            },
            INT,
        )
    };
    let body = vec![
        if_(
            bin(BinOp::Ge, read(hits), read(limit), PLAIN),
            vec![ret(boolean(false))],
            vec![],
        ),
        st(StmtKind::Assign {
            place: state_place(hits),
            op: Some(AssignOp::Add),
            value: int(1),
            mark: CHECKED,
            scratch: Scratch::default(),
        }),
        ret(boolean(true)),
    ];
    let hit = m.func(FnB::new().build("hit", Vis::Private, Isolation::MainActor, BOOL, body));
    let mut f = FnB::new();
    let n = f.param("n", INT);
    let body = vec![ret(bin(BinOp::Mul, f.get(n), int(2), CHECKED))];
    let mut twice = f.build("twice", Vis::Private, Isolation::Nonisolated, INT, body);
    twice.is_async = true;
    let twice = m.func(twice);
    let mut waited = call(twice, vec![int(21)], INT);
    waited.kind = ExprKind::Await(Box::new(waited.clone()));

    let mut f = FnB::new();
    let r = f.var("r", INT);
    let mut body: Vec<Stmt> = (0..4).map(|_| print(call(hit, vec![], BOOL))).collect();
    body.extend([print(read(hits)), let_(r, waited), print(f.get(r))]);
    let mut main = f.main(body);
    main.is_async = true;
    m.main(main)
}

fn keywords() -> FileIr {
    let mut m = Module::new("keywords");
    let mut f = FnB::new();
    let (a, b) = (f.param("in", INT), f.param("where", INT));
    let sum = f.var("defer", INT);
    let body = vec![
        let_(sum, bin(BinOp::Add, f.get(a), f.get(b), CHECKED)),
        ret(f.get(sum)),
    ];
    let guard = m.func(f.build("guard", Vis::Export, Isolation::Nonisolated, INT, body));
    let mut f = FnB::new();
    let repeat = f.var("repeat", INT);
    let body = vec![
        let_(repeat, call(guard, vec![int(2), int(3)], INT)),
        print(f.get(repeat)),
    ];
    m.main(f.main(body))
}

fn main_int() -> FileIr {
    let main = FnB::new().build(
        "main",
        Vis::Export,
        Isolation::MainActor,
        INT,
        vec![print(text("exit with 3")), ret(int(3))],
    );
    Module::new("main_int").main(main)
}

fn trap_overflow() -> FileIr {
    let mut f = FnB::new();
    let big = f.var("big", INT);
    let body = vec![
        print(text("before")),
        let_(big, key(Intrinsic::IntMAX, vec![], INT)),
        print(bin(BinOp::Add, f.get(big), int(1), CHECKED)),
    ];
    Module::new("trap_overflow").main(f.main(body))
}

fn trap_division() -> FileIr {
    let mut m = Module::new("trap_division");
    let mut f = FnB::new();
    let (a, b) = (f.param("a", INT), f.param("b", INT));
    let body = vec![ret(calls(
        Callee::Intrinsic(Intrinsic::IntDiv),
        vec![f.get(a), f.get(b)],
        INT,
        CHECKED,
    ))];
    let div = m.func(f.build("div", Vis::Private, Isolation::Nonisolated, INT, body));
    let main = FnB::new().main(vec![
        print(text("before")),
        print(call(div, vec![int(7), int(0)], INT)),
    ]);
    m.main(main)
}

fn trap_assert() -> FileIr {
    let main = FnB::new().main(vec![
        st(StmtKind::Expr(key(
            Intrinsic::CoreAssert,
            vec![boolean(true)],
            VOID,
        ))),
        print(text("before")),
        st(StmtKind::Expr(key(
            Intrinsic::CoreAssert,
            vec![
                bin(BinOp::Eq, int(1), int(2), PLAIN),
                text("one is not two"),
            ],
            VOID,
        ))),
        print(text("after")),
    ]);
    Module::new("trap_assert").main(main)
}

fn trap_message() -> FileIr {
    let mut m = Module::new("trap_message");
    let body = vec![st(StmtKind::Expr(key(
        Intrinsic::CoreTrap,
        vec![text("the message")],
        NEVER,
    )))];
    let fail = m.func(FnB::new().build("fail", Vis::Private, Isolation::Nonisolated, NEVER, body));
    let main = FnB::new().main(vec![
        print(text("before")),
        st(StmtKind::Expr(call(fail, vec![], NEVER))),
    ]);
    m.main(main)
}

fn trap_conversion() -> FileIr {
    let main = FnB::new().main(vec![
        print(text("before")),
        print(key(
            Intrinsic::MathFloor,
            vec![key(Intrinsic::FloatNaN, vec![], FLOAT)],
            INT,
        )),
    ]);
    Module::new("trap_conversion").main(main)
}

fn trap_status() -> FileIr {
    let main = FnB::new().build(
        "main",
        Vis::Export,
        Isolation::MainActor,
        INT,
        vec![print(text("before")), ret(int(256))],
    );
    Module::new("trap_status").main(main)
}

fn unreachable() -> FileIr {
    let mut m = Module::new("unreachable");
    let mut f = FnB::new();
    let n = f.param("n", INT);
    let body = vec![
        if_(
            bin(BinOp::Gt, f.get(n), int(0), PLAIN),
            vec![ret(f.get(n))],
            vec![],
        ),
        st(StmtKind::Unreachable),
    ];
    let positive = m.func(f.build("positive", Vis::Private, Isolation::Nonisolated, INT, body));
    let main = FnB::new().main(vec![print(call(positive, vec![int(5)], INT))]);
    m.main(main)
}

/// The text that `emit` prints for the case `name`, with no name space.
fn check(name: &str, expect: Expect) {
    let case = CASES
        .iter()
        .find(|case| case.name == name)
        .expect("a case of CASES");
    let output = emit(&(case.ir)(), &EmitOptions::default());
    assert_eq!(output.files.len(), 1);
    expect.assert_eq(&output.files[0].text);
}

#[test]
fn hello_prints_literals() {
    check(
        "hello",
        expect![[r#"
            // Generated by canoa from src/hello.cn. Do not edit.

            // src/hello.cn:1
            @MainActor func main() {
                cnPrint { cn_o in cn_o.write("hello, \"world\"") }
                cnPrint { cn_o in cn_o.write(42) }
                cnPrint { cn_o in cnWriteFloat(&cn_o, 0.1 + 0.2) }
                cnPrint { cn_o in cn_o.write(String(true)) }
            }

            // src/hello.cn:2
            @MainActor public func cnMain(_ args: [String]) async -> Int32 {
                cnStart(args)
                main()
                return cnEnd(0)
            }
        "#]],
    );
}

#[test]
fn int_forms_follow_section_6_1() {
    check(
        "int_forms",
        expect![[r#"
            // Generated by canoa from src/int_forms.cn. Do not edit.

            // src/int_forms.cn:1
            nonisolated private func forms(_ a: Int, _ b: Int) {
                cnPrint { cn_o in cn_o.write(cnIntAdd(a, b)) }
                cnPrint { cn_o in cn_o.write(cnIntSub(a, b)) }
                cnPrint { cn_o in cn_o.write(cnIntMul(a, b)) }
                cnPrint { cn_o in cn_o.write((a &+ b)) }
                cnPrint { cn_o in cn_o.write((a &- b)) }
                cnPrint { cn_o in cn_o.write((a &* b)) }
                cnPrint { cn_o in cn_o.write(cnIdxAdd(a, b)) }
                cnPrint { cn_o in cn_o.write(cnIdxMul(a, b)) }
                cnPrint { cn_o in cn_o.write(cnIdxCheckedAdd(a, b)) }
                cnPrint { cn_o in cn_o.write(cnIdxCheckedMul(a, b)) }
                cnPrint { cn_o in cn_o.write((-a)) }
                cnPrint { cn_o in cnWriteFloat(&cn_o, (Double(a) / Double(b))) }
                cnPrint { cn_o in cn_o.write(cnIntDiv(a, b)) }
                cnPrint { cn_o in cn_o.write((a / b)) }
                cnPrint { cn_o in cn_o.write(cnIntRem(a, b)) }
                cnPrint { cn_o in cn_o.write((a % b)) }
                cnPrint { cn_o in cn_o.write(cnIntPow(a, 3)) }
                cnPrint { cn_o in cn_o.write(-9007199254740991) }
                cnPrint { cn_o in cn_o.write(9007199254740991) }
                cnPrint { cn_o in cn_o.write(cnIntMul((-cnIntAdd(a, b)), -3)) }
                cnPrint { cn_o in cn_o.write(((a &+ b) &* (a &- b))) }
            }

            // src/int_forms.cn:2
            @MainActor func main() {
                forms(7, -2)
            }

            // src/int_forms.cn:3
            @MainActor public func cnMain(_ args: [String]) async -> Int32 {
                cnStart(args)
                main()
                return cnEnd(0)
            }
        "#]],
    );
}

#[test]
fn comparisons_follow_sections_6_and_8_5() {
    check(
        "comparisons",
        expect![[r#"
            // Generated by canoa from src/comparisons.cn. Do not edit.

            // src/comparisons.cn:1
            nonisolated private func compare(_ a: Int, _ b: Int, _ x: Double, _ s: String, _ t: String, _ p: Bool) {
                cnPrint { cn_o in cn_o.write(String((a == b))) }
                cnPrint { cn_o in cn_o.write(String((a != b))) }
                cnPrint { cn_o in cn_o.write(String(a < b)) }
                cnPrint { cn_o in cn_o.write(String(a <= b)) }
                cnPrint { cn_o in cn_o.write(String(a > b)) }
                cnPrint { cn_o in cn_o.write(String(a >= b)) }
                cnPrint { cn_o in cn_o.write(String((x == x))) }
                cnPrint { cn_o in cn_o.write(String(x < 1.5)) }
                cnPrint { cn_o in cn_o.write(String(cnStrEq(s, t))) }
                cnPrint { cn_o in cn_o.write(String(!cnStrEq(s, t))) }
                cnPrint { cn_o in cn_o.write(String((cnStrCompare(s, t) < 0))) }
                cnPrint { cn_o in cn_o.write(String((cnStrCompare(s, t) >= 0))) }
                cnPrint { cn_o in cn_o.write(String((p == true))) }
                cnPrint { cn_o in cn_o.write(String(!p)) }
                cnPrint { cn_o in cn_o.write(String((p && (a < b)))) }
                cnPrint { cn_o in cn_o.write(String((p || !p))) }
                cnPrint { cn_o in cn_o.write(String(!(a < b))) }
            }

            // src/comparisons.cn:2
            @MainActor func main() {
                compare(1, 2, Double.nan, "é", "é", true)
            }

            // src/comparisons.cn:3
            @MainActor public func cnMain(_ args: [String]) async -> Int32 {
                cnStart(args)
                main()
                return cnEnd(0)
            }
        "#]],
    );
}

#[test]
fn float_forms_follow_section_6_2() {
    check(
        "floats",
        expect![[r#"
            // Generated by canoa from src/floats.cn. Do not edit.

            // src/floats.cn:1
            nonisolated private func forms(_ x: Double, _ y: Double) {
                cnPrint { cn_o in cnWriteFloat(&cn_o, x + (y * 2.0)) }
                cnPrint { cn_o in cnWriteFloat(&cn_o, (x - y) / 4.0) }
                cnPrint { cn_o in cnWriteFloat(&cn_o, x.truncatingRemainder(dividingBy: y)) }
                cnPrint { cn_o in cnWriteFloat(&cn_o, (-x).truncatingRemainder(dividingBy: y)) }
                cnPrint { cn_o in cnWriteFloat(&cn_o, cnFloatPow(x, y)) }
                cnPrint { cn_o in cnWriteFloat(&cn_o, x.squareRoot()) }
                cnPrint { cn_o in cnWriteFloat(&cn_o, (-4.0).squareRoot()) }
                cnPrint { cn_o in cnWriteFloat(&cn_o, Double.nan) }
                cnPrint { cn_o in cnWriteFloat(&cn_o, Double.infinity) }
                cnPrint { cn_o in cnWriteFloat(&cn_o, (-Double.infinity)) }
                cnPrint { cn_o in cnWriteFloat(&cn_o, 1.0 / -0.0) }
                cnPrint { cn_o in cnWriteFloat(&cn_o, Double(bitPattern: 0x1)) }
                cnPrint { cn_o in cnWriteFloat(&cn_o, 1e+21) }
                cnPrint { cn_o in cnWriteFloat(&cn_o, 1e-7) }
                cnPrint { cn_o in cnWriteFloat(&cn_o, 123456789012345680000.0) }
                cnPrint { cn_o in cnWriteFloat(&cn_o, Double(7) / 2.0) }
                cnPrint { cn_o in cn_o.write(String((x == y))) }
                cnPrint { cn_o in cn_o.write(String((x != y))) }
            }

            // src/floats.cn:2
            @MainActor func main() {
                forms(5.5, 2.0)
            }

            // src/floats.cn:3
            @MainActor public func cnMain(_ args: [String]) async -> Int32 {
                cnStart(args)
                main()
                return cnEnd(0)
            }
        "#]],
    );
}

#[test]
fn rounding_converts_to_int() {
    check(
        "rounding",
        expect![[r#"
            // Generated by canoa from src/rounding.cn. Do not edit.

            // src/rounding.cn:1
            nonisolated private func round(_ x: Double) {
                cnPrint { cn_o in cn_o.write(cnIntFromFloat(x.rounded(.down))) }
                cnPrint { cn_o in cn_o.write(cnIntFromFloat(x.rounded(.up))) }
                cnPrint { cn_o in cn_o.write(cnIntFromFloat(x.rounded(.towardZero))) }
                cnPrint { cn_o in cn_o.write(cnIntFromFloat(cnRoundHalfUp(x))) }
            }

            // src/rounding.cn:2
            @MainActor func main() {
                round(-2.5)
                round(2.5)
                round(0.49999999999999994)
            }

            // src/rounding.cn:3
            @MainActor public func cnMain(_ args: [String]) async -> Int32 {
                cnStart(args)
                main()
                return cnEnd(0)
            }
        "#]],
    );
}

#[test]
fn strings_escape_and_append() {
    check(
        "strings",
        expect![[r#"
            // Generated by canoa from src/strings.cn. Do not edit.

            // src/strings.cn:1
            @MainActor func main() {
                let s: String = "tab\there \"q\" back\\slash"
                cnPrint { cn_o in cn_o.write(s) }
                cnPrint { cn_o in cn_o.write("bell\u{7}|nul\u{0}|del\u{7f}|bidi\u{202e}x\u{202c}|é😀|́x") }
                var t: String = "a"
                t += "b"
                t += s
                cnPrint { cn_o in cn_o.write(t) }
                cnPrint { cn_o in cn_o.write(String(42)) }
                cnPrint { cn_o in cn_o.write(cnFloatText(1.5)) }
                cnPrint { cn_o in cn_o.write(String(true)) }
                cnPrint { cn_o in cn_o.write("x") }
            }

            // src/strings.cn:2
            @MainActor public func cnMain(_ args: [String]) async -> Int32 {
                cnStart(args)
                main()
                return cnEnd(0)
            }
        "#]],
    );
}

#[test]
fn templates_write_into_a_writer() {
    check(
        "templates",
        expect![[r#"
            // Generated by canoa from src/templates.cn. Do not edit.

            // src/templates.cn:1
            nonisolated private func describe(_ n: Int, _ x: Double, _ ok: Bool, _ name: String) -> String {
                var cn_w1 = CnWriter(capacity: 102)
                cn_w1.write("sold ")
                cn_w1.write(n)
                cn_w1.write(" of ")
                cn_w1.write(name)
                cn_w1.write(": ")
                cnWriteFloat(&cn_w1, x)
                cn_w1.write(" ")
                cn_w1.write(String(ok))
                cn_w1.write(" (")
                cn_w1.write("nested ")
                cn_w1.write(cnIntAdd(n, 1))
                cn_w1.write(")")
                return cn_w1.finish()
            }

            // src/templates.cn:2
            @MainActor func main() {
                cnPrint { cn_o in cn_o.write(describe(3, 0.5, true, "tea")) }
                cnPrint { cn_o in
                    cn_o.write("a ")
                    cn_o.write(1)
                    cn_o.write(" b ")
                    cnWriteFloat(&cn_o, 2.5)
                    cn_o.write(" c ")
                    cn_o.write(String(false))
                    cn_o.write(" d")
                }
                cnPrint { cn_o in cn_o.write("no holes") }
                let plain: String = "just text"
                cnPrint { cn_o in cn_o.write(plain) }
                let ok: Bool = true
                var cn_w1 = CnWriter(capacity: 19)
                cn_w1.write("ok=")
                cn_w1.write(String(ok))
                cnPrint { cn_o in cn_o.write(cn_w1.toString()) }
                cnPrint { cn_o in
                    cn_o.write(cn_w1.toString())
                    cn_o.write(" again")
                }
            }

            // src/templates.cn:3
            @MainActor public func cnMain(_ args: [String]) async -> Int32 {
                cnStart(args)
                main()
                return cnEnd(0)
            }
        "#]],
    );
}

/// Row 128 and section 7.8: the parts of a `split` that is only iterated, indexed and measured are ranges of one
/// copy of the text; a part that escapes one time converts there, and one that escapes more often is a `String`.
#[test]
fn split_parts_stay_ranges_until_they_escape() {
    let mut m = Module::new("ranges");
    let list = m.ir.types.push(Type::Array(STRING));
    m.ir.classes.push(TypeClass::Owned);
    let split = |s, t| key(Intrinsic::StringSplit, vec![s, t], list);
    let at = |local, i| {
        let place = Place {
            root: Root::Local(local),
            steps: vec![canoa_ir::Step::Index {
                index: Box::new(int(i)),
                check: canoa_ir::IndexCheck {
                    passed: false,
                    elem_may_be_null: false,
                },
            }],
        };
        let how = Use::Read;
        ex(ExprKind::Use { place, how }, STRING)
    };
    let each = |part, over, kind, stmts| {
        st(StmtKind::ForEach {
            label: None,
            binding: canoa_ir::LoopBinding::One(part),
            over,
            kind,
            body: Block { stmts },
            scratch: Scratch::default(),
        })
    };

    // The fields of a line share the bytes of the text.
    let mut f = FnB::new();
    let s = f.param("s", STRING);
    let lines = f.var("lines", list);
    let line = f.local(user("line"), STRING, LocalKind::LoopVar);
    let fields = f.var("fields", list);
    let body = vec![
        let_(lines, split(f.get(s), text("\n"))),
        each(
            line,
            f.moved(lines),
            canoa_ir::LoopKind::Consume,
            vec![
                let_(fields, split(f.get(line), text(","))),
                print(key(Intrinsic::ArrayLength, vec![f.get(fields)], INT)),
                print(bin(BinOp::Eq, at(fields, 0), text("a"), PLAIN)),
                print(at(fields, 1)),
                print(f.get(line)),
            ],
        ),
    ];
    m.func(f.build("shared", Vis::Private, Isolation::MainActor, VOID, body));

    // A variable that escapes two times, and a loop that does not consume its list.
    let mut f = FnB::new();
    let s = f.param("s", STRING);
    let parts = f.var("parts", list);
    let part = f.local(user("part"), STRING, LocalKind::LoopVar);
    let body = vec![
        let_(parts, split(f.get(s), text(","))),
        each(
            part,
            f.get(parts),
            canoa_ir::LoopKind::View,
            vec![print(f.get(part)), print(f.get(part))],
        ),
    ];
    m.func(f.build("built", Vis::Private, Isolation::MainActor, VOID, body));

    // Two strings of one index: the list keeps its strings.
    let mut f = FnB::new();
    let s = f.param("s", STRING);
    let parts = f.var("parts", list);
    let body = vec![
        let_(parts, split(f.get(s), text(","))),
        print(at(parts, 0)),
        print(at(parts, 0)),
    ];
    m.func(f.build("kept", Vis::Private, Isolation::MainActor, VOID, body));

    let ir = m.main(FnB::new().main(Vec::new()));
    let text = emit(&ir, &EmitOptions::default()).files.remove(0).text;
    for part in [
        "let cn_u1 = CnText(s)\n    var lines = CnParts(cn_u1, cn_u1.all, \"\\n\")\n    while let line = lines.next(cn_u1) {",
        "let fields = CnPartList(cn_u1, line, \",\")",
        "cn_o.write((fields).count)",
        "cn_u1.equals(fields[cnIndex(0, fields.count)], \"a\")",
        "cn_o.write(cn_u1.string(fields[cnIndex(1, fields.count)]))",
        "cn_o.write(cn_u1.string(line))",
        "let parts = CnPartList(cn_u1, cn_u1.all, \",\")\n    for cn_p in Swift.stride(from: 0, to: parts.count, by: 1) {\n        let part: String = cn_u1.string(parts[cn_p])",
        "let parts: [String] = cnStrSplit(s, \",\")",
    ] {
        assert!(text.contains(part), "{part}\n{text}");
    }
}

#[test]
fn templates_with_string_and_int_holes_interpolate() {
    check(
        "interpolation",
        expect![[r##"
            // Generated by canoa from src/interpolation.cn. Do not edit.

            // src/interpolation.cn:1
            nonisolated private func label(_ n: Int, _ name: String) -> String {
                return "#\(n) \"q\" \\(n)\t\(name) (nested \(cnIntAdd(n, 1)))"
            }

            // src/interpolation.cn:2
            @MainActor func main() {
                let line: String = label(-3, "tea")
                cnPrint { cn_o in cn_o.write(line) }
                let alone: String = "\(42)"
                cnPrint { cn_o in cn_o.write(alone) }
            }

            // src/interpolation.cn:3
            @MainActor public func cnMain(_ args: [String]) async -> Int32 {
                cnStart(args)
                main()
                return cnEnd(0)
            }
        "##]],
    );
}

#[test]
fn control_flow_and_loops() {
    check(
        "control",
        expect![[r#"
            // Generated by canoa from src/control.cn. Do not edit.

            // src/control.cn:1
            nonisolated private func classify(_ n: Int) -> String {
                if n < 0 {
                    return "negative"
                } else if (n == 0) {
                    return "zero"
                } else {
                    return "positive"
                }
            }

            // src/control.cn:2
            nonisolated private func loops() {
                var i: Int = 0
                cn_l1: while true {
                    i = cnIntAdd(i, 1)
                    if ((i % 2) == 0) {
                        continue cn_l1
                    }
                    if i > 7 {
                        break cn_l1
                    }
                    cnPrint { cn_o in cn_o.write(i) }
                }
                for k in Swift.stride(from: 0, to: 3, by: 1) {
                    cnPrint { cn_o in cn_o.write(k) }
                }
                for k in Swift.stride(from: 3, through: 1, by: 1) {
                    cnPrint { cn_o in cn_o.write(k) }
                }
                for _ in Swift.stride(from: 0, to: 2, by: 1) {
                    cnPrint { cn_o in cn_o.write("tick") }
                }
                var total: Int = 0
                for k in Swift.stride(from: 1, through: 4, by: 1) {
                    total = total &+ k
                }
                cnPrint { cn_o in cn_o.write(total) }
            }

            // src/control.cn:3
            @MainActor func main() {
                cnPrint { cn_o in cn_o.write(classify(-5)) }
                cnPrint { cn_o in cn_o.write(classify(0)) }
                cnPrint { cn_o in cn_o.write(classify(9)) }
                loops()
            }

            // src/control.cn:4
            @MainActor public func cnMain(_ args: [String]) async -> Int32 {
                cnStart(args)
                main()
                return cnEnd(0)
            }
        "#]],
    );
}

#[test]
fn locals_and_parameters() {
    check(
        "locals",
        expect![[r#"
            // Generated by canoa from src/locals.cn. Do not edit.

            // src/locals.cn:1
            nonisolated private func side(_ n: Int) -> Int {
                cnPrint { cn_o in cn_o.write("side") }
                return n
            }

            // src/locals.cn:2
            nonisolated private func work(_ a: Int, _ s: consuming String) -> Int {
                var a = a
                a = cnIntMul(a, 2)
                s += "!"
                cnPrint { cn_o in cn_o.write(s) }
                let late: Int
                if a > 10 {
                    late = 1
                } else {
                    late = 2
                }
                _ = 5
                _ = side(3)
                return cnIntAdd(a, late)
            }

            // src/locals.cn:3
            @MainActor func main() {
                cnPrint { cn_o in cn_o.write(work(6, "hey")) }
                _ = cnIntAdd(2, 3)
                cnPrint { cn_o in cn_o.write(cnIntAdd(2, 3)) }
            }

            // src/locals.cn:4
            @MainActor public func cnMain(_ args: [String]) async -> Int32 {
                cnStart(args)
                main()
                return cnEnd(0)
            }
        "#]],
    );
}

#[test]
fn a_public_function_has_an_entry_and_a_body() {
    check(
        "public_fn",
        expect![[r#"
            // Generated by canoa from src/public_fn.cn. Do not edit.

            // src/public_fn.cn:1
            nonisolated public func areaOf(_ w: Int, _ h: Int) -> Int {
                return cn_b_areaOf(cnIntIn(w), cnIntIn(h))
            }

            // src/public_fn.cn:1
            nonisolated func cn_b_areaOf(_ w: Int, _ h: Int) -> Int {
                return cnIntMul(w, h)
            }

            // src/public_fn.cn:2
            nonisolated let cn_b_maxSize: Int = 64
            nonisolated public let maxSize: Int = cn_b_maxSize

            // src/public_fn.cn:3
            @MainActor func main() {
                cnPrint { cn_o in cn_o.write(cn_b_areaOf(3, 4)) }
                cnPrint { cn_o in cn_o.write(cn_b_maxSize) }
            }

            // src/public_fn.cn:4
            @MainActor public func cnMain(_ args: [String]) async -> Int32 {
                cnStart(args)
                main()
                return cnEnd(0)
            }
        "#]],
    );
}

#[test]
fn module_state_and_isolation() {
    check(
        "state",
        expect![[r#"
            // Generated by canoa from src/state.cn. Do not edit.

            // src/state.cn:1
            nonisolated private let limit: Int = 3

            // src/state.cn:2
            @MainActor var hits: Int = 0

            // src/state.cn:3
            @inline(__always)
            @MainActor private func hit() -> Bool {
                if hits >= limit {
                    return false
                }
                hits = cnIntAdd(hits, 1)
                return true
            }

            // src/state.cn:4
            nonisolated(nonsending) private func twice(_ n: Int) async -> Int {
                return cnIntMul(n, 2)
            }

            // src/state.cn:5
            @MainActor func main() async {
                cnPrint { cn_o in cn_o.write(String(hit())) }
                cnPrint { cn_o in cn_o.write(String(hit())) }
                cnPrint { cn_o in cn_o.write(String(hit())) }
                cnPrint { cn_o in cn_o.write(String(hit())) }
                cnPrint { cn_o in cn_o.write(hits) }
                let r: Int = await twice(21)
                cnPrint { cn_o in cn_o.write(r) }
            }

            // src/state.cn:6
            @MainActor public func cnMain(_ args: [String]) async -> Int32 {
                cnStart(args)
                await main()
                await cnWaitAll()
                return cnEnd(0)
            }
        "#]],
    );
}

#[test]
fn swift_keywords_are_escaped() {
    check(
        "keywords",
        expect![[r#"
            // Generated by canoa from src/keywords.cn. Do not edit.

            // src/keywords.cn:1
            nonisolated func `guard`(_ `in`: Int, _ `where`: Int) -> Int {
                let `defer`: Int = cnIntAdd(`in`, `where`)
                return `defer`
            }

            // src/keywords.cn:2
            @MainActor func main() {
                let `repeat`: Int = `guard`(2, 3)
                cnPrint { cn_o in cn_o.write(`repeat`) }
            }

            // src/keywords.cn:3
            @MainActor public func cnMain(_ args: [String]) async -> Int32 {
                cnStart(args)
                main()
                return cnEnd(0)
            }
        "#]],
    );
}

#[test]
fn main_returns_the_status() {
    check(
        "main_int",
        expect![[r#"
            // Generated by canoa from src/main_int.cn. Do not edit.

            // src/main_int.cn:1
            @MainActor func main() -> Int {
                cnPrint { cn_o in cn_o.write("exit with 3") }
                return 3
            }

            // src/main_int.cn:2
            @MainActor public func cnMain(_ args: [String]) async -> Int32 {
                cnStart(args)
                let cn_s: Int32 = cnStatus(main())
                return cnEnd(cn_s)
            }
        "#]],
    );
}

#[test]
fn traps_call_the_runtime() {
    check(
        "trap_overflow",
        expect![[r#"
            // Generated by canoa from src/trap_overflow.cn. Do not edit.

            // src/trap_overflow.cn:1
            @MainActor func main() {
                cnPrint { cn_o in cn_o.write("before") }
                let big: Int = 9007199254740991
                cnPrint { cn_o in cn_o.write(cnIntAdd(big, 1)) }
            }

            // src/trap_overflow.cn:2
            @MainActor public func cnMain(_ args: [String]) async -> Int32 {
                cnStart(args)
                main()
                return cnEnd(0)
            }
        "#]],
    );
    check(
        "trap_division",
        expect![[r#"
            // Generated by canoa from src/trap_division.cn. Do not edit.

            // src/trap_division.cn:1
            nonisolated private func div(_ a: Int, _ b: Int) -> Int {
                return cnIntDiv(a, b)
            }

            // src/trap_division.cn:2
            @MainActor func main() {
                cnPrint { cn_o in cn_o.write("before") }
                cnPrint { cn_o in cn_o.write(div(7, 0)) }
            }

            // src/trap_division.cn:3
            @MainActor public func cnMain(_ args: [String]) async -> Int32 {
                cnStart(args)
                main()
                return cnEnd(0)
            }
        "#]],
    );
    check(
        "trap_assert",
        expect![[r#"
            // Generated by canoa from src/trap_assert.cn. Do not edit.

            // src/trap_assert.cn:1
            @MainActor func main() {
                cnAssert(true)
                cnPrint { cn_o in cn_o.write("before") }
                cnAssert((1 == 2), "one is not two")
                cnPrint { cn_o in cn_o.write("after") }
            }

            // src/trap_assert.cn:2
            @MainActor public func cnMain(_ args: [String]) async -> Int32 {
                cnStart(args)
                main()
                return cnEnd(0)
            }
        "#]],
    );
    check(
        "trap_message",
        expect![[r#"
            // Generated by canoa from src/trap_message.cn. Do not edit.

            // src/trap_message.cn:1
            nonisolated private func fail() -> Never {
                cnTrap("the message")
            }

            // src/trap_message.cn:2
            @MainActor func main() {
                cnPrint { cn_o in cn_o.write("before") }
                fail()
            }

            // src/trap_message.cn:3
            @MainActor public func cnMain(_ args: [String]) async -> Int32 {
                cnStart(args)
                main()
                return cnEnd(0)
            }
        "#]],
    );
    check(
        "trap_conversion",
        expect![[r#"
            // Generated by canoa from src/trap_conversion.cn. Do not edit.

            // src/trap_conversion.cn:1
            @MainActor func main() {
                cnPrint { cn_o in cn_o.write("before") }
                cnPrint { cn_o in cn_o.write(cnIntFromFloat(Double.nan.rounded(.down))) }
            }

            // src/trap_conversion.cn:2
            @MainActor public func cnMain(_ args: [String]) async -> Int32 {
                cnStart(args)
                main()
                return cnEnd(0)
            }
        "#]],
    );
    check(
        "trap_status",
        expect![[r#"
            // Generated by canoa from src/trap_status.cn. Do not edit.

            // src/trap_status.cn:1
            @MainActor func main() -> Int {
                cnPrint { cn_o in cn_o.write("before") }
                return 256
            }

            // src/trap_status.cn:2
            @MainActor public func cnMain(_ args: [String]) async -> Int32 {
                cnStart(args)
                let cn_s: Int32 = cnStatus(main())
                return cnEnd(cn_s)
            }
        "#]],
    );
}

#[test]
fn unreachable_is_a_fatal_error() {
    check(
        "unreachable",
        expect![[r#"
            // Generated by canoa from src/unreachable.cn. Do not edit.

            // src/unreachable.cn:1
            nonisolated private func positive(_ n: Int) -> Int {
                if n > 0 {
                    return n
                }
                cnUnreachable()
            }

            // src/unreachable.cn:2
            @MainActor func main() {
                cnPrint { cn_o in cn_o.write(positive(5)) }
            }

            // src/unreachable.cn:3
            @MainActor public func cnMain(_ args: [String]) async -> Int32 {
                cnStart(args)
                main()
                return cnEnd(0)
            }
        "#]],
    );
}

#[test]
fn every_case_has_a_snapshot() {
    let mut names: Vec<_> = CASES.iter().map(|case| case.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), CASES.len(), "two cases with one name");
}

#[test]
fn a_name_space_prefixes_every_top_level_name_and_the_file() {
    let options = EmitOptions {
        namespace: Some("c0042".into()),
        ..EmitOptions::default()
    };
    let output = emit(&public_fn(), &options);
    assert_eq!(&*output.files[0].path, "c0042_public_fn.cn.swift");
    expect![[r#"
        // Generated by canoa from src/public_fn.cn. Do not edit.

        // src/public_fn.cn:1
        nonisolated public func c0042_areaOf(_ w: Int, _ h: Int) -> Int {
            return c0042_cn_b_areaOf(cnIntIn(w), cnIntIn(h))
        }

        // src/public_fn.cn:1
        nonisolated func c0042_cn_b_areaOf(_ w: Int, _ h: Int) -> Int {
            return cnIntMul(w, h)
        }

        // src/public_fn.cn:2
        nonisolated let c0042_cn_b_maxSize: Int = 64
        nonisolated public let c0042_maxSize: Int = c0042_cn_b_maxSize

        // src/public_fn.cn:3
        @MainActor func c0042_main() {
            cnPrint { cn_o in cn_o.write(c0042_cn_b_areaOf(3, 4)) }
            cnPrint { cn_o in cn_o.write(c0042_cn_b_maxSize) }
        }

        // src/public_fn.cn:4
        @MainActor public func c0042_cnMain(_ args: [String]) async -> Int32 {
            cnStart(args)
            c0042_main()
            return cnEnd(0)
        }
    "#]]
    .assert_eq(&output.files[0].text);
    let output = emit(&hello(), &EmitOptions::default());
    assert_eq!(&*output.files[0].path, "hello.cn.swift");
}

#[test]
fn a_module_path_becomes_a_file_name_with_dots() {
    let mut ir = Module::new("x").main(FnB::new().main(vec![]));
    ir.module = "util/text".into();
    ir.source.file = "src/util/text.cn".into();
    let output = emit(&ir, &EmitOptions::default());
    assert_eq!(&*output.files[0].path, "util.text.cn.swift");
    let meta = output.meta;
    assert_eq!(
        (&*meta.module, &*meta.source, meta.has_main),
        ("util/text", "src/util/text.cn", true)
    );
    assert!(
        meta.shapes.is_empty()
            && meta.tests.is_empty()
            && !meta.native_if
            && meta.mirror.is_empty()
    );
}

#[test]
#[should_panic(expected = "legalize prepared for Swift")]
fn emit_takes_only_an_ir_for_swift() {
    let mut ir = hello();
    ir.legal_for = Some(Target::Rust);
    emit(&ir, &EmitOptions::default());
}

#[test]
fn the_span_map_maps_each_node() {
    let m = Module::new("spans");
    let mut sum = bin(BinOp::Add, int(1), int(2), CHECKED);
    sum.origin = Origin::Source(Span::new(40, 45));
    let main = FnB::new().main(vec![print(sum)]);
    let file = emit(&m.main(main), &EmitOptions::default()).files.remove(0);
    let at = |needle: &str| {
        u32::try_from(file.text.find(needle).expect("the text holds it")).expect("small")
    };
    let entry = file.map.find(at("cnIntAdd")).expect("the sum is mapped");
    assert_eq!(
        (entry.source, entry.kind),
        (Span::new(40, 45), MapKind::Source)
    );
    let item = file
        .map
        .find(at("@MainActor func main"))
        .expect("the function is mapped");
    assert_eq!(item.source, Span::new(0, 5));
    assert!(
        file.map.find(0).is_none(),
        "the header line comes from no node"
    );
}

#[test]
fn project_files_write_the_runtime_once() {
    let files = project_files(&[], &EmitOptions::default());
    assert_eq!(files.len(), 2);
    assert_eq!(&*files[0].path, "cn_rt.swift");
    assert!(
        files[0].text.starts_with(
            "// Generated by canoa from canoa.json. Do not edit.\n// The Swift runtime"
        )
    );
    assert!(
        files[0]
            .text
            .contains("#error(\"Canoa output needs a 64-bit Int\")")
    );
    let options = EmitOptions {
        namespace: Some("c0001".into()),
        ..EmitOptions::default()
    };
    let namespaced = project_files(&[], &options);
    assert_eq!(namespaced[0], files[0], "cases share one runtime");
    assert_eq!(&*namespaced[1].path, "c0001_cn_rec.swift");
    assert_eq!(namespaced[1].text, files[1].text);
}

/// The test entry of a case stands in its name space (testing, section 6.3).
#[test]
fn the_test_entry_is_inside_the_name_space() {
    let options = EmitOptions {
        namespace: Some("c0001".into()),
        tests: true,
        ..EmitOptions::default()
    };
    let mut ir = public_fn();
    for item in &mut ir.items {
        if let ItemKind::Fn(f) = &mut item.kind {
            f.name = Name::Made(canoa_ir::MadeName::Test(0));
            f.vis = Vis::Private;
        }
    }
    let mut meta = emit(&ir, &options).meta;
    meta.tests = vec![canoa_ir::TestMeta {
        index: 0,
        name: "adds".into(),
        line: 3,
        is_async: false,
        cfg: None,
    }];
    let printed = &emit(&ir, &options).files[0].text;
    assert!(
        printed.contains("func c0001_cn_test_public_0fn_0("),
        "{printed}"
    );
    let entry = project_files(&[meta], &options).pop().unwrap();
    assert_eq!(&*entry.path, "c0001_cn_test.swift");
    expect![[r#"
        // Generated by canoa from canoa.json. Do not edit.
        @MainActor public func c0001_cnTestMain(_ args: [String]) async -> Int32 {
        var cnTests: [CnTestCase] = []
        cnTests.reserveCapacity(1)
        cnTests.append(CnTestCase(file: "public_fn.cn", name: "adds", line: 3, run: { c0001_cn_test_public_0fn_0() }))
        return await cnTestRun(args, cnTests)
        }
    "#]].assert_eq(&entry.text);
}

#[test]
fn print_api_records_the_public_heads() {
    expect![[r#"

        module public_fn
        fn area_of: nonisolated public func areaOf(_ w: Int, _ h: Int) -> Int [free]
        const max_size: nonisolated public let maxSize: Int
    "#]]
    .assert_eq(&print_api(&public_fn()));
    // A declaration under `#if` ends with the mark of its condition, after `[free]` (interop 10.2, rule 4).
    let mut ir = public_fn();
    for item in &mut ir.items {
        item.cfg = Some(ios_release());
    }
    expect![[r#"

        module public_fn
        fn area_of: nonisolated public func areaOf(_ w: Int, _ h: Int) -> Int [free] [if ios && !debug]
        const max_size: nonisolated public let maxSize: Int [if ios && !debug]
    "#]]
    .assert_eq(&print_api(&ir));
    let mut ir = state();
    for item in &mut ir.items {
        if let ItemKind::Fn(f) = &mut item.kind
            && f.name == user("hit")
        {
            f.vis = Vis::Public;
        }
    }
    expect![[r#"

        module state
        fn hit: @MainActor public func hit() -> Bool
    "#]]
    .assert_eq(&print_api(&ir));
    assert_eq!(print_api(&hello()), "");
}

/// The condition `ios && !debug`.
fn ios_release() -> canoa_base::CfgExpr {
    use canoa_base::{CfgExpr, CfgName, Platform};
    CfgExpr::And(
        Box::new(CfgExpr::Name(CfgName::Platform(Platform::Ios))),
        Box::new(CfgExpr::Not(Box::new(CfgExpr::Name(CfgName::Debug)))),
    )
}

pub(crate) fn deep_array_signature() -> FileIr {
    let mut module = Module::new("deep_array_signature");
    let mut ty = STRING;
    for _ in 0..31 {
        ty = module.ir.types.push(Type::Array(ty));
        module.ir.classes.push(TypeClass::Owned);
    }
    let mut function = FnB::new();
    function.param("value", ty);
    module.func(function.build(
        "deepSignature",
        Vis::Public,
        Isolation::Nonisolated,
        BOOL,
        vec![ret(boolean(false))],
    ));
    module.ir
}

#[test]
fn nested_array_types_avoid_recursive_bracket_sugar() {
    let output = emit(&deep_array_signature(), &EmitOptions::default());
    let expected = format!("{}[String]{}", "Array<".repeat(30), ">".repeat(30));
    assert!(output.files[0].text.contains(&expected));
    assert!(!output.files[0].text.contains("[["));
}

fn aligned_forms() -> FileIr {
    let mut m = Module::new("aligned_forms");
    let answer = m.state("alignedAnswer", Vis::Private, INT, false, int(42));
    let left = m.func(FnB::new().build(
        "alignedLeft",
        Vis::Private,
        Isolation::Nonisolated,
        BOOL,
        vec![print(text("left")), ret(boolean(false))],
    ));
    let right = m.func(FnB::new().build(
        "alignedRight",
        Vis::Private,
        Isolation::Nonisolated,
        BOOL,
        vec![print(text("right")), ret(boolean(true))],
    ));
    let count = key(Intrinsic::StringCount, vec![text("e\u{301}😀")], INT);
    let choice = ex(
        ExprKind::Cond {
            cond: Box::new(boolean(true)),
            then: Box::new(int(7)),
            els: Box::new(int(9)),
        },
        INT,
    );
    let value = ex(
        ExprKind::Use {
            place: Place {
                steps: Vec::new(),
                root: Root::State(ItemRef::Own(answer)),
            },
            how: Use::Read,
        },
        INT,
    );
    let body = vec![
        print(count.clone()),
        st(StmtKind::Drop(count)),
        st(StmtKind::Scope(Block {
            stmts: vec![print(choice)],
        })),
        print(value),
        print(bin(
            BinOp::Lt,
            call(left, vec![], BOOL),
            call(right, vec![], BOOL),
            PLAIN,
        )),
    ];
    m.main(FnB::new().main(body))
}

#[test]
fn aligned_forms_use_scalar_count_and_scope() {
    let text = emit(&aligned_forms(), &EmitOptions::default())
        .files
        .remove(0)
        .text;
    assert!(text.contains(".unicodeScalars.count"));
    assert!(text.contains("_ = \"e"));
    assert!(text.contains("do {"));
    assert!(text.contains("(true ? 7 : 9)"));
    assert!(text.contains("nonisolated private let alignedAnswer: Int = 42"));
}

#[test]
fn an_enum_with_no_finite_value_gets_the_hidden_case() {
    use canoa_ir::{DeclKind, Derived, DerivedKind, NativeDerives, TypeDecl};

    for native in [false, true] {
        let mut module = Module::new("empty");
        let decl = module.ir.decls.push(TypeDecl {
            local_name: None,
            cfg: None,
            type_params: Vec::new(),
            name: user("Empty"),
            module: "empty".into(),
            source: "src/empty.cn".into(),
            vis: Vis::Public,
            kind: DeclKind::Enum {
                variants: Vec::new(),
                raw: None,
                swift_moved_case: false,
            },
            source_fields: Vec::new(),
            native: NativeDerives::default(),
        });
        let ty = module.ir.types.push(Type::Named { decl, args: vec![] });
        module.ir.classes.push(TypeClass::Plain);
        module.item(ItemKind::Type(decl));
        let mut equality = FnB::new();
        equality.param("left", ty);
        equality.param("right", ty);
        module.item(ItemKind::Derived(Derived {
            kind: DerivedKind::Eq,
            of: ty,
            func: equality.build("eq", Vis::Private, Isolation::Nonisolated, BOOL, vec![]),
            native,
        }));
        let output = emit(&module.ir, &EmitOptions::default());
        let text = &output.files[0].text;
        assert!(text.contains("public enum Empty: Sendable {\n    case cnMoved\n}"));
        assert!(!text.contains("-> Bool { }"));
    }
}

#[test]
fn generic_record_declarations_scope_their_own_binders() {
    let mut ir = Module::new("generic").ir;
    let parameter = ir.types.push(canoa_ir::Type::Param(0));
    ir.classes.push(canoa_ir::TypeClass::Owned);
    let declaration = ir.decls.push(canoa_ir::TypeDecl {
        local_name: None,
        cfg: None,
        type_params: vec![canoa_ir::TypeParam {
            name: canoa_ir::Name::User("T".into()),
            constraints: Default::default(),
            needs: Vec::new(),
        }],
        name: canoa_ir::Name::User("Box".into()),
        module: "generic".into(),
        source: "src/generic.cn".into(),
        vis: canoa_ir::Vis::Export,
        kind: canoa_ir::DeclKind::Record {
            fields: vec![canoa_ir::FieldDecl {
                name: canoa_ir::Name::User("value".into()),
                ty: parameter,
                optional: false,
                default: None,
                indirect: false,
            }],
        },
        source_fields: Vec::new(),
        native: Default::default(),
    });
    ir.items.push(canoa_ir::Item {
        attrs: Vec::new(),
        cfg: None,
        origin: canoa_ir::Origin::Made(canoa_base::Span::default()),
        kind: canoa_ir::ItemKind::Type(declaration),
    });
    let text = emit(&ir, &EmitOptions::default()).files.remove(0).text;
    assert!(text.contains("struct Box<T> {"));
    assert!(text.contains("var value: T"));
    assert!(text.contains("extension Box: Sendable where T: Sendable {}"));
    ir.decls[declaration].type_params[0].name = Name::User("Self".into());
    let text = emit(&ir, &EmitOptions::default()).files.remove(0).text;
    assert!(text.contains("struct Box<cn_Self> {"));
    assert!(text.contains("var value: cn_Self"));
    assert!(text.contains("extension Box: Sendable where cn_Self: Sendable {}"));
}

#[test]
fn generic_enum_declarations_keep_all_binders_on_partial_and_empty_variants() {
    let mut ir = Module::new("generic_enum").ir;
    let first = ir.types.push(canoa_ir::Type::Param(0));
    ir.classes.push(canoa_ir::TypeClass::Owned);
    let second = ir.types.push(canoa_ir::Type::Param(1));
    ir.classes.push(canoa_ir::TypeClass::Owned);
    let binder = |name: &str| canoa_ir::TypeParam {
        name: canoa_ir::Name::User(name.into()),
        constraints: Default::default(),
        needs: Vec::new(),
    };
    let field = |name: &str, ty| canoa_ir::FieldDecl {
        name: canoa_ir::Name::User(name.into()),
        ty,
        optional: false,
        default: None,
        indirect: false,
    };
    let variant = |name: &str, fields| canoa_ir::VariantDecl {
        name: canoa_ir::Name::User(name.into()),
        fields,
        raw: None,
    };
    let declaration = ir.decls.push(canoa_ir::TypeDecl {
        local_name: None,
        cfg: None,
        type_params: vec![binder("T"), binder("Other")],
        name: canoa_ir::Name::User("Choice".into()),
        module: "generic_enum".into(),
        source: "src/generic_enum.cn".into(),
        vis: canoa_ir::Vis::Export,
        kind: canoa_ir::DeclKind::Enum {
            variants: vec![
                variant("Empty", vec![]),
                variant("First", vec![field("value", first)]),
                variant("Second", vec![field("other", second)]),
            ],
            raw: None,
            swift_moved_case: false,
        },
        source_fields: Vec::new(),
        native: Default::default(),
    });
    ir.items.push(canoa_ir::Item {
        attrs: Vec::new(),
        cfg: None,
        origin: canoa_ir::Origin::Made(canoa_base::Span::default()),
        kind: canoa_ir::ItemKind::Type(declaration),
    });
    let output = crate::emit(&ir, &EmitOptions::default());
    let text = &output.files[0].text;
    assert!(text.contains("enum Choice<T, Other> {"));
    assert!(text.contains("case first(value: T)"));
    assert!(text.contains("case second(other: Other)"));
    assert!(text.contains("extension Choice: Sendable where T: Sendable, Other: Sendable {}"));
}

#[test]
fn canonical_result_uses_the_runtime_and_user_spelling_remains_an_enum() {
    let mut ir = Module::new("canonical").ir;
    let first = ir.types.push(canoa_ir::Type::Param(0));
    ir.classes.push(canoa_ir::TypeClass::Owned);
    let second = ir.types.push(canoa_ir::Type::Param(1));
    ir.classes.push(canoa_ir::TypeClass::Owned);
    let binder = |name: &str| canoa_ir::TypeParam {
        name: canoa_ir::Name::User(name.into()),
        constraints: Default::default(),
        needs: vec![],
    };
    let variant = |name: &str, field: &str, ty| canoa_ir::VariantDecl {
        name: canoa_ir::Name::User(name.into()),
        raw: None,
        fields: vec![canoa_ir::FieldDecl {
            name: canoa_ir::Name::User(field.into()),
            ty,
            optional: false,
            default: None,
            indirect: false,
        }],
    };
    let decl = ir.decls.push(canoa_ir::TypeDecl {
        local_name: None,
        cfg: None,
        type_params: vec![binder("T"), binder("E")],
        name: canoa_ir::Name::Made(canoa_ir::MadeName::Result),
        module: "canonical".into(),
        source: "src/canonical.cn".into(),
        vis: canoa_ir::Vis::Export,
        kind: canoa_ir::DeclKind::Enum {
            variants: vec![
                variant("Ok", "value", first),
                variant("Err", "error", second),
            ],
            raw: None,
            swift_moved_case: false,
        },
        source_fields: Vec::new(),
        native: Default::default(),
    });
    let result = ir.types.push(canoa_ir::Type::Named {
        decl,
        args: vec![canoa_ir::TypeId(3), canoa_ir::TypeId(5)],
    });
    ir.classes.push(canoa_ir::TypeClass::SharedHeap);
    let origin = canoa_ir::Origin::Made(canoa_base::Span::default());
    ir.items.push(canoa_ir::Item {
        attrs: Vec::new(),
        cfg: None,
        kind: canoa_ir::ItemKind::Type(decl),
        origin,
    });
    ir.items.push(canoa_ir::Item {
        attrs: Vec::new(),
        cfg: None,
        origin,
        kind: canoa_ir::ItemKind::Fn(canoa_ir::Func {
            type_params: vec![],
            name: canoa_ir::Name::User("make".into()),
            vis: canoa_ir::Vis::Export,
            params: vec![],
            result,
            is_async: false,
            isolation: canoa_ir::Isolation::Nonisolated,
            kotlin_inline: false,
            recursive: false,
            entry: Default::default(),
            native: None,
            owner: None,
            method: false,
            locals: Default::default(),
            labels: Default::default(),
            body: canoa_ir::Block {
                stmts: vec![canoa_ir::Stmt {
                    origin,
                    split: false,
                    kind: canoa_ir::StmtKind::Return(Some(canoa_ir::Expr {
                        origin,
                        ty: result,
                        kind: canoa_ir::ExprKind::Variant {
                            ty: result,
                            variant: 0,
                            payload: vec![canoa_ir::Expr {
                                origin,
                                ty: canoa_ir::TypeId(3),
                                kind: canoa_ir::ExprKind::Lit(canoa_ir::Lit::Int(7)),
                            }],
                        },
                    })),
                }],
            },
        }),
    });
    let output = crate::emit(&ir, &EmitOptions::default());
    let text = &output.files[0].text;
    assert!(text.contains("CnResult<Int, String>"));
    assert!(text.contains(".ok(7)"));
    assert!(!text.contains("enum CnResult"));
    let make = ir.items.len() - 1;
    let original = ir.items[make].clone();
    let old_type = ir.types[result].clone();
    ir.types[result] = canoa_ir::Type::Named {
        decl,
        args: vec![canoa_ir::TypeId(0), canoa_ir::TypeId(5)],
    };
    let canoa_ir::ItemKind::Fn(function) = &mut ir.items[make].kind else {
        unreachable!()
    };
    let canoa_ir::StmtKind::Return(Some(value)) = &mut function.body.stmts[0].kind else {
        unreachable!()
    };
    let canoa_ir::ExprKind::Variant { payload, .. } = &mut value.kind else {
        unreachable!()
    };
    payload.clear();
    let unit = crate::emit(&ir, &EmitOptions::default())
        .files
        .remove(0)
        .text;
    assert!(unit.contains("CnResult<CnVoid, String>.ok(CnVoid())"));
    ir.items[make] = original;
    ir.types[result] = old_type;
    ir.decls[decl].name = canoa_ir::Name::User("Result".into());
    let ordinary = crate::emit(&ir, &EmitOptions::default())
        .files
        .remove(0)
        .text;
    assert!(ordinary.contains("enum cn_Result<T, E>"));
    assert!(ordinary.contains(".ok(value: 7)"));
}

/// `counts.set(k, (counts.get(r) ?? 0) + 1)`: with `r` the key `k` it is one lookup (section 7.6, CD-swift-29); with
/// another key, or with a value that reads the map again, it stays a read and a write.
fn map_update(read_key: &str, again: bool) -> String {
    let mut m = Module::new("map_update");
    let map = m.ir.types.push(Type::Map(STRING, INT));
    m.ir.classes.push(TypeClass::Owned);
    let maybe = m.ir.types.push(Type::Optional(INT));
    m.ir.classes.push(TypeClass::Plain);
    let mut f = FnB::new();
    let counts = f.changed("counts", map);
    let word = f.var("word", STRING);
    let other = f.var("other", STRING);
    let got = f.var("got", maybe);
    let base = f.var("base", INT);
    let next = f.var("next", INT);
    let read = if read_key == "word" { word } else { other };
    let value = if again {
        bin(
            BinOp::Add,
            f.get(base),
            key(Intrinsic::MapSize, vec![f.get(counts)], INT),
            CHECKED,
        )
    } else {
        bin(BinOp::Add, f.get(base), int(1), CHECKED)
    };
    let write = Call {
        callee: Callee::Intrinsic(Intrinsic::MapSet),
        type_args: Vec::new(),
        hidden: Vec::new(),
        args: vec![
            Arg::Mut(place(counts), canoa_ir::MutPass::InPlace),
            Arg::Value(f.get(word)),
            Arg::Value(f.get(next)),
        ],
        mark: PLAIN,
        fit_test: false,
        scratch: Scratch::default(),
    };
    let body = vec![
        let_(counts, key(Intrinsic::MapConstruct, vec![], map)),
        let_(word, text("a")),
        let_(other, text("b")),
        let_(
            got,
            key(Intrinsic::MapGet, vec![f.get(counts), f.get(read)], maybe),
        ),
        let_(
            base,
            ex(
                ExprKind::Coalesce(Box::new(f.get(got)), Box::new(int(0))),
                INT,
            ),
        ),
        let_(next, value),
        st(StmtKind::Expr(ex(ExprKind::call(write), VOID))),
        print(key(Intrinsic::MapSize, vec![f.get(counts)], INT)),
    ];
    let output = emit(&m.main(f.main(body)), &EmitOptions::default());
    output.files[0].text.clone()
}

#[test]
fn a_map_update_with_one_key_is_one_lookup() {
    let one = map_update("word", false);
    assert!(
        one.contains(
            "counts.cnSetWith(word) { (cn_v: Int?) -> Int in\n        let got: Int? = cn_v\n        let base: Int = (got ?? 0)\n        let next: Int = cnIntAdd(base, 1)\n        return next\n    }"
        ),
        "{one}"
    );
    assert!(!one.contains("cnGet("), "{one}");
    for text in [map_update("other", false), map_update("word", true)] {
        assert!(!text.contains("cnSetWith"), "{text}");
        assert!(text.contains("counts.cnSet(word, next)"), "{text}");
    }
}
