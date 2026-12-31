//! Snapshot tests of the printed text, from IR values made by hand (no checker, no lowering), and the test that
//! compiles every snapshot under the settings of TEST3 and runs it with node and with bun.

use canoa_base::{IdVec, Span, Target};
use canoa_ir::{
    Arg, AssignOp, BinOp, Block, Call, Callee, EmitOptions, Expr, ExprKind, FileIr, Func, Import,
    ImportName, Intrinsic, Isolation, Item, ItemId, ItemKind, ItemRef, LabelId, Lit, Local,
    LocalId, LocalKind, LocalRepr, LowerOptions, MainFn, MapKind, Name, OpMark, Origin, OtherId,
    OtherItem, OtherKind, Param, ParamMode, Place, Proof, Root, RuntimeNeeds, Scratch, SourceInfo,
    StateCell, StateInit, Stmt, StmtKind, TempPrefix, Template, TemplatePart, Type, TypeClass,
    TypeId, UnOp, Use, Vis,
};
use expect_test::{Expect, expect};

use super::{
    RT_NAMES, Rt, escape, module_file, module_specifier, print_module, spell, string_literal,
};

// ----- Builders -----

const VOID: TypeId = TypeId(0);
const NEVER: TypeId = TypeId(1);
const BOOL: TypeId = TypeId(2);
const INT: TypeId = TypeId(3);
const FLOAT: TypeId = TypeId(4);
const STRING: TypeId = TypeId(5);

const HERE: Origin = Origin::Source(Span { start: 0, end: 1 });

/// An origin on line `line` of a source whose lines are 100 bytes long.
fn at(line: u32) -> Origin {
    Origin::Source(Span::new((line - 1) * 100, (line - 1) * 100 + 1))
}

fn file(module: &str, others: Vec<OtherItem>, imports: Vec<Import>, items: Vec<Item>) -> FileIr {
    let (mut types, mut classes) = (IdVec::new(), IdVec::new());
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
    let mut other_items = IdVec::new();
    for other in others {
        other_items.push(other);
    }
    FileIr {
        foreign_imports: Vec::new(),
        raw: Vec::new(),
        spawns: false,
        tests: Vec::new(),
        module: module.into(),
        source: SourceInfo {
            file: format!("src/{module}.cn").into(),
            line_starts: (0..100).map(|line| line * 100).collect(),
        },
        options: LowerOptions {
            ownership: false,
            conservative_facts: true,
            interval_proof: false,
            chain_nodes: false,
            builders: false,
            append_forms: false,
            primitive_lists: false,
            kotlin_inline: false,
            tests: false,
            probe: false,
        },
        types,
        classes,
        decls: Default::default(),
        shapes: Default::default(),
        others: other_items,
        imports,
        reexports: Vec::new(),
        items,
        copies: Vec::new(),
        copy_fns: Vec::new(),
        proved_by_facts: Default::default(),
        counted_results: Default::default(),
        place_changes: Default::default(),
        unchanged: Default::default(),
        warnings: Vec::new(),
        legal_for: Some(Target::Ts),
    }
}

fn user(name: &str) -> Name {
    Name::User(name.into())
}

fn expr(kind: ExprKind, ty: TypeId) -> Expr {
    Expr {
        kind,
        ty,
        origin: HERE,
    }
}

fn int(value: i64) -> Expr {
    expr(ExprKind::Lit(Lit::Int(value.into())), INT)
}

fn float(value: f64) -> Expr {
    expr(ExprKind::Lit(Lit::Float(value)), FLOAT)
}

fn text(value: &str) -> Expr {
    expr(ExprKind::Lit(Lit::Str(value.into())), STRING)
}

fn read(root: Root, ty: TypeId) -> Expr {
    expr(
        ExprKind::Use {
            place: Place {
                root,
                steps: Vec::new(),
            },
            how: Use::Read,
        },
        ty,
    )
}

fn state(id: u32, ty: TypeId) -> Expr {
    read(Root::State(ItemRef::Own(ItemId(id))), ty)
}

fn mark(proof: Proof) -> OpMark {
    OpMark {
        proof,
        zero_test: false,
        non_negative: false,
        in_index: false,
    }
}

/// The scratch locals `t` and `p` of a checked form.
fn tp(t: LocalId, p: Option<LocalId>) -> Scratch {
    Scratch {
        t: t.into(),
        p: p.map(Into::into).unwrap_or_default(),
        ..Scratch::default()
    }
}

fn binary(op: BinOp, lhs: Expr, rhs: Expr, mark: OpMark, scratch: Scratch) -> Expr {
    let ty = match op {
        BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => BOOL,
        BinOp::Div if lhs.ty == INT => FLOAT,
        _ => lhs.ty,
    };
    let (lhs, rhs) = (Box::new(lhs), Box::new(rhs));
    expr(
        ExprKind::Binary {
            op,
            lhs,
            rhs,
            mark,
            scratch,
        },
        ty,
    )
}

/// A binary node with no check: the forms of `float`, `string`, `bool`, and the comparisons.
fn op(op: BinOp, lhs: Expr, rhs: Expr) -> Expr {
    binary(op, lhs, rhs, mark(Proof::NoCheck), Scratch::default())
}

fn neg(operand: Expr) -> Expr {
    let ty = operand.ty;
    let operand = Box::new(operand);
    expr(
        ExprKind::Unary {
            op: UnOp::Neg,
            operand,
            mark: mark(Proof::NoCheck),
            scratch: Scratch::default(),
        },
        ty,
    )
}

fn call(callee: Callee, args: Vec<Expr>, ty: TypeId, mark: OpMark, scratch: Scratch) -> Expr {
    let args = args.into_iter().map(Arg::Value).collect();
    expr(
        ExprKind::call(Call {
            callee,
            type_args: Vec::new(),
            hidden: Vec::new(),
            args,
            mark,
            fit_test: false,
            scratch,
        }),
        ty,
    )
}

fn intrinsic(key: Intrinsic, args: Vec<Expr>, ty: TypeId) -> Expr {
    call(
        Callee::Intrinsic(key),
        args,
        ty,
        mark(Proof::NoCheck),
        Scratch::default(),
    )
}

/// A conversion of `Math` with its scratch local `t` (`language/numbers-and-text.md`, section 6.1).
fn rounding(key: Intrinsic, x: Expr, t: LocalId) -> Expr {
    call(
        Callee::Intrinsic(key),
        vec![x],
        INT,
        mark(Proof::NoCheck),
        tp(t, None),
    )
}

/// `a.div(b)`.
fn div(a: Expr, b: Expr, mark: OpMark, scratch: Scratch) -> Expr {
    call(
        Callee::Intrinsic(Intrinsic::IntDiv),
        vec![a, b],
        INT,
        mark,
        scratch,
    )
}

fn call_fn(item: ItemRef, args: Vec<Expr>, ty: TypeId) -> Expr {
    call(
        Callee::Fn(item),
        args,
        ty,
        mark(Proof::NoCheck),
        Scratch::default(),
    )
}

fn own(id: u32) -> ItemRef {
    ItemRef::Own(ItemId(id))
}

enum P {
    T(&'static str),
    H(Expr),
}

fn template(parts: Vec<P>) -> Expr {
    let parts = parts
        .into_iter()
        .map(|part| match part {
            P::T(text) => TemplatePart::Text(text.into()),
            P::H(hole) => TemplatePart::Hole(hole),
        })
        .collect();
    expr(
        ExprKind::template(Template {
            parts,
            scratch: Scratch::default(),
        }),
        STRING,
    )
}

fn stmt(kind: StmtKind) -> Stmt {
    Stmt {
        kind,
        origin: HERE,
        split: false,
    }
}

fn print(value: Expr) -> Stmt {
    stmt(StmtKind::Expr(intrinsic(
        Intrinsic::CorePrint,
        vec![value],
        VOID,
    )))
}

fn ret(value: Expr) -> Stmt {
    stmt(StmtKind::Return(Some(value)))
}

fn block(stmts: Vec<Stmt>) -> Block {
    Block { stmts }
}

fn if_(cond: Expr, then: Vec<Stmt>, els: Vec<Stmt>) -> Stmt {
    stmt(StmtKind::If {
        cond,
        then: block(then),
        els: block(els),
    })
}

fn assign(root: Root, op: Option<AssignOp>, value: Expr, mark: OpMark, scratch: Scratch) -> Stmt {
    stmt(StmtKind::Assign {
        place: Place {
            root,
            steps: Vec::new(),
        },
        op,
        value,
        mark,
        scratch,
    })
}

/// The locals and labels of a function or of a lazy initializer under construction.
#[derive(Default)]
struct Body {
    locals: IdVec<LocalId, Local>,
    labels: IdVec<LabelId, Name>,
}

impl Body {
    fn add(&mut self, name: Name, ty: TypeId, kind: LocalKind, changed: bool) -> LocalId {
        self.locals.push(Local {
            name,
            ty,
            kind,
            repr: LocalRepr::Plain,
            changed,
            unused: false,
            counter: None,
            origin: HERE,
        })
    }

    fn param(&mut self, name: &str, ty: TypeId) -> LocalId {
        self.add(user(name), ty, LocalKind::Param, false)
    }

    fn constant(&mut self, name: &str, ty: TypeId) -> LocalId {
        self.add(user(name), ty, LocalKind::Const, false)
    }

    fn var(&mut self, name: &str, ty: TypeId) -> LocalId {
        self.add(user(name), ty, LocalKind::Let, true)
    }

    /// The scratch local `cn_t<n>`; `func` and `init` declare it at the start of the body.
    fn scratch(&mut self, n: u32) -> LocalId {
        let name = Name::Temp {
            prefix: TempPrefix::T,
            n,
        };
        self.add(name, INT, LocalKind::Scratch, true)
    }

    fn get(&self, id: LocalId) -> Expr {
        read(Root::Local(id), self.locals[id].ty)
    }

    fn let_(&self, id: LocalId, init: Expr) -> Stmt {
        stmt(StmtKind::Let {
            local: id,
            init: Some(init),
        })
    }

    /// The declarations of the scratch locals, then `stmts`.
    fn body(&self, stmts: Vec<Stmt>) -> Block {
        let mut all: Vec<Stmt> = self
            .locals
            .iter()
            .filter(|(_, local)| local.kind == LocalKind::Scratch)
            .map(|(id, _)| {
                stmt(StmtKind::Let {
                    local: id,
                    init: None,
                })
            })
            .collect();
        all.extend(stmts);
        block(all)
    }

    fn func(
        self,
        name: &str,
        vis: Vis,
        params: &[LocalId],
        result: TypeId,
        stmts: Vec<Stmt>,
    ) -> Func {
        let body = self.body(stmts);
        Func {
            type_params: Vec::new(),
            name: user(name),
            vis,
            params: params
                .iter()
                .map(|&local| Param {
                    local,
                    mode: ParamMode::Read,
                })
                .collect(),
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
            body,
        }
    }
}

fn item(kind: ItemKind, line: u32) -> Item {
    Item {
        attrs: Vec::new(),
        cfg: None,
        kind,
        origin: at(line),
    }
}

fn func_item(func: Func, line: u32) -> Item {
    item(ItemKind::Fn(func), line)
}

fn main_item(main: u32, returns_int: bool, line: u32) -> Item {
    let main = MainFn {
        main: ItemId(main),
        takes_args: false,
        returns_int,
        is_async: false,
    };
    item(ItemKind::Main(main), line)
}

fn constant(name: &str, vis: Vis, ty: TypeId, is_let: bool, value: Expr, line: u32) -> Item {
    let cell = StateCell {
        name: user(name),
        vis,
        ty,
        is_let,
        init: StateInit::Constant(value),
        owner: None,
        locals: IdVec::new(),
        labels: Default::default(),
    };
    item(ItemKind::State(cell), line)
}

fn lazy(
    name: &str,
    vis: Vis,
    ty: TypeId,
    is_let: bool,
    body: Body,
    stmts: Vec<Stmt>,
    line: u32,
) -> Item {
    let init = StateInit::Lazy(body.body(stmts));
    let cell = StateCell {
        name: user(name),
        vis,
        ty,
        is_let,
        init,
        locals: body.locals,
        owner: None,
        labels: Default::default(),
    };
    item(ItemKind::State(cell), line)
}

/// A program: its modules, and what a run gives.
struct Case {
    name: &'static str,
    files: Vec<FileIr>,
    stdout: &'static str,
    status: i32,
    /// The first line of standard error.
    stderr: &'static str,
}

/// A program of one module `main`, whose first item is the function `main`.
fn program(name: &'static str, mut items: Vec<Item>, stdout: &'static str) -> Case {
    items.push(main_item(0, false, 1));
    Case {
        name,
        files: vec![file("main", Vec::new(), Vec::new(), items)],
        stdout,
        status: 0,
        stderr: "",
    }
}

fn trapping(mut case: Case, line: &'static str) -> Case {
    case.status = 70;
    case.stderr = line;
    case
}

fn printed(files: &[FileIr], options: &EmitOptions) -> String {
    let mut out = String::new();
    for ir in files {
        let (file, _) = print_module(ir, options);
        out += &format!("==> {}\n{}", file.path, file.text);
    }
    out
}

fn check(case: Case, expect: Expect) {
    expect.assert_eq(&printed(&case.files, &EmitOptions::default()));
}

// ----- The cases -----

fn hello() -> Case {
    let main = Body::default().func(
        "main",
        Vis::Export,
        &[],
        VOID,
        vec![print(text("hello, world"))],
    );
    program("hello", vec![func_item(main, 1)], "hello, world\n")
}

/// Every row of `language/numbers-and-text.md`, section 6.1, that M1 prints, and the compound assignments.
fn int_forms() -> Case {
    let mut f = Body::default();
    let (a, b) = (f.param("a", INT), f.param("b", INT));
    let t: Vec<LocalId> = (1..=16).map(|n| f.scratch(n)).collect();
    let n = f.var("n", INT);
    let (ga, gb, gn) = (|| f.get(a), || f.get(b), || f.get(n));
    let checked = mark(Proof::Checked);
    let flags = |proof, zero_test, non_negative| OpMark {
        proof,
        zero_test,
        non_negative,
        in_index: false,
    };
    let none = Scratch::default;
    let stored = Scratch {
        t: t[10].into(),
        p: t[11].into(),
        x: t[8].into(),
        y: t[9].into(),
        ..Scratch::default()
    };
    let in_index = OpMark {
        in_index: true,
        ..checked
    };
    let stmts = vec![
        print(binary(BinOp::Add, ga(), gb(), checked, tp(t[0], None))),
        print(binary(BinOp::Sub, ga(), gb(), checked, tp(t[1], None))),
        print(binary(
            BinOp::Mul,
            ga(),
            gb(),
            checked,
            tp(t[2], Some(t[3])),
        )),
        print(binary(BinOp::Add, ga(), gb(), mark(Proof::In32), none())),
        print(binary(BinOp::Sub, ga(), gb(), mark(Proof::In53), none())),
        print(binary(BinOp::Mul, ga(), gb(), mark(Proof::In32), none())),
        print(binary(BinOp::Mul, ga(), gb(), mark(Proof::In53), none())),
        print(binary(
            BinOp::Mul,
            ga(),
            ga(),
            flags(Proof::In53, false, true),
            none(),
        )),
        print(neg(ga())),
        print(binary(BinOp::Div, ga(), gb(), mark(Proof::NoCheck), none())),
        print(div(ga(), gb(), flags(Proof::In53, true, false), none())),
        print(div(ga(), gb(), flags(Proof::In32, true, false), none())),
        print(div(ga(), int(2), mark(Proof::In53), none())),
        print(div(ga(), int(2), mark(Proof::In32), none())),
        print(binary(
            BinOp::Rem,
            ga(),
            gb(),
            flags(Proof::NoCheck, true, false),
            none(),
        )),
        print(binary(
            BinOp::Rem,
            ga(),
            gb(),
            flags(Proof::In53, true, false),
            none(),
        )),
        print(binary(
            BinOp::Rem,
            ga(),
            int(2),
            flags(Proof::NoCheck, false, true),
            none(),
        )),
        print(binary(BinOp::Rem, gb(), int(2), mark(Proof::In53), none())),
        print(binary(BinOp::Pow, ga(), int(2), checked, none())),
        print(op(BinOp::Eq, ga(), gb())),
        print(op(BinOp::Ne, ga(), gb())),
        print(op(BinOp::Lt, ga(), gb())),
        print(intrinsic(Intrinsic::IntMIN, Vec::new(), INT)),
        print(intrinsic(Intrinsic::IntMAX, Vec::new(), INT)),
        print(rounding(Intrinsic::MathFloor, float(2.5), t[4])),
        print(rounding(Intrinsic::MathCeil, float(-0.5), t[5])),
        print(rounding(Intrinsic::MathTrunc, float(-2.7), t[6])),
        print(rounding(Intrinsic::MathRound, float(2.5), t[7])),
        // `(a + 1) * b`: the checked product reads its operands twice, so it stores them first.
        print(binary(
            BinOp::Mul,
            binary(BinOp::Add, ga(), int(1), mark(Proof::In53), none()),
            gb(),
            checked,
            stored,
        )),
        print(binary(BinOp::Add, ga(), gb(), in_index, tp(t[12], None))),
        f.let_(n, ga()),
        assign(
            Root::Local(n),
            Some(AssignOp::Add),
            gb(),
            checked,
            tp(t[13], None),
        ),
        print(gn()),
        assign(
            Root::Local(n),
            Some(AssignOp::Add),
            int(1),
            mark(Proof::In53),
            none(),
        ),
        print(gn()),
        assign(
            Root::Local(n),
            Some(AssignOp::Sub),
            int(2),
            mark(Proof::In53),
            none(),
        ),
        print(gn()),
        assign(
            Root::Local(n),
            Some(AssignOp::Mul),
            gb(),
            checked,
            tp(t[14], Some(t[15])),
        ),
        print(gn()),
        assign(
            Root::Local(n),
            Some(AssignOp::Rem),
            int(4),
            mark(Proof::NoCheck),
            none(),
        ),
        print(gn()),
    ];
    let forms = f.func("forms", Vis::Private, &[a, b], VOID, stmts);
    let call = call_fn(own(1), vec![int(7), int(-3)], VOID);
    let main = Body::default().func(
        "main",
        Vis::Export,
        &[],
        VOID,
        vec![stmt(StmtKind::Expr(call))],
    );
    program(
        "int_forms",
        vec![func_item(main, 1), func_item(forms, 5)],
        "4\n10\n-21\n4\n10\n-21\n-21\n49\n-7\n-2.3333333333333335\n-2\n-2\n3\n3\n1\n1\n1\n-1\n49\nfalse\ntrue\nfalse\n\
         -9007199254740991\n9007199254740991\n2\n0\n-2\n3\n-24\n4\n4\n5\n3\n-9\n-1\n",
    )
}

/// The rows of section 6.2 and the `float` literals of section 2.4.
fn float_forms() -> Case {
    let mut f = Body::default();
    let (x, y) = (f.param("x", FLOAT), f.param("y", FLOAT));
    let (gx, gy) = (|| f.get(x), || f.get(y));
    let stmts = vec![
        print(op(BinOp::Add, gx(), gy())),
        print(op(BinOp::Sub, gx(), gy())),
        print(op(BinOp::Mul, gx(), gy())),
        print(op(BinOp::Div, gx(), gy())),
        print(op(BinOp::Rem, gx(), gy())),
        print(op(BinOp::Pow, gx(), gy())),
        print(neg(gx())),
        print(op(BinOp::Eq, gx(), gy())),
        print(op(BinOp::Lt, gx(), gy())),
        print(intrinsic(Intrinsic::FloatNaN, Vec::new(), FLOAT)),
        print(neg(intrinsic(Intrinsic::FloatInfinity, Vec::new(), FLOAT))),
        print(intrinsic(Intrinsic::MathSqrt, vec![float(2.0)], FLOAT)),
        print(float(1e21)),
        print(float(1.5e-7)),
        print(float(-0.0)),
        print(float(123_456_789_012_345_680_000.0)),
        print(intrinsic(Intrinsic::FloatConstruct, vec![int(3)], FLOAT)),
        print(op(BinOp::Mul, op(BinOp::Add, gx(), gy()), float(2.0))),
        print(op(BinOp::Pow, float(-2.0), float(2.0))),
    ];
    let floats = f.func("floats", Vis::Private, &[x, y], VOID, stmts);
    let call = call_fn(own(1), vec![float(0.1), float(0.2)], VOID);
    let main = Body::default().func(
        "main",
        Vis::Export,
        &[],
        VOID,
        vec![stmt(StmtKind::Expr(call))],
    );
    program(
        "float_forms",
        vec![func_item(main, 1), func_item(floats, 5)],
        "0.30000000000000004\n-0.1\n0.020000000000000004\n0.5\n0.1\n0.6309573444801932\n-0.1\nfalse\ntrue\nNaN\n\
         -Infinity\n1.4142135623730951\n1e+21\n1.5e-7\n0\n123456789012345680000\n3\n0.6000000000000001\n4\n",
    )
}

/// String literals (section 8.3), templates (section 11.1), the order of strings (section 8.5) and the text of a
/// value (section 13.1).
fn strings() -> Case {
    let mut f = Body::default();
    let name = f.param("name", STRING);
    let n = f.param("n", INT);
    let x = f.param("x", FLOAT);
    let ok = f.param("ok", BOOL);
    let s = f.var("s", STRING);
    let (gname, gn) = (|| f.get(name), || f.get(n));
    let nested = template(vec![P::T("<"), P::H(gname()), P::T(">")]);
    let stmts = vec![
        print(text("quote \" backslash \\ tab \t end")),
        print(text("esc \u{1b} bidi \u{202e} emoji \u{1f600} dollar ${")),
        print(template(vec![P::T("hello "), P::H(gname()), P::T("!")])),
        print(template(vec![
            P::T("n="),
            P::H(gn()),
            P::T(" x="),
            P::H(f.get(x)),
            P::T(" ok="),
            P::H(f.get(ok)),
        ])),
        print(template(vec![P::T("["), P::H(nested), P::T("]")])),
        print(template(vec![
            P::T("tick ` dollar $"),
            P::T("{ "),
            P::H(gname()),
        ])),
        print(template(vec![P::T("plain")])),
        print(template(vec![P::T("$"), P::H(gn()), P::T("\nnext line")])),
        print(op(BinOp::Lt, text("\u{ff5e}"), text("\u{1f600}"))),
        print(op(BinOp::Lt, text("Z"), text("a"))),
        print(op(BinOp::Ge, text("abc"), text("abd"))),
        print(op(BinOp::Add, gname(), text("!"))),
        f.let_(s, text("a")),
        assign(
            Root::Local(s),
            Some(AssignOp::Add),
            gname(),
            mark(Proof::NoCheck),
            Scratch::default(),
        ),
        print(f.get(s)),
        print(op(BinOp::Eq, gname(), text("canoa"))),
        print(intrinsic(Intrinsic::StringConstruct, vec![gn()], STRING)),
        print(intrinsic(Intrinsic::StringConstruct, vec![gname()], STRING)),
    ];
    let strings = f.func("strings", Vis::Private, &[name, n, x, ok], VOID, stmts);
    let args = vec![
        text("canoa"),
        int(42),
        float(0.5),
        expr(ExprKind::Lit(Lit::Bool(true)), BOOL),
    ];
    let call = call_fn(own(1), args, VOID);
    let main = Body::default().func(
        "main",
        Vis::Export,
        &[],
        VOID,
        vec![stmt(StmtKind::Expr(call))],
    );
    program(
        "strings",
        vec![func_item(main, 1), func_item(strings, 5)],
        "quote \" backslash \\ tab \t end\nesc \u{1b} bidi \u{202e} emoji \u{1f600} dollar ${\nhello canoa!\n\
         n=42 x=0.5 ok=true\n[<canoa>]\ntick ` dollar ${ canoa\nplain\n$42\nnext line\ntrue\ntrue\nfalse\ncanoa!\n\
         acanoa\ntrue\n42\ncanoa\n",
    )
}

/// Absence is undefined in generated values, but its Canoa text is null.
fn optional_text() -> Case {
    let optional = TypeId(6);
    let absent = || expr(ExprKind::Lit(Lit::Null), optional);
    let mut body = Body::default();
    let value = body.var("value", optional);
    let statements = vec![
        body.let_(value, absent()),
        print(body.get(value)),
        print(absent()),
        print(intrinsic(
            Intrinsic::StringConstruct,
            vec![absent()],
            STRING,
        )),
        print(template(vec![P::T("value="), P::H(body.get(value))])),
        print(template(vec![P::T("literal="), P::H(absent())])),
    ];
    let main = body.func("main", Vis::Export, &[], VOID, statements);
    let mut case = program(
        "optional_text",
        vec![func_item(main, 1)],
        "null\nnull\nnull\nvalue=null\nliteral=null\n",
    );
    case.files[0].types.push(Type::Optional(INT));
    case.files[0].classes.push(TypeClass::Plain);
    case
}

#[test]
fn optional_types_and_literals_use_undefined() {
    let case = optional_text();
    let text = crate::emit(&case.files[0], &EmitOptions::default())
        .files
        .remove(0)
        .text;
    assert!(text.contains("number | undefined"));
    assert!(text.contains("= undefined"));
    assert!(!text.contains("| null"));
}

/// `if` chains, labeled loops with `break` and `continue`, and ranges.
fn control() -> Case {
    let mut f = Body::default();
    let limit = f.param("limit", INT);
    let i = f.var("i", INT);
    let j = f.add(user("j"), INT, LocalKind::LoopVar, false);
    let k = f.add(user("k"), INT, LocalKind::LoopVar, false);
    f.locals[k].unused = true;
    let outer = f.labels.push(Name::Label(1));
    let (gi, gj, glimit) = (|| f.get(i), || f.get(j), || f.get(limit));
    let range = |from: Expr, to: Expr, closed| canoa_ir::RangeExpr {
        from: Box::new(from),
        to: Box::new(to),
        closed,
    };
    let inner = stmt(StmtKind::ForRange {
        label: None,
        counter: j,
        range: range(int(0), glimit(), false),
        body: block(vec![
            if_(
                op(BinOp::Eq, gj(), int(2)),
                vec![stmt(StmtKind::Continue(Some(outer)))],
                Vec::new(),
            ),
            if_(
                op(BinOp::Eq, gi(), int(3)),
                vec![stmt(StmtKind::Break(Some(outer)))],
                Vec::new(),
            ),
            print(template(vec![P::H(gi()), P::T(":"), P::H(gj())])),
        ]),
    });
    let stmts = vec![
        if_(
            op(BinOp::Gt, glimit(), int(10)),
            vec![print(text("big"))],
            vec![if_(
                op(BinOp::Gt, glimit(), int(3)),
                vec![print(text("medium"))],
                vec![print(text("small"))],
            )],
        ),
        f.let_(i, int(0)),
        stmt(StmtKind::While {
            label: Some(outer),
            cond: op(BinOp::Lt, gi(), int(3)),
            body: block(vec![
                assign(
                    Root::Local(i),
                    Some(AssignOp::Add),
                    int(1),
                    mark(Proof::In53),
                    Scratch::default(),
                ),
                if_(
                    op(BinOp::Eq, gi(), int(2)),
                    vec![stmt(StmtKind::Continue(None))],
                    Vec::new(),
                ),
                inner,
            ]),
        }),
        stmt(StmtKind::ForRange {
            label: None,
            counter: k,
            range: range(int(1), int(2), true),
            body: block(vec![print(text("closed"))]),
        }),
        print(gi()),
    ];
    let control = f.func("control", Vis::Private, &[limit], VOID, stmts);
    let call = call_fn(own(1), vec![int(5)], VOID);
    let main = Body::default().func(
        "main",
        Vis::Export,
        &[],
        VOID,
        vec![stmt(StmtKind::Expr(call))],
    );
    program(
        "control",
        vec![func_item(main, 1), func_item(control, 5)],
        "medium\n1:0\n1:1\nclosed\nclosed\n3\n",
    )
}

fn overflow() -> Case {
    let mut f = Body::default();
    let t1 = f.scratch(1);
    let big = f.constant("big", INT);
    let stmts = vec![
        print(text("before")),
        f.let_(big, intrinsic(Intrinsic::IntMAX, Vec::new(), INT)),
        print(binary(
            BinOp::Add,
            f.get(big),
            int(1),
            mark(Proof::Checked),
            tp(t1, None),
        )),
        print(text("after")),
    ];
    let main = f.func("main", Vis::Export, &[], VOID, stmts);
    trapping(
        program("overflow", vec![func_item(main, 1)], "before\n"),
        "canoa: trap: integer overflow",
    )
}

fn division() -> Case {
    let mut f = Body::default();
    let (a, b) = (f.param("a", INT), f.param("b", INT));
    let zero_test = OpMark {
        zero_test: true,
        ..mark(Proof::In53)
    };
    let quotient = div(f.get(a), f.get(b), zero_test, Scratch::default());
    let divide = f.func("divide", Vis::Private, &[a, b], INT, vec![ret(quotient)]);
    let stmts = vec![
        print(text("before")),
        print(call_fn(own(1), vec![int(7), int(0)], INT)),
        print(text("after")),
    ];
    let main = Body::default().func("main", Vis::Export, &[], VOID, stmts);
    trapping(
        program(
            "division",
            vec![func_item(main, 1), func_item(divide, 5)],
            "before\n",
        ),
        "canoa: trap: division by zero",
    )
}

fn assertion() -> Case {
    let mut f = Body::default();
    let n = f.constant("n", INT);
    let assert = |args| stmt(StmtKind::Expr(intrinsic(Intrinsic::CoreAssert, args, VOID)));
    let stmts = vec![
        print(text("checking")),
        f.let_(n, int(2)),
        assert(vec![op(BinOp::Eq, f.get(n), int(2)), text("fine")]),
        assert(vec![op(BinOp::Eq, f.get(n), int(3))]),
        print(text("never")),
    ];
    let main = f.func("main", Vis::Export, &[], VOID, stmts);
    trapping(
        program("assertion", vec![func_item(main, 1)], "checking\n"),
        "canoa: trap: assertion failed",
    )
}

/// `trap`, a function whose result is `never`, and the `Unreachable` after each call of one.
fn trap() -> Case {
    let unreachable = || stmt(StmtKind::Unreachable);
    let mut f = Body::default();
    let message = f.param("message", STRING);
    let trap = intrinsic(Intrinsic::CoreTrap, vec![f.get(message)], NEVER);
    let fail = f.func(
        "fail",
        Vis::Private,
        &[message],
        NEVER,
        vec![stmt(StmtKind::Expr(trap)), unreachable()],
    );
    let mut f = Body::default();
    let total = f.param("total", INT);
    let failed = call_fn(own(1), vec![text("too large")], NEVER);
    let stmts = vec![
        if_(
            op(BinOp::Gt, f.get(total), int(100)),
            vec![stmt(StmtKind::Expr(failed)), unreachable()],
            Vec::new(),
        ),
        ret(f.get(total)),
    ];
    let check = f.func("check", Vis::Private, &[total], INT, stmts);
    let stmts = vec![
        print(text("start")),
        print(call_fn(own(2), vec![int(5)], INT)),
        print(call_fn(own(2), vec![int(500)], INT)),
        print(text("never")),
    ];
    let main = Body::default().func("main", Vis::Export, &[], VOID, stmts);
    trapping(
        program(
            "trap",
            vec![func_item(main, 1), func_item(fail, 5), func_item(check, 9)],
            "start\n5\n",
        ),
        "canoa: trap: too large",
    )
}

/// `main` returns the status; a reserved word as a name, and a parameter that nothing reads.
fn status() -> Case {
    let mut f = Body::default();
    let new = f.param("new", INT);
    let unused = f.param("unused", INT);
    f.locals[unused].unused = true;
    let picked = vec![ret(f.get(new))];
    let pick = f.func("pick", Vis::Private, &[new, unused], INT, picked);
    let stmts = vec![
        print(text("status")),
        ret(call_fn(own(1), vec![int(3), int(4)], INT)),
    ];
    let main = Body::default().func("main", Vis::Export, &[], INT, stmts);
    let mut case = program(
        "status",
        vec![func_item(main, 1), func_item(pick, 5)],
        "status\n",
    );
    let ItemKind::Main(start) = &mut case.files[0].items[2].kind else {
        unreachable!("the last item is the start function");
    };
    start.returns_int = true;
    case.status = 3;
    case
}

/// Module state (`language/execution.md`, section 4): plain bindings, lazy cells, and the order of their first use.
fn module_state() -> Case {
    let mut f = Body::default();
    let text_param = f.param("text", STRING);
    let noted = vec![print(f.get(text_param)), ret(f.get(text_param))];
    let note = f.func("note", Vis::Private, &[text_param], STRING, noted);
    let mut f = Body::default();
    let n = f.param("n", INT);
    let (t1, t2) = (f.scratch(1), f.scratch(2));
    let product = binary(
        BinOp::Mul,
        f.get(n),
        int(2),
        mark(Proof::Checked),
        tp(t1, Some(t2)),
    );
    let twice = f.func(
        "twice",
        Vis::Private,
        &[n],
        INT,
        vec![print(text("twice")), ret(product)],
    );
    let noted = |name| vec![ret(call_fn(own(6), vec![text(name)], STRING))];
    let stmts = vec![
        print(text("start")),
        print(template(vec![
            P::H(state(3, STRING)),
            P::H(state(2, STRING)),
        ])),
        assign(
            Root::State(own(1)),
            Some(AssignOp::Add),
            int(1),
            mark(Proof::In53),
            Scratch::default(),
        ),
        print(state(1, INT)),
        assign(
            Root::State(own(4)),
            None,
            int(10),
            mark(Proof::NoCheck),
            Scratch::default(),
        ),
        print(state(4, INT)),
        print(state(0, STRING)),
    ];
    let main = Body::default().func("main", Vis::Export, &[], VOID, stmts);
    let items = vec![
        constant("greeting", Vis::Private, STRING, false, text("hello"), 1),
        constant("count", Vis::Private, INT, true, int(0), 2),
        lazy(
            "a",
            Vis::Private,
            STRING,
            false,
            Body::default(),
            noted("a"),
            3,
        ),
        lazy(
            "b",
            Vis::Private,
            STRING,
            false,
            Body::default(),
            noted("b"),
            4,
        ),
        lazy(
            "total",
            Vis::Private,
            INT,
            true,
            Body::default(),
            vec![ret(call_fn(own(7), vec![int(4)], INT))],
            5,
        ),
        func_item(main, 7),
        func_item(note, 16),
        func_item(twice, 21),
        main_item(5, false, 7),
    ];
    Case {
        name: "module_state",
        files: vec![file("main", Vec::new(), Vec::new(), items)],
        stdout: "start\nb\na\nba\n1\ntwice\n10\nhello\n",
        status: 0,
        stderr: "",
    }
}

/// Two lazy cells whose initializers use each other: the trap of `language/execution.md`, section 4.4.
fn state_cycle() -> Case {
    let cell = |name: &str, other: u32, step: i64, line| {
        let mut f = Body::default();
        let t1 = f.scratch(1);
        let value = binary(
            BinOp::Add,
            state(other, INT),
            int(step),
            mark(Proof::Checked),
            tp(t1, None),
        );
        lazy(name, Vis::Private, INT, false, f, vec![ret(value)], line)
    };
    let stmts = vec![print(text("start")), print(state(0, INT))];
    let main = Body::default().func("main", Vis::Export, &[], VOID, stmts);
    let items = vec![
        cell("first", 1, 1, 1),
        cell("second", 0, 2, 2),
        func_item(main, 4),
        main_item(2, false, 4),
    ];
    Case {
        name: "state_cycle",
        files: vec![file("main", Vec::new(), Vec::new(), items)],
        stdout: "start\n",
        status: 70,
        stderr: "canoa: trap: first is used while it is being initialized",
    }
}

/// Two modules: imports of a function, a plain binding, a lazy cell, and a function with a reserved name.
fn modules() -> Case {
    let mut f = Body::default();
    let n = f.param("n", INT);
    let (t1, t2) = (f.scratch(1), f.scratch(2));
    let product = binary(
        BinOp::Mul,
        f.get(n),
        int(2),
        mark(Proof::Checked),
        tp(t1, Some(t2)),
    );
    let twice = f.func("twice", Vis::Export, &[n], INT, vec![ret(product)]);
    let mut f = Body::default();
    let text_param = f.param("text", STRING);
    let shouted = template(vec![P::H(f.get(text_param)), P::T("!")]);
    let shout = f.func(
        "shout",
        Vis::Private,
        &[text_param],
        STRING,
        vec![ret(shouted)],
    );
    let mut f = Body::default();
    let x = f.param("x", INT);
    let t1 = f.scratch(1);
    let less = binary(
        BinOp::Sub,
        f.get(x),
        int(1),
        mark(Proof::Checked),
        tp(t1, None),
    );
    let delete = f.func("delete", Vis::Export, &[x], INT, vec![ret(less)]);
    let banner = vec![ret(call_fn(own(3), vec![text("util")], STRING))];
    let mut util = file(
        "lib/util",
        Vec::new(),
        Vec::new(),
        vec![
            constant("LIMIT", Vis::Export, INT, false, int(3), 1),
            lazy(
                "banner",
                Vis::Export,
                STRING,
                false,
                Body::default(),
                banner,
                2,
            ),
            func_item(twice, 4),
            func_item(shout, 8),
            func_item(delete, 12),
        ],
    );
    // The heads of the items of `lib/util` that `main` names.
    let head = |name: &str| {
        let mut f = Body::default();
        let param = f.param("n", INT);
        Func {
            body: Block::default(),
            ..f.func(name, Vis::Export, &[param], INT, Vec::new())
        }
    };
    let other = |kind| OtherItem {
        local_name: None,
        cfg: None,
        source: "src/lib/util.canoa".into(),
        module: "lib/util".into(),
        kind,
    };
    let other_state = |name: &str, ty, constant| {
        other(OtherKind::State {
            name: user(name),
            vis: Vis::Export,
            ty,
            is_let: false,
            constant,
            literal: constant,
            owner: None,
        })
    };
    let others = vec![
        other(OtherKind::Fn(head("twice"))),
        other_state("LIMIT", INT, true),
        other_state("banner", STRING, false),
        other(OtherKind::Fn(head("delete"))),
    ];
    let import = Import {
        source: "src/lib/util.canoa".into(),
        module: "lib/util".into(),
        names: (0..4).map(|id| ImportName::Item(OtherId(id))).collect(),
    };
    let other_ref = |id| ItemRef::Other(OtherId(id));
    let limit = read(Root::State(other_ref(1)), INT);
    let stmts = vec![
        print(call_fn(other_ref(0), vec![limit], INT)),
        print(read(Root::State(other_ref(2)), STRING)),
        print(call_fn(other_ref(3), vec![int(10)], INT)),
    ];
    let main = Body::default().func("main", Vis::Export, &[], VOID, stmts);
    let main = file(
        "main",
        others,
        vec![import],
        vec![func_item(main, 3), main_item(0, false, 3)],
    );
    util.source.file = "src/lib/util.canoa".into();
    Case {
        name: "modules",
        files: vec![main, util],
        stdout: "6\nutil!\n9\n",
        status: 0,
        stderr: "",
    }
}

/// Every case, for the test that compiles and runs them.
const CASES: [fn() -> Case; 15] = [
    hello,
    int_forms,
    float_forms,
    strings,
    optional_text,
    control,
    overflow,
    division,
    assertion,
    trap,
    status,
    module_state,
    state_cycle,
    modules,
    new_m1_forms,
];

fn new_m1_forms() -> Case {
    let conditional = expr(
        ExprKind::Cond {
            cond: Box::new(op(BinOp::Eq, int(1), int(2))),
            then: Box::new(text("wrong")),
            els: Box::new(text("right")),
        },
        STRING,
    );
    let stmts = vec![Stmt {
        split: false,
        origin: HERE,
        kind: StmtKind::Scope(Block {
            stmts: vec![
                Stmt {
                    split: false,
                    origin: HERE,
                    kind: StmtKind::Drop(text("use strict")),
                },
                print(intrinsic(Intrinsic::StringCount, vec![text("a😀é")], INT)),
                print(conditional),
            ],
        }),
    }];
    let main = Body::default().func("main", Vis::Export, &[], VOID, stmts);
    Case {
        name: "new_m1_forms",
        files: vec![file(
            "main",
            vec![],
            vec![],
            vec![func_item(main, 1), main_item(0, false, 1)],
        )],
        stdout: "3\nright\n",
        status: 0,
        stderr: "",
    }
}

#[test]
fn new_m1_nodes_have_printed_forms() {
    let printed = printed(&new_m1_forms().files, &EmitOptions::default());
    assert!(printed.contains("cn_strCount("));
    assert!(printed.contains("(\"use strict\");"));
    assert!(printed.contains(" ? "));
}

#[test]
fn bool_ordering_prints_without_native_boolean_operators() {
    for (operator, text) in [
        (BinOp::Lt, "<"),
        (BinOp::Le, "<="),
        (BinOp::Gt, ">"),
        (BinOp::Ge, ">="),
    ] {
        let expression = op(
            operator,
            expr(ExprKind::Lit(Lit::Bool(false)), BOOL),
            expr(ExprKind::Lit(Lit::Bool(true)), BOOL),
        );
        let main = Body::default().func("main", Vis::Export, &[], VOID, vec![print(expression)]);
        let files = vec![file(
            "main",
            vec![],
            vec![],
            vec![func_item(main, 1), main_item(0, false, 1)],
        )];
        let output = printed(&files, &EmitOptions::default());
        assert!(output.contains(&format!("(+false) {text} (+true)")));
    }
}

// ----- Snapshots -----

#[test]
fn hello_prints_one_line() {
    check(
        hello(),
        expect![[r#"
            ==> src/main.cn.ts
            // Generated by canoa from src/main.cn. Do not edit.
            import { cn_end, cn_mainTrap, cn_print, cn_start } from "../cn_rt.ts";

            // src/main.cn:1
            export function main(): void {
              cn_print("hello, world");
            }

            // src/main.cn:1
            export function cn_main(): void {
              cn_start(false);
              try {
                main();
                cn_end(0);
              } catch (cn_e) {
                cn_mainTrap(cn_e);
              }
            }
        "#]],
    );
}

#[test]
fn int_forms_print_the_rows_of_section_6_1() {
    check(
        int_forms(),
        expect![[r#"
            ==> src/main.cn.ts
            // Generated by canoa from src/main.cn. Do not edit.
            import { cn_convTrap, cn_divTrap, cn_end, cn_indexTrap, cn_intPow, cn_mainTrap, cn_overflowTrap, cn_print, cn_start } from "../cn_rt.ts";

            // src/main.cn:1
            export function main(): void {
              forms(7, -3);
            }

            // src/main.cn:5
            function forms(a: number, b: number): void {
              let cn_t1 = 0, cn_t2 = 0, cn_t3 = 0, cn_t4 = 0, cn_t5 = 0, cn_t6 = 0, cn_t7 = 0, cn_t8 = 0, cn_t9 = 0, cn_t10 = 0, cn_t11 = 0, cn_t12 = 0, cn_t13 = 0, cn_t14 = 0, cn_t15 = 0, cn_t16 = 0;
              cn_print(`${(cn_t1 = a + b, cn_t1 !== (cn_t1 | 0) && (cn_t1 > 9007199254740991 || cn_t1 < -9007199254740991) && cn_overflowTrap(), cn_t1)}`);
              cn_print(`${(cn_t2 = a - b, cn_t2 !== (cn_t2 | 0) && (cn_t2 > 9007199254740991 || cn_t2 < -9007199254740991) && cn_overflowTrap(), cn_t2)}`);
              cn_print(`${(cn_t3 = Math.imul(a, b), cn_t3 !== (cn_t4 = a * b) && ((cn_t4 > 9007199254740991 || cn_t4 < -9007199254740991) && cn_overflowTrap(), cn_t3 = cn_t4), cn_t3)}`);
              cn_print(`${((a + b) | 0)}`);
              cn_print(`${(a - b)}`);
              cn_print(`${Math.imul(a, b)}`);
              cn_print(`${(a * b + 0)}`);
              cn_print(`${(a * a)}`);
              cn_print(`${(0 - a)}`);
              cn_print(`${(a / b)}`);
              cn_print(`${(b === 0 && cn_divTrap(), Math.trunc(a / b) + 0)}`);
              cn_print(`${(b === 0 && cn_divTrap(), (a / b) | 0)}`);
              cn_print(`${(Math.trunc(a / 2) + 0)}`);
              cn_print(`${((a / 2) | 0)}`);
              cn_print(`${(b === 0 && cn_divTrap(), a % b + 0)}`);
              cn_print(`${(b === 0 && cn_divTrap(), a === (a | 0) ? a % b + 0 : a - Math.trunc(a / b) * b)}`);
              cn_print(`${(a % 2)}`);
              cn_print(`${(b === (b | 0) ? b % 2 + 0 : b - Math.trunc(b / 2) * 2)}`);
              cn_print(`${cn_intPow(a, 2)}`);
              cn_print(`${((a as number) === b)}`);
              cn_print(`${((a as number) !== b)}`);
              cn_print(`${a < b}`);
              cn_print(`${-9007199254740991}`);
              cn_print(`${9007199254740991}`);
              cn_print(`${(cn_t5 = Math.floor(2.5), cn_t5 >= -9007199254740991 && cn_t5 <= 9007199254740991 || cn_convTrap(), cn_t5 + 0)}`);
              cn_print(`${(cn_t6 = Math.ceil(-0.5), cn_t6 >= -9007199254740991 && cn_t6 <= 9007199254740991 || cn_convTrap(), cn_t6 + 0)}`);
              cn_print(`${(cn_t7 = Math.trunc(-2.7), cn_t7 >= -9007199254740991 && cn_t7 <= 9007199254740991 || cn_convTrap(), cn_t7 + 0)}`);
              cn_print(`${(cn_t8 = Math.round(2.5), cn_t8 >= -9007199254740991 && cn_t8 <= 9007199254740991 || cn_convTrap(), cn_t8 + 0)}`);
              cn_print(`${(cn_t9 = (a + 1), cn_t10 = b, (cn_t11 = Math.imul(cn_t9, cn_t10), cn_t11 !== (cn_t12 = cn_t9 * cn_t10) && ((cn_t12 > 9007199254740991 || cn_t12 < -9007199254740991) && cn_overflowTrap(), cn_t11 = cn_t12), cn_t11))}`);
              cn_print(`${(cn_t13 = a + b, cn_t13 !== (cn_t13 | 0) && (cn_t13 > 9007199254740991 || cn_t13 < -9007199254740991) && cn_indexTrap(), cn_t13)}`);
              let n: number = a;
              n = (cn_t14 = n + b, cn_t14 !== (cn_t14 | 0) && (cn_t14 > 9007199254740991 || cn_t14 < -9007199254740991) && cn_overflowTrap(), cn_t14);
              cn_print(`${n}`);
              n += 1;
              cn_print(`${n}`);
              n -= 2;
              cn_print(`${n}`);
              n = (cn_t15 = Math.imul(n, b), cn_t15 !== (cn_t16 = n * b) && ((cn_t16 > 9007199254740991 || cn_t16 < -9007199254740991) && cn_overflowTrap(), cn_t15 = cn_t16), cn_t15);
              cn_print(`${n}`);
              n = (n % 4 + 0);
              cn_print(`${n}`);
            }

            // src/main.cn:1
            export function cn_main(): void {
              cn_start(false);
              try {
                main();
                cn_end(0);
              } catch (cn_e) {
                cn_mainTrap(cn_e);
              }
            }
        "#]],
    );
}

#[test]
fn float_forms_print_the_rows_of_section_6_2() {
    check(
        float_forms(),
        expect![[r#"
            ==> src/main.cn.ts
            // Generated by canoa from src/main.cn. Do not edit.
            import { cn_end, cn_mainTrap, cn_print, cn_start } from "../cn_rt.ts";

            // src/main.cn:1
            export function main(): void {
              floats(0.1, 0.2);
            }

            // src/main.cn:5
            function floats(x: number, y: number): void {
              cn_print(`${x + y}`);
              cn_print(`${x - y}`);
              cn_print(`${x * y}`);
              cn_print(`${x / y}`);
              cn_print(`${(x % y)}`);
              cn_print(`${(x ** y)}`);
              cn_print(`${(-x)}`);
              cn_print(`${((x as number) === y)}`);
              cn_print(`${x < y}`);
              cn_print(`${NaN}`);
              cn_print(`${(-Infinity)}`);
              cn_print(`${Math.sqrt(2)}`);
              cn_print(`${1e+21}`);
              cn_print(`${1.5e-7}`);
              cn_print(`${-0}`);
              cn_print(`${123456789012345680000}`);
              cn_print(`${3}`);
              cn_print(`${(x + y) * 2}`);
              cn_print(`${((-2) ** 2)}`);
            }

            // src/main.cn:1
            export function cn_main(): void {
              cn_start(false);
              try {
                main();
                cn_end(0);
              } catch (cn_e) {
                cn_mainTrap(cn_e);
              }
            }
        "#]],
    );
}

#[test]
fn strings_print_their_escapes_templates_and_order() {
    check(
        strings(),
        expect![[r#"
            ==> src/main.cn.ts
            // Generated by canoa from src/main.cn. Do not edit.
            import { cn_end, cn_mainTrap, cn_print, cn_start, cn_strCompare } from "../cn_rt.ts";

            // src/main.cn:1
            export function main(): void {
              strings("canoa", 42, 0.5, true);
            }

            // src/main.cn:5
            function strings(name: string, n: number, x: number, ok: boolean): void {
              cn_print("quote \" backslash \\ tab \t end");
              cn_print("esc \u{1b} bidi \u{202e} emoji 😀 dollar ${");
              cn_print(`hello ${name}!`);
              cn_print(`n=${n} x=${x} ok=${ok}`);
              cn_print(`[<${name}>]`);
              cn_print(`tick \` dollar \${ ${name}`);
              cn_print("plain");
              cn_print(`$${n}\nnext line`);
              cn_print(`${(cn_strCompare("～", "😀") < 0)}`);
              cn_print(`${(cn_strCompare("Z", "a") < 0)}`);
              cn_print(`${(cn_strCompare("abc", "abd") >= 0)}`);
              cn_print(name + "!");
              let s: string = "a";
              s += name;
              cn_print(s);
              cn_print(`${((name as string) === "canoa")}`);
              cn_print(`${n}`);
              cn_print(name);
            }

            // src/main.cn:1
            export function cn_main(): void {
              cn_start(false);
              try {
                main();
                cn_end(0);
              } catch (cn_e) {
                cn_mainTrap(cn_e);
              }
            }
        "#]],
    );
}

#[test]
fn control_flow_prints_labels_and_ranges() {
    check(
        control(),
        expect![[r#"
            ==> src/main.cn.ts
            // Generated by canoa from src/main.cn. Do not edit.
            import { cn_end, cn_mainTrap, cn_print, cn_start } from "../cn_rt.ts";

            // src/main.cn:1
            export function main(): void {
              control(5);
            }

            // src/main.cn:5
            function control(limit: number): void {
              if (limit > 10) {
                cn_print("big");
              } else if (limit > 3) {
                cn_print("medium");
              } else {
                cn_print("small");
              }
              let i: number = 0;
              cn_l1: while (i < 3) {
                i += 1;
                if (((i as number) === 2)) {
                  continue;
                }
                for (let j = 0; j < limit; j++) {
                  if (((j as number) === 2)) {
                    continue cn_l1;
                  }
                  if (((i as number) === 3)) {
                    break cn_l1;
                  }
                  cn_print(`${i}:${j}`);
                }
              }
              for (let _k = 1; _k <= 2; _k++) {
                cn_print("closed");
              }
              cn_print(`${i}`);
            }

            // src/main.cn:1
            export function cn_main(): void {
              cn_start(false);
              try {
                main();
                cn_end(0);
              } catch (cn_e) {
                cn_mainTrap(cn_e);
              }
            }
        "#]],
    );
}

#[test]
fn an_overflow_calls_the_trap_of_the_runtime() {
    check(
        overflow(),
        expect![[r#"
            ==> src/main.cn.ts
            // Generated by canoa from src/main.cn. Do not edit.
            import { cn_end, cn_mainTrap, cn_overflowTrap, cn_print, cn_start } from "../cn_rt.ts";

            // src/main.cn:1
            export function main(): void {
              let cn_t1 = 0;
              cn_print("before");
              const big: number = 9007199254740991;
              cn_print(`${(cn_t1 = big + 1, cn_t1 !== (cn_t1 | 0) && (cn_t1 > 9007199254740991 || cn_t1 < -9007199254740991) && cn_overflowTrap(), cn_t1)}`);
              cn_print("after");
            }

            // src/main.cn:1
            export function cn_main(): void {
              cn_start(false);
              try {
                main();
                cn_end(0);
              } catch (cn_e) {
                cn_mainTrap(cn_e);
              }
            }
        "#]],
    );
}

#[test]
fn a_division_tests_its_divisor() {
    check(
        division(),
        expect![[r#"
            ==> src/main.cn.ts
            // Generated by canoa from src/main.cn. Do not edit.
            import { cn_divTrap, cn_end, cn_mainTrap, cn_print, cn_start } from "../cn_rt.ts";

            // src/main.cn:1
            export function main(): void {
              cn_print("before");
              cn_print(`${divide(7, 0)}`);
              cn_print("after");
            }

            // src/main.cn:5
            function divide(a: number, b: number): number {
              return (b === 0 && cn_divTrap(), Math.trunc(a / b) + 0);
            }

            // src/main.cn:1
            export function cn_main(): void {
              cn_start(false);
              try {
                main();
                cn_end(0);
              } catch (cn_e) {
                cn_mainTrap(cn_e);
              }
            }
        "#]],
    );
}

#[test]
fn assert_calls_the_runtime() {
    check(
        assertion(),
        expect![[r#"
            ==> src/main.cn.ts
            // Generated by canoa from src/main.cn. Do not edit.
            import { cn_assert, cn_end, cn_mainTrap, cn_print, cn_start } from "../cn_rt.ts";

            // src/main.cn:1
            export function main(): void {
              cn_print("checking");
              const n: number = 2;
              cn_assert(((n as number) === 2), "fine");
              cn_assert(((n as number) === 3));
              cn_print("never");
            }

            // src/main.cn:1
            export function cn_main(): void {
              cn_start(false);
              try {
                main();
                cn_end(0);
              } catch (cn_e) {
                cn_mainTrap(cn_e);
              }
            }
        "#]],
    );
}

#[test]
fn trap_and_never_print_no_unreachable_code() {
    check(
        trap(),
        expect![[r#"
            ==> src/main.cn.ts
            // Generated by canoa from src/main.cn. Do not edit.
            import { cn_end, cn_mainTrap, cn_print, cn_start, cn_trap, cn_unreachable } from "../cn_rt.ts";

            // src/main.cn:1
            export function main(): void {
              cn_print("start");
              cn_print(`${check(5)}`);
              cn_print(`${check(500)}`);
              cn_print("never");
            }

            // src/main.cn:5
            function fail(message: string): never {
              cn_trap(message);
              cn_unreachable();
            }

            // src/main.cn:9
            function check(total: number): number {
              if (total > 100) {
                fail("too large");
                cn_unreachable();
              }
              return total;
            }

            // src/main.cn:1
            export function cn_main(): void {
              cn_start(false);
              try {
                main();
                cn_end(0);
              } catch (cn_e) {
                cn_mainTrap(cn_e);
              }
            }
        "#]],
    );
}

#[test]
fn main_gives_its_status_and_names_are_escaped() {
    check(
        status(),
        expect![[r#"
            ==> src/main.cn.ts
            // Generated by canoa from src/main.cn. Do not edit.
            import { cn_end, cn_mainTrap, cn_print, cn_start } from "../cn_rt.ts";

            // src/main.cn:1
            export function main(): number {
              cn_print("status");
              return pick(3, 4);
            }

            // src/main.cn:5
            function pick(cn_new: number, _unused: number): number {
              return cn_new;
            }

            // src/main.cn:1
            export function cn_main(): void {
              cn_start(false);
              try {
                cn_end(main());
              } catch (cn_e) {
                cn_mainTrap(cn_e);
              }
            }
        "#]],
    );
}

#[test]
fn module_state_prints_plain_bindings_and_lazy_cells() {
    check(
        module_state(),
        expect![[r#"
            ==> src/main.cn.ts
            // Generated by canoa from src/main.cn. Do not edit.
            import { cn_end, cn_mainTrap, cn_overflowTrap, cn_print, cn_start, cn_trap } from "../cn_rt.ts";

            // src/main.cn:1
            const greeting: string = "hello";

            // src/main.cn:2
            let count: number = 0;

            // src/main.cn:3
            let cn_cell_a = 0;
            let cn_value_a: string;
            function cn_get_a(): string {
              if (cn_cell_a !== 2) {
                if (cn_cell_a === 1) cn_trap("a is used while it is being initialized");
                if (cn_cell_a === 3) cn_trap("initializer of a failed");
                cn_cell_a = 1;
                try {
                  cn_value_a = ((): string => {
                    return note("a");
                  })();
                  cn_cell_a = 2;
                } finally {
                  if (cn_cell_a === 1) cn_cell_a = 3;
                }
              }
              return cn_value_a;
            }

            // src/main.cn:4
            let cn_cell_b = 0;
            let cn_value_b: string;
            function cn_get_b(): string {
              if (cn_cell_b !== 2) {
                if (cn_cell_b === 1) cn_trap("b is used while it is being initialized");
                if (cn_cell_b === 3) cn_trap("initializer of b failed");
                cn_cell_b = 1;
                try {
                  cn_value_b = ((): string => {
                    return note("b");
                  })();
                  cn_cell_b = 2;
                } finally {
                  if (cn_cell_b === 1) cn_cell_b = 3;
                }
              }
              return cn_value_b;
            }

            // src/main.cn:5
            let cn_cell_total = 0;
            let cn_value_total: number;
            function cn_get_total(): number {
              if (cn_cell_total !== 2) {
                if (cn_cell_total === 1) cn_trap("total is used while it is being initialized");
                if (cn_cell_total === 3) cn_trap("initializer of total failed");
                cn_cell_total = 1;
                try {
                  cn_value_total = ((): number => {
                    return twice(4);
                  })();
                  cn_cell_total = 2;
                } finally {
                  if (cn_cell_total === 1) cn_cell_total = 3;
                }
              }
              return cn_value_total;
            }

            // src/main.cn:7
            export function main(): void {
              cn_print("start");
              cn_print(`${cn_get_b()}${cn_get_a()}`);
              count += 1;
              cn_print(`${count}`);
              cn_get_total();
              cn_value_total = 10;
              cn_print(`${cn_get_total()}`);
              cn_print(greeting);
            }

            // src/main.cn:16
            function note(text: string): string {
              cn_print(text);
              return text;
            }

            // src/main.cn:21
            function twice(n: number): number {
              let cn_t1 = 0, cn_t2 = 0;
              cn_print("twice");
              return (cn_t1 = Math.imul(n, 2), cn_t1 !== (cn_t2 = n * 2) && ((cn_t2 > 9007199254740991 || cn_t2 < -9007199254740991) && cn_overflowTrap(), cn_t1 = cn_t2), cn_t1);
            }

            // src/main.cn:7
            export function cn_main(): void {
              cn_start(false);
              try {
                main();
                cn_end(0);
              } catch (cn_e) {
                cn_mainTrap(cn_e);
              }
            }
        "#]],
    );
}

#[test]
fn a_lazy_cell_has_its_own_scratch_locals() {
    check(
        state_cycle(),
        expect![[r#"
            ==> src/main.cn.ts
            // Generated by canoa from src/main.cn. Do not edit.
            import { cn_end, cn_mainTrap, cn_overflowTrap, cn_print, cn_start, cn_trap } from "../cn_rt.ts";

            // src/main.cn:1
            let cn_cell_first = 0;
            let cn_value_first: number;
            function cn_get_first(): number {
              if (cn_cell_first !== 2) {
                if (cn_cell_first === 1) cn_trap("first is used while it is being initialized");
                if (cn_cell_first === 3) cn_trap("initializer of first failed");
                cn_cell_first = 1;
                try {
                  cn_value_first = ((): number => {
                    let cn_t1 = 0;
                    return (cn_t1 = cn_get_second() + 1, cn_t1 !== (cn_t1 | 0) && (cn_t1 > 9007199254740991 || cn_t1 < -9007199254740991) && cn_overflowTrap(), cn_t1);
                  })();
                  cn_cell_first = 2;
                } finally {
                  if (cn_cell_first === 1) cn_cell_first = 3;
                }
              }
              return cn_value_first;
            }

            // src/main.cn:2
            let cn_cell_second = 0;
            let cn_value_second: number;
            function cn_get_second(): number {
              if (cn_cell_second !== 2) {
                if (cn_cell_second === 1) cn_trap("second is used while it is being initialized");
                if (cn_cell_second === 3) cn_trap("initializer of second failed");
                cn_cell_second = 1;
                try {
                  cn_value_second = ((): number => {
                    let cn_t1 = 0;
                    return (cn_t1 = cn_get_first() + 2, cn_t1 !== (cn_t1 | 0) && (cn_t1 > 9007199254740991 || cn_t1 < -9007199254740991) && cn_overflowTrap(), cn_t1);
                  })();
                  cn_cell_second = 2;
                } finally {
                  if (cn_cell_second === 1) cn_cell_second = 3;
                }
              }
              return cn_value_second;
            }

            // src/main.cn:4
            export function main(): void {
              cn_print("start");
              cn_print(`${cn_get_first()}`);
            }

            // src/main.cn:4
            export function cn_main(): void {
              cn_start(false);
              try {
                main();
                cn_end(0);
              } catch (cn_e) {
                cn_mainTrap(cn_e);
              }
            }
        "#]],
    );
}

#[test]
fn modules_import_each_other_inside_a_name_space() {
    let options = EmitOptions {
        namespace: Some("c0042".into()),

        ..EmitOptions::default()
    };
    expect![[r#"
        ==> cases/c0042/src/main.cn.ts
        // Generated by canoa from src/main.cn. Do not edit.
        import { cn_end, cn_mainTrap, cn_print, cn_start } from "../../../cn_rt.ts";
        import { twice, LIMIT, cn_get_banner, delete as cn_delete } from "./lib/util.canoa.ts";

        // src/main.cn:3
        export function main(): void {
          cn_print(`${twice(LIMIT)}`);
          cn_print(cn_get_banner());
          cn_print(`${cn_delete(10)}`);
        }

        // src/main.cn:3
        export function cn_main(): void {
          cn_start(false);
          try {
            main();
            cn_end(0);
          } catch (cn_e) {
            cn_mainTrap(cn_e);
          }
        }
        ==> cases/c0042/src/lib/util.canoa.ts
        // Generated by canoa from src/lib/util.canoa. Do not edit.
        import { cn_overflowTrap, cn_trap } from "../../../../cn_rt.ts";

        // src/lib/util.canoa:1
        export const LIMIT: number = 3;

        // src/lib/util.canoa:2
        let cn_cell_banner = 0;
        let cn_value_banner: string;
        export function cn_get_banner(): string {
          if (cn_cell_banner !== 2) {
            if (cn_cell_banner === 1) cn_trap("banner is used while it is being initialized");
            if (cn_cell_banner === 3) cn_trap("initializer of banner failed");
            cn_cell_banner = 1;
            try {
              cn_value_banner = ((): string => {
                return shout("util");
              })();
              cn_cell_banner = 2;
            } finally {
              if (cn_cell_banner === 1) cn_cell_banner = 3;
            }
          }
          return cn_value_banner;
        }

        // src/lib/util.canoa:4
        export function twice(n: number): number {
          let cn_t1 = 0, cn_t2 = 0;
          return (cn_t1 = Math.imul(n, 2), cn_t1 !== (cn_t2 = n * 2) && ((cn_t2 > 9007199254740991 || cn_t2 < -9007199254740991) && cn_overflowTrap(), cn_t1 = cn_t2), cn_t1);
        }

        // src/lib/util.canoa:8
        function shout(text: string): string {
          return `${text}!`;
        }

        // src/lib/util.canoa:12
        function cn_delete(x: number): number {
          let cn_t1 = 0;
          return (cn_t1 = x - 1, cn_t1 !== (cn_t1 | 0) && (cn_t1 > 9007199254740991 || cn_t1 < -9007199254740991) && cn_overflowTrap(), cn_t1);
        }
        export { cn_delete as delete };
    "#]].assert_eq(&printed(&modules().files, &options));
}

// ----- The span map, `emit`, `project_files` and the spellings -----

#[test]
fn the_span_map_maps_items_statements_and_values() {
    let mut case = hello();
    let ItemKind::Fn(main) = &mut case.files[0].items[0].kind else {
        unreachable!("the first item is `main`");
    };
    let statement = &mut main.body.stmts[0];
    statement.origin = Origin::Source(Span::new(20, 42));
    let StmtKind::Expr(call) = &mut statement.kind else {
        unreachable!("a call statement");
    };
    call.origin = Origin::Source(Span::new(20, 41));
    let ExprKind::Call(call) = &mut call.kind else {
        unreachable!("a call");
    };
    let Arg::Value(literal) = &mut call.args[0] else {
        unreachable!()
    };
    literal.origin = Origin::Made(Span::new(26, 40));
    let (file, _) = print_module(&case.files[0], &EmitOptions::default());
    let offset = |part: &str| file.text.find(part).expect("a part of the text") as u32;
    let source = |at| file.map.find(at).map(|entry| (entry.source, entry.kind));
    assert_eq!(
        source(offset("cn_print(")),
        Some((Span::new(20, 41), MapKind::Source))
    );
    assert_eq!(
        source(offset("\"hello")),
        Some((Span::new(26, 40), MapKind::Made))
    );
    assert_eq!(
        source(offset(";\n}")),
        Some((Span::new(20, 42), MapKind::Source))
    );
    assert_eq!(
        source(offset("export function main")),
        Some((Span::new(0, 1), MapKind::Source))
    );
    assert_eq!(source(0), None, "the header line maps to no source");
    let js = crate::javascript(&file);
    assert!(js.contains("export function main()       {") && !js.contains(": void"));
}

#[test]
fn emit_prints_the_module_and_records_what_step_7_needs() {
    let ir = &hello().files[0];
    let output = crate::emit(ir, &EmitOptions::default());
    assert_eq!(output.files, [print_module(ir, &EmitOptions::default()).0]);
    let meta = output.meta;
    assert_eq!(
        (&*meta.module, &*meta.source, meta.has_main),
        ("main", "src/main.cn", true)
    );
    assert_eq!(
        meta.needs,
        RuntimeNeeds(
            1 << Rt::Print as u128
                | 1 << Rt::Start as u128
                | 1 << Rt::End as u128
                | 1 << Rt::MainTrap as u128
        )
    );
    assert!(
        !crate::emit(&modules().files[1], &EmitOptions::default())
            .meta
            .has_main
    );
}

#[test]
#[should_panic(expected = "prepared for TypeScript")]
fn emit_takes_only_the_ir_that_legalize_prepared_for_typescript() {
    let mut ir = hello().files.remove(0);
    ir.legal_for = Some(Target::Rust);
    crate::emit(&ir, &EmitOptions::default());
}

/// The test entry of a case stands in its name space (testing, section 6.3).
#[test]
fn the_test_entry_is_inside_the_name_space() {
    let options = EmitOptions {
        namespace: Some("c0001".into()),
        tests: true,
        ..EmitOptions::default()
    };
    let mut meta = crate::emit(&file("main", Vec::new(), Vec::new(), Vec::new()), &options).meta;
    meta.tests = vec![canoa_ir::TestMeta {
        index: 0,
        name: "adds".into(),
        line: 3,
        is_async: false,
        cfg: None,
    }];
    let entry = crate::project_files(&[meta], &options).pop().unwrap();
    assert_eq!(&*entry.path, "cases/c0001/cn_test.ts");
    expect![[r#"
        // Generated by canoa from canoa.json. Do not edit.
        import { cn_runTests } from '../../cn_rt.ts';
        import * as cn_m0 from "./src/main.cn.ts";
        export function cn_test_main(): void { void cn_runTests([
        { name: "adds", file: "main.cn", line: 3, run: cn_m0.cn_test_0 },
        ]); }
    "#]]
    .assert_eq(&entry.text);
}

#[test]
fn project_files_write_the_one_runtime_copy() {
    let options = EmitOptions {
        namespace: Some("c0001".into()),
        ..EmitOptions::default()
    };
    let files = crate::project_files(&[], &options);
    let [runtime] = files.as_slice() else {
        panic!("one project file");
    };
    assert_eq!(&*runtime.path, "cn_rt.ts");
    assert!(
        runtime
            .text
            .starts_with("// Generated by canoa from canoa.json. Do not edit.\n")
    );
    for name in RT_NAMES {
        assert!(
            ["", "async "]
                .iter()
                .any(|word| ["(", "<"].iter().any(|next| {
                    let head = format!("export {word}function {name}{next}");
                    runtime.text.contains(&head)
                })),
            "the runtime exports {name}"
        );
    }
}

/// The names of the functions, constants and variables of a runtime text.
fn code_items(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|line| {
            !line.starts_with([' ', '/', '}', ']', ')', '\n']) && !line.starts_with("declare")
        })
        .filter_map(|line| {
            let line = line
                .trim_start_matches("export ")
                .trim_start_matches("async ");
            let (word, rest) = line.split_once(' ')?;
            matches!(word, "function" | "const" | "let")
                .then(|| rest.split(['(', '<', ':', ' ', ';']).next().unwrap())
        })
        .collect()
}

#[test]
fn a_build_on_disk_writes_the_runtime_items_that_it_uses() {
    let options = EmitOptions::default();
    let mut meta = crate::emit(&file("main", Vec::new(), Vec::new(), Vec::new()), &options).meta;
    let text = |meta: &canoa_ir::ModuleMeta, tests: bool| {
        let options = EmitOptions {
            tests,
            ..EmitOptions::default()
        };
        crate::project_files(std::slice::from_ref(meta), &options)[0]
            .text
            .clone()
    };
    // A host imports `cn_isTrap` and the types of a library that uses no item.
    let library = text(&meta, false);
    expect![[r#"
        [
            "CN_MARK",
            "cn_isTrap",
        ]
    "#]]
    .assert_debug_eq(&code_items(&library));
    assert!(library.contains("export type CnResult<"), "{library}");
    meta.needs = RuntimeNeeds(1 << Rt::StrCompare as u128);
    assert!(code_items(&text(&meta, false)).contains(&"cn_strCompare"));
    assert!(code_items(&text(&meta, true)).contains(&"cn_runTests"));
    // Every item is reached from an item that a module, a test entry or a host imports.
    meta.needs = RuntimeNeeds(u128::MAX);
    let full = crate::project_files(
        &[],
        &EmitOptions {
            namespace: Some("c".into()),
            ..EmitOptions::default()
        },
    );
    let every = text(&meta, true);
    let unused: Vec<_> = (code_items(&full[0].text).into_iter())
        .filter(|item| !code_items(&every).contains(item))
        .collect();
    assert_eq!(unused, [""; 0]);
    assert_eq!(every, full[0].text);
}

#[test]
fn names_follow_the_name_table() {
    assert_eq!(spell(&user("total")), "total");
    assert_eq!(spell(&user("delete")), "cn_delete");
    assert_eq!(spell(&user("Math")), "cn_Math");
    assert_eq!(
        spell(&Name::Temp {
            prefix: TempPrefix::T,
            n: 3
        }),
        "cn_t3"
    );
    assert_eq!(spell(&Name::Label(2)), "cn_l2");
}

#[test]
fn a_literal_escapes_the_scalars_of_section_8_3() {
    assert_eq!(string_literal("a\"b\\c\n\r\t'"), r#""a\"b\\c\n\r\t'""#);
    assert_eq!(
        string_literal("\0\u{1f}\u{7f}\u{202a}\u{2069}\u{e9}\u{1f600}$`${"),
        "\"\\u{0}\\u{1f}\\u{7f}\\u{202a}\\u{2069}\u{e9}\u{1f600}$`${\""
    );
    assert_eq!(escape("`${x}$", true), "\\`\\${x}$");
}

#[test]
fn projection_fragments_preserve_casts_assertions_and_index_maps_when_reused() {
    let mut ir = file("fragments", Vec::new(), Vec::new(), Vec::new());
    let optional = ir.types.push(Type::Optional(INT));
    ir.classes.push(TypeClass::Plain);
    let array = ir.types.push(Type::Array(optional));
    ir.classes.push(TypeClass::Owned);
    let decl = ir.decls.push(canoa_ir::TypeDecl {
        local_name: None,
        cfg: None,
        type_params: Vec::new(),
        name: user("Message"),
        module: "fragments".into(),
        source: "src/fragments.cn".into(),
        vis: Vis::Private,
        kind: canoa_ir::DeclKind::Enum {
            variants: vec![canoa_ir::VariantDecl {
                name: user("Values"),
                raw: None,
                fields: vec![canoa_ir::FieldDecl {
                    name: user("values"),
                    ty: array,
                    optional: false,
                    default: None,
                    indirect: false,
                }],
            }],
            raw: None,
            swift_moved_case: false,
        },
        source_fields: Vec::new(),
        native: canoa_ir::NativeDerives::default(),
    });
    let message = ir.types.push(Type::Named {
        decl,
        args: Vec::new(),
    });
    ir.classes.push(TypeClass::Owned);
    let mut body = Body::default();
    let value = body.constant("value", message);
    let index = body.constant("index", optional);
    let alias = body.constant("alias", INT);
    let index = expr(
        ExprKind::Unwrap {
            operand: Box::new(read(Root::Local(index), optional)),
            proved: true,
        },
        INT,
    );
    let mut place = Place {
        root: Root::Local(value),
        steps: vec![
            canoa_ir::Step::Payload {
                variant: 0,
                field: 0,
            },
            canoa_ir::Step::Index {
                index: Box::new(index),
                check: canoa_ir::IndexCheck {
                    passed: false,
                    elem_may_be_null: true,
                },
            },
            canoa_ir::Step::Unwrap { proved: true },
        ],
    };
    let options = EmitOptions::default();
    let used = std::cell::Cell::new(0);
    let printer = super::Printer {
        ir: &ir,
        options: &options,
        used: &used,
        seen: &Default::default(),
        type_params: &[],
    };
    let fx = super::Fx {
        locals: &body.locals,
        labels: None,
        element_places: &[],
        native_mut: &[],
        state: None,
    };
    let fragment = printer.read_place(fx, &place);
    assert!(fragment.text.contains(" as unknown as Extract<"));
    assert!(fragment.text.contains("!"));
    assert!(
        fragment.map.entries.len() >= 3,
        "index source maps were lost"
    );
    let aliases = [(alias, fragment)];
    let aliased = printer.read_place(
        super::Fx {
            element_places: &aliases,
            ..fx
        },
        &Place {
            root: Root::Local(alias),
            steps: Vec::new(),
        },
    );
    let mut writer = canoa_ir::CodeWriter::new("  ");
    writer.text("!");
    writer.append(&aliased);
    let output = writer.finish("fragment.ts".into());
    let js = crate::javascript(&output);
    assert!(!js.contains(" as "));
    assert!(!js.contains("Extract<"));
    assert_eq!(
        js.matches('!').count(),
        1,
        "the JavaScript logical not must survive"
    );
    assert_eq!(output.map.entries.len(), aliases[0].1.map.entries.len());
    place.steps.pop();
    let stored = printer.store_place(fx, &place);
    let js = crate::javascript(&stored);
    assert!(!js.contains(" as "));
    assert!(!js.contains('!'));
    assert!(js.contains("cn_indexTrap()"));
    assert!(!stored.map.entries.is_empty());
}

#[test]
fn paths_and_specifiers_follow_the_module_path() {
    let plain = EmitOptions::default();
    let spaced = EmitOptions {
        namespace: Some("c0042".into()),
        ..EmitOptions::default()
    };
    let vite = EmitOptions {
        vite: true,
        ..EmitOptions::default()
    };
    assert_eq!(
        module_file("src/app/main.canoa", &plain),
        "src/app/main.canoa.ts"
    );
    assert_eq!(
        module_file("src/app/main.canoa", &spaced),
        "cases/c0042/src/app/main.canoa.ts"
    );
    assert_eq!(
        module_specifier("main.cn", "lib/util.canoa", &plain),
        "./lib/util.canoa.ts"
    );
    assert_eq!(
        module_specifier("app/main.cn", "app/util.canoa", &plain),
        "./util.canoa.ts"
    );
    assert_eq!(
        module_specifier("a/b/main.cn", "c/util.cn", &plain),
        "../../c/util.cn.ts"
    );
    assert_eq!(
        module_specifier("app/main.cn", "util.cn", &vite),
        "../util.cn"
    );
    assert!(printed(&hello().files, &vite).contains("from \"virtual:canoa/runtime\";"));
}

// ----- The printed text under TEST3, on node and bun -----

/// TEST3: the settings of TypeScript. The project names no `@types/node`, so the runtime must declare what it
/// uses of the platform.
const TSCONFIG: &str = r#"{
  "compilerOptions": {
    "target": "es2025",
    "lib": ["es2025"],
    "module": "nodenext",
    "moduleResolution": "nodenext",
    "types": [],
    "noEmit": true,
    "allowImportingTsExtensions": true,
    "declaration": true,
    "strict": true,
    "noUncheckedIndexedAccess": true,
    "exactOptionalPropertyTypes": true,
    "erasableSyntaxOnly": true,
    "verbatimModuleSyntax": true,
    "isolatedDeclarations": true,
    "noImplicitOverride": true,
    "noPropertyAccessFromIndexSignature": true,
    "noImplicitReturns": true,
    "noFallthroughCasesInSwitch": true,
    "noUnusedLocals": true,
    "noUnusedParameters": true
  },
  "include": ["**/*.ts"]
}
"#;

/// The tests of the runtime (`runtime/tests/`), which the project holds beside the runtime file.
const RUNTIME_TESTS: [(&str, &str); 4] = [
    (
        "cn_rt.test.ts",
        include_str!("../../runtime/tests/cn_rt.test.ts"),
    ),
    ("child.ts", include_str!("../../runtime/tests/child.ts")),
    (
        "float_text.txt",
        include_str!("../../runtime/tests/float_text.txt"),
    ),
    (
        "int_edges.txt",
        include_str!("../../runtime/tests/int_edges.txt"),
    ),
];

/// The entry of the project: the first argument chooses the case and is not an argument of the program (TEST1).
fn dispatcher(cases: &[Case]) -> String {
    let mut text = String::from("// The entry of the test project of canoa_emit_ts.\n");
    for case in cases {
        text += &format!(
            "import {{ cn_main as cn_main_{0} }} from \"./cases/{0}/src/main.cn.ts\";\n",
            case.name
        );
    }
    text +=
        "\nconst argv = (globalThis as unknown as { process: { argv: string[] } }).process.argv;\n";
    text += "const name = argv[2];\nargv.splice(2, 1);\nswitch (name) {\n";
    for case in cases {
        text += &format!(
            "  case \"{0}\":\n    cn_main_{0}();\n    break;\n",
            case.name
        );
    }
    text + "  default:\n    throw new Error(`no case ${name}`);\n}\n"
}

/// Writes every case in the conformance layout (one name space and one start function for each case, one runtime
/// copy), checks the project with `tsc` 7 under TEST3, and runs each case and the tests of the runtime with node and
/// with bun. Runs only with `CANOA_TARGET_TESTS=1`; needs `node`, `bun` and `bunx` on the PATH. The project goes to
/// `CANOA_TARGET_OUT`, else to `canoa_emit_ts` in the temporary folder.
// The test starts native tools and writes files, which only `canoa_host` does in the compiler; this is a test of
// the printed text, so it does both here.
#[allow(clippy::disallowed_methods, clippy::disallowed_types)]
#[test]
fn every_case_compiles_under_test3_and_runs_on_node_and_bun() {
    use std::process::Command;
    if std::env::var("CANOA_TARGET_TESTS").as_deref() != Ok("1") {
        return;
    }
    let out = std::env::var_os("CANOA_TARGET_OUT").map_or_else(
        || std::env::temp_dir().join("canoa_emit_ts"),
        std::path::PathBuf::from,
    );
    let _ = std::fs::remove_dir_all(&out);
    let write = |path: &str, text: &str| {
        let path = out.join(path);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("make a folder");
        std::fs::write(&path, text).expect("write a file");
    };
    let cases: Vec<Case> = CASES.iter().map(|case| case()).collect();
    for case in &cases {
        let options = EmitOptions {
            namespace: Some(case.name.into()),

            ..EmitOptions::default()
        };
        for ir in &case.files {
            for file in crate::emit(ir, &options).files {
                write(&file.path, &file.text);
            }
        }
    }
    let everything = EmitOptions {
        namespace: Some("all".into()),
        ..EmitOptions::default()
    };
    for file in crate::project_files(&[], &everything) {
        write(&file.path, &file.text);
    }
    for (name, text) in RUNTIME_TESTS {
        write(&format!("rt_tests/{name}"), text);
    }
    write("main.ts", &dispatcher(&cases));
    write("tsconfig.json", TSCONFIG);
    write(
        "package.json",
        "{ \"private\": true, \"type\": \"module\" }\n",
    );

    let run = |program: &str, args: &[&str]| {
        let output = Command::new(program)
            .args(args)
            .current_dir(&out)
            .output()
            .unwrap_or_else(|error| panic!("start {program}: {error}"));
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        (
            output.status.code(),
            text(&output.stdout),
            text(&output.stderr),
        )
    };
    let (status, stdout, stderr) = run(
        "bunx",
        &["--bun", "-p", "typescript@7.0.2", "tsc", "-p", "."],
    );
    assert_eq!(status, Some(0), "tsc under TEST3:\n{stdout}{stderr}");
    let mut failures = Vec::new();
    for runner in ["node", "bun"] {
        for case in &cases {
            let (status, stdout, stderr) = run(runner, &["main.ts", case.name]);
            let first = stderr.lines().next().unwrap_or("");
            if (status, stdout.as_str(), first) != (Some(case.status), case.stdout, case.stderr) {
                failures.push(format!(
                    "{runner} {}: status {status:?}, stdout {stdout:?}, stderr {stderr:?}",
                    case.name
                ));
            }
        }
        let (status, stdout, stderr) = run(runner, &["rt_tests/cn_rt.test.ts"]);
        if status != Some(0) {
            failures.push(format!(
                "{runner} rt_tests/cn_rt.test.ts: status {status:?}\n{stdout}{stderr}"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_module_without_public_declarations_has_no_recorded_api() {
    assert_eq!(crate::print_api(&hello().files[0]), "");
}

#[test]
fn the_recorded_api_marks_a_declaration_under_if_after_free() {
    use canoa_base::{CfgExpr, CfgName, Platform};
    let mut f = Body::default();
    let n = f.param("n", INT);
    let twice = f.func("twice", Vis::Public, &[n], INT, Vec::new());
    let mut marked = func_item(twice.clone(), 2);
    marked.cfg = Some(CfgExpr::Name(CfgName::Platform(Platform::Browser)));
    let api = file(
        "api",
        Vec::new(),
        Vec::new(),
        vec![func_item(twice, 1), marked],
    );
    assert_eq!(
        crate::print_api(&api),
        "\nmodule api\nfn twice: export function twice(n: number): number [free]\nfn twice: export function twice(n: number): number [free] [if browser]\n"
    );
}

#[test]
fn in_memory_code_omits_position_comments_but_disk_code_keeps_them() {
    let mut ir = hello().files.remove(0);
    let disk = EmitOptions::default();
    let memory = EmitOptions {
        vite: true,
        ..EmitOptions::default()
    };
    let before_disk = print_module(&ir, &disk).0;
    let before_memory = print_module(&ir, &memory).0;
    assert!(
        before_disk.text.contains("// src/main.cn:1"),
        "{}",
        before_disk.text
    );
    assert!(!before_memory.text.contains("// src/main.cn:"));
    ir.items[0].origin = at(2);
    let after_disk = print_module(&ir, &disk).0;
    let after_memory = print_module(&ir, &memory).0;
    assert!(
        after_disk.text.contains("// src/main.cn:2"),
        "{}",
        after_disk.text
    );
    assert_ne!(before_disk.text, after_disk.text);
    assert_eq!(before_memory.text, after_memory.text);
    assert!(
        after_memory
            .map
            .entries
            .iter()
            .any(|entry| entry.source.start == 100)
    );
}

#[test]
fn generic_record_declarations_scope_their_own_binders() {
    let mut ir = file("generic", Vec::new(), Vec::new(), Vec::new());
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
    let output = print_module(&ir, &EmitOptions::default()).0;
    let text = &output.text;
    assert!(text.contains("type Box<T> = {"));
    assert!(text.contains("value: T"));
    assert!(!crate::javascript(&output).contains("type Box"));
    let mirror = crate::emit(&ir, &EmitOptions::default()).meta.mirror;
    assert!(mirror.contains("type Box<T> = {"));
    assert!(mirror.contains("value: T"));
}

#[test]
fn nested_helper_applications_keep_the_callers_second_type_parameter() {
    let binder = |name: &str| canoa_ir::TypeParam {
        name: user(name),
        constraints: Default::default(),
        needs: vec![canoa_ir::HiddenParam {
            kind: canoa_ir::HiddenKind::Derived(canoa_ir::DerivedKind::Copy),
            unused: false,
        }],
    };
    let mut ir = file("generic", Vec::new(), Vec::new(), Vec::new());
    let first = ir.types.push(Type::Param(0));
    let second = ir.types.push(Type::Param(1));
    ir.classes.push(TypeClass::Owned);
    ir.classes.push(TypeClass::Owned);
    let mut body = Body::default();
    let value = body.param("value", first);
    let mut helper = body.func("helper", Vis::Export, &[value], first, Vec::new());
    helper.type_params = vec![binder("Element")];
    let reference = ir.others.push(OtherItem {
        cfg: None,
        local_name: Some(user("copier")),
        source: "src/helper.cn".into(),
        module: "helper".into(),
        kind: OtherKind::Fn(helper),
    });
    ir.imports.push(Import {
        module: "helper".into(),
        source: "src/helper.cn".into(),
        names: vec![ImportName::Item(reference)],
    });
    let parameters = [binder("A"), binder("B")];
    let options = EmitOptions::default();
    let used = std::cell::Cell::new(0);
    let printer = super::Printer {
        ir: &ir,
        options: &options,
        used: &used,
        seen: &Default::default(),
        type_params: &parameters,
    };
    let kind = canoa_ir::HiddenKind::Derived(canoa_ir::DerivedKind::Copy);
    let nested = canoa_ir::HiddenArg {
        kind,
        of: second,
        type_args: Vec::new(),
        item: None,
        hidden: Vec::new(),
    };
    let argument = canoa_ir::HiddenArg {
        kind,
        of: second,
        type_args: vec![second],
        item: Some(ItemRef::Other(reference)),
        hidden: vec![nested],
    };
    let mut writer = canoa_ir::CodeWriter::new("  ");
    printer.imports(&mut writer, 0);
    printer.hidden_argument(&mut writer, &argument);
    let output = writer.finish("callback.ts".into());
    assert!(
        output.text.contains("copier<B>(cn_v, cn_p1_copy)"),
        "{}",
        output.text
    );
    assert!(output.text.contains("helper as copier"));
    let javascript = crate::javascript(&output);
    assert!(
        javascript.contains("copier   (cn_v, cn_p1_copy)"),
        "{javascript}"
    );
    assert!(!javascript.contains(": B"));
}

#[test]
fn generic_enum_declarations_keep_all_binders_on_partial_and_empty_variants() {
    let mut ir = file("generic_enum", Vec::new(), Vec::new(), Vec::new());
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
    assert!(text.contains("type Choice<T, Other> ="));
    assert!(text.contains("value: T"));
    assert!(text.contains("other: Other"));
    assert!(output.meta.mirror.contains("type Choice<T, Other> ="));
    assert!(!crate::javascript(&output.files[0]).contains("Choice"));
}

#[test]
fn type_parameters_that_no_field_names_take_the_underscore() {
    let mut ir = file("phantom", Vec::new(), Vec::new(), Vec::new());
    let parameter = ir.types.push(Type::Param(0));
    ir.classes.push(TypeClass::Owned);
    let declaration = |name: &str, kind| canoa_ir::TypeDecl {
        local_name: None,
        cfg: None,
        type_params: vec![canoa_ir::TypeParam {
            name: user("T"),
            constraints: Default::default(),
            needs: Vec::new(),
        }],
        name: user(name),
        module: "phantom".into(),
        source: "src/phantom.cn".into(),
        vis: Vis::Export,
        kind,
        source_fields: Vec::new(),
        native: Default::default(),
    };
    let field = |name: &str, ty| canoa_ir::FieldDecl {
        name: user(name),
        ty,
        optional: false,
        default: None,
        indirect: false,
    };
    let variant = |name: &str| canoa_ir::VariantDecl {
        name: user(name),
        fields: Vec::new(),
        raw: None,
    };
    let tag = ir.decls.push(declaration(
        "Tag",
        canoa_ir::DeclKind::Record {
            fields: vec![field("name", STRING)],
        },
    ));
    let side = ir.decls.push(declaration(
        "Side",
        canoa_ir::DeclKind::Enum {
            variants: vec![variant("Left"), variant("Right")],
            raw: None,
            swift_moved_case: false,
        },
    ));
    let tag_of = ir.types.push(Type::Named {
        decl: tag,
        args: vec![parameter],
    });
    ir.classes.push(TypeClass::Owned);
    let held = ir.decls.push(declaration(
        "Ref",
        canoa_ir::DeclKind::Record {
            fields: vec![field("tag", tag_of)],
        },
    ));
    for declaration in [tag, side, held] {
        ir.items.push(Item {
            attrs: Vec::new(),
            cfg: None,
            origin: Origin::Made(Span::default()),
            kind: ItemKind::Type(declaration),
        });
    }
    let text = &crate::emit(&ir, &EmitOptions::default()).files[0].text;
    assert!(text.contains("type Tag<_T> = {"), "{text}");
    assert!(
        text.contains(r#"type Side<_T> = "Left" | "Right";"#),
        "{text}"
    );
    assert!(text.contains("type Ref<T> = {\n  tag: Tag<T>;"), "{text}");
}

#[test]
fn canonical_result_uses_the_runtime_and_user_spelling_remains_an_enum() {
    let mut ir = file("canonical", Vec::new(), Vec::new(), Vec::new());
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
    assert!(text.contains("import type { CnResult }"));
    assert!(!text.contains("type CnResult<"));
    assert!(text.contains("CnResult<number, string>"));
    assert!(!crate::javascript(&output.files[0]).contains("CnResult"));
    assert!(output.meta.mirror.contains("cn_rt.js"));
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
    let unit_output = crate::emit(&ir, &EmitOptions::default());
    let unit = &unit_output.files[0].text;
    assert!(unit.contains(r#"{ kind: "Ok", value: undefined }"#));
    assert!(unit.contains("CnResult<undefined, string>"));
    assert!(
        unit_output
            .meta
            .mirror
            .contains("CnResult<undefined, string>")
    );
    assert_eq!(super::ts_type_in(&ir, &canoa_ir::Type::Void, &[]), "void");
    ir.items[make] = original;
    ir.types[result] = old_type;
    ir.decls[decl].name = canoa_ir::Name::User("Result".into());
    let ordinary = crate::emit(&ir, &EmitOptions::default())
        .files
        .remove(0)
        .text;
    assert!(ordinary.contains("type Result<T, E> ="));
    assert!(!ordinary.contains("import type { CnResult }"));
}

#[test]
fn foreign_imports_follow_the_place_of_the_generated_file() {
    let name = |form, local: &str, type_only| canoa_ir::ForeignName {
        form,
        local: local.into(),
        type_only,
    };
    let import = |spec: &str, names| canoa_ir::ForeignImport {
        cfg: None,
        target: Target::Ts,
        spec: spec.into(),
        names,
        origin: canoa_ir::Origin::Source(canoa_base::Span::default()),
    };
    let named = |native: &str| canoa_ir::ForeignForm::Named(native.into());
    let imports = [
        import(
            "../lib/x.ts",
            vec![
                name(named("b"), "b", false),
                name(named("a"), "z", false),
                name(named("T"), "T", true),
            ],
        ),
        import(
            "lit",
            vec![name(canoa_ir::ForeignForm::Default, "lit", true)],
        ),
    ];
    let lines = |file| {
        super::foreign_imports(&imports, "src/app/main.cn", |to| super::relative(file, to))
            .into_iter()
            .map(|(_, line, _)| line)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        lines("src/app/main.cn"),
        [
            "import { a as z, b } from \"../lib/x.ts\";",
            "import type { T } from \"../lib/x.ts\";",
            "import type lit from \"lit\";",
        ]
    );
    assert_eq!(
        lines(".canoa/types/src/app/main.cn")[1],
        "import type { T } from \"../../../../src/lib/x.ts\";"
    );
}
