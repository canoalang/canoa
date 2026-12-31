//! IR values made by hand for the tests of the printer: no checker and no lowering run. Every node gets a span of
//! its own, so the span map and the position comments can be checked.

use std::cell::Cell;

use canoa_base::{IdVec, Span, Target};
use canoa_ir::{
    Arg, AssignOp, BinOp, Block, Call, Callee, CounterMark, Expr, ExprKind, FileIr, Func, Import,
    ImportName, Intrinsic, Isolation, Item, ItemId, ItemKind, ItemRef, LabelId, Lit, Local,
    LocalId, LocalKind, LocalRepr, LowerOptions, MainFn, Name, OpMark, Origin, OtherId, OtherItem,
    OtherKind, Param, ParamMode, Place, Proof, RangeExpr, Root, Scratch, SourceInfo, StateCell,
    StateInit, Stmt, StmtKind, Template, TemplatePart, Type, TypeClass, TypeId, UnOp, Use, Vis,
};

pub(crate) const VOID: TypeId = TypeId(0);
pub(crate) const NEVER: TypeId = TypeId(1);
pub(crate) const BOOL: TypeId = TypeId(2);
pub(crate) const INT: TypeId = TypeId(3);
pub(crate) const FLOAT: TypeId = TypeId(4);
pub(crate) const STRING: TypeId = TypeId(5);

/// The bytes of one line of the made-up source file: item `k` starts on line `4k + 3`.
const LINE: u32 = 40;

thread_local! {
    /// The next span: every node of a test gets its own, in the order of construction, after the spans of the
    /// items.
    static NEXT: Cell<u32> = const { Cell::new(100_000) };
}

/// A new span inside the source file, after all earlier ones.
pub(crate) fn at() -> Origin {
    let start = NEXT.with(|next| {
        let start = next.get();
        next.set(start + 1);
        start
    });
    Origin::Source(Span::new(start, start + 1))
}

pub(crate) const CHECKED: OpMark = OpMark {
    proof: Proof::Checked,
    zero_test: true,
    non_negative: false,
    in_index: false,
};

pub(crate) fn mark(proof: Proof, zero_test: bool, in_index: bool) -> OpMark {
    OpMark {
        proof,
        zero_test,
        non_negative: false,
        in_index,
    }
}

fn expr(kind: ExprKind, ty: TypeId) -> Expr {
    Expr {
        kind,
        ty,
        origin: at(),
    }
}

pub(crate) fn int(value: i64) -> Expr {
    expr(ExprKind::Lit(Lit::Int(value.into())), INT)
}

pub(crate) fn float(value: f64) -> Expr {
    expr(ExprKind::Lit(Lit::Float(value)), FLOAT)
}

pub(crate) fn text(value: &str) -> Expr {
    expr(ExprKind::Lit(Lit::Str(value.into())), STRING)
}

pub(crate) fn boolean(value: bool) -> Expr {
    expr(ExprKind::Lit(Lit::Bool(value)), BOOL)
}

/// The type of a binary operation of M1 from its operands.
fn binary_type(op: BinOp, lhs: TypeId, rhs: TypeId) -> TypeId {
    match op {
        BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => BOOL,
        _ if lhs == FLOAT || rhs == FLOAT => FLOAT,
        BinOp::Div if lhs == INT => FLOAT,
        _ => lhs,
    }
}

pub(crate) fn bin_marked(op: BinOp, lhs: Expr, rhs: Expr, mark: OpMark) -> Expr {
    let ty = binary_type(op, lhs.ty, rhs.ty);
    expr(
        ExprKind::Binary {
            op,
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
            mark,
            scratch: Scratch::default(),
        },
        ty,
    )
}

/// A binary operation with the marks of the plain form: `Checked`, with the test of zero.
pub(crate) fn bin(op: BinOp, lhs: Expr, rhs: Expr) -> Expr {
    bin_marked(op, lhs, rhs, CHECKED)
}

fn unary(op: UnOp, operand: Expr) -> Expr {
    let ty = operand.ty;
    expr(
        ExprKind::Unary {
            op,
            operand: Box::new(operand),
            mark: CHECKED,
            scratch: Scratch::default(),
        },
        ty,
    )
}

pub(crate) fn neg(operand: Expr) -> Expr {
    unary(UnOp::Neg, operand)
}

pub(crate) fn not(operand: Expr) -> Expr {
    unary(UnOp::Not, operand)
}

pub(crate) fn and(a: Expr, b: Expr) -> Expr {
    expr(ExprKind::And(Box::new(a), Box::new(b)), BOOL)
}

pub(crate) fn or(a: Expr, b: Expr) -> Expr {
    expr(ExprKind::Or(Box::new(a), Box::new(b)), BOOL)
}

fn call_of(callee: Callee, args: Vec<Expr>, ty: TypeId, mark: OpMark) -> Expr {
    expr(
        ExprKind::call(Call {
            callee,
            type_args: Vec::new(),
            hidden: Vec::new(),
            args: args.into_iter().map(Arg::Value).collect(),
            mark,
            fit_test: false,
            scratch: Scratch::default(),
        }),
        ty,
    )
}

pub(crate) fn call(item: ItemRef, args: Vec<Expr>, ty: TypeId) -> Expr {
    call_of(Callee::Fn(item), args, ty, CHECKED)
}

/// A call of an intrinsic; its type follows from the key and its argument.
pub(crate) fn intrinsic(key: Intrinsic, args: Vec<Expr>) -> Expr {
    let ty = match key {
        Intrinsic::ErrorFrom => panic!("opaque Error calls specify their nominal type explicitly"),
        Intrinsic::ErrorName | Intrinsic::ErrorMessage | Intrinsic::ErrorShow => STRING,
        Intrinsic::ErrorEq => BOOL,
        Intrinsic::CorePrint
        | Intrinsic::CoreAssert
        | Intrinsic::CoreTestFail
        | Intrinsic::CoreProbe
        | Intrinsic::CoreTestFailEqual
        | Intrinsic::ArrayPush => VOID,
        Intrinsic::CellNew => panic!("a cell has the type of its value"),
        Intrinsic::CoreTestQuote => STRING,
        Intrinsic::CoreTestCheck | Intrinsic::CoreProbeOn => BOOL,
        Intrinsic::CoreNativeIn => panic!("the checked value gives the result type"),
        Intrinsic::CoreTrap => NEVER,
        Intrinsic::ArrayIncludes => BOOL,
        Intrinsic::IntParse | Intrinsic::ArrayIndexOf | Intrinsic::ArrayLastIndexOf => {
            panic!("result is optional int")
        }
        Intrinsic::ArrayToSorted
        | Intrinsic::ArrayMin
        | Intrinsic::ArrayMax
        | Intrinsic::ArrayEntries
        | Intrinsic::ArrayToReversed
        | Intrinsic::ArrayFilled
        | Intrinsic::ArrayConcat
        | Intrinsic::ArraySplice
        | Intrinsic::ArraySlice
        | Intrinsic::ArrayAt
        | Intrinsic::ArrayFirst
        | Intrinsic::ArrayLast
        | Intrinsic::ArrayPop
        | Intrinsic::ArrayShift => panic!("the array element gives the result type"),
        Intrinsic::FixedConstruct | Intrinsic::FixedWrap | Intrinsic::FixedDiv => {
            panic!("the call names its fixed width")
        }
        Intrinsic::TimeNow => INT,
        Intrinsic::TimeMonotonic => FLOAT,
        Intrinsic::TimeSleep => VOID,
        Intrinsic::ProcessExit => NEVER,
        Intrinsic::HtmlEscape => STRING,
        canoa_ir::json_intrinsics!() | canoa_ir::http_intrinsics!() => {
            panic!("the call names its result type")
        }
        Intrinsic::EnvGet | Intrinsic::ProcessArgs => {
            panic!("the call names its result type")
        }
        Intrinsic::ResultOk | Intrinsic::ResultErr | Intrinsic::TaskWait | Intrinsic::TaskAll => {
            panic!("an argument gives the result type")
        }
        Intrinsic::ArraySort
        | Intrinsic::ArraySortCmp
        | Intrinsic::ArrayUnshift
        | Intrinsic::ArrayClear
        | Intrinsic::ArraySwap
        | Intrinsic::ArrayReverse
        | Intrinsic::MapSet
        | Intrinsic::MapClear
        | Intrinsic::SetAdd
        | Intrinsic::SetClear
        | Intrinsic::TextwriterWrite => VOID,
        Intrinsic::StringCount
        | Intrinsic::ArrayLength
        | Intrinsic::MapSize
        | Intrinsic::SetSize
        | Intrinsic::IntConstruct
        | Intrinsic::IntMIN
        | Intrinsic::IntMAX
        | Intrinsic::IntDiv
        | Intrinsic::MathFloor
        | Intrinsic::MathCeil
        | Intrinsic::MathTrunc
        | Intrinsic::MathRound => INT,
        Intrinsic::FloatConstruct
        | Intrinsic::FloatNaN
        | Intrinsic::FloatInfinity
        | Intrinsic::MathSqrt => FLOAT,
        Intrinsic::StringConstruct | Intrinsic::ArrayJoin | Intrinsic::TextwriterToString => STRING,
        canoa_ir::text_intrinsics!() | canoa_ir::number_intrinsics!() => {
            panic!("a text method gives its own result type")
        }
        Intrinsic::MapHas | Intrinsic::MapDelete | Intrinsic::SetHas | Intrinsic::SetDelete => BOOL,
        Intrinsic::MapConstruct
        | Intrinsic::MapConstructEntries
        | Intrinsic::MapGet
        | Intrinsic::MapKeys
        | Intrinsic::MapValues
        | Intrinsic::MapEntries
        | Intrinsic::SetConstruct
        | Intrinsic::SetConstructValues
        | Intrinsic::SetValues
        | Intrinsic::RangeNew
        | Intrinsic::RangeReversed
        | Intrinsic::RangeStep
        | Intrinsic::TextwriterConstruct => panic!("the call gives its own result type"),
    };
    call_of(Callee::Intrinsic(key), args, ty, CHECKED)
}

/// `a.div(b)` with the given test of zero.
pub(crate) fn div(a: Expr, b: Expr, zero_test: bool) -> Expr {
    call_of(
        Callee::Intrinsic(Intrinsic::IntDiv),
        vec![a, b],
        INT,
        mark(Proof::Checked, zero_test, false),
    )
}

pub(crate) enum Piece {
    T(&'static str),
    H(Expr),
}

pub(crate) fn template(pieces: Vec<Piece>) -> Expr {
    let parts = pieces
        .into_iter()
        .map(|piece| match piece {
            Piece::T(text) => TemplatePart::Text(text.into()),
            Piece::H(hole) => TemplatePart::Hole(hole),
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

/// A read of module state.
pub(crate) fn state(item: ItemRef, ty: TypeId) -> Expr {
    expr(
        ExprKind::Use {
            place: Place {
                steps: Vec::new(),
                root: Root::State(item),
            },
            how: Use::Read,
        },
        ty,
    )
}

// ----- Statements -----

fn stmt(kind: StmtKind) -> Stmt {
    Stmt {
        kind,
        origin: at(),
        split: false,
    }
}

pub(crate) fn block(stmts: Vec<Stmt>) -> Block {
    Block { stmts }
}

pub(crate) fn print(value: Expr) -> Stmt {
    run(intrinsic(Intrinsic::CorePrint, vec![value]))
}

/// An expression used as a statement.
pub(crate) fn run(value: Expr) -> Stmt {
    stmt(StmtKind::Expr(value))
}

pub(crate) fn assign_marked(root: Root, op: Option<AssignOp>, value: Expr, mark: OpMark) -> Stmt {
    stmt(StmtKind::Assign {
        place: Place {
            root,
            steps: Vec::new(),
        },
        op,
        value,
        mark,
        scratch: Scratch::default(),
    })
}

pub(crate) fn assign(root: Root, op: Option<AssignOp>, value: Expr) -> Stmt {
    assign_marked(root, op, value, CHECKED)
}

pub(crate) fn if_else(cond: Expr, then: Vec<Stmt>, els: Vec<Stmt>) -> Stmt {
    stmt(StmtKind::If {
        cond,
        then: block(then),
        els: block(els),
    })
}

pub(crate) fn while_loop(label: Option<LabelId>, cond: Expr, body: Vec<Stmt>) -> Stmt {
    stmt(StmtKind::While {
        label,
        cond,
        body: block(body),
    })
}

pub(crate) fn for_range(
    label: Option<LabelId>,
    counter: LocalId,
    (from, to, closed): (Expr, Expr, bool),
    body: Vec<Stmt>,
) -> Stmt {
    stmt(StmtKind::ForRange {
        label,
        counter,
        range: RangeExpr {
            from: Box::new(from),
            to: Box::new(to),
            closed,
        },
        body: block(body),
    })
}

pub(crate) fn ret(value: Option<Expr>) -> Stmt {
    stmt(StmtKind::Return(value))
}

pub(crate) fn brk(label: Option<LabelId>) -> Stmt {
    stmt(StmtKind::Break(label))
}

pub(crate) fn cont(label: Option<LabelId>) -> Stmt {
    stmt(StmtKind::Continue(label))
}

pub(crate) fn unreachable_point() -> Stmt {
    stmt(StmtKind::Unreachable)
}

// ----- Functions and items -----

/// The locals and labels of one item.
#[derive(Default)]
pub(crate) struct Body {
    pub(crate) locals: IdVec<LocalId, Local>,
    pub(crate) labels: IdVec<LabelId, Name>,
    params: Vec<LocalId>,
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
            origin: at(),
        })
    }

    pub(crate) fn param(&mut self, name: &str, ty: TypeId) -> LocalId {
        let id = self.add(Name::User(name.into()), ty, LocalKind::Param, false);
        self.params.push(id);
        id
    }

    /// A parameter that the body changes.
    pub(crate) fn param_changed(&mut self, name: &str, ty: TypeId) -> LocalId {
        let id = self.param(name, ty);
        self.locals[id].changed = true;
        id
    }

    pub(crate) fn val(&mut self, name: &str, ty: TypeId) -> LocalId {
        self.add(Name::User(name.into()), ty, LocalKind::Const, false)
    }

    pub(crate) fn var(&mut self, name: &str, ty: TypeId) -> LocalId {
        self.add(Name::User(name.into()), ty, LocalKind::Let, true)
    }

    pub(crate) fn temp(&mut self, n: u32, ty: TypeId) -> LocalId {
        let name = Name::Temp {
            prefix: canoa_ir::TempPrefix::T,
            n,
        };
        self.add(name, ty, LocalKind::Temp, false)
    }

    pub(crate) fn counter(&mut self, name: &str, mark: CounterMark) -> LocalId {
        let id = self.add(Name::User(name.into()), INT, LocalKind::LoopVar, false);
        self.locals[id].counter = Some(mark);
        id
    }

    pub(crate) fn label(&mut self, n: u32) -> LabelId {
        self.labels.push(Name::Label(n))
    }

    /// A read of a local.
    pub(crate) fn get(&self, id: LocalId) -> Expr {
        expr(
            ExprKind::Use {
                place: Place {
                    steps: Vec::new(),
                    root: Root::Local(id),
                },
                how: Use::Read,
            },
            self.locals[id].ty,
        )
    }

    pub(crate) fn func(self, name: &str, vis: Vis, result: TypeId, stmts: Vec<Stmt>) -> Func {
        Func {
            type_params: Vec::new(),
            name: Name::User(name.into()),
            vis,
            params: self
                .params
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
            body: block(stmts),
        }
    }
}

pub(crate) fn let_init(local: LocalId, init: Expr) -> Stmt {
    stmt(StmtKind::Let {
        local,
        init: Some(init),
    })
}

pub(crate) fn let_none(local: LocalId) -> Stmt {
    stmt(StmtKind::Let { local, init: None })
}

pub(crate) fn plain_state(name: &str, vis: Vis, ty: TypeId, is_let: bool, value: Expr) -> ItemKind {
    ItemKind::State(StateCell {
        name: Name::User(name.into()),
        vis,
        ty,
        is_let,
        init: StateInit::Constant(value),
        owner: None,
        locals: IdVec::new(),
        labels: Default::default(),
    })
}

pub(crate) fn lazy_state(
    name: &str,
    vis: Vis,
    ty: TypeId,
    is_let: bool,
    body: Body,
    stmts: Vec<Stmt>,
) -> ItemKind {
    ItemKind::State(StateCell {
        name: Name::User(name.into()),
        vis,
        ty,
        is_let,
        init: StateInit::Lazy(block(stmts)),
        owner: None,
        locals: body.locals,
        labels: Default::default(),
    })
}

pub(crate) fn main_item(main: usize, returns_int: bool) -> ItemKind {
    ItemKind::Main(MainFn {
        main: ItemId(u32::try_from(main).expect("a small item index")),
        takes_args: false,
        returns_int,
        is_async: false,
    })
}

pub(crate) fn own(index: usize) -> ItemRef {
    ItemRef::Own(ItemId(u32::try_from(index).expect("a small item index")))
}

pub(crate) fn other(index: usize) -> ItemRef {
    ItemRef::Other(OtherId(u32::try_from(index).expect("a small item index")))
}

/// The head of a function of another module, as `others` holds it.
pub(crate) fn other_fn(
    module: &str,
    name: &str,
    vis: Vis,
    params: &[(&str, TypeId)],
    result: TypeId,
) -> OtherItem {
    let mut body = Body::default();
    for &(param, ty) in params {
        body.param(param, ty);
    }
    OtherItem {
        local_name: None,
        cfg: None,
        source: "".into(),
        module: module.into(),
        kind: OtherKind::Fn(body.func(name, vis, result, Vec::new())),
    }
}

pub(crate) fn other_state(
    module: &str,
    name: &str,
    ty: TypeId,
    is_let: bool,
    constant: bool,
) -> OtherItem {
    OtherItem {
        local_name: None,
        cfg: None,
        source: "".into(),
        module: module.into(),
        kind: OtherKind::State {
            name: Name::User(name.into()),
            vis: Vis::Export,
            ty,
            is_let,
            constant,
            literal: constant,
            owner: None,
        },
    }
}

/// A legalized module of the given items. Item `k` stands on line `4k + 3` of `src/<module>.cn`.
pub(crate) fn module(path: &str, items: Vec<ItemKind>) -> FileIr {
    module_with(path, Vec::new(), items)
}

/// A module that uses the items `others` of other modules; it imports all of them.
pub(crate) fn module_with(path: &str, others: Vec<OtherItem>, items: Vec<ItemKind>) -> FileIr {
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
    let mut imports: Vec<Import> = Vec::new();
    let mut table = IdVec::new();
    for item in others {
        let module = item.module.clone();
        let id: OtherId = table.push(item);
        match imports.last_mut() {
            Some(import) if import.module == module => import.names.push(ImportName::Item(id)),
            _ => imports.push(Import {
                source: format!("{module}.cn").into(),
                module,
                names: vec![ImportName::Item(id)],
            }),
        }
    }
    let items = items
        .into_iter()
        .enumerate()
        .map(|(k, kind)| {
            let start = LINE * (4 * u32::try_from(k).expect("a small item index") + 2);
            Item {
                attrs: Vec::new(),
                cfg: None,
                kind,
                origin: Origin::Source(Span::new(start, start + 1)),
            }
        })
        .collect();
    FileIr {
        foreign_imports: Vec::new(),
        raw: Vec::new(),
        spawns: false,
        tests: Vec::new(),
        module: path.into(),
        source: SourceInfo {
            file: format!("src/{path}.cn").into(),
            line_starts: (0..400).map(|line| line * LINE).collect(),
        },
        options: LowerOptions {
            ownership: false,
            conservative_facts: false,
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
        others: table,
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
        legal_for: Some(Target::Kotlin),
    }
}
