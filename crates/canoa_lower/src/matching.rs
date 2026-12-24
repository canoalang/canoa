//! Target-independent arm fallthrough used by source lowering and target preparation.
use canoa_base::IdVec;
use canoa_ir::*;

#[derive(Clone, Copy)]
pub(crate) struct PatternTypes<'a> {
    pub types: &'a IdVec<TypeId, Type>,
    pub decls: &'a IdVec<DeclId, TypeDecl>,
}
impl PatternTypes<'_> {
    pub(crate) fn project(self, subject: &Expr, step: Step) -> Expr {
        let mut value = subject.clone();
        let ExprKind::Use { place, .. } = &mut value.kind else {
            unreachable!("captured pattern subject")
        };
        if let Type::Optional(inner) = self.types[value.ty] {
            place.steps.push(Step::Unwrap { proved: true });
            value.ty = inner;
        }
        value.ty = match (&self.types[value.ty], &step) {
            (Type::Tuple(parts), Step::Elem(index)) => parts[*index as usize],
            (Type::Shape { args, .. }, Step::Field(index)) => args[*index as usize],
            (Type::Named { decl, args }, Step::Field(index)) => {
                let DeclKind::Record { fields } = &self.decls[*decl].kind else {
                    unreachable!("record pattern")
                };
                canoa_ir::substitute_type(self.types, fields[*index as usize].ty, args)
                    .expect("applied record field")
            }
            (Type::Named { decl, args }, Step::Payload { variant, field }) => {
                let DeclKind::Enum { variants, .. } = &self.decls[*decl].kind else {
                    unreachable!("enum pattern")
                };
                canoa_ir::substitute_type(
                    self.types,
                    variants[*variant as usize].fields[*field as usize].ty,
                    args,
                )
                .expect("applied enum payload")
            }
            _ => unreachable!("checked structural pattern projection"),
        };
        place.steps.push(step);
        value
    }
}

pub(crate) fn has_bindings(pattern: &Pattern) -> bool {
    match pattern {
        Pattern::Bind { .. } => true,
        Pattern::Tuple(parts) | Pattern::Or(parts) => parts.iter().any(has_bindings),
        Pattern::Record(fields) => fields.iter().any(|(_, part)| has_bindings(part)),
        Pattern::Variant {
            payload: Some(parts),
            ..
        } => parts.iter().any(has_bindings),
        _ => false,
    }
}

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

pub(crate) struct Guard {
    pub prefix: Vec<Stmt>,
    // A source condition with branch-local work skips only this arm on false.
    pub exit: Option<LabelId>,
}

/// Adds the variants that a test accepts, when it tests nothing else.
fn tested_variants(test: &Expr, variants: &mut Vec<u32>) -> bool {
    match &test.kind {
        ExprKind::Is { variant, .. } => {
            variants.push(*variant);
            true
        }
        ExprKind::Or(lhs, rhs) => tested_variants(lhs, variants) && tested_variants(rhs, variants),
        _ => false,
    }
}

/// The subject is captured once; a binding keeps its canonical arm scope. With `exhaustive_end` the last arm has no
/// test when the arms without a guard before it test every other variant of the enum.
#[allow(clippy::too_many_arguments)] // the parts of one match
pub(crate) fn guard_fallthrough(
    subject: Expr,
    arms: Vec<Arm>,
    guards: Vec<Guard>,
    label: LabelId,
    schema: PatternTypes<'_>,
    origin: Origin,
    source_completes: Option<&[bool]>,
    exhaustive_end: bool,
) -> Stmt {
    assert_eq!(arms.len(), guards.len());
    if let Some(flags) = source_completes {
        assert_eq!(arms.len(), flags.len());
    }
    let mut stmts = Vec::new();
    let mut closed = false;
    let variants = match &schema.types[subject.ty] {
        Type::Named { decl, .. } => match &schema.decls[*decl].kind {
            DeclKind::Enum { variants, .. } => variants.len() as u32,
            _ => 0,
        },
        _ => 0,
    };
    let mut covered = Vec::new();
    let last = arms.len() - 1;
    for (index, (arm, guard)) in arms.into_iter().zip(guards).enumerate() {
        let start = stmts.len();
        let Guard {
            prefix: mut guard_prefix,
            exit,
        } = guard;
        let test = pattern_test(schema, &arm.pattern, &subject, origin);
        let unguarded_end = index == last && arm.guard.is_none();
        let mut tested = Vec::new();
        let plain = arm.guard.is_none() && tested_variants(&test, &mut tested);
        if plain {
            covered.extend(tested);
        }
        let always = matches!(test.kind, ExprKind::Lit(Lit::Bool(true)))
            || exhaustive_end
                && index == last
                && plain
                && variants > 0
                && (0..variants).all(|variant| covered.contains(&variant));
        let final_arm = always && unguarded_end;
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
            crate::never::block(
                &mut body,
                schema.types,
                &crate::locals::Quiet::conservative(schema.types),
            );
        }
        if has_bindings(&arm.pattern) {
            // Retain canonical binding scope until native preparation creates locals.
            body = Block {
                stmts: vec![statement(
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
                )],
            };
        }
        if always {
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
        if let Some(label) = exit {
            let body = Block {
                stmts: stmts.split_off(start),
            };
            stmts.push(statement(StmtKind::Labeled { label, body }, origin));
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

pub(crate) fn pattern_test(
    schema: PatternTypes<'_>,
    pattern: &Pattern,
    subject: &Expr,
    origin: Origin,
) -> Expr {
    let types = schema.types;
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
        Pattern::Lit(value) => {
            let kind = ExprKind::Lit(value.clone());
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
        Pattern::Tuple(_) | Pattern::Record(_) | Pattern::Variant { .. } => {
            let parts: Vec<_> = match pattern {
                Pattern::Tuple(parts) => parts
                    .iter()
                    .enumerate()
                    .map(|(index, part)| (Step::Elem(index as u32), part))
                    .collect(),
                Pattern::Record(fields) => fields
                    .iter()
                    .map(|(index, part)| (Step::Field(*index), part))
                    .collect(),
                Pattern::Variant { variant, payload } => payload
                    .iter()
                    .flatten()
                    .enumerate()
                    .map(|(index, part)| {
                        (
                            Step::Payload {
                                variant: *variant,
                                field: index as u32,
                            },
                            part,
                        )
                    })
                    .collect(),
                _ => unreachable!(),
            };
            let mut tests = Vec::new();
            if matches!(types[subject.ty], Type::Optional(_)) {
                tests.push(binary(BinOp::Ne, subject.clone(), null()));
            }
            if let Pattern::Variant { variant, .. } = pattern {
                let mut operand = subject.clone();
                if let Type::Optional(inner) = types[subject.ty] {
                    let ExprKind::Use { place, .. } = &mut operand.kind else {
                        unreachable!("captured subject")
                    };
                    place.steps.push(Step::Unwrap { proved: true });
                    operand.ty = inner;
                }
                tests.push(Expr {
                    kind: ExprKind::Is {
                        operand: Box::new(operand),
                        variant: *variant,
                    },
                    ty: boolean,
                    origin,
                });
            }
            for (step, part) in parts {
                tests.push(pattern_test(
                    schema,
                    part,
                    &schema.project(subject, step),
                    origin,
                ));
            }
            tests
                .into_iter()
                .reduce(|lhs, rhs| {
                    if matches!(lhs.kind, ExprKind::Lit(Lit::Bool(true))) {
                        rhs
                    } else if matches!(rhs.kind, ExprKind::Lit(Lit::Bool(true))) {
                        lhs
                    } else {
                        Expr {
                            kind: ExprKind::And(Box::new(lhs), Box::new(rhs)),
                            ty: boolean,
                            origin,
                        }
                    }
                })
                .unwrap_or(Expr {
                    kind: ExprKind::Lit(Lit::Bool(true)),
                    ty: boolean,
                    origin,
                })
        }
        Pattern::Or(parts) => {
            let mut tests = parts
                .iter()
                .map(|part| pattern_test(schema, part, subject, origin));
            let first = tests.next().expect("nonempty alternatives");
            tests.fold(first, |lhs, rhs| {
                if matches!(lhs.kind, ExprKind::Lit(Lit::Bool(true))) {
                    lhs
                } else if matches!(rhs.kind, ExprKind::Lit(Lit::Bool(true))) {
                    rhs
                } else {
                    Expr {
                        kind: ExprKind::Or(Box::new(lhs), Box::new(rhs)),
                        ty: boolean,
                        origin,
                    }
                }
            })
        }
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
                StmtKind::If { then, els, .. } | StmtKind::NativeIf { then, els, .. } => {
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

/// These patterns use conditional tests across native targets.
pub(crate) fn value_test(pattern: &Pattern) -> bool {
    match pattern {
        Pattern::Variant { .. }
        | Pattern::Lit(Lit::Str(_) | Lit::Char(_))
        | Pattern::Tuple(_)
        | Pattern::Record(_) => true,
        Pattern::Or(parts) => !pattern.is_scalar() || parts.iter().any(value_test),
        _ => false,
    }
}
