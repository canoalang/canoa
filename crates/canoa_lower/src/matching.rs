//! Target-independent arm fallthrough used by source lowering and target preparation.
use canoa_base::IdVec;
use canoa_ir::*;

fn statement(kind: StmtKind, origin: Origin) -> Stmt {
    Stmt {
        kind,
        origin,
        split: false,
    }
}
fn plain() -> OpMark {
    OpMark {
        proof: Proof::NoCheck,
        zero_test: false,
        non_negative: false,
        in_index: false,
    }
}

/// The subject is captured once; a binding keeps its canonical arm scope.
pub(crate) fn guard_fallthrough(
    subject: Expr,
    arms: Vec<Arm>,
    guards: Vec<Vec<Stmt>>,
    label: LabelId,
    types: &IdVec<TypeId, Type>,
    origin: Origin,
    source_completes: Option<&[bool]>,
) -> Stmt {
    assert_eq!(arms.len(), guards.len());
    if let Some(flags) = source_completes {
        assert_eq!(arms.len(), flags.len());
    }
    let mut stmts = Vec::new();
    let mut closed = false;
    let last = arms.len() - 1;
    for (index, (arm, mut guard_prefix)) in arms.into_iter().zip(guards).enumerate() {
        let test = scalar_test(types, &arm.pattern, &subject, origin);
        let always = matches!(test.kind, ExprKind::Lit(Lit::Bool(true)));
        let final_arm = index == last && always && arm.guard.is_none();
        let mut body = arm.body;
        if !final_arm && source_completes.is_none_or(|flags| flags[index]) {
            body.stmts
                .push(statement(StmtKind::Break(Some(label)), origin));
        }
        if let Some(guard) = arm.guard {
            guard_prefix.push(statement(
                StmtKind::If {
                    cond: guard,
                    then: body,
                    els: Block::default(),
                },
                origin,
            ));
            body = Block {
                stmts: guard_prefix,
            };
        } else {
            assert!(guard_prefix.is_empty());
        }
        // Native preparation removes a guard read after a prefix whose every
        // branch leaves, on every target.
        // Source lowering keeps original declarations, including unreachable
        // ones, until native preparation can discard their local-table entries.
        if source_completes.is_none() {
            crate::never::block(&mut body, types, &crate::locals::Quiet::conservative(types));
        }
        if matches!(arm.pattern, Pattern::Bind { .. }) {
            // Guard prefixes may read this binding before the arm body. Keep
            // their common scope until native preparation makes the local.
            stmts.push(statement(
                StmtKind::Match {
                    subject: subject.clone(),
                    arms: vec![Arm {
                        pattern: arm.pattern,
                        guard: None,
                        body,
                    }],
                    consumed: false,
                },
                origin,
            ));
            closed |= final_arm;
        } else if always {
            if final_arm {
                stmts.extend(body.stmts);
                closed = true;
            } else {
                stmts.push(statement(StmtKind::Scope(body), origin));
            }
        } else {
            stmts.push(statement(
                StmtKind::If {
                    cond: test,
                    then: body,
                    els: Block::default(),
                },
                origin,
            ));
        }
    }
    if !closed {
        stmts.push(statement(StmtKind::Unreachable, origin));
    }
    statement(
        StmtKind::Labeled {
            label,
            body: Block { stmts },
        },
        origin,
    )
}

fn scalar_test(
    types: &IdVec<TypeId, Type>,
    pattern: &Pattern,
    subject: &Expr,
    origin: Origin,
) -> Expr {
    let boolean = types
        .iter()
        .find_map(|(id, ty)| (*ty == Type::Bool).then_some(id))
        .expect("bool type");
    let binary = |op, lhs: Expr, rhs| Expr {
        kind: ExprKind::Binary {
            op,
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
            mark: plain(),
            scratch: Scratch::default(),
        },
        ty: boolean,
        origin,
    };
    let null = || Expr {
        kind: ExprKind::Lit(Lit::Null),
        ty: subject.ty,
        origin,
    };
    match pattern {
        Pattern::Wild | Pattern::Bind { .. } => Expr {
            kind: ExprKind::Lit(Lit::Bool(true)),
            ty: boolean,
            origin,
        },
        Pattern::Null => binary(BinOp::Eq, subject.clone(), null()),
        Pattern::Lit(_) | Pattern::Variant { payload: None, .. } => {
            let base = match types[subject.ty] {
                Type::Optional(inner) => inner,
                _ => subject.ty,
            };
            let kind = match pattern {
                Pattern::Lit(value) => ExprKind::Lit(value.clone()),
                Pattern::Variant { variant, .. } => ExprKind::Variant {
                    ty: base,
                    variant: *variant,
                    payload: Vec::new(),
                },
                _ => unreachable!(),
            };
            let mut read = subject.clone();
            if let Type::Optional(inner) = types[subject.ty] {
                let ExprKind::Use { place, .. } = &mut read.kind else {
                    unreachable!("captured subject")
                };
                place.steps.push(Step::Unwrap { proved: true });
                read.ty = inner;
                let literal = Expr {
                    kind: kind.clone(),
                    ty: inner,
                    origin,
                };
                Expr {
                    kind: ExprKind::And(
                        Box::new(binary(BinOp::Ne, subject.clone(), null())),
                        Box::new(binary(BinOp::Eq, read, literal)),
                    ),
                    ty: boolean,
                    origin,
                }
            } else {
                binary(
                    BinOp::Eq,
                    read,
                    Expr {
                        kind,
                        ty: subject.ty,
                        origin,
                    },
                )
            }
        }
        Pattern::Or(parts) => {
            let mut tests = parts
                .iter()
                .map(|part| scalar_test(types, part, subject, origin));
            let first = tests.next().expect("nonempty alternatives");
            tests.fold(first, |lhs, rhs| Expr {
                kind: ExprKind::Or(Box::new(lhs), Box::new(rhs)),
                ty: boolean,
                origin,
            })
        }
        _ => unreachable!("V14: guard fallthrough pattern preparation is pending"),
    }
}

/// Keep enclosing-loop targets when a header is moved into a loop body.
pub(crate) fn header_jumps(body: &mut Block, jump: &mut impl FnMut(&mut Option<LabelId>)) {
    fn value(expr: &mut Expr, jump: &mut impl FnMut(&mut Option<LabelId>)) {
        if let ExprKind::Exit(Exit::Break(label) | Exit::Continue(label)) = &mut expr.kind {
            jump(label);
        }
        if let ExprKind::Match { arms, .. } = &mut expr.kind {
            for arm in arms {
                if let ArmValue::Leave(body) = &mut arm.value {
                    block(body, jump);
                }
            }
        }
        for child in crate::never::children_mut(expr) {
            value(child, jump);
        }
    }
    fn block(body: &mut Block, jump: &mut impl FnMut(&mut Option<LabelId>)) {
        for stmt in &mut body.stmts {
            for expr in crate::never::statement_values_mut(stmt) {
                value(expr, jump);
            }
            match &mut stmt.kind {
                StmtKind::Break(label) | StmtKind::Continue(label) => jump(label),
                StmtKind::Scope(body) | StmtKind::Labeled { body, .. } => block(body, jump),
                StmtKind::If { then, els, .. } => {
                    block(then, jump);
                    block(els, jump);
                }
                StmtKind::Match { arms, .. } => {
                    for arm in arms {
                        if let Some(guard) = &mut arm.guard {
                            value(guard, jump);
                        }
                        block(&mut arm.body, jump);
                    }
                }
                _ => {}
            }
        }
    }
    block(body, jump);
}

pub(crate) fn variant_test(pattern: &Pattern) -> bool {
    match pattern {
        Pattern::Variant { payload: None, .. } => true,
        Pattern::Or(parts) => parts.iter().any(variant_test),
        _ => false,
    }
}

/// Strings and unit variants use value tests across native targets.
pub(crate) fn value_test(pattern: &Pattern) -> bool {
    match pattern {
        Pattern::Variant { payload: None, .. } | Pattern::Lit(Lit::Str(_)) => true,
        Pattern::Or(parts) => parts.iter().any(value_test),
        _ => false,
    }
}

pub(crate) fn scalar_or_unit_pattern(pattern: &Pattern) -> bool {
    match pattern {
        Pattern::Variant { payload: None, .. }
        | Pattern::Bind { .. }
        | Pattern::Lit(Lit::Str(_)) => true,
        Pattern::Or(parts) => parts.iter().all(|part| {
            matches!(
                part,
                Pattern::Null
                    | Pattern::Lit(Lit::Bool(_) | Lit::Int(_) | Lit::Float(_) | Lit::Str(_))
                    | Pattern::Variant { payload: None, .. }
            )
        }),
        _ => pattern.is_scalar(),
    }
}
