use canoa_base::{Span, Target};
use canoa_ir::*;

use crate::source_tests::from_source;

const MADE: Origin = Origin::Made(Span { start: 0, end: 0 });
fn stmt(kind: StmtKind) -> Stmt {
    Stmt {
        kind,
        origin: MADE,
        split: false,
    }
}
fn func(ir: &mut FileIr) -> &mut Func {
    ir.items
        .iter_mut()
        .find_map(|item| match &mut item.kind {
            ItemKind::Fn(func) => Some(func),
            _ => None,
        })
        .unwrap()
}
fn read(local: LocalId, ty: TypeId) -> Expr {
    Expr {
        kind: ExprKind::Use {
            place: Place {
                root: Root::Local(local),
                steps: Vec::new(),
            },
            how: Use::Read,
        },
        ty,
        origin: MADE,
    }
}
fn literal(n: i64, ty: TypeId) -> Expr {
    Expr {
        kind: ExprKind::Lit(Lit::Int(n.into())),
        ty,
        origin: MADE,
    }
}
fn temp(f: &mut Func, ty: TypeId, n: u32) -> LocalId {
    f.locals.push(Local {
        name: Name::Temp {
            prefix: TempPrefix::T,
            n,
        },
        ty,
        kind: LocalKind::Temp,
        repr: LocalRepr::Plain,
        changed: false,
        unused: false,
        counter: None,
        origin: MADE,
    })
}
fn replace_if(body: &mut Block) {
    let statement = body
        .stmts
        .iter_mut()
        .find(|s| matches!(s.kind, StmtKind::If { .. }))
        .unwrap();
    let StmtKind::If { cond, then, els } =
        std::mem::replace(&mut statement.kind, StmtKind::Unreachable)
    else {
        unreachable!()
    };
    statement.kind = StmtKind::Match {
        subject: cond,
        consumed: false,
        arms: vec![
            Arm {
                pattern: Pattern::Lit(Lit::Bool(true)),
                guard: None,
                body: then,
            },
            Arm {
                pattern: Pattern::Wild,
                guard: None,
                body: els,
            },
        ],
    };
}

#[test]
fn statement_matches_keep_reads_and_join_first_assignments() {
    for initialized in [true, false] {
        let mut ir = from_source(
            "export fn select(flag: bool): int { let result = 0; if (flag) { result = 1 } else { result = 2 }; return result }",
        );
        let f = func(&mut ir);
        replace_if(&mut f.body);
        let StmtKind::Let { local, init } = &mut f.body.stmts[0].kind else {
            unreachable!()
        };
        let destination = *local;
        if !initialized {
            *init = None;
        }
        crate::locals::run(&mut ir, true);
        validate(&ir);
        let f = func(&mut ir);
        assert!(!f.locals[destination].unused);
        assert_eq!(f.locals[destination].changed, initialized);
        let StmtKind::Match { arms, .. } = &f.body.stmts[1].kind else {
            panic!("match removed")
        };
        assert!(
            arms.iter()
                .all(|arm| matches!(arm.body.stmts[0].kind, StmtKind::Assign { .. }))
        );
    }
}

#[test]
fn value_matches_clean_leaving_arms_and_keep_guard_bindings() {
    let mut ir = from_source("export fn choose(flag: bool): int { return 0 }");
    let f = func(&mut ir);
    let ty = f.result;
    let subject = read(f.params[0].local, f.locals[f.params[0].local].ty);
    let bound = f.locals.push(Local {
        name: Name::User("matched".into()),
        ty: subject.ty,
        kind: LocalKind::PatternBind,
        repr: LocalRepr::Plain,
        changed: false,
        unused: false,
        counter: None,
        origin: MADE,
    });
    let needed = temp(f, ty, 8);
    let dependency = temp(f, ty, 9);
    let dead = temp(f, ty, 10);
    let label = f.labels.push(Name::Label(1));
    let leaving = Block {
        stmts: vec![stmt(StmtKind::Labeled {
            label,
            body: Block {
                stmts: vec![
                    stmt(StmtKind::Let {
                        local: needed,
                        init: Some(literal(3, ty)),
                    }),
                    stmt(StmtKind::Let {
                        local: dependency,
                        init: Some(literal(4, ty)),
                    }),
                    stmt(StmtKind::Let {
                        local: dead,
                        init: Some(read(dependency, ty)),
                    }),
                    stmt(StmtKind::Return(Some(read(needed, ty)))),
                    stmt(StmtKind::Drop(literal(99, ty))),
                ],
            },
        })],
    };
    f.body.stmts = vec![stmt(StmtKind::Return(Some(Expr {
        kind: ExprKind::Match {
            subject: Box::new(subject),
            consumed: false,
            arms: vec![
                ValueArm {
                    pattern: Pattern::Bind {
                        local: bound,
                        mark: BindMark::View,
                    },
                    guard: Some(read(bound, f.locals[bound].ty)),
                    value: ArmValue::Expr(literal(1, ty)),
                },
                ValueArm {
                    pattern: Pattern::Wild,
                    guard: None,
                    value: ArmValue::Leave(leaving),
                },
            ],
        },
        ty,
        origin: MADE,
    })))];
    crate::locals::renumber(&f.body, &mut f.locals);
    validate(&ir);
    // Native match preparation is still gated. Check the cleanup output directly:
    // its removed local-table entries are only valid in a prepared target IR.
    func(&mut ir).locals[needed].name = Name::Temp {
        prefix: TempPrefix::T,
        n: 8,
    };
    crate::locals::run(&mut ir, true);
    let f = func(&mut ir);
    assert!(!f.locals[bound].unused);
    assert!(f.locals[dead].unused);
    assert!(f.locals[dependency].unused);
    assert_eq!(
        f.locals[needed].name,
        Name::Temp {
            prefix: TempPrefix::T,
            n: 1
        }
    );
    let StmtKind::Return(Some(Expr {
        kind: ExprKind::Match { arms, .. },
        ..
    })) = &f.body.stmts[0].kind
    else {
        unreachable!()
    };
    let ArmValue::Leave(body) = &arms[1].value else {
        unreachable!()
    };
    assert_eq!(body.stmts.len(), 2);
    assert!(matches!(body.stmts[1].kind, StmtKind::Return(_)));
}

#[test]
fn match_breaks_keep_loop_continuations_and_arm_returns_trim_theirs() {
    let mut ir = from_source(
        "export fn choose(flag: bool): int { while (true) { if (flag) { break } }; return 3 }",
    );
    let f = func(&mut ir);
    let StmtKind::While { body, .. } = &mut f.body.stmts[0].kind else {
        unreachable!()
    };
    replace_if(body);
    crate::locals::run(&mut ir, true);
    validate(&ir);
    assert_eq!(func(&mut ir).body.stmts.len(), 2);

    let mut ir = from_source(
        "export fn choose(flag: bool): int { if (flag) { return 1 } else { return 2 } }",
    );
    let f = func(&mut ir);
    replace_if(&mut f.body);
    f.body
        .stmts
        .push(stmt(StmtKind::Return(Some(literal(99, f.result)))));
    crate::locals::run(&mut ir, true);
    validate(&ir);
    assert_eq!(func(&mut ir).body.stmts.len(), 1);
}

#[test]
fn copied_pattern_bindings_retain_private_copy_helpers() {
    let mut ir = from_source(
        "type Box = { n: int }; fn inspect(b: Box) {}; export fn main() { inspect({ n: 1 }) }",
    );
    let f = func(&mut ir);
    let parameter = f.params[0].local;
    let ty = f.locals[parameter].ty;
    let bound = f.locals.push(Local {
        name: Name::User("snapshot".into()),
        ty,
        kind: LocalKind::PatternBind,
        repr: LocalRepr::Plain,
        changed: false,
        unused: true,
        counter: None,
        origin: MADE,
    });
    f.body.stmts.push(stmt(StmtKind::Match {
        subject: read(parameter, ty),
        consumed: false,
        arms: vec![Arm {
            pattern: Pattern::Bind {
                local: bound,
                mark: BindMark::Copied(CopyReason::Unproved),
            },
            guard: None,
            body: Block::default(),
        }],
    }));
    validate(&ir);
    let copy = ir
        .copy_fns
        .iter()
        .find(|copy| copy.of == ty)
        .expect("copy helper")
        .clone();
    crate::locals::run(&mut ir, true);
    crate::cleanup::run(&mut ir, crate::caps(Target::Ts));
    validate(&ir);
    assert_eq!(ir.copy_fns.len(), 1);
    assert_eq!(ir.copy_fns[0].of, copy.of);
    let Callee::Fn(ItemRef::Own(id)) = ir.copy_fns[0].callee else {
        unreachable!()
    };
    assert!(matches!(
        ir.items[id.0 as usize].kind,
        ItemKind::Derived(Derived {
            kind: DerivedKind::Copy,
            ..
        })
    ));
}

#[test]
fn breaks_in_value_match_block_arms_keep_the_outer_loop_exit() {
    let mut ir = from_source(
        "export fn choose(flag: bool): int { while (true) { if (flag) { break } }; return 3 }",
    );
    let f = func(&mut ir);
    let ty = f.result;
    let parameter = f.params[0].local;
    let subject = read(parameter, f.locals[parameter].ty);
    let StmtKind::While { body, .. } = &mut f.body.stmts[0].kind else {
        unreachable!()
    };
    body.stmts = vec![stmt(StmtKind::Drop(Expr {
        kind: ExprKind::Match {
            subject: Box::new(subject),
            consumed: false,
            arms: vec![
                ValueArm {
                    pattern: Pattern::Lit(Lit::Bool(true)),
                    guard: None,
                    value: ArmValue::Leave(Block {
                        stmts: vec![
                            stmt(StmtKind::Break(None)),
                            stmt(StmtKind::Return(Some(literal(99, ty)))),
                        ],
                    }),
                },
                ValueArm {
                    pattern: Pattern::Wild,
                    guard: None,
                    value: ArmValue::Expr(literal(0, ty)),
                },
            ],
        },
        ty,
        origin: MADE,
    }))];
    validate(&ir);
    crate::locals::run(&mut ir, true);
    validate(&ir);
    let f = func(&mut ir);
    assert_eq!(f.body.stmts.len(), 2);
    let StmtKind::While { body, .. } = &f.body.stmts[0].kind else {
        unreachable!()
    };
    let StmtKind::Drop(Expr {
        kind: ExprKind::Match { arms, .. },
        ..
    }) = &body.stmts[0].kind
    else {
        unreachable!()
    };
    let ArmValue::Leave(body) = &arms[0].value else {
        unreachable!()
    };
    assert_eq!(body.stmts.len(), 1);
}

#[test]
fn generated_pattern_bindings_follow_canonical_local_order() {
    let mut ir = from_source("export fn choose(pair: [int, int]): int { return 0 }");
    let f = func(&mut ir);
    let ty = f.result;
    let parameter = f.params[0].local;
    let subject = read(parameter, f.locals[parameter].ty);
    let first = temp(f, ty, 8);
    let second = temp(f, ty, 9);
    f.locals[first].kind = LocalKind::PatternBind;
    f.locals[second].kind = LocalKind::PatternBind;
    f.body.stmts = vec![stmt(StmtKind::Return(Some(Expr {
        kind: ExprKind::Match {
            subject: Box::new(subject),
            consumed: false,
            arms: vec![ValueArm {
                pattern: Pattern::Tuple(vec![
                    Pattern::Bind {
                        local: second,
                        mark: BindMark::View,
                    },
                    Pattern::Bind {
                        local: first,
                        mark: BindMark::View,
                    },
                ]),
                guard: None,
                value: ArmValue::Expr(read(first, ty)),
            }],
        },
        ty,
        origin: MADE,
    })))];
    crate::locals::run(&mut ir, true);
    validate(&ir);
    let f = func(&mut ir);
    assert_eq!(
        f.locals[first].name,
        Name::Temp {
            prefix: TempPrefix::T,
            n: 1
        }
    );
    assert_eq!(
        f.locals[second].name,
        Name::Temp {
            prefix: TempPrefix::T,
            n: 2
        }
    );
}

#[test]
fn copied_bindings_keep_their_reported_copy_site_after_native_preparation() {
    let mut ir = from_source(
        "export fn f(value: int[]): int { return match (value) { bound => bound.length } }",
    );
    let f = func(&mut ir);
    let arms = f
        .body
        .stmts
        .iter_mut()
        .find_map(|stmt| match &mut stmt.kind {
            StmtKind::Return(Some(Expr {
                kind: ExprKind::Match { arms, .. },
                ..
            })) => Some(arms),
            _ => None,
        })
        .expect("canonical value match");
    let Pattern::Bind { local, mark } = &mut arms[0].pattern else {
        panic!("binding pattern")
    };
    *mark = BindMark::Copied(CopyReason::UsedLater);
    let origin = f.locals[*local].origin;
    let ty = f.locals[*local].ty;
    ir.copies.push(CopySite {
        origin,
        ty,
        reason: CopyReason::UsedLater,
        in_loop: false,
        targets: TargetSet::ALL,
        what: "one value".into(),
        note: CopyNote::default(),
        fix: None,
    });
    validate(&ir);
    for target in Target::ALL {
        let prepared = crate::legalize(&ir, crate::caps(target));
        validate(&prepared);
        assert_eq!(prepared.copies.len(), 1);
        assert_eq!(prepared.copies[0].origin, origin);
        assert_eq!(prepared.copies[0].reason, CopyReason::UsedLater);
    }
}

#[test]
fn alternative_binding_copies_keep_each_reported_site() {
    fn copies(
        pattern: &mut Pattern,
        locals: &canoa_base::IdVec<LocalId, Local>,
        sites: &mut Vec<CopySite>,
    ) {
        match pattern {
            Pattern::Bind { local, mark } => {
                *mark = BindMark::Copied(CopyReason::UsedLater);
                sites.push(CopySite {
                    origin: locals[*local].origin,
                    ty: locals[*local].ty,
                    reason: CopyReason::UsedLater,
                    in_loop: false,
                    targets: TargetSet::ALL,
                    what: "one value".into(),
                    note: CopyNote::default(),
                    fix: None,
                });
            }
            Pattern::Or(parts) | Pattern::Tuple(parts) => {
                for part in parts {
                    copies(part, locals, sites);
                }
            }
            Pattern::Record(fields) => {
                for (_, part) in fields {
                    copies(part, locals, sites);
                }
            }
            _ => {}
        }
    }
    let mut ir = from_source(
        "export type Data = { values: int[] }; export type R = { left: Data?, right: Data? }; export fn f(value: R, flag: bool): int { return match (value) { { left: { values: x } } | { right: { values: x } } if (flag) => x.length, _ => 0 } }",
    );
    let f = func(&mut ir);
    let arms = f
        .body
        .stmts
        .iter_mut()
        .find_map(|stmt| match &mut stmt.kind {
            StmtKind::Return(Some(Expr {
                kind: ExprKind::Match { arms, .. },
                ..
            })) => Some(arms),
            _ => None,
        })
        .expect("canonical alternative match");
    let mut sites = Vec::new();
    copies(&mut arms[0].pattern, &f.locals, &mut sites);
    assert_eq!(sites.len(), 2);
    ir.copies.extend(sites);
    validate(&ir);
    for target in Target::ALL {
        let prepared = crate::legalize(&ir, crate::caps(target));
        validate(&prepared);
        assert_eq!(prepared.copies.len(), 2);
    }
}
