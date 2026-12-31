use crate::*;
use canoa_base::{IdVec, Span};
use expect_test::expect;

const ORIGIN: Origin = Origin::Source(Span { start: 0, end: 1 });
const INT: TypeId = TypeId(0);
const BOOL: TypeId = TypeId(1);
const VOID: TypeId = TypeId(2);
fn expr(kind: ExprKind, ty: TypeId) -> Expr {
    Expr {
        kind,
        ty,
        origin: ORIGIN,
    }
}
fn lit(n: i64) -> Expr {
    expr(ExprKind::Lit(Lit::Int(n.into())), INT)
}
fn stmt(kind: StmtKind) -> Stmt {
    Stmt {
        kind,
        split: false,
        origin: ORIGIN,
    }
}
pub(crate) fn sample() -> FileIr {
    let mut types = IdVec::new();
    types.push(Type::Int);
    types.push(Type::Bool);
    types.push(Type::Void);
    let mut classes = IdVec::new();
    for _ in 0..3 {
        classes.push(TypeClass::Plain);
    }
    let mut locals = IdVec::new();
    let n = locals.push(Local {
        name: Name::User("n".into()),
        ty: INT,
        kind: LocalKind::Const,
        repr: LocalRepr::Plain,
        changed: false,
        unused: false,
        counter: None,
        origin: ORIGIN,
    });
    let use_n = expr(
        ExprKind::Use {
            place: Place {
                steps: Vec::new(),
                root: Root::Local(n),
            },
            how: Use::Read,
        },
        INT,
    );
    FileIr {
        module: "main".into(),
        source: SourceInfo {
            file: "src/main.cn".into(),
            line_starts: vec![0],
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
        others: IdVec::new(),
        imports: Vec::new(),
        reexports: Vec::new(),
        spawns: false,
        tests: Vec::new(),
        items: vec![
            Item {
                attrs: Vec::new(),
                cfg: None,
                origin: ORIGIN,
                kind: ItemKind::Fn(Func {
                    type_params: Vec::new(),
                    name: Name::User("main".into()),
                    vis: Vis::Export,
                    params: Vec::new(),
                    result: INT,
                    is_async: false,
                    isolation: Isolation::Nonisolated,
                    kotlin_inline: false,
                    recursive: false,
                    entry: Default::default(),
                    native: None,
                    owner: None,
                    method: false,
                    locals,
                    labels: IdVec::new(),
                    body: Block {
                        stmts: vec![
                            stmt(StmtKind::Let {
                                local: n,
                                init: Some(lit(7)),
                            }),
                            stmt(StmtKind::Return(Some(use_n))),
                        ],
                    },
                }),
            },
            Item {
                attrs: Vec::new(),
                cfg: None,
                origin: ORIGIN,
                kind: ItemKind::Main(MainFn {
                    main: ItemId(0),
                    takes_args: false,
                    returns_int: true,
                    is_async: false,
                }),
            },
        ],
        copies: Vec::new(),
        copy_fns: Vec::new(),
        proved_by_facts: Default::default(),
        counted_results: Default::default(),
        place_changes: Default::default(),
        unchanged: Default::default(),
        warnings: Vec::new(),
        foreign_imports: Vec::new(),
        raw: Vec::new(),
        legal_for: None,
    }
}
#[test]
#[should_panic(expected = "V2")]
fn a_nested_optional_fails_validation() {
    let mut ir = sample();
    let optional = ir.types.push(Type::Optional(INT));
    ir.classes.push(TypeClass::Plain);
    ir.types.push(Type::Optional(optional));
    ir.classes.push(TypeClass::Plain);
    validate(&ir);
}

#[test]
#[should_panic(expected = "V1")]
fn an_optional_with_an_invalid_inner_id_fails_validation() {
    let mut ir = sample();
    ir.types.push(Type::Optional(TypeId(999)));
    ir.classes.push(TypeClass::Plain);
    validate(&ir);
}

#[test]
#[should_panic(expected = "V3")]
fn an_unwrap_requires_an_optional_operand() {
    let mut ir = sample();
    function(&mut ir).body.stmts.insert(
        0,
        stmt(StmtKind::Drop(expr(
            ExprKind::Unwrap {
                operand: Box::new(lit(1)),
                proved: false,
            },
            INT,
        ))),
    );
    validate(&ir);
}

fn function(ir: &mut FileIr) -> &mut Func {
    let ItemKind::Fn(f) = &mut ir.items[0].kind else {
        unreachable!()
    };
    f
}

#[test]
fn dump_uses_the_documented_layout() {
    let ir = sample();
    validate(&ir);
    expect![[r#"
        export fn main(): int {
          const n: int = 7
          return n
        }

        main cn_main -> main #int
    "#]]
    .assert_eq(&dump(&ir));
}
#[test]
fn dump_preserves_precedence_and_negative_zero() {
    let mut ir = sample();
    let float = ir.types.push(Type::Float);
    ir.classes.push(TypeClass::Plain);
    let checked = OpMark {
        proof: Proof::Checked,
        zero_test: false,
        non_negative: false,
        in_index: false,
    };
    let a = expr(
        ExprKind::Binary {
            op: BinOp::Add,
            lhs: Box::new(lit(1)),
            rhs: Box::new(lit(2)),
            mark: checked,
            scratch: Scratch::default(),
        },
        INT,
    );
    let e = expr(
        ExprKind::Binary {
            op: BinOp::Mul,
            lhs: Box::new(a),
            rhs: Box::new(lit(3)),
            mark: checked,
            scratch: Scratch::default(),
        },
        INT,
    );
    let f = function(&mut ir);
    f.body.stmts.insert(0, stmt(StmtKind::Drop(e)));
    f.body.stmts.insert(
        1,
        stmt(StmtKind::Drop(expr(ExprKind::Lit(Lit::Float(-0.0)), float))),
    );
    let text = dump(&ir);
    assert!(text.contains("_ = (1 + 2) * 3"));
    assert!(text.contains("_ = -0.0"));
    validate(&ir);
}
#[test]
#[should_panic(expected = "V2")]
fn validator_rejects_duplicate_types() {
    let mut ir = sample();
    ir.types.push(Type::Int);
    ir.classes.push(TypeClass::Plain);
    validate(&ir);
}
#[test]
#[should_panic(expected = "V3")]
fn validator_rejects_mismatched_initializer() {
    let mut ir = sample();
    let StmtKind::Let { init: Some(e), .. } = &mut function(&mut ir).body.stmts[0].kind else {
        unreachable!()
    };
    *e = expr(ExprKind::Lit(Lit::Bool(true)), BOOL);
    validate(&ir);
}
#[test]
#[should_panic(expected = "V4")]
fn validator_rejects_read_before_declaration() {
    let mut ir = sample();
    function(&mut ir).body.stmts.swap(0, 1);
    validate(&ir);
}

#[test]
fn validator_accepts_removed_local_table_entries_only_after_legalization() {
    let mut ir = sample();
    let f = function(&mut ir);
    let mut removed = f.locals[LocalId(0)].clone();
    removed.changed = true;
    removed.unused = false;
    f.locals.push(removed);
    assert!(std::panic::catch_unwind(|| validate(&ir)).is_err());
    ir.legal_for = Some(canoa_base::Target::Rust);
    validate(&ir);
    function(&mut ir).locals[LocalId(1)].kind = LocalKind::Param;
    assert!(std::panic::catch_unwind(|| validate(&ir)).is_err());
}
#[test]
#[should_panic(expected = "V6")]
fn validator_rejects_break_outside_loop() {
    let mut ir = sample();
    function(&mut ir)
        .body
        .stmts
        .push(stmt(StmtKind::Break(None)));
    validate(&ir);
}
#[test]
#[should_panic(expected = "V8")]
fn validator_rejects_scratch_before_legalization() {
    let mut ir = sample();
    let StmtKind::Let { init: Some(e), .. } = &mut function(&mut ir).body.stmts[0].kind else {
        unreachable!()
    };
    *e = expr(
        ExprKind::call(Call {
            callee: Callee::Intrinsic(Intrinsic::CorePrint),
            type_args: Vec::new(),
            hidden: Vec::new(),
            args: vec![Arg::Value(lit(1))],
            mark: OpMark {
                proof: Proof::Checked,
                zero_test: false,
                non_negative: false,
                in_index: false,
            },
            fit_test: false,
            scratch: Scratch {
                t: LocalId(0).into(),
                ..Scratch::default()
            },
        }),
        VOID,
    );
    validate(&ir);
}
#[test]
fn validator_requires_initialization_in_every_completing_branch() {
    let mut ir = sample();
    let f = function(&mut ir);
    let original = f.body.stmts[0].clone();
    let StmtKind::Let { local, .. } = original.kind else {
        unreachable!()
    };
    f.body.stmts[0] = stmt(StmtKind::Let { local, init: None });
    let assign = stmt(StmtKind::Assign {
        place: Place {
            steps: Vec::new(),
            root: Root::Local(local),
        },
        op: None,
        value: lit(1),
        mark: OpMark {
            proof: Proof::Checked,
            zero_test: false,
            non_negative: false,
            in_index: false,
        },
        scratch: Scratch::default(),
    });
    f.body.stmts.insert(
        1,
        stmt(StmtKind::If {
            cond: expr(ExprKind::Lit(Lit::Bool(true)), BOOL),
            then: Block {
                stmts: vec![assign.clone()],
            },
            els: Block {
                stmts: vec![assign],
            },
        }),
    );
    validate(&ir);
    let StmtKind::If { els, .. } = &mut function(&mut ir).body.stmts[1].kind else {
        unreachable!()
    };
    els.stmts.clear();
    assert!(std::panic::catch_unwind(|| validate(&ir)).is_err());
}

fn coalescing_exit() -> FileIr {
    let mut ir = sample();
    let optional = ir.types.push(Type::Optional(INT));
    ir.classes.push(TypeClass::Plain);
    let never = ir.types.push(Type::Never);
    ir.classes.push(TypeClass::Plain);
    let f = function(&mut ir);
    let local = LocalId(0);
    f.locals[local].ty = optional;
    f.body.stmts = vec![
        stmt(StmtKind::Let {
            local,
            init: Some(expr(ExprKind::Lit(Lit::Null), optional)),
        }),
        stmt(StmtKind::Return(Some(expr(
            ExprKind::Coalesce(
                Box::new(expr(
                    ExprKind::Use {
                        place: Place {
                            root: Root::Local(local),
                            steps: Vec::new(),
                        },
                        how: Use::Read,
                    },
                    optional,
                )),
                Box::new(expr(
                    ExprKind::Exit(Exit::Return(Some(Box::new(lit(1))))),
                    never,
                )),
            ),
            INT,
        )))),
    ];
    ir
}

#[test]
fn coalescing_return_exits_validate_on_native_expression_targets() {
    let mut ir = coalescing_exit();
    validate(&ir);
    for target in [canoa_base::Target::Rust, canoa_base::Target::Kotlin] {
        ir.legal_for = Some(target);
        validate(&ir);
    }
}

#[test]
#[should_panic(expected = "V6")]
fn an_exit_cannot_be_a_statement_expression() {
    let mut ir = coalescing_exit();
    let StmtKind::Return(Some(value)) = &function(&mut ir).body.stmts[1].kind else {
        unreachable!()
    };
    let ExprKind::Coalesce(_, exit) = &value.kind else {
        unreachable!()
    };
    let exit = *exit.clone();
    function(&mut ir).body.stmts[1] = stmt(StmtKind::Expr(exit));
    validate(&ir);
}

#[test]
#[should_panic(expected = "V6")]
fn an_exit_cannot_be_nested_in_an_exit_payload() {
    let mut ir = coalescing_exit();
    let StmtKind::Return(Some(value)) = &mut function(&mut ir).body.stmts[1].kind else {
        unreachable!()
    };
    let ExprKind::Coalesce(_, exit) = &mut value.kind else {
        unreachable!()
    };
    let nested = exit.clone();
    exit.kind = ExprKind::Exit(Exit::Return(Some(nested)));
    validate(&ir);
}

#[test]
#[should_panic(expected = "V6")]
fn a_coalescing_break_requires_an_enclosing_loop() {
    let mut ir = coalescing_exit();
    let StmtKind::Return(Some(value)) = &mut function(&mut ir).body.stmts[1].kind else {
        unreachable!()
    };
    let ExprKind::Coalesce(_, exit) = &mut value.kind else {
        unreachable!()
    };
    exit.kind = ExprKind::Exit(Exit::Break(None));
    validate(&ir);
}

#[test]
#[should_panic(expected = "V9")]
fn swift_legalization_must_remove_expression_exits() {
    let mut ir = coalescing_exit();
    ir.legal_for = Some(canoa_base::Target::Swift);
    validate(&ir);
}

fn native_condition(target: canoa_base::Target) {
    let mut ir = sample();
    function(&mut ir).body.stmts.insert(
        0,
        stmt(StmtKind::NativeIf {
            cond: canoa_base::CfgExpr::Name(canoa_base::CfgName::Debug),
            then: Block::default(),
            els: Block::default(),
        }),
    );
    assert!(dump(&ir).contains("native_if debug {"));
    validate(&ir);
    ir.legal_for = Some(target);
    validate(&ir);
}
#[test]
#[should_panic(expected = "V10")]
fn only_swift_and_rust_keep_an_item_under_a_native_condition() {
    let mut ir = sample();
    ir.items[0].cfg = Some(canoa_base::CfgExpr::Name(canoa_base::CfgName::Debug));
    assert!(dump(&ir).contains("native_if debug\n"));
    ir.legal_for = Some(canoa_base::Target::Rust);
    validate(&ir);
    ir.legal_for = Some(canoa_base::Target::Ts);
    validate(&ir);
}
#[test]
#[should_panic(expected = "V10")]
fn only_swift_and_rust_keep_a_native_condition() {
    native_condition(canoa_base::Target::Kotlin);
}

pub(super) fn optional_proof_ir() -> (FileIr, TypeId) {
    let mut ir = sample();
    let optional = ir.types.push(Type::Optional(INT));
    ir.classes.push(TypeClass::Plain);
    let f = function(&mut ir);
    f.locals[LocalId(0)].ty = optional;
    f.locals[LocalId(0)].kind = LocalKind::Let;
    f.body.stmts = vec![stmt(StmtKind::Let {
        local: LocalId(0),
        init: Some(expr(ExprKind::Lit(Lit::Null), optional)),
    })];
    (ir, optional)
}
fn optional_read(optional: TypeId) -> Expr {
    expr(
        ExprKind::Use {
            place: Place {
                root: Root::Local(LocalId(0)),
                steps: Vec::new(),
            },
            how: Use::Read,
        },
        optional,
    )
}
fn presence_test(optional: TypeId, ne: bool) -> Expr {
    expr(
        ExprKind::Binary {
            op: if ne { BinOp::Ne } else { BinOp::Eq },
            lhs: Box::new(optional_read(optional)),
            rhs: Box::new(expr(ExprKind::Lit(Lit::Null), optional)),
            mark: OpMark {
                proof: Proof::NoCheck,
                zero_test: false,
                non_negative: false,
                in_index: false,
            },
            scratch: Scratch::default(),
        },
        BOOL,
    )
}
fn proved_read(optional: TypeId, step: bool) -> Expr {
    if step {
        expr(
            ExprKind::Use {
                place: Place {
                    root: Root::Local(LocalId(0)),
                    steps: vec![Step::Unwrap { proved: true }],
                },
                how: Use::Read,
            },
            INT,
        )
    } else {
        expr(
            ExprKind::Unwrap {
                operand: Box::new(optional_read(optional)),
                proved: true,
            },
            INT,
        )
    }
}
fn assign_optional(value: Expr) -> Stmt {
    stmt(StmtKind::Assign {
        place: Place {
            root: Root::Local(LocalId(0)),
            steps: Vec::new(),
        },
        op: None,
        value,
        mark: OpMark {
            proof: Proof::NoCheck,
            zero_test: false,
            non_negative: false,
            in_index: false,
        },
        scratch: Scratch::default(),
    })
}

#[test]
fn v5_accepts_test_assignment_and_scope_proofs() {
    for step in [true, false] {
        let (mut ir, optional) = optional_proof_ir();
        function(&mut ir).body.stmts.extend([
            stmt(StmtKind::Scope(Block {
                stmts: vec![stmt(StmtKind::If {
                    cond: presence_test(optional, false),
                    then: Block {
                        stmts: vec![stmt(StmtKind::Return(Some(lit(0))))],
                    },
                    els: Block::default(),
                })],
            })),
            stmt(StmtKind::Return(Some(proved_read(optional, step)))),
        ]);
        validate(&ir);
        let (mut ir, optional) = optional_proof_ir();
        function(&mut ir).body.stmts.extend([
            assign_optional(lit(1)),
            stmt(StmtKind::Return(Some(proved_read(optional, step)))),
        ]);
        validate(&ir);
    }
}

#[test]
#[should_panic(expected = "V5")]
fn v5_rejects_a_proved_read_without_a_proof() {
    let (mut ir, optional) = optional_proof_ir();
    function(&mut ir)
        .body
        .stmts
        .push(stmt(StmtKind::Return(Some(proved_read(optional, true)))));
    validate(&ir);
}

#[test]
#[should_panic(expected = "V5")]
fn v5_rejects_the_null_branch_as_a_presence_proof() {
    let (mut ir, optional) = optional_proof_ir();
    function(&mut ir).body.stmts.push(stmt(StmtKind::If {
        cond: presence_test(optional, false),
        then: Block {
            stmts: vec![stmt(StmtKind::Return(Some(proved_read(optional, false))))],
        },
        els: Block {
            stmts: vec![stmt(StmtKind::Return(Some(lit(0))))],
        },
    }));
    validate(&ir);
}

#[test]
#[should_panic(expected = "V5")]
fn v5_rejects_a_proof_after_nullable_reassignment() {
    let (mut ir, optional) = optional_proof_ir();
    function(&mut ir).body.stmts.extend([
        assign_optional(lit(1)),
        assign_optional(expr(ExprKind::Lit(Lit::Null), optional)),
        stmt(StmtKind::Return(Some(proved_read(optional, true)))),
    ]);
    validate(&ir);
}

#[test]
fn v5_preserves_a_proof_from_a_surviving_loop_break() {
    let (mut ir, optional) = optional_proof_ir();
    function(&mut ir).body.stmts.extend([
        stmt(StmtKind::While {
            label: None,
            cond: expr(ExprKind::Lit(Lit::Bool(true)), BOOL),
            body: Block {
                stmts: vec![
                    stmt(StmtKind::If {
                        cond: presence_test(optional, false),
                        then: Block {
                            stmts: vec![stmt(StmtKind::Return(Some(lit(0))))],
                        },
                        els: Block::default(),
                    }),
                    stmt(StmtKind::Break(None)),
                ],
            },
        }),
        stmt(StmtKind::Return(Some(proved_read(optional, true)))),
    ]);
    validate(&ir);
}

#[test]
fn v5_uses_backedges_and_does_not_treat_a_return_as_a_backedge() {
    for (nullable, returns) in [(false, false), (true, true)] {
        let (mut ir, optional) = optional_proof_ir();
        let mut body = vec![
            stmt(StmtKind::Drop(proved_read(optional, true))),
            assign_optional(if nullable {
                expr(ExprKind::Lit(Lit::Null), optional)
            } else {
                lit(2)
            }),
        ];
        if returns {
            body.push(stmt(StmtKind::Return(Some(lit(0)))));
        }
        function(&mut ir).body.stmts.extend([
            assign_optional(lit(1)),
            stmt(StmtKind::While {
                label: None,
                cond: expr(ExprKind::Lit(Lit::Bool(false)), BOOL),
                body: Block { stmts: body },
            }),
            stmt(StmtKind::Return(Some(proved_read(optional, false)))),
        ]);
        validate(&ir);
    }
}

#[test]
#[should_panic(expected = "V5")]
fn v5_rejects_a_first_iteration_only_proof() {
    let (mut ir, optional) = optional_proof_ir();
    function(&mut ir).body.stmts.extend([
        assign_optional(lit(1)),
        stmt(StmtKind::While {
            label: None,
            cond: expr(ExprKind::Lit(Lit::Bool(false)), BOOL),
            body: Block {
                stmts: vec![
                    stmt(StmtKind::Drop(proved_read(optional, true))),
                    assign_optional(expr(ExprKind::Lit(Lit::Null), optional)),
                ],
            },
        }),
        stmt(StmtKind::Return(Some(lit(0)))),
    ]);
    validate(&ir);
}

#[test]
#[should_panic(expected = "V5")]
fn v5_continue_contributes_to_a_loop_proof() {
    let (mut ir, optional) = optional_proof_ir();
    function(&mut ir).body.stmts.extend([
        assign_optional(lit(1)),
        stmt(StmtKind::While {
            label: None,
            cond: expr(ExprKind::Lit(Lit::Bool(false)), BOOL),
            body: Block {
                stmts: vec![
                    stmt(StmtKind::Drop(proved_read(optional, true))),
                    assign_optional(expr(ExprKind::Lit(Lit::Null), optional)),
                    stmt(StmtKind::Continue(None)),
                ],
            },
        }),
        stmt(StmtKind::Return(Some(lit(0)))),
    ]);
    validate(&ir);
}

#[test]
fn v5_calls_invalidate_shared_state_but_keep_read_only_roots() {
    for is_let in [false, true] {
        let (mut ir, optional) = optional_proof_ir();
        let state = ItemRef::Own(ItemId(ir.items.len() as u32));
        ir.items.push(Item {
            attrs: Vec::new(),
            cfg: None,
            origin: ORIGIN,
            kind: ItemKind::State(StateCell {
                name: Name::User("current".into()),
                vis: Vis::Private,
                ty: optional,
                is_let,
                init: StateInit::Constant(expr(ExprKind::Lit(Lit::Null), optional)),
                owner: None,
                locals: IdVec::new(),
                labels: Default::default(),
            }),
        });
        let read = expr(
            ExprKind::Use {
                place: Place {
                    root: Root::State(state),
                    steps: Vec::new(),
                },
                how: Use::Read,
            },
            optional,
        );
        let mut test = presence_test(optional, true);
        let ExprKind::Binary { lhs, .. } = &mut test.kind else {
            unreachable!()
        };
        **lhs = read;
        let mut value = proved_read(optional, true);
        let ExprKind::Use { place, .. } = &mut value.kind else {
            unreachable!()
        };
        place.root = Root::State(state);
        function(&mut ir).body.stmts = vec![stmt(StmtKind::If {
            cond: test,
            then: Block {
                stmts: vec![
                    stmt(StmtKind::Expr(expr(
                        ExprKind::call(Call {
                            callee: Callee::Intrinsic(Intrinsic::CorePrint),
                            type_args: Vec::new(),
                            hidden: Vec::new(),
                            args: vec![Arg::Value(lit(1))],
                            mark: OpMark {
                                proof: Proof::NoCheck,
                                zero_test: false,
                                non_negative: false,
                                in_index: false,
                            },
                            fit_test: false,
                            scratch: Scratch::default(),
                        }),
                        VOID,
                    ))),
                    stmt(StmtKind::Return(Some(value))),
                ],
            },
            els: Block {
                stmts: vec![stmt(StmtKind::Return(Some(lit(0))))],
            },
        })];
        function(&mut ir).locals = IdVec::new();
        assert_eq!(std::panic::catch_unwind(|| validate(&ir)).is_err(), is_let);
    }
}

fn tuple_sample() -> FileIr {
    let mut ir = sample();
    let tuple = ir.types.push(Type::Tuple(vec![INT, INT]));
    ir.classes.push(TypeClass::Plain);
    let ItemKind::Fn(func) = &mut ir.items[0].kind else {
        unreachable!()
    };
    func.locals[LocalId(0)].ty = tuple;
    let StmtKind::Let { init, .. } = &mut func.body.stmts[0].kind else {
        unreachable!()
    };
    *init = Some(expr(ExprKind::Tuple(vec![lit(7), lit(8)]), tuple));
    let StmtKind::Return(Some(value)) = &mut func.body.stmts[1].kind else {
        unreachable!()
    };
    let ExprKind::Use { place, .. } = &mut value.kind else {
        unreachable!()
    };
    place.steps.push(Step::Elem(0));
    ir
}

#[test]
fn tuple_literal_and_constant_projection_validate() {
    validate(&tuple_sample());
}

#[test]
#[should_panic(expected = "V3")]
fn tuple_literal_count_must_match_its_type() {
    let mut ir = tuple_sample();
    let ItemKind::Fn(func) = &mut ir.items[0].kind else {
        unreachable!()
    };
    let StmtKind::Let {
        init: Some(value), ..
    } = &mut func.body.stmts[0].kind
    else {
        unreachable!()
    };
    let ExprKind::Tuple(parts) = &mut value.kind else {
        unreachable!()
    };
    parts.pop();
    validate(&ir);
}

#[test]
#[should_panic(expected = "V3")]
fn tuple_projection_must_be_in_range() {
    let mut ir = tuple_sample();
    let ItemKind::Fn(func) = &mut ir.items[0].kind else {
        unreachable!()
    };
    let StmtKind::Return(Some(value)) = &mut func.body.stmts[1].kind else {
        unreachable!()
    };
    let ExprKind::Use { place, .. } = &mut value.kind else {
        unreachable!()
    };
    place.steps[0] = Step::Elem(2);
    validate(&ir);
}

#[test]
#[should_panic(expected = "V2")]
fn tuple_class_must_follow_its_parts() {
    let mut ir = tuple_sample();
    ir.classes[TypeId(3)] = TypeClass::Owned;
    validate(&ir);
}

#[test]
#[should_panic(expected = "V3")]
fn tuple_component_must_match_its_type() {
    let mut ir = tuple_sample();
    let ItemKind::Fn(func) = &mut ir.items[0].kind else {
        unreachable!()
    };
    let StmtKind::Let {
        init: Some(value), ..
    } = &mut func.body.stmts[0].kind
    else {
        unreachable!()
    };
    let ExprKind::Tuple(parts) = &mut value.kind else {
        unreachable!()
    };
    parts[0] = expr(ExprKind::Lit(Lit::Bool(true)), BOOL);
    validate(&ir);
}

fn tuple_presence_ir() -> (FileIr, TypeId) {
    let mut ir = sample();
    let optional = ir.types.push(Type::Optional(INT));
    ir.classes.push(TypeClass::Plain);
    let tuple = ir.types.push(Type::Tuple(vec![optional, INT]));
    ir.classes.push(TypeClass::Plain);
    let func = function(&mut ir);
    func.locals[LocalId(0)].ty = tuple;
    let StmtKind::Let { init, .. } = &mut func.body.stmts[0].kind else {
        unreachable!()
    };
    *init = Some(expr(ExprKind::Tuple(vec![lit(7), lit(8)]), tuple));
    let StmtKind::Return(Some(value)) = &mut func.body.stmts[1].kind else {
        unreachable!()
    };
    let ExprKind::Use { place, .. } = &mut value.kind else {
        unreachable!()
    };
    place
        .steps
        .extend([Step::Elem(0), Step::Unwrap { proved: true }]);
    (ir, tuple)
}

#[test]
fn v5_tuple_presence_survives_copy_and_source_replacement() {
    let (mut ir, tuple) = tuple_presence_ir();
    let func = function(&mut ir);
    let mut local = func.locals[LocalId(0)].clone();
    local.name = Name::User("saved".into());
    let saved = func.locals.push(local);
    func.body.stmts.insert(
        1,
        stmt(StmtKind::Let {
            local: saved,
            init: Some(expr(
                ExprKind::Use {
                    place: Place {
                        root: Root::Local(LocalId(0)),
                        steps: Vec::new(),
                    },
                    how: Use::Store(StoreMark::Plain),
                },
                tuple,
            )),
        }),
    );
    let optional = match &ir.types[tuple] {
        Type::Tuple(parts) => parts[0],
        _ => unreachable!(),
    };
    let func = function(&mut ir);
    func.body.stmts.insert(
        2,
        stmt(StmtKind::Assign {
            place: Place {
                root: Root::Local(LocalId(0)),
                steps: Vec::new(),
            },
            op: None,
            value: expr(
                ExprKind::Tuple(vec![expr(ExprKind::Lit(Lit::Null), optional), lit(0)]),
                tuple,
            ),
            mark: OpMark {
                proof: Proof::NoCheck,
                zero_test: false,
                non_negative: false,
                in_index: false,
            },
            scratch: Scratch::default(),
        }),
    );
    let StmtKind::Return(Some(value)) = &mut func.body.stmts[3].kind else {
        unreachable!()
    };
    let ExprKind::Use { place, .. } = &mut value.kind else {
        unreachable!()
    };
    place.root = Root::Local(saved);
    validate(&ir);
}

#[test]
#[should_panic(expected = "V5")]
fn v5_tuple_replacement_invalidates_element_presence() {
    let (mut ir, tuple) = tuple_presence_ir();
    let optional = match &ir.types[tuple] {
        Type::Tuple(parts) => parts[0],
        _ => unreachable!(),
    };
    function(&mut ir).body.stmts.insert(
        1,
        stmt(StmtKind::Assign {
            place: Place {
                root: Root::Local(LocalId(0)),
                steps: Vec::new(),
            },
            op: None,
            value: expr(
                ExprKind::Tuple(vec![expr(ExprKind::Lit(Lit::Null), optional), lit(0)]),
                tuple,
            ),
            mark: OpMark {
                proof: Proof::NoCheck,
                zero_test: false,
                non_negative: false,
                in_index: false,
            },
            scratch: Scratch::default(),
        }),
    );
    validate(&ir);
}

fn array_sample() -> FileIr {
    let mut ir = sample();
    let array = ir.types.push(Type::Array(INT));
    ir.classes.push(TypeClass::Owned);
    let func = function(&mut ir);
    func.locals[LocalId(0)].ty = array;
    let StmtKind::Let { init, .. } = &mut func.body.stmts[0].kind else {
        unreachable!()
    };
    *init = Some(expr(
        ExprKind::Array(vec![ArrayPart::Elem(lit(7)), ArrayPart::Elem(lit(8))]),
        array,
    ));
    let StmtKind::Return(Some(value)) = &mut func.body.stmts[1].kind else {
        unreachable!()
    };
    let ExprKind::Use { place, .. } = &mut value.kind else {
        unreachable!()
    };
    place.steps.push(Step::Index {
        index: Box::new(lit(0)),
        check: IndexCheck {
            passed: false,
            elem_may_be_null: false,
        },
    });
    ir
}

#[test]
fn array_literal_and_checked_projection_validate() {
    validate(&array_sample());
}

#[test]
#[should_panic(expected = "V3")]
fn array_index_requires_int() {
    let mut ir = array_sample();
    let StmtKind::Return(Some(value)) = &mut function(&mut ir).body.stmts[1].kind else {
        unreachable!()
    };
    let ExprKind::Use { place, .. } = &mut value.kind else {
        unreachable!()
    };
    let Step::Index { index, .. } = &mut place.steps[0] else {
        unreachable!()
    };
    **index = expr(ExprKind::Lit(Lit::Bool(true)), BOOL);
    validate(&ir);
}

#[test]
#[should_panic(expected = "V3")]
fn array_index_nullability_check_matches_element_type() {
    let mut ir = array_sample();
    let StmtKind::Return(Some(value)) = &mut function(&mut ir).body.stmts[1].kind else {
        unreachable!()
    };
    let ExprKind::Use { place, .. } = &mut value.kind else {
        unreachable!()
    };
    let Step::Index { check, .. } = &mut place.steps[0] else {
        unreachable!()
    };
    check.elem_may_be_null = true;
    validate(&ir);
}

#[test]
#[should_panic(expected = "V3")]
fn array_literal_elements_match_the_array_type() {
    let mut ir = array_sample();
    let StmtKind::Let {
        init: Some(value), ..
    } = &mut function(&mut ir).body.stmts[0].kind
    else {
        unreachable!()
    };
    let ExprKind::Array(parts) = &mut value.kind else {
        unreachable!()
    };
    parts[0] = ArrayPart::Elem(expr(ExprKind::Lit(Lit::Bool(true)), BOOL));
    validate(&ir);
}

#[test]
#[should_panic(expected = "V2")]
fn arrays_are_owned_even_with_plain_elements() {
    let mut ir = array_sample();
    ir.classes[TypeId(3)] = TypeClass::Plain;
    validate(&ir);
}

#[test]
#[should_panic(expected = "V5")]
fn indexed_elements_cannot_supply_a_stable_presence_proof() {
    let mut ir = array_sample();
    let optional = ir.types.push(Type::Optional(INT));
    ir.classes.push(TypeClass::Plain);
    ir.types[TypeId(3)] = Type::Array(optional);
    let func = function(&mut ir);
    let StmtKind::Return(Some(value)) = &mut func.body.stmts[1].kind else {
        unreachable!()
    };
    let ExprKind::Use { place, .. } = &mut value.kind else {
        unreachable!()
    };
    let Step::Index { check, .. } = &mut place.steps[0] else {
        unreachable!()
    };
    check.elem_may_be_null = true;
    place.steps.push(Step::Unwrap { proved: true });
    validate(&ir);
}

fn array_push_sample() -> FileIr {
    let mut ir = array_sample();
    let func = function(&mut ir);
    func.locals[LocalId(0)].kind = LocalKind::Let;
    func.locals[LocalId(0)].changed = true;
    func.body.stmts.insert(
        1,
        stmt(StmtKind::Expr(expr(
            ExprKind::call(Call {
                callee: Callee::Intrinsic(Intrinsic::ArrayPush),
                type_args: Vec::new(),
                hidden: Vec::new(),
                args: vec![
                    Arg::Mut(
                        Place {
                            root: Root::Local(LocalId(0)),
                            steps: Vec::new(),
                        },
                        MutPass::InPlace,
                    ),
                    Arg::Value(expr(
                        ExprKind::Array(vec![ArrayPart::Elem(lit(9))]),
                        TypeId(3),
                    )),
                ],
                mark: OpMark {
                    proof: Proof::NoCheck,
                    zero_test: false,
                    non_negative: false,
                    in_index: false,
                },
                fit_test: false,
                scratch: Scratch::default(),
            }),
            VOID,
        ))),
    );
    ir
}

#[test]
fn array_push_has_a_mutable_receiver_and_a_rest_array() {
    validate(&array_push_sample());
}

#[test]
#[should_panic(expected = "V3")]
fn array_push_rejects_a_scalar_in_place_of_its_rest_array() {
    let mut ir = array_push_sample();
    let StmtKind::Expr(value) = &mut function(&mut ir).body.stmts[1].kind else {
        unreachable!()
    };
    let ExprKind::Call(call) = &mut value.kind else {
        unreachable!()
    };
    call.args[1] = Arg::Value(lit(9));
    validate(&ir);
}

#[test]
#[should_panic(expected = "V3")]
fn array_push_requires_a_mutable_receiver_argument() {
    let mut ir = array_push_sample();
    let StmtKind::Expr(value) = &mut function(&mut ir).body.stmts[1].kind else {
        unreachable!()
    };
    let ExprKind::Call(call) = &mut value.kind else {
        unreachable!()
    };
    call.args[0] = Arg::Value(expr(
        ExprKind::Use {
            place: Place {
                root: Root::Local(LocalId(0)),
                steps: Vec::new(),
            },
            how: Use::Read,
        },
        TypeId(3),
    ));
    validate(&ir);
}

mod patterns {
    use super::*;

    fn binding(locals: &mut IdVec<LocalId, Local>, name: &str, ty: TypeId) -> Pattern {
        let local = locals.push(Local {
            name: Name::User(name.into()),
            ty,
            kind: LocalKind::PatternBind,
            repr: LocalRepr::Plain,
            changed: false,
            unused: false,
            counter: None,
            origin: ORIGIN,
        });
        Pattern::Bind {
            local,
            mark: BindMark::View,
        }
    }
    fn field(name: &str, ty: TypeId) -> FieldDecl {
        FieldDecl {
            name: Name::User(name.into()),
            ty,
            optional: false,
            default: None,
            indirect: false,
        }
    }
    fn named(ir: &mut FileIr, name: &str, kind: DeclKind) -> TypeId {
        let decl = ir.decls.push(TypeDecl {
            local_name: None,
            cfg: None,
            type_params: Vec::new(),
            name: Name::User(name.into()),
            module: "main".into(),
            source: "src/main.cn".into(),
            vis: Vis::Private,
            kind,
            source_fields: Vec::new(),
            native: NativeDerives::default(),
        });
        let ty = ir.types.push(Type::Named {
            decl,
            args: Vec::new(),
        });
        ir.classes.push(if ir.is_plain_enum(ty) {
            TypeClass::Plain
        } else {
            TypeClass::Owned
        });
        ty
    }
    fn rejects(
        ir: &FileIr,
        locals: &IdVec<LocalId, Local>,
        pattern: Pattern,
        ty: TypeId,
        consumed: bool,
        rule: &str,
    ) {
        let panic = std::panic::catch_unwind(|| {
            validate_pattern(ir, locals, &pattern, ty, consumed, ORIGIN)
        })
        .expect_err("invalid pattern accepted");
        let message = panic
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| panic.downcast_ref::<&str>().copied())
            .unwrap_or("");
        assert!(message.contains(rule), "wanted {rule}, got {message}");
    }

    #[test]
    fn canonical_patterns_keep_positions_and_alternatives_share_bindings() {
        let mut ir = sample();
        let record = named(
            &mut ir,
            "R",
            DeclKind::Record {
                fields: vec![field("number", INT), field("flag", BOOL)],
            },
        );
        let sum = named(
            &mut ir,
            "E",
            DeclKind::Enum {
                variants: vec![
                    VariantDecl {
                        name: Name::User("Empty".into()),
                        fields: Vec::new(),
                        raw: None,
                    },
                    VariantDecl {
                        name: Name::User("Data".into()),
                        fields: vec![field("record", record)],
                        raw: None,
                    },
                ],
                raw: None,
                swift_moved_case: false,
            },
        );
        let mut locals = IdVec::new();
        let x = binding(&mut locals, "x", INT);
        let case = Pattern::Variant {
            variant: 1,
            payload: Some(vec![Pattern::Record(vec![
                (0, x.clone()),
                (1, Pattern::Lit(Lit::Bool(true))),
            ])]),
        };
        assert_eq!(
            validate_pattern(
                &ir,
                &locals,
                &Pattern::Or(vec![case.clone(), case]),
                sum,
                false,
                ORIGIN
            ),
            [LocalId(0)]
        );
        assert!(
            validate_pattern(
                &ir,
                &locals,
                &Pattern::Variant {
                    variant: 0,
                    payload: None
                },
                sum,
                false,
                ORIGIN
            )
            .is_empty()
        );
        rejects(
            &ir,
            &locals,
            Pattern::Variant {
                variant: 0,
                payload: Some(Vec::new()),
            },
            sum,
            false,
            "V3",
        );
        rejects(
            &ir,
            &locals,
            Pattern::Variant {
                variant: 2,
                payload: None,
            },
            sum,
            false,
            "V1",
        );
        rejects(
            &ir,
            &locals,
            Pattern::Variant {
                variant: 1,
                payload: Some(vec![x.clone()]),
            },
            sum,
            false,
            "V3",
        );
        rejects(
            &ir,
            &locals,
            Pattern::Record(vec![(0, x.clone()), (0, Pattern::Wild)]),
            record,
            false,
            "V3",
        );
        rejects(
            &ir,
            &locals,
            Pattern::Record(vec![(2, Pattern::Wild)]),
            record,
            false,
            "V1",
        );
        rejects(
            &ir,
            &locals,
            Pattern::Or(vec![x, Pattern::Wild]),
            INT,
            false,
            "V4",
        );
    }
    #[test]
    fn optional_bindings_keep_the_declared_type_and_parts_use_the_inner_type() {
        let mut ir = sample();
        let optional = ir.types.push(Type::Optional(INT));
        ir.classes.push(TypeClass::Plain);
        let tuple = ir.types.push(Type::Tuple(vec![optional, BOOL]));
        ir.classes.push(TypeClass::Plain);
        let mut locals = IdVec::new();
        let whole = binding(&mut locals, "whole", optional);
        assert_eq!(
            validate_pattern(&ir, &locals, &whole, optional, false, ORIGIN),
            [LocalId(0)]
        );
        assert!(
            validate_pattern(
                &ir,
                &locals,
                &Pattern::Lit(Lit::Int(1)),
                optional,
                false,
                ORIGIN
            )
            .is_empty()
        );
        assert!(
            validate_pattern(
                &ir,
                &locals,
                &Pattern::Tuple(vec![Pattern::Null, Pattern::Wild]),
                tuple,
                false,
                ORIGIN
            )
            .is_empty()
        );
        rejects(&ir, &locals, whole, INT, false, "V3");
        rejects(&ir, &locals, Pattern::Null, INT, false, "V3");
        rejects(&ir, &locals, Pattern::Lit(Lit::Null), optional, false, "V3");
        rejects(
            &ir,
            &locals,
            Pattern::Tuple(vec![Pattern::Wild]),
            tuple,
            false,
            "V3",
        );
        rejects(
            &ir,
            &locals,
            Pattern::Tuple(vec![Pattern::Wild, Pattern::Wild]),
            INT,
            false,
            "V3",
        );
    }
    #[test]
    fn duplicate_bindings_and_wrong_alternative_local_ids_are_rejected() {
        let mut ir = sample();
        let tuple = ir.types.push(Type::Tuple(vec![INT, INT]));
        ir.classes.push(TypeClass::Plain);
        let mut locals = IdVec::new();
        let x = binding(&mut locals, "x", INT);
        let other_x = binding(&mut locals, "x", INT);
        rejects(
            &ir,
            &locals,
            Pattern::Tuple(vec![x.clone(), x.clone()]),
            tuple,
            false,
            "V4",
        );
        rejects(
            &ir,
            &locals,
            Pattern::Or(vec![x.clone(), other_x]),
            INT,
            false,
            "V4",
        );
        rejects(&ir, &locals, Pattern::Or(vec![x.clone()]), INT, false, "V3");
        rejects(
            &ir,
            &locals,
            Pattern::Bind {
                local: LocalId(999),
                mark: BindMark::View,
            },
            INT,
            false,
            "V1",
        );
        locals[LocalId(0)].kind = LocalKind::Const;
        rejects(&ir, &locals, x, INT, false, "V4");
    }
    #[test]
    fn ownership_marks_obey_consumption_and_plain_ownership_mode() {
        let mut ir = sample();
        let mut locals = IdVec::new();
        binding(&mut locals, "x", INT);
        let moved = Pattern::Bind {
            local: LocalId(0),
            mark: BindMark::Moved,
        };
        rejects(&ir, &locals, moved.clone(), INT, false, "V8");
        assert_eq!(
            validate_pattern(&ir, &locals, &moved, INT, true, ORIGIN),
            [LocalId(0)]
        );
        let copied = Pattern::Bind {
            local: LocalId(0),
            mark: BindMark::Copied(CopyReason::Unproved),
        };
        assert_eq!(
            validate_pattern(&ir, &locals, &copied, INT, false, ORIGIN),
            [LocalId(0)]
        );
        ir.options.ownership = true;
        rejects(&ir, &locals, copied, INT, false, "V8");
    }
    #[test]
    fn literals_are_canonical_finite_values_and_void_has_no_binding() {
        let mut ir = sample();
        let float = ir.types.push(Type::Float);
        ir.classes.push(TypeClass::Plain);
        let mut locals = IdVec::new();
        let empty = binding(&mut locals, "empty", VOID);
        rejects(&ir, &locals, empty, VOID, false, "V3");
        assert!(validate_pattern(&ir, &locals, &Pattern::Wild, VOID, false, ORIGIN).is_empty());
        for literal in [Lit::Float(f64::INFINITY), Lit::Float(f64::NAN), Lit::Int(1)] {
            rejects(&ir, &locals, Pattern::Lit(literal), float, false, "V3");
        }
        rejects(
            &ir,
            &locals,
            Pattern::Lit(Lit::Int(9_007_199_254_740_992)),
            INT,
            false,
            "V3",
        );
        rejects(
            &ir,
            &locals,
            Pattern::Lit(Lit::Bool(true)),
            INT,
            false,
            "V3",
        );
        assert!(
            validate_pattern(
                &ir,
                &locals,
                &Pattern::Lit(Lit::Float(-0.0)),
                float,
                false,
                ORIGIN
            )
            .is_empty()
        );
    }
    #[test]
    fn flat_classification_follows_the_native_capability_rows() {
        let x = Pattern::Bind {
            local: LocalId(0),
            mark: BindMark::View,
        };
        assert!(Pattern::Tuple(vec![x.clone(), Pattern::Wild]).is_flat());
        assert!(Pattern::Record(vec![(0, x.clone())]).is_flat());
        assert!(
            Pattern::Variant {
                variant: 0,
                payload: Some(vec![x])
            }
            .is_flat()
        );
        assert!(
            Pattern::Or(vec![
                Pattern::Null,
                Pattern::Variant {
                    variant: 0,
                    payload: None
                }
            ])
            .is_flat()
        );
        assert!(!Pattern::Tuple(vec![Pattern::Lit(Lit::Int(1)), Pattern::Wild]).is_flat());
        assert!(
            !Pattern::Variant {
                variant: 0,
                payload: Some(vec![Pattern::Lit(Lit::Int(1))])
            }
            .is_flat()
        );
        assert!(!Pattern::Or(vec![Pattern::Wild, Pattern::Null]).is_flat());
    }
}

mod matches {
    use super::*;
    fn read(local: LocalId, ty: TypeId) -> Expr {
        expr(
            ExprKind::Use {
                place: Place {
                    root: Root::Local(local),
                    steps: Vec::new(),
                },
                how: Use::Read,
            },
            ty,
        )
    }
    fn bind(ir: &mut FileIr, name: &str, ty: TypeId, kind: LocalKind) -> LocalId {
        function(ir).locals.push(Local {
            name: Name::User(name.into()),
            ty,
            kind,
            repr: LocalRepr::Plain,
            changed: false,
            unused: false,
            counter: None,
            origin: ORIGIN,
        })
    }
    fn pattern(local: LocalId) -> Pattern {
        Pattern::Bind {
            local,
            mark: BindMark::View,
        }
    }
    fn returning(n: i64) -> Block {
        Block {
            stmts: vec![stmt(StmtKind::Return(Some(lit(n))))],
        }
    }
    fn rejects(ir: &FileIr, rule: &str) {
        let panic = std::panic::catch_unwind(|| validate(ir)).expect_err("invalid match accepted");
        let message = panic
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| panic.downcast_ref::<&str>().copied())
            .unwrap_or("");
        assert!(message.contains(rule), "wanted {rule}, got {message}");
    }
    fn value_match() -> FileIr {
        let mut ir = sample();
        let local = bind(&mut ir, "bound", INT, LocalKind::PatternBind);
        let value = expr(
            ExprKind::Match {
                subject: Box::new(read(LocalId(0), INT)),
                consumed: false,
                arms: vec![
                    ValueArm {
                        pattern: Pattern::Lit(Lit::Int(0)),
                        guard: None,
                        value: ArmValue::Leave(returning(0)),
                    },
                    ValueArm {
                        pattern: pattern(local),
                        guard: Some(expr(ExprKind::Lit(Lit::Bool(true)), BOOL)),
                        value: ArmValue::Expr(read(local, INT)),
                    },
                    ValueArm {
                        pattern: Pattern::Wild,
                        guard: None,
                        value: ArmValue::Expr(lit(2)),
                    },
                ],
            },
            INT,
        );
        function(&mut ir).body.stmts[1] = stmt(StmtKind::Return(Some(value)));
        ir
    }
    #[test]
    fn value_arms_keep_bindings_guards_and_leaving_blocks() {
        let ir = value_match();
        validate(&ir);
        let text = dump(&ir);
        expect![[r#"
            export fn main(): int {
              const n: int = 7
              return match n {
                0 => {
                  return 0
                }
                view bound if true => bound
                _ => 2
              }
            }

            main cn_main -> main #int
        "#]]
        .assert_eq(&text);
        assert!(text.contains("return match n"), "{text}");
        assert!(text.contains("view bound if true => bound"), "{text}");
        assert!(text.contains("return 0"), "{text}");
    }
    #[test]
    fn statements_merge_only_completing_arm_initializers() {
        let mut ir = sample();
        let result = bind(&mut ir, "result", INT, LocalKind::Temp);
        function(&mut ir).locals[result].name = Name::Temp {
            prefix: TempPrefix::T,
            n: 1,
        };
        let initial = function(&mut ir).body.stmts[0].clone();
        let assign = stmt(StmtKind::Assign {
            place: Place {
                root: Root::Local(result),
                steps: Vec::new(),
            },
            op: None,
            value: lit(1),
            mark: OpMark {
                proof: Proof::NoCheck,
                zero_test: false,
                non_negative: false,
                in_index: false,
            },
            scratch: Scratch::default(),
        });
        function(&mut ir).body.stmts = vec![
            initial,
            stmt(StmtKind::Let {
                local: result,
                init: None,
            }),
            stmt(StmtKind::Match {
                subject: lit(0),
                arms: vec![
                    Arm {
                        pattern: Pattern::Lit(Lit::Int(0)),
                        guard: None,
                        body: Block {
                            stmts: vec![assign],
                        },
                    },
                    Arm {
                        pattern: Pattern::Wild,
                        guard: None,
                        body: returning(0),
                    },
                ],
                consumed: false,
            }),
            stmt(StmtKind::Return(Some(read(result, INT)))),
        ];
        validate(&ir);
        assert!(dump(&ir).contains("match 0"));
        let StmtKind::Match { arms, .. } = &mut function(&mut ir).body.stmts[2].kind else {
            unreachable!()
        };
        arms[1].body = Block::default();
        rejects(&ir, "V4");
    }
    #[test]
    fn pattern_bindings_do_not_escape_or_allow_writes() {
        let mut ir = value_match();
        function(&mut ir)
            .body
            .stmts
            .push(stmt(StmtKind::Drop(read(LocalId(1), INT))));
        rejects(&ir, "V4");
        let mut ir = sample();
        let local = bind(&mut ir, "bound", INT, LocalKind::PatternBind);
        function(&mut ir).body.stmts[1] = stmt(StmtKind::Match {
            subject: lit(0),
            consumed: false,
            arms: vec![Arm {
                pattern: pattern(local),
                guard: None,
                body: Block {
                    stmts: vec![stmt(StmtKind::Assign {
                        place: Place {
                            root: Root::Local(local),
                            steps: Vec::new(),
                        },
                        op: None,
                        value: lit(1),
                        mark: OpMark {
                            proof: Proof::NoCheck,
                            zero_test: false,
                            non_negative: false,
                            in_index: false,
                        },
                        scratch: Scratch::default(),
                    })],
                },
            }],
        });
        rejects(&ir, "V8");
    }
    #[test]
    fn guards_and_result_types_are_checked_and_block_arms_leave() {
        for control in 0..3 {
            let mut ir = value_match();
            let StmtKind::Return(Some(Expr {
                kind: ExprKind::Match { arms, .. },
                ..
            })) = &mut function(&mut ir).body.stmts[1].kind
            else {
                unreachable!()
            };
            match control {
                0 => arms[1].guard = Some(lit(1)),
                1 => arms[1].value = ArmValue::Expr(expr(ExprKind::Lit(Lit::Bool(true)), BOOL)),
                _ => arms[0].value = ArmValue::Leave(Block::default()),
            }
            rejects(&ir, "V3");
        }
    }
    #[test]
    fn null_pattern_failure_proves_presence_in_the_next_arm() {
        let (mut ir, optional) = optional_proof_ir();
        function(&mut ir)
            .body
            .stmts
            .push(stmt(StmtKind::Return(Some(expr(
                ExprKind::Match {
                    subject: Box::new(optional_read(optional)),
                    consumed: false,
                    arms: vec![
                        ValueArm {
                            pattern: Pattern::Null,
                            guard: None,
                            value: ArmValue::Expr(lit(0)),
                        },
                        ValueArm {
                            pattern: Pattern::Wild,
                            guard: None,
                            value: ArmValue::Expr(expr(
                                ExprKind::Unwrap {
                                    operand: Box::new(optional_read(optional)),
                                    proved: true,
                                },
                                INT,
                            )),
                        },
                    ],
                },
                INT,
            )))));
        validate(&ir);
        let StmtKind::Return(Some(Expr {
            kind: ExprKind::Match { arms, .. },
            ..
        })) = &mut function(&mut ir).body.stmts[1].kind
        else {
            unreachable!()
        };
        arms[0].pattern = Pattern::Or(vec![Pattern::Null, Pattern::Lit(Lit::Int(0))]);
        validate(&ir);
        let StmtKind::Return(Some(Expr {
            kind: ExprKind::Match { arms, .. },
            ..
        })) = &mut function(&mut ir).body.stmts[1].kind
        else {
            unreachable!()
        };
        arms[0].guard = Some(expr(ExprKind::Lit(Lit::Bool(true)), BOOL));
        // A guard's false path keeps the null case alive.
        rejects(&ir, "V5");
    }
    #[test]
    fn arm_blocks_share_binding_names_but_inner_scopes_can_shadow() {
        for scoped in [false, true] {
            let mut ir = value_match();
            let shadow = bind(&mut ir, "bound", INT, LocalKind::Const);
            let declaration = stmt(StmtKind::Let {
                local: shadow,
                init: Some(lit(1)),
            });
            let declaration = if scoped {
                stmt(StmtKind::Scope(Block {
                    stmts: vec![declaration],
                }))
            } else {
                declaration
            };
            let StmtKind::Return(Some(Expr {
                kind: ExprKind::Match { arms, .. },
                ..
            })) = &mut function(&mut ir).body.stmts[1].kind
            else {
                unreachable!()
            };
            arms[1].value = ArmValue::Leave(Block {
                stmts: vec![
                    declaration,
                    stmt(StmtKind::Return(Some(read(LocalId(1), INT)))),
                ],
            });
            if scoped {
                validate(&ir);
            } else {
                rejects(&ir, "V4");
            }
        }
    }
    #[test]
    fn nested_record_patterns_prove_only_the_fields_they_test() {
        let mut ir = sample();
        let optional_int = ir.types.push(Type::Optional(INT));
        ir.classes.push(TypeClass::Plain);
        let decl = ir.decls.push(TypeDecl {
            local_name: None,
            cfg: None,
            type_params: Vec::new(),
            name: Name::User("R".into()),
            module: "main".into(),
            source: "src/main.cn".into(),
            vis: Vis::Private,
            kind: DeclKind::Record {
                fields: vec![FieldDecl {
                    name: Name::User("value".into()),
                    ty: optional_int,
                    optional: false,
                    default: None,
                    indirect: false,
                }],
            },
            source_fields: Vec::new(),
            native: NativeDerives::default(),
        });
        let record = ir.types.push(Type::Named {
            decl,
            args: Vec::new(),
        });
        ir.classes.push(TypeClass::Owned);
        let optional_record = ir.types.push(Type::Optional(record));
        ir.classes.push(TypeClass::Owned);
        function(&mut ir).locals[LocalId(0)].ty = optional_record;
        function(&mut ir).body.stmts[0] = stmt(StmtKind::Let {
            local: LocalId(0),
            init: Some(expr(
                ExprKind::Record {
                    ty: record,
                    fields: vec![FieldInit {
                        field: 0,
                        value: lit(1),
                        from: FieldFrom::Written,
                    }],
                },
                record,
            )),
        });
        let proved = expr(
            ExprKind::Use {
                place: Place {
                    root: Root::Local(LocalId(0)),
                    steps: vec![
                        Step::Unwrap { proved: true },
                        Step::Field(0),
                        Step::Unwrap { proved: true },
                    ],
                },
                how: Use::Read,
            },
            INT,
        );
        function(&mut ir).body.stmts[1] = stmt(StmtKind::Return(Some(expr(
            ExprKind::Match {
                subject: Box::new(read(LocalId(0), optional_record)),
                consumed: false,
                arms: vec![
                    ValueArm {
                        pattern: Pattern::Record(vec![(0, Pattern::Lit(Lit::Int(1)))]),
                        guard: None,
                        value: ArmValue::Expr(proved),
                    },
                    ValueArm {
                        pattern: Pattern::Wild,
                        guard: None,
                        value: ArmValue::Expr(lit(0)),
                    },
                ],
            },
            INT,
        ))));
        validate(&ir);
        let StmtKind::Return(Some(Expr {
            kind: ExprKind::Match { arms, .. },
            ..
        })) = &mut function(&mut ir).body.stmts[1].kind
        else {
            unreachable!()
        };
        arms[0].pattern = Pattern::Record(Vec::new());
        rejects(&ir, "V5");
    }
    #[test]
    fn effectful_guard_failures_do_not_reprove_mutable_state_in_later_arms() {
        for is_let in [false, true] {
            let (mut ir, optional) = optional_proof_ir();
            let state = ItemRef::Own(ItemId(ir.items.len() as u32));
            ir.items.push(Item {
                attrs: Vec::new(),
                cfg: None,
                origin: ORIGIN,
                kind: ItemKind::State(StateCell {
                    name: Name::User("current".into()),
                    vis: Vis::Private,
                    ty: optional,
                    is_let,
                    init: StateInit::Constant(expr(ExprKind::Lit(Lit::Null), optional)),
                    owner: None,
                    locals: IdVec::new(),
                    labels: Default::default(),
                }),
            });
            let mut gate = function(&mut ir).clone();
            gate.name = Name::User("gate".into());
            gate.result = BOOL;
            gate.locals = IdVec::new();
            gate.body = Block {
                stmts: vec![stmt(StmtKind::Return(Some(expr(
                    ExprKind::Lit(Lit::Bool(true)),
                    BOOL,
                ))))],
            };
            let callee = ItemRef::Own(ItemId(ir.items.len() as u32));
            ir.items.push(Item {
                attrs: Vec::new(),
                cfg: None,
                kind: ItemKind::Fn(gate),
                origin: ORIGIN,
            });
            let current = expr(
                ExprKind::Use {
                    place: Place {
                        root: Root::State(state),
                        steps: Vec::new(),
                    },
                    how: Use::Read,
                },
                optional,
            );
            let guard = expr(
                ExprKind::call(Call {
                    callee: Callee::Fn(callee),
                    type_args: Vec::new(),
                    args: Vec::new(),
                    hidden: Vec::new(),
                    mark: OpMark {
                        proof: Proof::NoCheck,
                        zero_test: false,
                        non_negative: false,
                        in_index: false,
                    },
                    fit_test: false,
                    scratch: Scratch::default(),
                }),
                BOOL,
            );
            let tested = Pattern::Lit(Lit::Int(1));
            function(&mut ir)
                .body
                .stmts
                .push(stmt(StmtKind::Return(Some(expr(
                    ExprKind::Match {
                        subject: Box::new(current.clone()),
                        consumed: false,
                        arms: vec![
                            ValueArm {
                                pattern: tested.clone(),
                                guard: Some(guard),
                                value: ArmValue::Expr(lit(1)),
                            },
                            ValueArm {
                                pattern: tested,
                                guard: None,
                                value: ArmValue::Expr(expr(
                                    ExprKind::Unwrap {
                                        operand: Box::new(current),
                                        proved: true,
                                    },
                                    INT,
                                )),
                            },
                            ValueArm {
                                pattern: Pattern::Wild,
                                guard: None,
                                value: ArmValue::Expr(lit(0)),
                            },
                        ],
                    },
                    INT,
                )))));
            if is_let {
                rejects(&ir, "V5");
            } else {
                validate(&ir);
            }
        }
    }

    #[test]
    fn binding_matches_require_native_target_preparation() {
        for target in canoa_base::Target::ALL {
            let mut ir = value_match();
            ir.legal_for = Some(target);
            rejects(&ir, "V14");
        }
    }
}

fn labeled_sample(body: Vec<Stmt>) -> FileIr {
    let mut ir = sample();
    let f = function(&mut ir);
    let label = f.labels.push(Name::Label(1));
    let mut block = stmt(StmtKind::Labeled {
        label,
        body: Block { stmts: body },
    });
    block.origin = Origin::Made(Span { start: 0, end: 0 });
    f.body.stmts.insert(1, block);
    ir
}

#[test]
fn labeled_blocks_accept_named_exits_and_require_generated_origin() {
    let mut ir = labeled_sample(vec![stmt(StmtKind::Break(Some(LabelId(0))))]);
    validate(&ir);
    function(&mut ir).body.stmts[1].origin = ORIGIN;
    assert!(std::panic::catch_unwind(|| validate(&ir)).is_err());
}

#[test]
fn labeled_blocks_do_not_supply_bare_loop_jump_targets() {
    for jump in [
        StmtKind::Break(None),
        StmtKind::Continue(None),
        StmtKind::Continue(Some(LabelId(0))),
    ] {
        let ir = labeled_sample(vec![stmt(jump)]);
        assert!(std::panic::catch_unwind(|| validate(&ir)).is_err());
    }
}

#[test]
fn labeled_blocks_merge_initialization_at_every_reachable_exit() {
    let assign = stmt(StmtKind::Assign {
        place: Place {
            root: Root::Local(LocalId(0)),
            steps: Vec::new(),
        },
        op: None,
        value: lit(1),
        mark: OpMark {
            proof: Proof::Checked,
            zero_test: false,
            non_negative: false,
            in_index: false,
        },
        scratch: Scratch::default(),
    });
    let early = stmt(StmtKind::If {
        cond: expr(ExprKind::Lit(Lit::Bool(true)), BOOL),
        then: Block {
            stmts: vec![assign.clone(), stmt(StmtKind::Break(Some(LabelId(0))))],
        },
        els: Block::default(),
    });
    let mut ir = labeled_sample(vec![early, assign]);
    let StmtKind::Let { init, .. } = &mut function(&mut ir).body.stmts[0].kind else {
        unreachable!()
    };
    *init = None;
    validate(&ir);
    let StmtKind::Labeled { body, .. } = &mut function(&mut ir).body.stmts[1].kind else {
        unreachable!()
    };
    // A dead break after a return cannot contribute an uninitialized exit.
    let StmtKind::If { then, .. } = &mut body.stmts[0].kind else {
        unreachable!()
    };
    then.stmts = vec![
        stmt(StmtKind::Return(Some(lit(0)))),
        stmt(StmtKind::Break(Some(LabelId(0)))),
    ];
    validate(&ir);
    let StmtKind::Labeled { body, .. } = &mut function(&mut ir).body.stmts[1].kind else {
        unreachable!()
    };
    let StmtKind::If { then, .. } = &mut body.stmts[0].kind else {
        unreachable!()
    };
    then.stmts.remove(0);
    assert!(std::panic::catch_unwind(|| validate(&ir)).is_err());
}

#[test]
fn labeled_block_presence_proofs_join_named_and_normal_exits() {
    let (mut ir, optional) = optional_proof_ir();
    let f = function(&mut ir);
    let label = f.labels.push(Name::Label(1));
    let mut labeled = stmt(StmtKind::Labeled {
        label,
        body: Block {
            stmts: vec![
                stmt(StmtKind::If {
                    cond: presence_test(optional, true),
                    then: Block {
                        stmts: vec![stmt(StmtKind::Break(Some(label)))],
                    },
                    els: Block::default(),
                }),
                assign_optional(lit(1)),
            ],
        },
    });
    labeled.origin = Origin::Made(Span { start: 0, end: 0 });
    f.body.stmts.extend([
        labeled,
        stmt(StmtKind::Return(Some(proved_read(optional, true)))),
    ]);
    validate(&ir);
    let StmtKind::Labeled { body, .. } = &mut function(&mut ir).body.stmts[1].kind else {
        unreachable!()
    };
    body.stmts.pop();
    assert!(std::panic::catch_unwind(|| validate(&ir)).is_err());
}

#[test]
fn scalar_match_native_contexts_follow_target_capabilities() {
    use canoa_base::Target;
    let value = expr(
        ExprKind::Match {
            subject: Box::new(lit(0)),
            consumed: false,
            arms: vec![ValueArm {
                pattern: Pattern::Wild,
                guard: None,
                value: ArmValue::Expr(lit(1)),
            }],
        },
        INT,
    );
    for target in Target::ALL {
        let mut ir = sample();
        ir.legal_for = Some(target);
        function(&mut ir).body.stmts = vec![stmt(StmtKind::Return(Some(value.clone())))];
        if target == Target::Ts {
            assert!(std::panic::catch_unwind(|| validate(&ir)).is_err());
            continue;
        }
        validate(&ir);
        function(&mut ir).body.stmts = vec![stmt(StmtKind::Return(Some(expr(
            ExprKind::Binary {
                op: BinOp::Add,
                lhs: Box::new(lit(1)),
                rhs: Box::new(value.clone()),
                mark: OpMark {
                    proof: Proof::Checked,
                    zero_test: false,
                    non_negative: false,
                    in_index: false,
                },
                scratch: Scratch::default(),
            },
            INT,
        ))))];
        if target == Target::Swift {
            assert!(std::panic::catch_unwind(|| validate(&ir)).is_err());
        } else {
            validate(&ir);
        }
    }
}

#[test]
fn canonical_error_is_opaque_shared_and_intrinsics_keep_exact_types() {
    let mut ir = sample();
    ir.items.truncate(1);
    let string = ir.types.push(Type::String);
    let decl = ir.decls.push(TypeDecl {
        local_name: None,
        cfg: None,
        type_params: vec![],
        name: Name::Made(MadeName::Error),
        module: "main".into(),
        source: "main.cn".into(),
        vis: Vis::Private,
        source_fields: Vec::new(),
        native: Default::default(),
        kind: DeclKind::Opaque,
    });
    let error = ir.types.push(Type::Named { decl, args: vec![] });
    ir.classes = ir.type_classes();
    let text = |value: &str| expr(ExprKind::Lit(Lit::Str(value.into())), string);
    let made = || {
        expr(
            ExprKind::call(Call {
                callee: Callee::Intrinsic(Intrinsic::ErrorFrom),
                type_args: vec![],
                hidden: vec![],
                args: vec![Arg::Value(text("Error")), Arg::Value(text("message"))],
                mark: OpMark {
                    proof: Proof::NoCheck,
                    zero_test: false,
                    non_negative: false,
                    in_index: false,
                },
                fit_test: false,
                scratch: Scratch::default(),
            }),
            error,
        )
    };
    let ItemKind::Fn(func) = &mut ir.items[0].kind else {
        unreachable!()
    };
    func.locals = IdVec::new();
    func.result = error;
    func.body.stmts = vec![stmt(StmtKind::Return(Some(made())))];
    validate(&ir);
    assert!(ir.is_error(error));
    assert!(!ir.needs_value_copy(error));
    assert!(ir.record_fields(error).is_none());
    assert!(ir.enum_variants(error).is_none());
    assert_eq!(ir.classes[error], TypeClass::SharedHeap);
    assert!(ir.finite_values()[error.0 as usize]);
    assert!(!ir.comparable_types()[error.0 as usize]);
    for (key, result) in [
        (Intrinsic::ErrorName, string),
        (Intrinsic::ErrorMessage, string),
        (Intrinsic::ErrorShow, string),
        (Intrinsic::ErrorEq, BOOL),
    ] {
        let mut args = vec![Arg::Value(made())];
        if key == Intrinsic::ErrorEq {
            args.push(Arg::Value(made()));
        }
        let value = expr(
            ExprKind::call(Call {
                callee: Callee::Intrinsic(key),
                type_args: vec![],
                hidden: vec![],
                args,
                mark: OpMark {
                    proof: Proof::NoCheck,
                    zero_test: false,
                    non_negative: false,
                    in_index: false,
                },
                fit_test: false,
                scratch: Scratch::default(),
            }),
            result,
        );
        let ItemKind::Fn(func) = &mut ir.items[0].kind else {
            unreachable!()
        };
        func.result = result;
        func.body.stmts = vec![stmt(StmtKind::Return(Some(value)))];
        validate(&ir);
    }
    ir.decls[decl].name = Name::User("Error".into());
    assert!(std::panic::catch_unwind(|| validate(&ir)).is_err());
}

#[test]
fn character_literals_keep_a_distinct_plain_scalar_type() {
    let mut ir = sample();
    let character = ir.types.push(Type::Char);
    ir.classes.push(TypeClass::Plain);
    ir.items.truncate(1);
    let f = function(&mut ir);
    f.result = character;
    f.locals = IdVec::new();
    f.body = Block {
        stmts: vec![stmt(StmtKind::Return(Some(expr(
            ExprKind::Lit(Lit::Char('😀')),
            character,
        ))))],
    };
    validate(&ir);
    assert!(ir.finite_values()[character.0 as usize]);
    assert!(dump(&ir).contains("char"));
    assert!(dump(&ir).contains("'😀'"));
    let f = function(&mut ir);
    f.body.stmts[0].kind =
        StmtKind::Return(Some(expr(ExprKind::Lit(Lit::Int(0x1f600)), character)));
    assert!(
        std::panic::catch_unwind(|| validate(&ir)).is_err(),
        "a code point integer cannot stand in for a character literal"
    );
}
