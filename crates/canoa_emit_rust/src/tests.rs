//! Snapshot tests of the printer (TEST2). Each case is the IR of one construct, made by hand as `legalize` leaves
//! it for Rust, with a `main` that prints what the construct gives; `target_tests` compiles and runs every case.

use canoa_base::{IdVec, Span, Target};
use canoa_ir::{
    Arg, AssignOp, BinOp, Block, Call, Callee, CopyReason, EmitOptions, Expr, ExprKind, FileIr,
    Func, Import, ImportName, Intrinsic, Isolation, Item, ItemId, ItemKind, ItemRef, LabelId, Lit,
    Local, LocalId, LocalKind, LocalRepr, LowerOptions, MainFn, Name, OpMark, Origin, OtherId,
    OtherItem, OtherKind, Param, ParamMode, Place, Proof, RangeExpr, Root, RuntimeNeeds, Scratch,
    SourceInfo, StateCell, StateInit, Stmt, StmtKind, StoreMark, TempPrefix, Template,
    TemplatePart, Type, TypeClass, TypeId, UnOp, Use, Vis,
};
use expect_test::{Expect, expect};

use crate::{RUNTIME, emit, project_files};

const VOID: TypeId = TypeId(0);
const NEVER: TypeId = TypeId(1);
const BOOL: TypeId = TypeId(2);
const INT: TypeId = TypeId(3);
const FLOAT: TypeId = TypeId(4);
const STRING: TypeId = TypeId(5);

const AT: Origin = Origin::Source(Span { start: 0, end: 1 });

/// The mark of an operation that needs no check, and of a checked one.
const PLAIN: OpMark = OpMark {
    proof: Proof::NoCheck,
    zero_test: false,
    non_negative: false,
    in_index: false,
};
const CHECKED: OpMark = OpMark {
    proof: Proof::Checked,
    zero_test: true,
    ..PLAIN
};

fn mark(proof: Proof) -> OpMark {
    OpMark { proof, ..PLAIN }
}

/// A `+` or `*` in index position (NUM1).
fn index(proof: Proof) -> OpMark {
    OpMark {
        proof,
        in_index: true,
        ..PLAIN
    }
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
            let class = if ty == Type::String {
                TypeClass::SharedHeap
            } else {
                TypeClass::Plain
            };
            types.push(ty);
            classes.push(class);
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
                legal_for: Some(Target::Rust),
            },
        }
    }

    fn func(&mut self, f: Func) -> ItemId {
        let n = u32::try_from(self.ir.items.len()).expect("a small module");
        self.ir.items.push(Item {
            attrs: Vec::new(),
            cfg: None,
            kind: ItemKind::Fn(f),
            origin: Origin::Source(Span::new(n * 10, n * 10 + 5)),
        });
        ItemId(n)
    }

    /// The head of a function of `module` that this file imports by name.
    fn import(&mut self, module: &str, head: Func) -> OtherId {
        let id = self.ir.others.push(OtherItem {
            local_name: None,
            cfg: None,
            source: "".into(),
            module: module.into(),
            kind: OtherKind::Fn(head),
        });
        match self
            .ir
            .imports
            .iter_mut()
            .find(|import| &*import.module == module)
        {
            Some(import) => import.names.push(ImportName::Item(id)),
            None => self.ir.imports.push(Import {
                source: "".into(),
                module: module.into(),
                names: vec![ImportName::Item(id)],
            }),
        }
        id
    }

    /// `main` and the start function of MOD3, which the compiler makes for it.
    fn main(mut self, f: Func) -> FileIr {
        let returns_int = f.result == INT;
        let main = self.func(f);
        let Origin::Source(span) = self.ir.items[main.0 as usize].origin else {
            unreachable!("`func` gives a source origin")
        };
        self.ir.items.push(Item {
            attrs: Vec::new(),
            cfg: None,
            kind: ItemKind::Main(MainFn {
                main,
                takes_args: false,
                returns_int,
                is_async: false,
            }),
            origin: Origin::Made(span),
        });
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

    fn local(&mut self, name: Name, ty: TypeId, kind: LocalKind, changed: bool) -> LocalId {
        self.locals.push(Local {
            name,
            ty,
            kind,
            repr: LocalRepr::Plain,
            changed,
            unused: false,
            counter: None,
            origin: AT,
        })
    }

    fn param(&mut self, name: &str, ty: TypeId, mode: ParamMode) -> LocalId {
        let local = self.local(user(name), ty, LocalKind::Param, false);
        self.params.push(Param { local, mode });
        local
    }

    fn var(&mut self, name: &str, ty: TypeId) -> LocalId {
        self.local(user(name), ty, LocalKind::Let, false)
    }

    fn changed(&mut self, name: &str, ty: TypeId) -> LocalId {
        self.local(user(name), ty, LocalKind::Let, true)
    }

    fn counter(&mut self, name: &str) -> LocalId {
        self.local(user(name), INT, LocalKind::LoopVar, false)
    }

    /// `cn_<prefix><n>`; the buffer `cn_s<n>` of a template value changes.
    fn temp(&mut self, prefix: TempPrefix, n: u32, ty: TypeId) -> LocalId {
        let kind = if prefix == TempPrefix::S {
            LocalKind::Scratch
        } else {
            LocalKind::Temp
        };
        self.local(Name::Temp { prefix, n }, ty, kind, prefix == TempPrefix::S)
    }

    fn label(&mut self, name: Name) -> LabelId {
        self.labels.push(name)
    }

    fn use_of(&self, local: LocalId, how: Use) -> Expr {
        let place = Place {
            steps: Vec::new(),
            root: Root::Local(local),
        };
        ex(ExprKind::Use { place, how }, self.locals[local].ty)
    }

    fn get(&self, local: LocalId) -> Expr {
        self.use_of(local, Use::Read)
    }

    /// The plain form of a store of a `string` (`toolchain/ir.md`, section 6.2): a copy.
    fn copy(&self, local: LocalId) -> Expr {
        self.use_of(local, Use::Store(StoreMark::Copy(CopyReason::Unproved)))
    }

    fn moved(&self, local: LocalId) -> Expr {
        self.use_of(local, Use::Store(StoreMark::Move))
    }

    fn build(self, name: &str, vis: Vis, result: TypeId, body: Vec<Stmt>) -> Func {
        Func {
            type_params: Vec::new(),
            name: user(name),
            vis,
            params: self.params,
            result,
            is_async: false,
            isolation: Isolation::Nonisolated,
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

    fn main(self, body: Vec<Stmt>) -> Func {
        self.build("main", Vis::Private, VOID, body)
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

fn cmp(op: BinOp, lhs: Expr, rhs: Expr) -> Expr {
    bin(op, lhs, rhs, PLAIN)
}

fn neg(operand: Expr) -> Expr {
    let ty = operand.ty;
    let kind = ExprKind::Unary {
        op: UnOp::Neg,
        operand: Box::new(operand),
        mark: PLAIN,
        scratch: Scratch::default(),
    };
    ex(kind, ty)
}

fn not(operand: Expr) -> Expr {
    let kind = ExprKind::Unary {
        op: UnOp::Not,
        operand: Box::new(operand),
        mark: PLAIN,
        scratch: Scratch::default(),
    };
    ex(kind, BOOL)
}

fn and(lhs: Expr, rhs: Expr) -> Expr {
    ex(ExprKind::And(Box::new(lhs), Box::new(rhs)), BOOL)
}

fn or(lhs: Expr, rhs: Expr) -> Expr {
    ex(ExprKind::Or(Box::new(lhs), Box::new(rhs)), BOOL)
}

fn calls(callee: Callee, args: Vec<Expr>, ty: TypeId, mark: OpMark, scratch: Scratch) -> Expr {
    let call = Call {
        callee,
        type_args: Vec::new(),
        hidden: Vec::new(),
        args: args.into_iter().map(Arg::Value).collect(),
        mark,
        fit_test: false,
        scratch,
    };
    ex(ExprKind::call(call), ty)
}

fn call(item: ItemId, args: Vec<Expr>, ty: TypeId) -> Expr {
    calls(
        Callee::Fn(ItemRef::Own(item)),
        args,
        ty,
        PLAIN,
        Scratch::default(),
    )
}

fn call_other(item: OtherId, args: Vec<Expr>, ty: TypeId) -> Expr {
    calls(
        Callee::Fn(ItemRef::Other(item)),
        args,
        ty,
        PLAIN,
        Scratch::default(),
    )
}

fn key(key: Intrinsic, args: Vec<Expr>, ty: TypeId) -> Expr {
    calls(Callee::Intrinsic(key), args, ty, PLAIN, Scratch::default())
}

fn to_float(e: Expr) -> Expr {
    key(Intrinsic::FloatConstruct, vec![e], FLOAT)
}

/// A template; `buffer` is the scratch local `cn_s` of a template value (section 9.4).
fn template(parts: Vec<TemplatePart>, buffer: Option<LocalId>) -> Expr {
    let template = Template {
        parts,
        scratch: Scratch {
            s: buffer.map(Into::into).unwrap_or_default(),
            ..Scratch::default()
        },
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

fn exec(e: Expr) -> Stmt {
    st(StmtKind::Expr(e))
}

fn print(e: Expr) -> Stmt {
    exec(key(Intrinsic::CorePrint, vec![e], VOID))
}

fn let_(local: LocalId, init: Expr) -> Stmt {
    st(StmtKind::Let {
        local,
        init: Some(init),
    })
}

fn set(local: LocalId, value: Expr) -> Stmt {
    update_by(local, None, value, PLAIN)
}

fn update(local: LocalId, op: AssignOp, value: Expr, mark: OpMark) -> Stmt {
    update_by(local, Some(op), value, mark)
}

fn update_by(local: LocalId, op: Option<AssignOp>, value: Expr, mark: OpMark) -> Stmt {
    st(StmtKind::Assign {
        place: Place {
            steps: Vec::new(),
            root: Root::Local(local),
        },
        op,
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

fn while_(label: Option<LabelId>, cond: Expr, body: Vec<Stmt>) -> Stmt {
    st(StmtKind::While {
        label,
        cond,
        body: Block { stmts: body },
    })
}

fn for_(
    label: Option<LabelId>,
    counter: LocalId,
    from: Expr,
    to: Expr,
    closed: bool,
    body: Vec<Stmt>,
) -> Stmt {
    st(StmtKind::ForRange {
        label,
        counter,
        range: RangeExpr {
            from: Box::new(from),
            to: Box::new(to),
            closed,
        },
        body: Block { stmts: body },
    })
}

/// A case: its modules, the first with `main`, and what the compiled program writes and returns.
pub(crate) struct Case {
    pub(crate) name: &'static str,
    pub(crate) modules: fn() -> Vec<FileIr>,
    pub(crate) stdout: &'static str,
    pub(crate) status: i32,
    /// The first line of standard error; empty when the program writes none.
    pub(crate) stderr: &'static str,
}

const fn ok(name: &'static str, modules: fn() -> Vec<FileIr>, stdout: &'static str) -> Case {
    Case {
        name,
        modules,
        stdout,
        status: 0,
        stderr: "",
    }
}

/// A case that writes `before`, then traps with the line of `kind` and the status 70 (ERR2, ERR3).
const fn trap(name: &'static str, modules: fn() -> Vec<FileIr>, stderr: &'static str) -> Case {
    Case {
        name,
        modules,
        stdout: "before\n",
        status: 70,
        stderr,
    }
}

pub(crate) const CASES: &[Case] = &[
    ok(
        "aligned_forms",
        aligned_forms,
        "3\n7\n42\nleft\nright\ntrue\n",
    ),
    ok(
        "hello",
        hello,
        "hello, \"world\"\n42\n0.30000000000000004\ntrue\n",
    ),
    ok(
        "int_forms",
        int_forms,
        "5\n5\n9\n9\n-14\n-14\n5\n-14\n5\n-14\n-7\n-3.5\n-3\n-3\n1\n1\n343\n-9007199254740991\n9007199254740991\n7\n\
         -9\n2\n7\n9007199254740991\n-0.5\n15\n45\n5\n",
    ),
    ok(
        "comparisons",
        comparisons,
        "false\nfalse\ntrue\ntrue\nfalse\ntrue\ntrue\ntrue\ntrue\nfalse\ntrue\nfalse\nfalse\ntrue\ntrue\ntrue\ntrue\n\
         true\ntrue\nfalse\n",
    ),
    ok(
        "floats",
        floats,
        "10.5\n13\n-0.5\n0.625\n0.5\n-2.5\n2.5\n6.25\nNaN\n2\n2.5495097567963922\nNaN\n-Infinity\n-Infinity\n5e-324\n\
         1e+21\n1e-7\n123456789012345680000\n0\n7\n3.5\n-3\n5.5\n3.125\n",
    ),
    ok("rounding", rounding, "-3\n-2\n-2\n-2\n3\n0\n-3\n0\n"),
    ok(
        "strings",
        strings,
        "tab\there \"q\" back\\slash\nbell\u{7}|nul\0|del\u{7f}|bidi\u{202e}x\u{202c}|\u{e9}\u{1F600}|\u{301}x\n\
         abcdefabc\nhey!\nabcdefabc!\nx\nabc\n42\n",
    ),
    ok(
        "templates",
        templates,
        "sold 3 of tea: 0.5 true (nested 4)\na 1 b 2.5 c false d\nn=3\n",
    ),
    ok(
        "control",
        control,
        "negative\nzero\npositive\n1\n3\n5\n0\n1\n10\n11\ntick\ntick\ntick\n6\n2\n",
    ),
    ok("locals", locals, "side\n1\n5\nside\nvalue 5\nside\n"),
    ok("modules", modules, "hey!\n42\n"),
    ok("keywords", keywords, "5\n"),
    ok("unreachable", unreachable, "5\n"),
    ok(
        "unused_parameters",
        unused_parameters,
        "true\ntrue\ntrue\nfalse\nfalse\n",
    ),
    Case {
        name: "main_int",
        modules: main_int,
        stdout: "exit with 3\n",
        status: 3,
        stderr: "",
    },
    trap(
        "trap_overflow",
        trap_overflow,
        "canoa: trap: integer overflow",
    ),
    trap(
        "trap_division",
        trap_division,
        "canoa: trap: division by zero",
    ),
    trap("trap_assert", trap_assert, "canoa: trap: assertion failed"),
    trap("trap_message", trap_message, "canoa: trap: code 7"),
    trap("trap_pow", trap_pow, "canoa: trap: negative exponent"),
    trap(
        "trap_conversion",
        trap_conversion,
        "canoa: trap: conversion out of range",
    ),
    trap(
        "trap_status",
        trap_status,
        "canoa: trap: conversion out of range",
    ),
    trap("trap_index", trap_index, "canoa: trap: index out of range"),
    trap("trap_native", trap_native, "canoa: trap: foreign exception"),
    trap(
        "trap_foreign",
        trap_foreign,
        "canoa: trap: foreign exception",
    ),
];

fn hello() -> Vec<FileIr> {
    let main = FnB::new().main(vec![
        print(text("hello, \"world\"")),
        print(int(42)),
        print(bin(BinOp::Add, float(0.1), float(0.2), PLAIN)),
        print(boolean(true)),
    ]);
    vec![Module::new("hello").main(main)]
}

/// The rows of `numbers-and-text.md`, section 6.1, by mark; then operands that need parentheses, and compound
/// assignments (rule 5).
fn int_forms() -> Vec<FileIr> {
    let mut f = FnB::new();
    let a = f.var("a", INT);
    let b = f.var("b", INT);
    let n = f.changed("n", INT);
    let int_div = |a, b, mark| {
        calls(
            Callee::Intrinsic(Intrinsic::IntDiv),
            vec![a, b],
            INT,
            mark,
            Scratch::default(),
        )
    };
    let body = vec![
        let_(a, int(7)),
        let_(b, int(-2)),
        print(bin(BinOp::Add, f.get(a), f.get(b), CHECKED)),
        print(bin(BinOp::Add, f.get(a), f.get(b), mark(Proof::In53))),
        print(bin(BinOp::Sub, f.get(a), f.get(b), CHECKED)),
        print(bin(BinOp::Sub, f.get(a), f.get(b), mark(Proof::In32))),
        print(bin(BinOp::Mul, f.get(a), f.get(b), CHECKED)),
        print(bin(BinOp::Mul, f.get(a), f.get(b), mark(Proof::In53))),
        print(bin(BinOp::Add, f.get(a), f.get(b), index(Proof::Index))),
        print(bin(BinOp::Mul, f.get(a), f.get(b), index(Proof::Index))),
        print(bin(BinOp::Add, f.get(a), f.get(b), index(Proof::Checked))),
        print(bin(BinOp::Mul, f.get(a), f.get(b), index(Proof::Checked))),
        print(neg(f.get(a))),
        print(bin(BinOp::Div, f.get(a), f.get(b), PLAIN)),
        print(int_div(f.get(a), f.get(b), CHECKED)),
        print(int_div(f.get(a), f.get(b), PLAIN)),
        print(bin(BinOp::Rem, f.get(a), f.get(b), CHECKED)),
        print(bin(BinOp::Rem, f.get(a), f.get(b), PLAIN)),
        print(bin(BinOp::Pow, f.get(a), int(3), CHECKED)),
        print(key(Intrinsic::IntMIN, vec![], INT)),
        print(key(Intrinsic::IntMAX, vec![], INT)),
        print(key(Intrinsic::IntConstruct, vec![f.get(a)], INT)),
        print(bin(BinOp::Add, neg(f.get(a)), f.get(b), mark(Proof::In53))),
        print(bin(BinOp::Add, int(-5), f.get(a), mark(Proof::In53))),
        print(neg(neg(f.get(a)))),
        print(neg(key(Intrinsic::IntMIN, vec![], INT))),
        print(bin(
            BinOp::Div,
            bin(BinOp::Rem, f.get(a), f.get(b), PLAIN),
            f.get(b),
            PLAIN,
        )),
        let_(n, int(10)),
        update(n, AssignOp::Add, int(5), CHECKED),
        print(f.get(n)),
        update(n, AssignOp::Mul, int(3), mark(Proof::In53)),
        print(f.get(n)),
        update(n, AssignOp::Sub, int(5), mark(Proof::In32)),
        update(n, AssignOp::Rem, int(7), CHECKED),
        print(f.get(n)),
    ];
    vec![Module::new("int_forms").main(f.main(body))]
}

/// Sections 6.1, 6.2 and 8.5: the comparisons of each type, a cast before `<`, and `&&`, `||` and `!`.
fn comparisons() -> Vec<FileIr> {
    let mut f = FnB::new();
    let a = f.var("a", INT);
    let b = f.var("b", INT);
    let x = f.var("x", FLOAT);
    let nan = f.var("nan", FLOAT);
    let s = f.var("s", STRING);
    let t = f.var("t", STRING);
    let body = vec![
        let_(a, int(7)),
        let_(b, int(-2)),
        let_(x, float(7.5)),
        // rustc rejects a comparison with `f64::NAN` itself (the lint `invalid_nan_comparisons`).
        let_(nan, key(Intrinsic::FloatNaN, vec![], FLOAT)),
        let_(s, text("abc")),
        let_(t, f.copy(s)),
        print(cmp(BinOp::Lt, f.get(a), f.get(b))),
        print(cmp(BinOp::Le, f.get(a), f.get(b))),
        print(cmp(BinOp::Gt, f.get(a), f.get(b))),
        print(cmp(BinOp::Ge, f.get(a), f.get(b))),
        print(cmp(BinOp::Eq, f.get(a), f.get(b))),
        print(cmp(BinOp::Ne, f.get(a), f.get(b))),
        print(cmp(BinOp::Lt, to_float(f.get(a)), f.get(x))),
        print(cmp(BinOp::Le, to_float(f.get(a)), f.get(x))),
        print(cmp(BinOp::Gt, f.get(x), to_float(f.get(a)))),
        print(cmp(BinOp::Eq, f.get(nan), f.get(nan))),
        print(cmp(BinOp::Ne, f.get(nan), f.get(nan))),
        print(cmp(BinOp::Lt, f.get(nan), f.get(x))),
        print(cmp(BinOp::Eq, boolean(true), boolean(false))),
        print(cmp(BinOp::Eq, f.get(s), text("abc"))),
        print(cmp(BinOp::Lt, f.get(s), text("abd"))),
        print(cmp(BinOp::Ge, text("abd"), f.get(s))),
        print(cmp(BinOp::Eq, f.get(s), f.get(t))),
        print(cmp(BinOp::Gt, text("\u{e9}"), text("z"))),
        print(or(
            not(and(
                cmp(BinOp::Lt, f.get(a), f.get(b)),
                cmp(BinOp::Lt, f.get(b), f.get(a)),
            )),
            boolean(false),
        )),
        print(cmp(
            BinOp::Eq,
            cmp(BinOp::Lt, f.get(a), f.get(b)),
            cmp(BinOp::Lt, f.get(b), f.get(a)),
        )),
    ];
    vec![Module::new("comparisons").main(f.main(body))]
}

/// Section 6.2, the literals of section 2.4, the conversion of an `int`, and compound assignments.
fn floats() -> Vec<FileIr> {
    let mut f = FnB::new();
    let x = f.var("x", FLOAT);
    let y = f.var("y", FLOAT);
    let n = f.var("n", INT);
    let z = f.changed("z", FLOAT);
    let infinity = || key(Intrinsic::FloatInfinity, vec![], FLOAT);
    let body = vec![
        let_(x, float(2.5)),
        let_(y, float(4.0)),
        let_(n, int(3)),
        print(bin(
            BinOp::Add,
            f.get(x),
            bin(BinOp::Mul, f.get(y), float(2.0), PLAIN),
            PLAIN,
        )),
        print(bin(
            BinOp::Mul,
            bin(BinOp::Add, f.get(x), f.get(y), PLAIN),
            float(2.0),
            PLAIN,
        )),
        print(bin(
            BinOp::Sub,
            f.get(x),
            bin(BinOp::Sub, f.get(y), float(1.0), PLAIN),
            PLAIN,
        )),
        print(bin(BinOp::Div, f.get(x), f.get(y), PLAIN)),
        print(bin(BinOp::Rem, f.get(x), float(2.0), PLAIN)),
        print(neg(f.get(x))),
        print(neg(neg(f.get(x)))),
        print(bin(BinOp::Pow, f.get(x), float(2.0), PLAIN)),
        print(bin(BinOp::Pow, float(1.0), infinity(), PLAIN)),
        print(key(Intrinsic::MathSqrt, vec![f.get(y)], FLOAT)),
        print(key(
            Intrinsic::MathSqrt,
            vec![bin(BinOp::Add, f.get(x), f.get(y), PLAIN)],
            FLOAT,
        )),
        print(key(Intrinsic::FloatNaN, vec![], FLOAT)),
        print(neg(infinity())),
        print(float(f64::NEG_INFINITY)),
        print(float(5e-324)),
        print(float(1e21)),
        print(float(1e-7)),
        print(float(123456789012345680000.0)),
        print(float(-0.0)),
        print(to_float(int(7))),
        print(bin(BinOp::Div, int(7), int(2), PLAIN)),
        print(to_float(neg(f.get(n)))),
        print(bin(BinOp::Add, f.get(x), to_float(f.get(n)), PLAIN)),
        let_(z, float(1.5)),
        update(z, AssignOp::Add, float(1.0), PLAIN),
        update(z, AssignOp::Div, float(2.0), PLAIN),
        update(z, AssignOp::Mul, f.get(x), PLAIN),
        print(f.get(z)),
    ];
    vec![Module::new("floats").main(f.main(body))]
}

/// `Math.floor`, `Math.ceil`, `Math.trunc` and `Math.round` to an `int` (section 6.1).
fn rounding() -> Vec<FileIr> {
    let mut f = FnB::new();
    let v = f.var("v", FLOAT);
    let math = |name, x| key(name, vec![x], INT);
    let body = vec![
        let_(v, float(-2.5)),
        print(math(Intrinsic::MathFloor, f.get(v))),
        print(math(Intrinsic::MathCeil, f.get(v))),
        print(math(Intrinsic::MathTrunc, f.get(v))),
        print(math(Intrinsic::MathRound, f.get(v))),
        print(math(Intrinsic::MathRound, float(2.5))),
        print(math(Intrinsic::MathRound, float(-0.5))),
        print(math(
            Intrinsic::MathFloor,
            bin(BinOp::Add, f.get(v), float(0.25), PLAIN),
        )),
        print(math(Intrinsic::MathRound, float(0.49999999999999994))),
    ];
    vec![Module::new("rounding").main(f.main(body))]
}

/// The escapes of section 8.3; read-only and stored parameters, copies, `+=`, and `string(x)`.
fn strings() -> Vec<FileIr> {
    let mut m = Module::new("strings");
    let mut f = FnB::new();
    let s = f.param("s", STRING, ParamMode::Read);
    let buffer = f.temp(TempPrefix::S, 0, STRING);
    let body = vec![ret(template(vec![hole(f.get(s)), part("!")], Some(buffer)))];
    let shout = m.func(f.build("shout", Vis::Private, STRING, body));
    let mut f = FnB::new();
    let s = f.param("s", STRING, ParamMode::Owned);
    let body = vec![ret(f.moved(s))];
    let keep = m.func(f.build("keep", Vis::Private, STRING, body));

    let mut f = FnB::new();
    let t = f.var("t", STRING);
    let u = f.changed("u", STRING);
    let buffer = f.temp(TempPrefix::S, 0, STRING);
    let construct = calls(
        Callee::Intrinsic(Intrinsic::StringConstruct),
        vec![int(42)],
        STRING,
        PLAIN,
        Scratch {
            s: buffer.into(),
            ..Scratch::default()
        },
    );
    let body = vec![
        print(text("tab\there \"q\" back\\slash")),
        print(text(
            "bell\u{7}|nul\0|del\u{7f}|bidi\u{202e}x\u{202c}|\u{e9}\u{1F600}|\u{301}x",
        )),
        let_(t, text("abc")),
        let_(u, f.copy(t)),
        update(u, AssignOp::Add, text("def"), PLAIN),
        update(u, AssignOp::Add, f.get(t), PLAIN),
        print(f.get(u)),
        print(call(shout, vec![text("hey")], STRING)),
        print(call(shout, vec![f.get(u)], STRING)),
        print(call(keep, vec![text("x")], STRING)),
        print(call(keep, vec![f.copy(t)], STRING)),
        print(construct),
    ];
    vec![m.main(f.main(body))]
}

/// Section 11.1: the parts of each type into the buffer of `print`, a template inside a template, and a
/// template value.
fn templates() -> Vec<FileIr> {
    let mut f = FnB::new();
    let n = f.var("n", INT);
    let item = f.var("item", STRING);
    let price = f.var("price", FLOAT);
    let ok = f.var("ok", BOOL);
    let line = f.var("line", STRING);
    let buffer = f.temp(TempPrefix::S, 0, STRING);
    let nested = template(vec![hole(bin(BinOp::Add, f.get(n), int(1), CHECKED))], None);
    let body = vec![
        let_(n, int(3)),
        let_(item, text("tea")),
        let_(price, float(0.5)),
        let_(ok, boolean(true)),
        print(template(
            vec![
                part("sold "),
                hole(f.get(n)),
                part(" of "),
                hole(f.get(item)),
                part(": "),
                hole(f.get(price)),
                part(" "),
                hole(f.get(ok)),
                part(" (nested "),
                hole(nested),
                part(")"),
            ],
            None,
        )),
        let_(
            line,
            template(
                vec![
                    part("a "),
                    hole(int(1)),
                    part(" b "),
                    hole(float(2.5)),
                    part(" c "),
                    hole(boolean(false)),
                    part(" d"),
                ],
                Some(buffer),
            ),
        ),
        print(f.get(line)),
        print(template(vec![part("n="), hole(f.get(n))], None)),
    ];
    vec![Module::new("templates").main(f.main(body))]
}

/// `if` with `else if`, `return` with and without a value, open and closed ranges, labels, `while`, and the
/// `while true` of a made label.
fn control() -> Vec<FileIr> {
    let mut m = Module::new("control");
    let mut f = FnB::new();
    let n = f.param("n", INT, ParamMode::Read);
    let body = vec![if_(
        cmp(BinOp::Lt, f.get(n), int(0)),
        vec![print(text("negative")), st(StmtKind::Return(None))],
        vec![if_(
            cmp(BinOp::Eq, f.get(n), int(0)),
            vec![print(text("zero"))],
            vec![print(text("positive"))],
        )],
    )];
    let sign = m.func(f.build("sign", Vis::Private, VOID, body));

    let mut f = FnB::new();
    let limit = f.param("limit", INT, ParamMode::Read);
    let i = f.counter("i");
    let even = and(
        cmp(BinOp::Eq, bin(BinOp::Rem, f.get(i), int(2), PLAIN), int(0)),
        cmp(BinOp::Gt, f.get(i), int(0)),
    );
    let body = vec![
        for_(
            None,
            i,
            int(0),
            f.get(limit),
            false,
            vec![if_(even, vec![ret(f.get(i))], vec![])],
        ),
        ret(int(-1)),
    ];
    let first_even = m.func(f.build("first_even", Vis::Private, INT, body));

    let mut f = FnB::new();
    let i = f.counter("i");
    let row = f.counter("row");
    let col = f.counter("col");
    let k = f.changed("k", INT);
    let outer = f.label(user("outer"));
    let made = f.label(Name::Label(0));
    let body = vec![
        exec(call(sign, vec![int(-5)], VOID)),
        exec(call(sign, vec![int(0)], VOID)),
        exec(call(sign, vec![int(3)], VOID)),
        for_(
            None,
            i,
            int(0),
            int(6),
            true,
            vec![
                if_(
                    cmp(BinOp::Eq, bin(BinOp::Rem, f.get(i), int(2), PLAIN), int(0)),
                    vec![st(StmtKind::Continue(None))],
                    vec![],
                ),
                print(f.get(i)),
            ],
        ),
        for_(
            Some(outer),
            row,
            int(0),
            int(3),
            false,
            vec![for_(
                None,
                col,
                int(0),
                int(3),
                false,
                vec![
                    if_(
                        cmp(BinOp::Eq, f.get(col), int(2)),
                        vec![st(StmtKind::Continue(Some(outer)))],
                        vec![],
                    ),
                    if_(
                        cmp(BinOp::Eq, f.get(row), int(2)),
                        vec![st(StmtKind::Break(Some(outer)))],
                        vec![],
                    ),
                    print(bin(
                        BinOp::Add,
                        bin(BinOp::Mul, f.get(row), int(10), mark(Proof::In53)),
                        f.get(col),
                        mark(Proof::In53),
                    )),
                ],
            )],
        ),
        let_(k, int(0)),
        while_(
            None,
            cmp(BinOp::Lt, f.get(k), int(3)),
            vec![
                print(text("tick")),
                update(k, AssignOp::Add, int(1), mark(Proof::In53)),
            ],
        ),
        while_(
            Some(made),
            boolean(true),
            vec![
                update(k, AssignOp::Add, int(1), mark(Proof::In53)),
                if_(
                    cmp(BinOp::Gt, f.get(k), int(5)),
                    vec![st(StmtKind::Break(Some(made)))],
                    vec![],
                ),
            ],
        ),
        print(f.get(k)),
        print(call(first_even, vec![int(10)], INT)),
    ];
    vec![m.main(f.main(body))]
}

/// A temporary that each branch assigns, a first value that no path reads (`unused_assignments`, TGT3), a call in
/// the argument of `print` that prints first, and a value that a statement drops.
fn locals() -> Vec<FileIr> {
    let mut m = Module::new("locals");
    let body = vec![print(text("side")), ret(int(5))];
    let side = m.func(FnB::new().build("side", Vis::Private, INT, body));
    let mut f = FnB::new();
    let pick = f.temp(TempPrefix::T, 0, INT);
    let x = f.var("x", INT);
    let y = f.changed("y", INT);
    let body = vec![
        st(StmtKind::Let {
            local: pick,
            init: None,
        }),
        if_(
            cmp(BinOp::Gt, call(side, vec![], INT), int(3)),
            vec![set(pick, int(1))],
            vec![set(pick, int(2))],
        ),
        print(f.get(pick)),
        let_(x, int(4)),
        let_(y, int(0)),
        set(y, bin(BinOp::Add, f.get(x), int(1), CHECKED)),
        print(f.get(y)),
        print(template(
            vec![part("value "), hole(call(side, vec![], INT))],
            None,
        )),
        exec(call(side, vec![], INT)),
    ];
    vec![m.main(f.main(body))]
}

/// `export fn shout(read s: string): string { return `${s}!` }`, or its head only.
fn shout(with_body: bool) -> Func {
    let mut f = FnB::new();
    let s = f.param("s", STRING, ParamMode::Read);
    let mut body = Vec::new();
    if with_body {
        let buffer = f.temp(TempPrefix::S, 0, STRING);
        body.push(ret(template(vec![hole(f.get(s)), part("!")], Some(buffer))));
    }
    f.build("shout", Vis::Export, STRING, body)
}

/// `public fn twice(n: int): int { return n * 2 }`, with the product proved in 53 bits; or its head only.
fn twice(with_body: bool) -> Func {
    let mut f = FnB::new();
    let n = f.param("n", INT, ParamMode::Read);
    let mut body = Vec::new();
    if with_body {
        body.push(ret(bin(BinOp::Mul, f.get(n), int(2), mark(Proof::In53))));
    }
    f.build("twice", Vis::Public, INT, body)
}

/// Two modules: an import of two names from a module in a folder whose name has a `-` (MOD5). The other module
/// names no runtime function, so it has no `use` of `cn_rt`.
fn modules() -> Vec<FileIr> {
    let mut tools = Module::new("lib/text-tools");
    tools.func(shout(true));
    tools.func(twice(true));
    let mut m = Module::new("modules");
    let shout = m.import("lib/text-tools", shout(false));
    let twice = m.import("lib/text-tools", twice(false));
    let main = FnB::new().main(vec![
        print(call_other(shout, vec![text("hey")], STRING)),
        print(call_other(twice, vec![int(21)], INT)),
        exec(call_other(twice, vec![int(1)], INT)),
    ]);
    vec![m.main(main), tools.ir]
}

/// Rust keywords as names: `r#` (MOD5), and `cn_` for the four that `r#` cannot take.
fn keywords() -> Vec<FileIr> {
    let mut m = Module::new("keywords");
    let mut f = FnB::new();
    let matched = f.param("match", INT, ParamMode::Read);
    let fn_ = f.var("fn", INT);
    let krate = f.var("crate", INT);
    let body = vec![
        let_(fn_, bin(BinOp::Add, f.get(matched), int(1), CHECKED)),
        let_(krate, f.get(fn_)),
        ret(f.get(krate)),
    ];
    let looped = m.func(f.build("loop", Vis::Private, INT, body));
    let main = FnB::new().main(vec![print(call(looped, vec![int(4)], INT))]);
    vec![m.main(main)]
}

fn unreachable() -> Vec<FileIr> {
    let mut m = Module::new("unreachable");
    let mut f = FnB::new();
    let n = f.param("n", INT, ParamMode::Read);
    let body = vec![
        if_(
            cmp(BinOp::Gt, f.get(n), int(0)),
            vec![ret(f.get(n))],
            vec![],
        ),
        st(StmtKind::Unreachable),
    ];
    let positive = m.func(f.build("positive", Vis::Private, INT, body));
    let main = FnB::new().main(vec![print(call(positive, vec![int(5)], INT))]);
    vec![m.main(main)]
}

/// A record and two enums whose type parameter no field names: the marker field and the impls of
/// `../../spec/targets/rust.md`, sections 5.1 and 5.2.
fn unused_parameters() -> Vec<FileIr> {
    let mut m = Module::new("unused_parameters");
    m.ir.types.push(Type::Param(0));
    m.ir.classes.push(TypeClass::Owned);
    let field = |name: &str, ty| canoa_ir::FieldDecl {
        name: user(name),
        ty,
        optional: false,
        default: None,
        indirect: false,
    };
    let variant = |name: &str, fields| canoa_ir::VariantDecl {
        name: user(name),
        fields,
        raw: None,
    };
    let enumeration = |variants| canoa_ir::DeclKind::Enum {
        variants,
        raw: None,
        swift_moved_case: false,
    };
    let derives = |rust_copy, rust_eq_hash| canoa_ir::NativeDerives {
        rust_clone: true,
        rust_copy,
        rust_partial_eq: true,
        rust_eq_hash,
        ..Default::default()
    };
    let mut named = |name: &str, kind, native, class| {
        let decl = m.ir.decls.push(canoa_ir::TypeDecl {
            local_name: None,
            cfg: None,
            type_params: vec![canoa_ir::TypeParam {
                name: user("T"),
                constraints: Default::default(),
                needs: Vec::new(),
            }],
            name: user(name),
            module: "unused_parameters".into(),
            source: "src/unused_parameters.cn".into(),
            vis: Vis::Private,
            kind,
            source_fields: Vec::new(),
            native,
        });
        m.ir.items.push(Item {
            attrs: Vec::new(),
            cfg: None,
            kind: ItemKind::Type(decl),
            origin: AT,
        });
        m.ir.classes.push(class);
        m.ir.types.push(Type::Named {
            decl,
            args: vec![STRING],
        })
    };
    let tag = named(
        "Tag",
        canoa_ir::DeclKind::Record {
            fields: vec![field("name", STRING)],
        },
        derives(false, false),
        TypeClass::Owned,
    );
    let id = named(
        "Id",
        enumeration(vec![
            variant("Known", vec![field("value", INT)]),
            variant("Unknown", vec![]),
        ]),
        derives(true, false),
        TypeClass::Plain,
    );
    let side = named(
        "Side",
        enumeration(vec![variant("Left", vec![]), variant("Right", vec![])]),
        derives(true, true),
        TypeClass::Plain,
    );
    let mut f = FnB::new();
    let (t, i, s) = (f.var("t", tag), f.var("i", id), f.var("s", side));
    let is = |operand: Expr, variant| {
        ex(
            ExprKind::Is {
                operand: Box::new(operand),
                variant,
            },
            BOOL,
        )
    };
    let main = vec![
        let_(
            t,
            ex(
                ExprKind::Record {
                    ty: tag,
                    fields: vec![canoa_ir::FieldInit {
                        field: 0,
                        value: text("a"),
                        from: canoa_ir::FieldFrom::Written,
                    }],
                },
                tag,
            ),
        ),
        let_(
            i,
            ex(
                ExprKind::Variant {
                    ty: id,
                    variant: 0,
                    payload: vec![int(7)],
                },
                id,
            ),
        ),
        let_(
            s,
            ex(
                ExprKind::Variant {
                    ty: side,
                    variant: 0,
                    payload: Vec::new(),
                },
                side,
            ),
        ),
        print(cmp(BinOp::Eq, f.get(t), f.copy(t))),
        print(cmp(BinOp::Eq, f.get(i), f.get(i))),
        print(is(f.get(s), 0)),
        print(is(f.get(i), 1)),
        print(cmp(
            BinOp::Eq,
            f.get(s),
            ex(
                ExprKind::Variant {
                    ty: side,
                    variant: 1,
                    payload: Vec::new(),
                },
                side,
            ),
        )),
    ];
    vec![m.main(f.main(main))]
}

/// `main` returns the status of the process (MOD3).
fn main_int() -> Vec<FileIr> {
    let main = FnB::new().build(
        "main",
        Vis::Private,
        INT,
        vec![print(text("exit with 3")), ret(int(3))],
    );
    vec![Module::new("main_int").main(main)]
}

/// A module whose `main` writes `before`, then runs `body`.
fn trapping(module: &str, f: FnB, mut body: Vec<Stmt>) -> Vec<FileIr> {
    body.insert(0, print(text("before")));
    vec![Module::new(module).main(f.main(body))]
}

fn max() -> Expr {
    key(Intrinsic::IntMAX, vec![], INT)
}

/// A trap inside the argument of `print` writes no part of its line (ERR3, point 4).
fn trap_overflow() -> Vec<FileIr> {
    let sum = bin(BinOp::Add, max(), int(1), CHECKED);
    trapping(
        "trap_overflow",
        FnB::new(),
        vec![print(template(vec![part("partial "), hole(sum)], None))],
    )
}

fn trap_division() -> Vec<FileIr> {
    let mut f = FnB::new();
    let zero = f.var("zero", INT);
    let div = calls(
        Callee::Intrinsic(Intrinsic::IntDiv),
        vec![int(7), f.get(zero)],
        INT,
        CHECKED,
        Scratch::default(),
    );
    trapping("trap_division", f, vec![let_(zero, int(0)), print(div)])
}

fn trap_assert() -> Vec<FileIr> {
    let assert = key(
        Intrinsic::CoreAssert,
        vec![cmp(BinOp::Gt, int(1), int(2)), text("never written")],
        VOID,
    );
    trapping("trap_assert", FnB::new(), vec![exec(assert)])
}

/// `trap(message)`: the first line holds the message up to its first line feed.
fn trap_message() -> Vec<FileIr> {
    let mut f = FnB::new();
    let n = f.var("n", INT);
    let buffer = f.temp(TempPrefix::S, 0, STRING);
    let message = template(
        vec![part("code "), hole(f.get(n)), part("\nsecond line")],
        Some(buffer),
    );
    let body = vec![
        let_(n, int(7)),
        exec(key(Intrinsic::CoreTrap, vec![message], NEVER)),
    ];
    trapping("trap_message", f, body)
}

fn trap_pow() -> Vec<FileIr> {
    let pow = bin(BinOp::Pow, int(2), int(-1), CHECKED);
    trapping("trap_pow", FnB::new(), vec![print(pow)])
}

fn trap_conversion() -> Vec<FileIr> {
    let floor = key(
        Intrinsic::MathFloor,
        vec![key(Intrinsic::FloatNaN, vec![], FLOAT)],
        INT,
    );
    trapping("trap_conversion", FnB::new(), vec![print(floor)])
}

/// A status outside 0 to 255 (MOD3).
fn trap_status() -> Vec<FileIr> {
    let main = FnB::new().build(
        "main",
        Vis::Private,
        INT,
        vec![print(text("before")), ret(int(300))],
    );
    vec![Module::new("trap_status").main(main)]
}

fn trap_index() -> Vec<FileIr> {
    let sum = bin(BinOp::Add, max(), int(1), index(Proof::Checked));
    trapping("trap_index", FnB::new(), vec![print(sum)])
}

/// A native panic under the start function: a `%` whose mark has no zero test, by zero. The runtime
/// writes the line of its trap (ERR2, "Native failures").
fn trap_native() -> Vec<FileIr> {
    let mut m = Module::new("trap_native");
    let mut f = FnB::new();
    let a = f.param("a", INT, ParamMode::Read);
    let b = f.param("b", INT, ParamMode::Read);
    let body = vec![ret(bin(BinOp::Rem, f.get(a), f.get(b), PLAIN))];
    let rem = m.func(f.build("rem", Vis::Private, INT, body));
    let main = FnB::new().main(vec![
        print(text("before")),
        print(call(rem, vec![int(7), int(0)], INT)),
    ]);
    vec![m.main(main)]
}

/// A panic that is neither a trap nor a native failure of ERR2 is a foreign exception (ERR5): here an
/// `Unreachable` that a wrong IR reaches.
fn trap_foreign() -> Vec<FileIr> {
    let mut m = Module::new("trap_foreign");
    let body = vec![st(StmtKind::Unreachable)];
    let never = m.func(FnB::new().build("never", Vis::Private, INT, body));
    let main = FnB::new().main(vec![print(text("before")), print(call(never, vec![], INT))]);
    vec![m.main(main)]
}

/// More than 65,536 bytes of lines, then one line longer than the buffer of `print` (STR7).
pub(crate) fn buffer() -> FileIr {
    let mut f = FnB::new();
    let i = f.changed("i", INT);
    let s = f.changed("s", STRING);
    let j = f.changed("j", INT);
    let step = || mark(Proof::In53);
    let body = vec![
        let_(i, int(0)),
        while_(
            None,
            cmp(BinOp::Lt, f.get(i), int(2_000)),
            vec![
                print(template(vec![hole(f.get(i)), part(&"-".repeat(95))], None)),
                update(i, AssignOp::Add, int(1), step()),
            ],
        ),
        let_(s, text("")),
        let_(j, int(0)),
        while_(
            None,
            cmp(BinOp::Lt, f.get(j), int(7_000)),
            vec![
                update(s, AssignOp::Add, text("xxxxxxxxxx"), PLAIN),
                update(j, AssignOp::Add, int(1), step()),
            ],
        ),
        print(f.get(s)),
        print(text("end")),
    ];
    Module::new("buffer").main(f.main(body))
}

pub(crate) fn buffer_stdout() -> String {
    let lines: String = (0..2_000)
        .map(|i| format!("{i}{}\n", "-".repeat(95)))
        .collect();
    lines + &"x".repeat(70_000) + "\nend\n"
}

/// The files that `emit` prints for `modules`, with no name space.
fn printed(modules: &[FileIr]) -> String {
    let mut text = String::new();
    for ir in modules {
        for file in emit(ir, &EmitOptions::default()).files {
            text += &format!("==> {}\n{}", file.path, file.text);
        }
    }
    text
}

fn check(name: &str, expect: Expect) {
    let case = CASES
        .iter()
        .find(|case| case.name == name)
        .expect("a case of this name");
    expect.assert_eq(&printed(&(case.modules)()));
}

#[test]
fn hello_prints_each_type() {
    check(
        "hello",
        expect![[r#"
            ==> hello.cn.rs
            // Generated by canoa from src/hello.cn. Do not edit.

            use crate::canoa::cn_rt;

            // src/hello.cn:1
            fn main() {
                cn_rt::print(|cn_o| cn_o.push_str("hello, \"world\""));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, 42i64 as i64));
                cn_rt::print(|cn_o| cn_rt::write_float(cn_o, (0.1f64 + 0.2f64) as f64));
                cn_rt::print(|cn_o| cn_o.push_str(if true { "true" } else { "false" }));
            }

            // src/hello.cn:1
            pub fn cn_main(args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> ::std::primitive::i32 {
                cn_rt::cn_start();
                crate::canoa::cn_isolate();
                cn_rt::cn_set_args(args);
                cn_rt::cn_main_task(|| main());
                cn_rt::cn_end(0)
            }
        "#]],
    );
}

#[test]
fn int_forms_follow_section_6_1() {
    check(
        "int_forms",
        expect![[r#"
            ==> int_forms.cn.rs
            // Generated by canoa from src/int_forms.cn. Do not edit.

            use crate::canoa::cn_rt;

            // src/int_forms.cn:1
            fn main() {
                let a = 7i64;
                let b = -2i64;
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, cn_rt::int_add(a, b) as i64));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, a.wrapping_add(b) as i64));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, cn_rt::int_sub(a, b) as i64));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, a.wrapping_sub(b) as i64));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, cn_rt::int_mul(a, b) as i64));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, a.wrapping_mul(b) as i64));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, cn_rt::idx_add(a, b) as i64));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, cn_rt::idx_mul(a, b) as i64));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, cn_rt::idx_checked_add(a, b) as i64));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, cn_rt::idx_checked_mul(a, b) as i64));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, (-a) as i64));
                cn_rt::print(|cn_o| cn_rt::write_float(cn_o, (a as f64 / b as f64) as f64));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, cn_rt::int_div(a, b) as i64));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, (a / b) as i64));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, cn_rt::int_rem(a, b) as i64));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, (a % b) as i64));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, cn_rt::int_pow(a, 3i64) as i64));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, (-9007199254740991i64) as i64));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, 9007199254740991i64 as i64));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, a as i64));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, (-a).wrapping_add(b) as i64));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, (-5i64).wrapping_add(a) as i64));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, (-(-a)) as i64));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, (-(-9007199254740991i64)) as i64));
                cn_rt::print(|cn_o| cn_rt::write_float(cn_o, ((a % b) as f64 / b as f64) as f64));
                let mut n = 10i64;
                n = cn_rt::int_add(n, 5i64);
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, n as i64));
                n = n.wrapping_mul(3i64);
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, n as i64));
                n = n.wrapping_sub(5i64);
                n = cn_rt::int_rem(n, 7i64);
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, n as i64));
            }

            // src/int_forms.cn:1
            pub fn cn_main(args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> ::std::primitive::i32 {
                cn_rt::cn_start();
                crate::canoa::cn_isolate();
                cn_rt::cn_set_args(args);
                cn_rt::cn_main_task(|| main());
                cn_rt::cn_end(0)
            }
        "#]],
    );
}

#[test]
fn comparisons_follow_sections_6_and_8_5() {
    check(
        "comparisons",
        expect![[r#"
            ==> comparisons.cn.rs
            // Generated by canoa from src/comparisons.cn. Do not edit.

            use crate::canoa::cn_rt;

            // src/comparisons.cn:1
            fn main() {
                let a = 7i64;
                let b = -2i64;
                let x = 7.5f64;
                let nan = f64::NAN;
                let s = "abc".to_string();
                let t = s.clone();
                cn_rt::print(|cn_o| cn_o.push_str(if a < b { "true" } else { "false" }));
                cn_rt::print(|cn_o| cn_o.push_str(if a <= b { "true" } else { "false" }));
                cn_rt::print(|cn_o| cn_o.push_str(if a > b { "true" } else { "false" }));
                cn_rt::print(|cn_o| cn_o.push_str(if a >= b { "true" } else { "false" }));
                cn_rt::print(|cn_o| cn_o.push_str(if a == b { "true" } else { "false" }));
                cn_rt::print(|cn_o| cn_o.push_str(if a != b { "true" } else { "false" }));
                cn_rt::print(|cn_o| cn_o.push_str(if (a as f64) < x { "true" } else { "false" }));
                cn_rt::print(|cn_o| cn_o.push_str(if (a as f64) <= x { "true" } else { "false" }));
                cn_rt::print(|cn_o| cn_o.push_str(if x > (a as f64) { "true" } else { "false" }));
                cn_rt::print(|cn_o| cn_o.push_str(if nan == nan { "true" } else { "false" }));
                cn_rt::print(|cn_o| cn_o.push_str(if nan != nan { "true" } else { "false" }));
                cn_rt::print(|cn_o| cn_o.push_str(if nan < x { "true" } else { "false" }));
                cn_rt::print(|cn_o| cn_o.push_str(if true == false { "true" } else { "false" }));
                cn_rt::print(|cn_o| cn_o.push_str(if s.as_str() == "abc" { "true" } else { "false" }));
                cn_rt::print(|cn_o| cn_o.push_str(if s.as_str() < "abd" { "true" } else { "false" }));
                cn_rt::print(|cn_o| cn_o.push_str(if "abd" >= s.as_str() { "true" } else { "false" }));
                cn_rt::print(|cn_o| cn_o.push_str(if s == t { "true" } else { "false" }));
                cn_rt::print(|cn_o| cn_o.push_str(if "é" > "z" { "true" } else { "false" }));
                cn_rt::print(|cn_o| cn_o.push_str(if (!((a < b) && (b < a))) || false { "true" } else { "false" }));
                cn_rt::print(|cn_o| cn_o.push_str(if (a < b) == (b < a) { "true" } else { "false" }));
            }

            // src/comparisons.cn:1
            pub fn cn_main(args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> ::std::primitive::i32 {
                cn_rt::cn_start();
                crate::canoa::cn_isolate();
                cn_rt::cn_set_args(args);
                cn_rt::cn_main_task(|| main());
                cn_rt::cn_end(0)
            }
        "#]],
    );
}

#[test]
fn float_forms_follow_section_6_2() {
    check(
        "floats",
        expect![[r#"
            ==> floats.cn.rs
            // Generated by canoa from src/floats.cn. Do not edit.

            use crate::canoa::cn_rt;

            // src/floats.cn:1
            fn main() {
                let x = 2.5f64;
                let y = 4f64;
                let n = 3i64;
                cn_rt::print(|cn_o| cn_rt::write_float(cn_o, (x + (y * 2f64)) as f64));
                cn_rt::print(|cn_o| cn_rt::write_float(cn_o, ((x + y) * 2f64) as f64));
                cn_rt::print(|cn_o| cn_rt::write_float(cn_o, (x - (y - 1f64)) as f64));
                cn_rt::print(|cn_o| cn_rt::write_float(cn_o, (x / y) as f64));
                cn_rt::print(|cn_o| cn_rt::write_float(cn_o, (x % 2f64) as f64));
                cn_rt::print(|cn_o| cn_rt::write_float(cn_o, (-x) as f64));
                cn_rt::print(|cn_o| cn_rt::write_float(cn_o, (-(-x)) as f64));
                cn_rt::print(|cn_o| cn_rt::write_float(cn_o, cn_rt::float_pow(x, 2f64) as f64));
                cn_rt::print(|cn_o| cn_rt::write_float(cn_o, cn_rt::float_pow(1f64, f64::INFINITY) as f64));
                cn_rt::print(|cn_o| cn_rt::write_float(cn_o, y.sqrt() as f64));
                cn_rt::print(|cn_o| cn_rt::write_float(cn_o, (x + y).sqrt() as f64));
                cn_rt::print(|cn_o| cn_rt::write_float(cn_o, f64::NAN as f64));
                cn_rt::print(|cn_o| cn_rt::write_float(cn_o, (-f64::INFINITY) as f64));
                cn_rt::print(|cn_o| cn_rt::write_float(cn_o, f64::NEG_INFINITY as f64));
                cn_rt::print(|cn_o| cn_rt::write_float(cn_o, 5e-324f64 as f64));
                cn_rt::print(|cn_o| cn_rt::write_float(cn_o, 1e+21f64 as f64));
                cn_rt::print(|cn_o| cn_rt::write_float(cn_o, 1e-7f64 as f64));
                cn_rt::print(|cn_o| cn_rt::write_float(cn_o, 123456789012345680000f64 as f64));
                cn_rt::print(|cn_o| cn_rt::write_float(cn_o, (-0f64) as f64));
                cn_rt::print(|cn_o| cn_rt::write_float(cn_o, (7i64 as f64) as f64));
                cn_rt::print(|cn_o| cn_rt::write_float(cn_o, (7i64 as f64 / 2i64 as f64) as f64));
                cn_rt::print(|cn_o| cn_rt::write_float(cn_o, ((-n) as f64) as f64));
                cn_rt::print(|cn_o| cn_rt::write_float(cn_o, (x + (n as f64)) as f64));
                let mut z = 1.5f64;
                z = z + 1f64;
                z = z / 2f64;
                z = z * x;
                cn_rt::print(|cn_o| cn_rt::write_float(cn_o, z as f64));
            }

            // src/floats.cn:1
            pub fn cn_main(args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> ::std::primitive::i32 {
                cn_rt::cn_start();
                crate::canoa::cn_isolate();
                cn_rt::cn_set_args(args);
                cn_rt::cn_main_task(|| main());
                cn_rt::cn_end(0)
            }
        "#]],
    );
}

#[test]
fn rounding_converts_to_int() {
    check(
        "rounding",
        expect![[r#"
            ==> rounding.cn.rs
            // Generated by canoa from src/rounding.cn. Do not edit.

            use crate::canoa::cn_rt;

            // src/rounding.cn:1
            fn main() {
                let v = -2.5f64;
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, cn_rt::int_from_float(v.floor()) as i64));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, cn_rt::int_from_float(v.ceil()) as i64));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, cn_rt::int_from_float(v.trunc()) as i64));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, cn_rt::int_from_float(cn_rt::round_half_up(v)) as i64));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, cn_rt::int_from_float(cn_rt::round_half_up(2.5f64)) as i64));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, cn_rt::int_from_float(cn_rt::round_half_up(-0.5f64)) as i64));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, cn_rt::int_from_float((v + 0.25f64).floor()) as i64));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, cn_rt::int_from_float(cn_rt::round_half_up(0.49999999999999994f64)) as i64));
            }

            // src/rounding.cn:1
            pub fn cn_main(args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> ::std::primitive::i32 {
                cn_rt::cn_start();
                crate::canoa::cn_isolate();
                cn_rt::cn_set_args(args);
                cn_rt::cn_main_task(|| main());
                cn_rt::cn_end(0)
            }
        "#]],
    );
}

#[test]
fn strings_escape_borrow_and_copy() {
    check(
        "strings",
        expect![[r#"
            ==> strings.cn.rs
            // Generated by canoa from src/strings.cn. Do not edit.

            use crate::canoa::cn_rt;

            // src/strings.cn:1
            fn shout(s: &str) -> String {
                return { let mut cn_s0 = String::with_capacity(17); cn_s0.push_str(s); cn_s0.push_str("!"); cn_s0 };
            }

            // src/strings.cn:2
            fn keep(s: String) -> String {
                return s;
            }

            // src/strings.cn:3
            fn main() {
                cn_rt::print(|cn_o| cn_o.push_str("tab\there \"q\" back\\slash"));
                cn_rt::print(|cn_o| cn_o.push_str("bell\u{7}|nul\u{0}|del\u{7f}|bidi\u{202e}x\u{202c}|é😀|́x"));
                let t = "abc".to_string();
                let mut u = t.clone();
                u += "def";
                u += &t;
                cn_rt::print(|cn_o| cn_o.push_str(&u));
                cn_rt::print(|cn_o| cn_o.push_str(&shout("hey")));
                cn_rt::print(|cn_o| cn_o.push_str(&shout(&u)));
                cn_rt::print(|cn_o| cn_o.push_str(&keep("x".to_string())));
                cn_rt::print(|cn_o| cn_o.push_str(&keep(t.clone())));
                cn_rt::print(|cn_o| cn_o.push_str(&{ let mut cn_s0 = String::with_capacity(16); cn_rt::write_int(&mut cn_s0, 42i64 as i64); cn_s0 }));
            }

            // src/strings.cn:3
            pub fn cn_main(args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> ::std::primitive::i32 {
                cn_rt::cn_start();
                crate::canoa::cn_isolate();
                cn_rt::cn_set_args(args);
                cn_rt::cn_main_task(|| main());
                cn_rt::cn_end(0)
            }
        "#]],
    );
}

/// Row 131 and section 4.4 (CD-rust-26): the parts of a `split` that is only iterated, indexed and measured are
/// `&str` views; a part converts where it is stored or returned, and a list that is returned stays `Vec<String>`.
#[test]
fn split_parts_stay_views_until_they_escape() {
    let mut m = Module::new("split_views");
    let list = m.ir.types.push(Type::Array(STRING));
    m.ir.classes.push(TypeClass::Owned);
    let split = |s, t| key(Intrinsic::StringSplit, vec![s, t], list);
    let at = |local, i, how| {
        let index = canoa_ir::Step::Index {
            index: Box::new(int(i)),
            check: canoa_ir::IndexCheck {
                passed: false,
                elem_may_be_null: false,
            },
        };
        let place = Place {
            root: Root::Local(local),
            steps: vec![index],
        };
        ex(ExprKind::Use { place, how }, STRING)
    };
    let copy = Use::Store(StoreMark::Copy(CopyReason::Unproved));

    let mut f = FnB::new();
    let s = f.param("s", STRING, ParamMode::Read);
    let sep = f.param("sep", STRING, ParamMode::Read);
    let parts = f.var("parts", list);
    let body = vec![
        let_(parts, split(f.get(s), f.get(sep))),
        ret(at(parts, 0, copy)),
    ];
    m.func(f.build("first", Vis::Private, STRING, body));

    let mut f = FnB::new();
    let s = f.param("s", STRING, ParamMode::Read);
    let parts = f.var("parts", list);
    let body = vec![let_(parts, split(f.get(s), text(","))), ret(f.moved(parts))];
    m.func(f.build("whole", Vis::Private, list, body));

    // A `for` that does not consume the list (it runs again in an outer loop) keeps the `Vec<&str>`.
    let mut f = FnB::new();
    let s = f.param("s", STRING, ParamMode::Read);
    let parts = f.var("parts", list);
    let part = f.local(user("part"), STRING, LocalKind::LoopVar, false);
    let body = vec![
        let_(parts, split(f.get(s), text(";;"))),
        st(StmtKind::ForEach {
            label: None,
            binding: canoa_ir::LoopBinding::One(part),
            over: f.get(parts),
            kind: canoa_ir::LoopKind::View,
            body: Block {
                stmts: vec![print(f.get(part))],
            },
            scratch: Scratch::default(),
        }),
    ];
    m.func(f.build("again", Vis::Private, VOID, body));

    let mut f = FnB::new();
    let source = f.var("text", STRING);
    let lines = f.temp(TempPrefix::T, 1, list);
    let line = f.local(user("line"), STRING, LocalKind::LoopVar, false);
    let fields = f.var("fields", list);
    let kept = f.var("kept", STRING);
    let held = f.var("held", STRING);
    let each = vec![
        let_(fields, split(f.get(line), text(","))),
        print(at(fields, 0, Use::Read)),
        print(key(Intrinsic::ArrayLength, vec![f.get(fields)], INT)),
        let_(kept, at(fields, 1, copy)),
        print(f.moved(kept)),
        let_(held, f.moved(line)),
        print(f.moved(held)),
    ];
    let body = vec![
        let_(source, text("a,b\nc,d")),
        let_(lines, split(f.get(source), text("\n"))),
        st(StmtKind::ForEach {
            label: None,
            binding: canoa_ir::LoopBinding::One(line),
            over: f.moved(lines),
            kind: canoa_ir::LoopKind::Consume,
            body: Block { stmts: each },
            scratch: Scratch::default(),
        }),
    ];
    let ir = m.main(f.main(body));
    canoa_ir::validate(&ir);
    let text = emit(&ir, &EmitOptions::default()).files.remove(0).text;
    for line in [
        "let parts = cn_rt::Parts::new(cn_rt::str_split_view(s, sep));",
        "return parts[(0i64) as usize].to_string();",
        "let parts = cn_rt::str_split(s, \",\");",
        "let parts = cn_rt::Parts::new(s.split(\";;\"));",
        "for part in parts.iter().copied() {",
        "cn_o.push_str(part)",
        "let cn_t1 = text.split('\\n');",
        "for line in cn_t1 {",
        "let fields = cn_rt::Parts::new(line.split(','));",
        "cn_o.push_str(fields[(0i64) as usize])",
        "(&fields).len() as i64",
        "let kept = fields[(1i64) as usize].to_string();",
        "let held = line.to_string();",
    ] {
        assert!(text.contains(line), "{line}\n{text}");
    }
}

#[test]
fn templates_write_into_one_buffer() {
    check(
        "templates",
        expect![[r#"
            ==> templates.cn.rs
            // Generated by canoa from src/templates.cn. Do not edit.

            use crate::canoa::cn_rt;

            // src/templates.cn:1
            fn main() {
                let n = 3i64;
                let item = "tea".to_string();
                let price = 0.5f64;
                let ok = true;
                cn_rt::print(|cn_o| {
                    cn_o.push_str("sold ");
                    cn_rt::write_int(cn_o, n as i64);
                    cn_o.push_str(" of ");
                    cn_o.push_str(&item);
                    cn_o.push_str(": ");
                    cn_rt::write_float(cn_o, price as f64);
                    cn_o.push_str(" ");
                    cn_o.push_str(if ok { "true" } else { "false" });
                    cn_o.push_str(" (nested ");
                    cn_rt::write_int(cn_o, cn_rt::int_add(n, 1i64) as i64);
                    cn_o.push_str(")");
                });
                let line = { let mut cn_s0 = String::with_capacity(58); cn_s0.push_str("a "); cn_rt::write_int(&mut cn_s0, 1i64 as i64); cn_s0.push_str(" b "); cn_rt::write_float(&mut cn_s0, 2.5f64 as f64); cn_s0.push_str(" c "); cn_s0.push_str(if false { "true" } else { "false" }); cn_s0.push_str(" d"); cn_s0 };
                cn_rt::print(|cn_o| cn_o.push_str(&line));
                cn_rt::print(|cn_o| {
                    cn_o.push_str("n=");
                    cn_rt::write_int(cn_o, n as i64);
                });
            }

            // src/templates.cn:1
            pub fn cn_main(args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> ::std::primitive::i32 {
                cn_rt::cn_start();
                crate::canoa::cn_isolate();
                cn_rt::cn_set_args(args);
                cn_rt::cn_main_task(|| main());
                cn_rt::cn_end(0)
            }
        "#]],
    );
}

#[test]
fn control_flow_and_loops() {
    check(
        "control",
        expect![[r#"
            ==> control.cn.rs
            // Generated by canoa from src/control.cn. Do not edit.

            use crate::canoa::cn_rt;

            // src/control.cn:1
            fn sign(n: i64) {
                if n < 0i64 {
                    cn_rt::print(|cn_o| cn_o.push_str("negative"));
                    return;
                } else if n == 0i64 {
                    cn_rt::print(|cn_o| cn_o.push_str("zero"));
                } else {
                    cn_rt::print(|cn_o| cn_o.push_str("positive"));
                }
            }

            // src/control.cn:2
            fn first_even(limit: i64) -> i64 {
                for i in 0i64..limit {
                    if ((i % 2i64) == 0i64) && (i > 0i64) {
                        return i;
                    }
                }
                return -1i64;
            }

            // src/control.cn:3
            fn main() {
                sign(-5i64);
                sign(0i64);
                sign(3i64);
                for i in 0i64..=6i64 {
                    if (i % 2i64) == 0i64 {
                        continue;
                    }
                    cn_rt::print(|cn_o| cn_rt::write_int(cn_o, i as i64));
                }
                'outer: for row in 0i64..3i64 {
                    for col in 0i64..3i64 {
                        if col == 2i64 {
                            continue 'outer;
                        }
                        if row == 2i64 {
                            break 'outer;
                        }
                        cn_rt::print(|cn_o| cn_rt::write_int(cn_o, row.wrapping_mul(10i64).wrapping_add(col) as i64));
                    }
                }
                let mut k = 0i64;
                while k < 3i64 {
                    cn_rt::print(|cn_o| cn_o.push_str("tick"));
                    k = k.wrapping_add(1i64);
                }
                'cn_l0: loop {
                    k = k.wrapping_add(1i64);
                    if k > 5i64 {
                        break 'cn_l0;
                    }
                }
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, k as i64));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, first_even(10i64) as i64));
            }

            // src/control.cn:3
            pub fn cn_main(args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> ::std::primitive::i32 {
                cn_rt::cn_start();
                crate::canoa::cn_isolate();
                cn_rt::cn_set_args(args);
                cn_rt::cn_main_task(|| main());
                cn_rt::cn_end(0)
            }
        "#]],
    );
}

#[test]
fn locals_and_dropped_values() {
    check(
        "locals",
        expect![[r#"
            ==> locals.cn.rs
            // Generated by canoa from src/locals.cn. Do not edit.

            use crate::canoa::cn_rt;

            // src/locals.cn:1
            fn side() -> i64 {
                cn_rt::print(|cn_o| cn_o.push_str("side"));
                return 5i64;
            }

            // src/locals.cn:2
            fn main() {
                let cn_t0: i64;
                if side() > 3i64 {
                    cn_t0 = 1i64;
                } else {
                    cn_t0 = 2i64;
                }
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, cn_t0 as i64));
                let x = 4i64;
                let mut y = 0i64;
                y = cn_rt::int_add(x, 1i64);
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, y as i64));
                cn_rt::print(|cn_o| {
                    cn_o.push_str("value ");
                    cn_rt::write_int(cn_o, side() as i64);
                });
                let _ = side();
            }

            // src/locals.cn:2
            pub fn cn_main(args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> ::std::primitive::i32 {
                cn_rt::cn_start();
                crate::canoa::cn_isolate();
                cn_rt::cn_set_args(args);
                cn_rt::cn_main_task(|| main());
                cn_rt::cn_end(0)
            }
        "#]],
    );
}

#[test]
fn imports_name_the_module_path() {
    check(
        "modules",
        expect![[r#"
            ==> modules.cn.rs
            // Generated by canoa from src/modules.cn. Do not edit.

            use crate::canoa::cn_rt;
            use crate::canoa::lib::text_tools::{shout, cn_b_twice};

            // src/modules.cn:1
            fn main() {
                cn_rt::print(|cn_o| cn_o.push_str(&shout("hey")));
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, cn_b_twice(21i64) as i64));
                let _ = cn_b_twice(1i64);
            }

            // src/modules.cn:1
            pub fn cn_main(args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> ::std::primitive::i32 {
                cn_rt::cn_start();
                crate::canoa::cn_isolate();
                cn_rt::cn_set_args(args);
                cn_rt::cn_main_task(|| main());
                cn_rt::cn_end(0)
            }
            ==> lib/text_tools.cn.rs
            // Generated by canoa from src/lib/text-tools.cn. Do not edit.

            use crate::canoa::cn_rt;

            // src/lib/text-tools.cn:1
            pub(crate) fn shout(s: &str) -> String {
                return { let mut cn_s0 = String::with_capacity(17); cn_s0.push_str(s); cn_s0.push_str("!"); cn_s0 };
            }

            // src/lib/text-tools.cn:2
            pub fn twice(n: i64) -> i64 { cn_rt::cn_entry(|| { if !(-9007199254740991i64..=9007199254740991i64).contains(&n) { cn_rt::trap("conversion out of range"); } cn_b_twice(n) }) }
            pub(crate) fn cn_b_twice(n: i64) -> i64 {
                return n.wrapping_mul(2i64);
            }
        "#]],
    );
}

#[test]
fn rust_keywords_are_escaped() {
    check(
        "keywords",
        expect![[r#"
            ==> keywords.cn.rs
            // Generated by canoa from src/keywords.cn. Do not edit.

            use crate::canoa::cn_rt;

            // src/keywords.cn:1
            fn r#loop(r#match: i64) -> i64 {
                let r#fn = cn_rt::int_add(r#match, 1i64);
                let cn_crate = r#fn;
                return cn_crate;
            }

            // src/keywords.cn:2
            fn main() {
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, r#loop(4i64) as i64));
            }

            // src/keywords.cn:2
            pub fn cn_main(args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> ::std::primitive::i32 {
                cn_rt::cn_start();
                crate::canoa::cn_isolate();
                cn_rt::cn_set_args(args);
                cn_rt::cn_main_task(|| main());
                cn_rt::cn_end(0)
            }
        "#]],
    );
}

#[test]
fn unreachable_is_the_macro() {
    check(
        "unreachable",
        expect![[r#"
            ==> unreachable.cn.rs
            // Generated by canoa from src/unreachable.cn. Do not edit.

            use crate::canoa::cn_rt;

            // src/unreachable.cn:1
            fn positive(n: i64) -> i64 {
                if n > 0i64 {
                    return n;
                }
                unreachable!();
            }

            // src/unreachable.cn:2
            fn main() {
                cn_rt::print(|cn_o| cn_rt::write_int(cn_o, positive(5i64) as i64));
            }

            // src/unreachable.cn:2
            pub fn cn_main(args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> ::std::primitive::i32 {
                cn_rt::cn_start();
                crate::canoa::cn_isolate();
                cn_rt::cn_set_args(args);
                cn_rt::cn_main_task(|| main());
                cn_rt::cn_end(0)
            }
        "#]],
    );
}

#[test]
fn unused_parameters_have_a_marker_and_impls_without_their_bound() {
    check(
        "unused_parameters",
        expect![[r#"
            ==> unused_parameters.cn.rs
            // Generated by canoa from src/unused_parameters.cn. Do not edit.

            use crate::canoa::cn_rt;

            // src/unused_parameters.cn:1
            struct Tag<T> {
                name: String,
                cn_marker: ::std::marker::PhantomData<fn() -> T>,
            }
            impl<T> ::std::clone::Clone for Tag<T> {
                fn clone(&self) -> Self {
                    Self { name: ::std::clone::Clone::clone(&self.name), cn_marker: ::std::marker::PhantomData }
                }
            }
            impl<T> ::std::cmp::PartialEq for Tag<T> {
                fn eq(&self, other: &Self) -> bool {
                    self.name == other.name
                }
            }

            // src/unused_parameters.cn:1
            enum Id<T> {
                Known { value: i64, cn_marker: ::std::marker::PhantomData<fn() -> T> },
                Unknown,
            }
            impl<T> ::std::clone::Clone for Id<T> {
                fn clone(&self) -> Self {
                    match self {
                        Self::Known { value: cn_a0, .. } => Self::Known { value: ::std::clone::Clone::clone(cn_a0), cn_marker: ::std::marker::PhantomData },
                        Self::Unknown => Self::Unknown,
                    }
                }
            }
            impl<T> ::std::marker::Copy for Id<T> {}
            impl<T> ::std::cmp::PartialEq for Id<T> {
                fn eq(&self, other: &Self) -> bool {
                    match (self, other) {
                        (Self::Known { value: cn_a0, .. }, Self::Known { value: cn_b0, .. }) => cn_a0 == cn_b0,
                        (Self::Unknown, Self::Unknown) => true,
                        _ => false,
                    }
                }
            }

            // src/unused_parameters.cn:1
            enum Side<T> {
                Left { cn_marker: ::std::marker::PhantomData<fn() -> T> },
                Right,
            }
            impl<T> ::std::clone::Clone for Side<T> {
                fn clone(&self) -> Self {
                    match self {
                        Self::Left { .. } => Self::Left { cn_marker: ::std::marker::PhantomData },
                        Self::Right => Self::Right,
                    }
                }
            }
            impl<T> ::std::marker::Copy for Side<T> {}
            impl<T> ::std::cmp::PartialEq for Side<T> {
                fn eq(&self, other: &Self) -> bool {
                    match (self, other) {
                        (Self::Left { .. }, Self::Left { .. }) => true,
                        (Self::Right, Self::Right) => true,
                        _ => false,
                    }
                }
            }
            impl<T> ::std::cmp::Eq for Side<T> {}
            impl<T> ::std::hash::Hash for Side<T> {
                fn hash<H: ::std::hash::Hasher>(&self, state: &mut H) {
                    ::std::hash::Hash::hash(&::std::mem::discriminant(self), state);
                }
            }
            impl <T> cn_rt::CnHashKey for Side<T> {
                fn cn_hash<H: ::std::hash::Hasher>(&self, state: &mut H) { ::std::hash::Hash::hash(self, state); }
                fn cn_key_eq(&self, other: &Self) -> bool { self == other }
            }

            // src/unused_parameters.cn:4
            fn main() {
                let t = Tag::<String> { name: "a".to_string(), cn_marker: ::std::marker::PhantomData };
                let i = Id::<String>::Known { value: 7i64, cn_marker: ::std::marker::PhantomData };
                let s = Side::<String>::Left { cn_marker: ::std::marker::PhantomData };
                cn_rt::print(|cn_o| cn_o.push_str(if t == ::std::clone::Clone::clone(&t) { "true" } else { "false" }));
                cn_rt::print(|cn_o| cn_o.push_str(if i == i { "true" } else { "false" }));
                cn_rt::print(|cn_o| cn_o.push_str(if matches!(s, Side::<String>::Left { .. }) { "true" } else { "false" }));
                cn_rt::print(|cn_o| cn_o.push_str(if matches!(i, Id::<String>::Unknown) { "true" } else { "false" }));
                cn_rt::print(|cn_o| cn_o.push_str(if s == Side::<String>::Right { "true" } else { "false" }));
            }

            // src/unused_parameters.cn:4
            pub fn cn_main(args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> ::std::primitive::i32 {
                cn_rt::cn_start();
                crate::canoa::cn_isolate();
                cn_rt::cn_set_args(args);
                cn_rt::cn_main_task(|| main());
                cn_rt::cn_end(0)
            }
        "#]],
    );
    // The marker is part of the native type, so the recorded API and the hover show it (section 3.9).
    let mut ir = unused_parameters().remove(0);
    for index in 0..ir.decls.len() {
        ir.decls[canoa_ir::DeclId(index as u32)].vis = Vis::Public;
    }
    let api = crate::print_api(&ir);
    assert!(
        api.contains(
            "type Tag: pub struct Tag<T> { pub name: String, pub cn_marker: ::std::marker::PhantomData<fn() -> T> }\n"
        ),
        "{api}"
    );
    assert!(
        api.contains("enum Side: pub enum Side<T> { Left { cn_marker: ::std::marker::PhantomData<fn() -> T> }, Right }\n"),
        "{api}"
    );
}

#[test]
fn print_api_marks_a_declaration_under_if_after_free() {
    use canoa_base::{CfgExpr, CfgName, Platform};
    let mut m = Module::new("api");
    m.func(twice(false));
    let marked = m.func(twice(false));
    let system = |platform| Box::new(CfgExpr::Name(CfgName::Platform(platform)));
    m.ir.items[marked.0 as usize].cfg = Some(CfgExpr::Not(Box::new(CfgExpr::Or(
        system(Platform::Ios),
        system(Platform::Macos),
    ))));
    expect![[r#"

        module api
        fn twice: pub fn twice(n: i64) -> i64 [free]
        fn twice: pub fn twice(n: i64) -> i64 [free] [if !(ios || macos)]
    "#]]
    .assert_eq(&crate::print_api(&m.ir));
}

#[test]
fn main_returns_the_status() {
    check(
        "main_int",
        expect![[r#"
            ==> main_int.cn.rs
            // Generated by canoa from src/main_int.cn. Do not edit.

            use crate::canoa::cn_rt;

            // src/main_int.cn:1
            fn main() -> i64 {
                cn_rt::print(|cn_o| cn_o.push_str("exit with 3"));
                return 3i64;
            }

            // src/main_int.cn:1
            pub fn cn_main(args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> ::std::primitive::i32 {
                cn_rt::cn_start();
                crate::canoa::cn_isolate();
                cn_rt::cn_set_args(args);
                let cn_v: i64 = cn_rt::cn_main_task(|| main());
                cn_rt::cn_end(cn_rt::cn_status(cn_v))
            }
        "#]],
    );
}

#[test]
fn traps_call_the_runtime() {
    let text: String = CASES
        .iter()
        .filter(|case| case.name.starts_with("trap_"))
        .map(|case| printed(&(case.modules)()))
        .collect();
    expect![[r#"
        ==> trap_overflow.cn.rs
        // Generated by canoa from src/trap_overflow.cn. Do not edit.

        use crate::canoa::cn_rt;

        // src/trap_overflow.cn:1
        fn main() {
            cn_rt::print(|cn_o| cn_o.push_str("before"));
            cn_rt::print(|cn_o| {
                cn_o.push_str("partial ");
                cn_rt::write_int(cn_o, cn_rt::int_add(9007199254740991i64, 1i64) as i64);
            });
        }

        // src/trap_overflow.cn:1
        pub fn cn_main(args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> ::std::primitive::i32 {
            cn_rt::cn_start();
            crate::canoa::cn_isolate();
            cn_rt::cn_set_args(args);
            cn_rt::cn_main_task(|| main());
            cn_rt::cn_end(0)
        }
        ==> trap_division.cn.rs
        // Generated by canoa from src/trap_division.cn. Do not edit.

        use crate::canoa::cn_rt;

        // src/trap_division.cn:1
        fn main() {
            cn_rt::print(|cn_o| cn_o.push_str("before"));
            let zero = 0i64;
            cn_rt::print(|cn_o| cn_rt::write_int(cn_o, cn_rt::int_div(7i64, zero) as i64));
        }

        // src/trap_division.cn:1
        pub fn cn_main(args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> ::std::primitive::i32 {
            cn_rt::cn_start();
            crate::canoa::cn_isolate();
            cn_rt::cn_set_args(args);
            cn_rt::cn_main_task(|| main());
            cn_rt::cn_end(0)
        }
        ==> trap_assert.cn.rs
        // Generated by canoa from src/trap_assert.cn. Do not edit.

        use crate::canoa::cn_rt;

        // src/trap_assert.cn:1
        fn main() {
            cn_rt::print(|cn_o| cn_o.push_str("before"));
            cn_rt::assert(1i64 > 2i64, "never written");
        }

        // src/trap_assert.cn:1
        pub fn cn_main(args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> ::std::primitive::i32 {
            cn_rt::cn_start();
            crate::canoa::cn_isolate();
            cn_rt::cn_set_args(args);
            cn_rt::cn_main_task(|| main());
            cn_rt::cn_end(0)
        }
        ==> trap_message.cn.rs
        // Generated by canoa from src/trap_message.cn. Do not edit.

        use crate::canoa::cn_rt;

        // src/trap_message.cn:1
        fn main() {
            cn_rt::print(|cn_o| cn_o.push_str("before"));
            let n = 7i64;
            cn_rt::trap(&{ let mut cn_s0 = String::with_capacity(33); cn_s0.push_str("code "); cn_rt::write_int(&mut cn_s0, n as i64); cn_s0.push_str("\nsecond line"); cn_s0 });
        }

        // src/trap_message.cn:1
        pub fn cn_main(args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> ::std::primitive::i32 {
            cn_rt::cn_start();
            crate::canoa::cn_isolate();
            cn_rt::cn_set_args(args);
            cn_rt::cn_main_task(|| main());
            cn_rt::cn_end(0)
        }
        ==> trap_pow.cn.rs
        // Generated by canoa from src/trap_pow.cn. Do not edit.

        use crate::canoa::cn_rt;

        // src/trap_pow.cn:1
        fn main() {
            cn_rt::print(|cn_o| cn_o.push_str("before"));
            cn_rt::print(|cn_o| cn_rt::write_int(cn_o, cn_rt::int_pow(2i64, -1i64) as i64));
        }

        // src/trap_pow.cn:1
        pub fn cn_main(args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> ::std::primitive::i32 {
            cn_rt::cn_start();
            crate::canoa::cn_isolate();
            cn_rt::cn_set_args(args);
            cn_rt::cn_main_task(|| main());
            cn_rt::cn_end(0)
        }
        ==> trap_conversion.cn.rs
        // Generated by canoa from src/trap_conversion.cn. Do not edit.

        use crate::canoa::cn_rt;

        // src/trap_conversion.cn:1
        fn main() {
            cn_rt::print(|cn_o| cn_o.push_str("before"));
            cn_rt::print(|cn_o| cn_rt::write_int(cn_o, cn_rt::int_from_float(f64::NAN.floor()) as i64));
        }

        // src/trap_conversion.cn:1
        pub fn cn_main(args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> ::std::primitive::i32 {
            cn_rt::cn_start();
            crate::canoa::cn_isolate();
            cn_rt::cn_set_args(args);
            cn_rt::cn_main_task(|| main());
            cn_rt::cn_end(0)
        }
        ==> trap_status.cn.rs
        // Generated by canoa from src/trap_status.cn. Do not edit.

        use crate::canoa::cn_rt;

        // src/trap_status.cn:1
        fn main() -> i64 {
            cn_rt::print(|cn_o| cn_o.push_str("before"));
            return 300i64;
        }

        // src/trap_status.cn:1
        pub fn cn_main(args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> ::std::primitive::i32 {
            cn_rt::cn_start();
            crate::canoa::cn_isolate();
            cn_rt::cn_set_args(args);
            let cn_v: i64 = cn_rt::cn_main_task(|| main());
            cn_rt::cn_end(cn_rt::cn_status(cn_v))
        }
        ==> trap_index.cn.rs
        // Generated by canoa from src/trap_index.cn. Do not edit.

        use crate::canoa::cn_rt;

        // src/trap_index.cn:1
        fn main() {
            cn_rt::print(|cn_o| cn_o.push_str("before"));
            cn_rt::print(|cn_o| cn_rt::write_int(cn_o, cn_rt::idx_checked_add(9007199254740991i64, 1i64) as i64));
        }

        // src/trap_index.cn:1
        pub fn cn_main(args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> ::std::primitive::i32 {
            cn_rt::cn_start();
            crate::canoa::cn_isolate();
            cn_rt::cn_set_args(args);
            cn_rt::cn_main_task(|| main());
            cn_rt::cn_end(0)
        }
        ==> trap_native.cn.rs
        // Generated by canoa from src/trap_native.cn. Do not edit.

        use crate::canoa::cn_rt;

        // src/trap_native.cn:1
        fn rem(a: i64, b: i64) -> i64 {
            return a % b;
        }

        // src/trap_native.cn:2
        fn main() {
            cn_rt::print(|cn_o| cn_o.push_str("before"));
            cn_rt::print(|cn_o| cn_rt::write_int(cn_o, rem(7i64, 0i64) as i64));
        }

        // src/trap_native.cn:2
        pub fn cn_main(args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> ::std::primitive::i32 {
            cn_rt::cn_start();
            crate::canoa::cn_isolate();
            cn_rt::cn_set_args(args);
            cn_rt::cn_main_task(|| main());
            cn_rt::cn_end(0)
        }
        ==> trap_foreign.cn.rs
        // Generated by canoa from src/trap_foreign.cn. Do not edit.

        use crate::canoa::cn_rt;

        // src/trap_foreign.cn:1
        fn never() -> i64 {
            unreachable!();
        }

        // src/trap_foreign.cn:2
        fn main() {
            cn_rt::print(|cn_o| cn_o.push_str("before"));
            cn_rt::print(|cn_o| cn_rt::write_int(cn_o, never() as i64));
        }

        // src/trap_foreign.cn:2
        pub fn cn_main(args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> ::std::primitive::i32 {
            cn_rt::cn_start();
            crate::canoa::cn_isolate();
            cn_rt::cn_set_args(args);
            cn_rt::cn_main_task(|| main());
            cn_rt::cn_end(0)
        }
    "#]].assert_eq(&text);
}

#[test]
fn the_buffer_program() {
    expect![[r#"
        ==> buffer.cn.rs
        // Generated by canoa from src/buffer.cn. Do not edit.

        use crate::canoa::cn_rt;

        // src/buffer.cn:1
        fn main() {
            let mut i = 0i64;
            while i < 2000i64 {
                cn_rt::print(|cn_o| {
                    cn_rt::write_int(cn_o, i as i64);
                    cn_o.push_str("-----------------------------------------------------------------------------------------------");
                });
                i = i.wrapping_add(1i64);
            }
            let mut s = "".to_string();
            let mut j = 0i64;
            while j < 7000i64 {
                s += "xxxxxxxxxx";
                j = j.wrapping_add(1i64);
            }
            cn_rt::print(|cn_o| cn_o.push_str(&s));
            cn_rt::print(|cn_o| cn_o.push_str("end"));
        }

        // src/buffer.cn:1
        pub fn cn_main(args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> ::std::primitive::i32 {
            cn_rt::cn_start();
            crate::canoa::cn_isolate();
            cn_rt::cn_set_args(args);
            cn_rt::cn_main_task(|| main());
            cn_rt::cn_end(0)
        }
    "#]].assert_eq(&printed(&[buffer()]));
}

/// A name space puts the module under it, in the path, the record and the imports, and the caller names the
/// start function (TEST1).
#[test]
fn a_name_space_moves_the_module() {
    let options = EmitOptions {
        namespace: Some("c07".into()),
        ..EmitOptions::default()
    };
    let modules = modules();
    let main = emit(&modules[0], &options);
    assert_eq!(&*main.files[0].path, "c07/modules.cn.rs");
    assert_eq!(&*main.meta.module, "modules");
    let text = &main.files[0].text;
    assert!(
        text.contains("use crate::canoa::c07::lib::text_tools::{shout, cn_b_twice};"),
        "{text}"
    );
    assert!(
        text.contains(
            "pub fn cn_main(args: impl ::std::iter::IntoIterator<Item = ::std::ffi::OsString>) -> ::std::primitive::i32 {"
        )
    );
    let tools = emit(&modules[1], &options);
    assert_eq!(&*tools.files[0].path, "c07/lib/text_tools.cn.rs");
}

#[test]
fn the_record_names_main_and_the_runtime() {
    let modules = modules();
    let main = emit(&modules[0], &EmitOptions::default()).meta;
    let tools = emit(&modules[1], &EmitOptions::default()).meta;
    assert_eq!(
        (&*main.module, &*main.source),
        ("modules", "src/modules.cn")
    );
    assert!(main.has_main && !tools.has_main);
    assert_eq!(
        (main.needs, tools.needs),
        (RuntimeNeeds(1), RuntimeNeeds(1))
    );
    assert!(!main.native_if && main.shapes.is_empty() && main.tests.is_empty());
}

/// Each node maps to its span: the item, the parameter, the statement and the expressions inside it.
#[test]
fn the_span_map_follows_the_nodes() {
    let at = |start, end| Origin::Source(Span::new(start, end));
    let mut f = FnB::new();
    let n = f.param("n", INT, ParamMode::Read);
    f.locals[n].origin = at(14, 15);
    let mut read = f.get(n);
    read.origin = at(31, 32);
    let mut one = int(1);
    one.origin = at(35, 36);
    let mut sum = bin(BinOp::Add, read, one, CHECKED);
    sum.origin = at(31, 36);
    let mut body = ret(sum);
    body.origin = at(24, 36);
    let mut m = Module::new("map");
    m.func(f.build("next", Vis::Private, INT, vec![body]));
    let file = emit(&m.ir, &EmitOptions::default()).files.remove(0);
    let entries: String = file
        .map
        .entries
        .iter()
        .map(|entry| {
            let out = &file.text[entry.out.start as usize..entry.out.end as usize];
            format!(
                "{:?} {}..{}: {out}\n",
                entry.kind, entry.source.start, entry.source.end
            )
        })
        .collect();
    expect![[r#"
        Source 0..5: fn next(n: i64) -> i64 {
            return cn_rt::int_add(n, 1i64);
        }
        Source 14..15: n: i64
        Source 24..36: return cn_rt::int_add(n, 1i64);
        Source 31..36: cn_rt::int_add(n, 1i64)
        Source 31..32: n
        Source 35..36: 1i64
    "#]]
    .assert_eq(&entries);
}

/// The root file of TGT3 (architecture, section 11.4): one inline `mod` for each folder and module, the runtime,
/// and the allow list of a module with a `native_if`.
#[test]
fn the_root_file_nests_the_modules() {
    let mut metas: Vec<_> = modules()
        .iter()
        .chain(&hello())
        .map(|ir| emit(ir, &EmitOptions::default()).meta)
        .collect();
    metas[2].native_if = true;
    let files = project_files(&metas, &EmitOptions::default());
    let paths: Vec<&str> = files.iter().map(|file| &*file.path).collect();
    assert_eq!(paths, ["cn_root.rs", "cn_rt.rs", "cn_rec.rs"]);
    expect![[r#"
        // Generated by canoa from canoa.json. Do not edit.
        #[allow(dead_code, unused_variables, unused_assignments, unreachable_code, bindings_with_variant_name, non_snake_case, non_camel_case_types, non_upper_case_globals)]
        #[forbid(unsafe_code)]
        pub mod canoa {
            pub mod cn_rt { include!("cn_rt.rs"); }
            pub mod cn_rec { include!("cn_rec.rs"); }
            #[allow(unused_mut, unused_imports)]
            pub mod hello { include!("hello.cn.rs"); }
            pub mod lib {
                pub mod text_tools { include!("lib/text_tools.cn.rs"); }
            }
            pub mod modules { include!("modules.cn.rs"); }

            // canoa.json
            pub fn cn_isolate() { cn_rt::isolate() }
        }
    "#]].assert_eq(&files[0].text);
    assert_eq!(
        files[1].text,
        format!("// Generated by canoa from canoa.json. Do not edit.\n{RUNTIME}")
    );
    assert_eq!(
        files[2].text,
        "// Generated by canoa from canoa.json. Do not edit.\n"
    );
}

/// With a name space the conformance build writes the root file; the cases share the runtime.
#[test]
fn a_name_space_has_its_own_root_file() {
    let options = EmitOptions {
        namespace: Some("c00".into()),
        ..EmitOptions::default()
    };
    let files = project_files(&[], &options);
    let paths: Vec<&str> = files.iter().map(|file| &*file.path).collect();
    assert_eq!(paths, ["c00/cn_root.rs", "cn_rt.rs", "c00/cn_rec.rs"]);
}

/// The test entry of a case stands in its name space (testing, section 6.3).
#[test]
fn the_test_entry_is_inside_the_name_space() {
    let options = EmitOptions {
        namespace: Some("c0001".into()),
        tests: true,
        ..EmitOptions::default()
    };
    let mut meta = emit(&hello()[0], &options).meta;
    meta.tests = vec![canoa_ir::TestMeta {
        index: 0,
        name: "adds".into(),
        line: 3,
        is_async: false,
        cfg: None,
    }];
    let files = project_files(&[meta], &options);
    assert!(
        files[0]
            .text
            .contains("pub mod cn_test { include!(\"cn_test.rs\"); }")
    );
    let entry = files.last().unwrap();
    assert_eq!(&*entry.path, "c0001/cn_test.rs");
    expect![[r#"
        // Generated by canoa from canoa.json. Do not edit.
        pub fn cn_test_main(args: impl IntoIterator<Item=std::ffi::OsString>) -> i32 { crate::canoa::cn_rt::cn_test_run(args, &[
        crate::canoa::cn_rt::CnTest { name: "adds", file: "hello.cn", line: 3, run: super::hello::cn_test_0 },
        ]) }
    "#]].assert_eq(&entry.text);
}

fn aligned_forms() -> Vec<FileIr> {
    let mut constants = Module::new("shared/constants");
    constants.ir.items.push(Item {
        attrs: Vec::new(),
        cfg: None,
        origin: AT,
        kind: ItemKind::State(StateCell {
            name: user("answer"),
            vis: Vis::Export,
            ty: INT,
            is_let: false,
            init: StateInit::Constant(int(42)),
            owner: None,
            locals: IdVec::new(),
            labels: Default::default(),
        }),
    });
    let mut m = Module::new("aligned_forms");
    let other = m.ir.others.push(OtherItem {
        local_name: None,
        cfg: None,
        module: "shared/constants".into(),
        source: "shared/constants.canoa".into(),
        kind: OtherKind::State {
            name: user("answer"),
            vis: Vis::Export,
            ty: INT,
            is_let: false,
            constant: true,
            literal: true,
            owner: None,
        },
    });
    m.ir.imports.push(Import {
        module: "shared/constants".into(),
        source: "shared/constants.canoa".into(),
        names: vec![ImportName::Item(other)],
    });
    let left = m.func(FnB::new().build(
        "alignedLeft",
        Vis::Private,
        BOOL,
        vec![print(text("left")), ret(boolean(false))],
    ));
    let right = m.func(FnB::new().build(
        "alignedRight",
        Vis::Private,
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
                root: Root::State(ItemRef::Other(other)),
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
    vec![m.main(FnB::new().main(body)), constants.ir]
}

#[test]
fn aligned_forms_use_scalar_count_scope_and_constant_paths() {
    let text = printed(&aligned_forms());
    assert!(text.contains("cn_rt::str_count(\"e"));
    assert!(text.contains("let _ = cn_rt::str_count"));
    assert!(text.contains("if true { 7i64 } else { 9i64 }"));
    assert!(text.contains("crate::canoa::shared::constants::ANSWER"));
    assert!(text.contains("pub(crate) const ANSWER: i64 = 42i64;"));
    assert!(!text.contains("use crate::canoa::shared::constants"));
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
    assert!(text.contains("struct Box<T>"));
    assert!(text.contains("value: T"));
    ir.decls[declaration].type_params[0].name = Name::User("String".into());
    let canoa_ir::DeclKind::Record { fields } = &mut ir.decls[declaration].kind else {
        unreachable!()
    };
    fields.push(canoa_ir::FieldDecl {
        name: Name::User("label".into()),
        ty: STRING,
        optional: false,
        default: None,
        indirect: false,
    });
    let text = emit(&ir, &EmitOptions::default()).files.remove(0).text;
    assert!(text.contains("struct Box<String>"));
    assert!(text.contains("value: String"));
    assert!(text.contains("label: ::std::string::String"));
}

#[test]
fn imported_comparator_aliases_reach_every_ordering_callback() {
    let mut module = Module::new("main");
    let declaration = module.ir.decls.push(canoa_ir::TypeDecl {
        local_name: None,
        cfg: None,
        type_params: Vec::new(),
        name: user("Ranked"),
        module: "model".into(),
        source: "src/model.cn".into(),
        vis: Vis::Export,
        kind: canoa_ir::DeclKind::Record {
            fields: vec![canoa_ir::FieldDecl {
                name: user("rank"),
                ty: INT,
                optional: false,
                default: None,
                indirect: false,
            }],
        },
        source_fields: Vec::new(),
        native: canoa_ir::NativeDerives {
            rust_clone: true,
            rust_partial_eq: true,
            ..Default::default()
        },
    });
    let ranked = module.ir.types.push(Type::Named {
        decl: declaration,
        args: Vec::new(),
    });
    module.ir.classes.push(TypeClass::Owned);
    let array = module.ir.types.push(Type::Array(ranked));
    module.ir.classes.push(TypeClass::Owned);
    let optional = module.ir.types.push(Type::Optional(ranked));
    module.ir.classes.push(TypeClass::Owned);
    let mut compare = FnB::new();
    compare.param("left", ranked, ParamMode::Read);
    compare.param("right", ranked, ParamMode::Read);
    let mut head = compare.build("unused", Vis::Export, INT, Vec::new());
    head.name = Name::Made(canoa_ir::MadeName::Derived {
        kind: canoa_ir::DerivedKind::Cmp,
        of: canoa_ir::DerivedOf::Named("Ranked".into()),
    });
    let other = module.import("model", head.clone());
    module.ir.others[other].kind = OtherKind::Derived(canoa_ir::Derived {
        kind: canoa_ir::DerivedKind::Cmp,
        of: ranked,
        func: head,
        native: false,
    });
    module.ir.others[other].local_name = Some(Name::Made(canoa_ir::MadeName::Import(7)));
    module.ir.imports[0]
        .names
        .push(ImportName::Type(declaration));
    let mut body = FnB::new();
    let values = body.param("values", array, ParamMode::Owned);
    body.locals[values].changed = true;
    let mut statements = Vec::new();
    for key in [
        Intrinsic::ArraySort,
        Intrinsic::ArrayToSorted,
        Intrinsic::ArrayMin,
        Intrinsic::ArrayMax,
    ] {
        let argument = if key == Intrinsic::ArraySort {
            Arg::Mut(
                Place {
                    root: Root::Local(values),
                    steps: Vec::new(),
                },
                canoa_ir::MutPass::InPlace,
            )
        } else {
            Arg::Value(body.get(values))
        };
        let call = Call {
            callee: Callee::Intrinsic(key),
            type_args: vec![ranked],
            args: vec![argument],
            hidden: vec![canoa_ir::HiddenArg {
                kind: canoa_ir::HiddenKind::Derived(canoa_ir::DerivedKind::Cmp),
                of: ranked,
                item: Some(ItemRef::Other(other)),
                type_args: Vec::new(),
                hidden: Vec::new(),
            }],
            mark: PLAIN,
            fit_test: false,
            scratch: Default::default(),
        };
        let result = match key {
            Intrinsic::ArraySort => VOID,
            Intrinsic::ArrayToSorted => array,
            _ => optional,
        };
        statements.push(exec(ex(ExprKind::call(call), result)));
    }
    module.func(body.build("order", Vis::Export, VOID, statements));
    canoa_ir::validate(&module.ir);
    let text = emit(&module.ir, &EmitOptions::default())
        .files
        .remove(0)
        .text;
    assert!(text.contains("cn_cmp_Ranked as cn_import_7"), "{text}");
    assert_eq!(text.matches("cn_import_7(cn_a, cn_b)").count(), 4, "{text}");
    assert!(!text.contains("|cn_a, cn_b| cn_cmp_Ranked("));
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
    assert!(text.contains("enum Choice<T, Other>"));
    assert!(text.contains("First { value: T }"));
    assert!(text.contains("Second { other: Other }"));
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
    let make = ir.items.len();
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
    assert!(text.contains("::std::result::Result<i64, String>"));
    assert!(text.contains("::std::result::Result::<i64, String>::Ok(7i64)"));
    assert!(!text.contains("enum CnResult"));
    let never_result = ir.types.push(Type::Named {
        decl,
        args: vec![NEVER, STRING],
    });
    ir.classes.push(TypeClass::SharedHeap);
    let original = ir.items[make].clone();
    let ItemKind::Fn(function) = &mut ir.items[make].kind else {
        unreachable!()
    };
    function.body.stmts[0].kind = StmtKind::Expr(Expr {
        origin,
        ty: NEVER,
        kind: ExprKind::Try(Box::new(Expr {
            origin,
            ty: never_result,
            kind: ExprKind::Variant {
                ty: never_result,
                variant: 1,
                payload: vec![Expr {
                    origin,
                    ty: STRING,
                    kind: ExprKind::Lit(Lit::Str("error".into())),
                }],
            },
        })),
    });
    let divergent = crate::emit(&ir, &EmitOptions::default())
        .files
        .remove(0)
        .text;
    assert!(
        divergent
            .contains("match ::std::result::Result::<::std::convert::Infallible, String>::Err(")
    );
    assert!(divergent.contains("? {}"));
    ir.items[make] = original;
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
    assert!(unit.contains("::std::result::Result::<(), String>::Ok(())"));
    ir.items[make] = original;
    ir.types[result] = old_type;
    ir.decls[decl].name = canoa_ir::Name::User("Result".into());
    let ordinary = crate::emit(&ir, &EmitOptions::default())
        .files
        .remove(0)
        .text;
    assert!(ordinary.contains("enum Result<T, E>"));
    assert!(ordinary.contains("Result::<i64, String>::Ok { value: 7i64 }"));
}
