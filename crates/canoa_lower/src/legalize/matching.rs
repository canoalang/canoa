//! Conditional guard statements need the arm fallthrough of IR11.4.
use super::*;

impl Pass<'_> {
    pub(super) fn guard_expr(&mut self, guard: &mut Expr, prefix: &mut Vec<Stmt>) {
        // A contextual bool match can leave through every arm. Keep those
        // exits as statements; its guarded arm body can never be reached.
        if let ExprKind::Match {
            subject,
            arms,
            consumed,
        } = &guard.kind
            && arms.iter().all(|arm| match &arm.value {
                ArmValue::Leave(_) => true,
                ArmValue::Expr(value) => self.types[value.ty] == Type::Never,
            })
        {
            let origin = guard.origin;
            let mut body = Block {
                stmts: vec![statement(
                    StmtKind::Match {
                        subject: (**subject).clone(),
                        consumed: *consumed,
                        arms: arms
                            .iter()
                            .map(|arm| Arm {
                                pattern: arm.pattern.clone(),
                                guard: arm.guard.clone(),
                                body: match &arm.value {
                                    ArmValue::Leave(body) => body.clone(),
                                    ArmValue::Expr(value) => Block {
                                        stmts: vec![statement(
                                            StmtKind::Expr(value.clone()),
                                            value.origin,
                                        )],
                                    },
                                },
                            })
                            .collect(),
                    },
                    origin,
                )],
            };
            self.block(&mut body);
            prefix.extend(body.stmts);
            guard.kind = ExprKind::Lit(Lit::Bool(false));
        } else {
            self.expr(guard, prefix);
        }
    }

    pub(super) fn guarded_match(
        &mut self,
        subject: Expr,
        arms: Vec<Arm>,
        guards: Vec<Vec<Stmt>>,
        prefix: &mut Vec<Stmt>,
        origin: Origin,
    ) -> Stmt {
        assert_eq!(arms.len(), guards.len());
        assert!(
            self.classes[subject.ty] == TypeClass::Plain,
            "V14: borrowed match subjects need view preparation before guard fallthrough"
        );
        let origin = Origin::Made(span(origin));
        let subject = self.capture_value(subject, prefix);
        let labels = self
            .labels
            .as_mut()
            .expect("V6: labeled match belongs to a function");
        let label = labels.push(Name::Label(labels.len() as u32 + 1));
        let mut stmts = Vec::new();
        let mut closed = false;
        let last = arms.len() - 1;
        for (index, (arm, mut guard_prefix)) in arms.into_iter().zip(guards).enumerate() {
            let test = self.scalar_test(&arm.pattern, &subject, origin);
            let always = matches!(test.kind, ExprKind::Lit(Lit::Bool(true)));
            let final_arm = index == last && always && arm.guard.is_none();
            let mut body = arm.body;
            if !final_arm {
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
            // This also removes a break after a return, and a guard read after
            // a guard prefix whose every branch leaves, on every target.
            crate::never::block(
                &mut body,
                self.types,
                &crate::locals::Quiet::conservative(self.types),
            );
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

    fn scalar_test(&self, pattern: &Pattern, subject: &Expr, origin: Origin) -> Expr {
        let boolean = self
            .types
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
            Pattern::Wild => Expr {
                kind: ExprKind::Lit(Lit::Bool(true)),
                ty: boolean,
                origin,
            },
            Pattern::Null => binary(BinOp::Eq, subject.clone(), null()),
            Pattern::Lit(value) => {
                let mut read = subject.clone();
                if let Type::Optional(inner) = self.types[subject.ty] {
                    let ExprKind::Use { place, .. } = &mut read.kind else {
                        unreachable!("captured subject")
                    };
                    place.steps.push(Step::Unwrap { proved: true });
                    read.ty = inner;
                    let literal = Expr {
                        kind: ExprKind::Lit(value.clone()),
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
                            kind: ExprKind::Lit(value.clone()),
                            ty: subject.ty,
                            origin,
                        },
                    )
                }
            }
            Pattern::Or(parts) => {
                let mut tests = parts
                    .iter()
                    .map(|part| self.scalar_test(part, subject, origin));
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

    /// Prefixes moved into a while body must keep the loop targets they had
    /// in its header. Nested loop bodies already have their own targets.
    pub(super) fn header_jumps(&mut self, prefix: &mut Vec<Stmt>) {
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
        let mut body = Block {
            stmts: std::mem::take(prefix),
        };
        block(&mut body, &mut |label| {
            if label.is_some() {
                return;
            }
            let frame = self
                .loops
                .last_mut()
                .expect("V6: header jump has an enclosing loop");
            let target = frame.0.get_or_insert_with(|| {
                let labels = self.labels.as_mut().expect("function labels");
                labels.push(Name::Label(labels.len() as u32 + 1))
            });
            *label = Some(*target);
        });
        *prefix = body.stmts;
    }
}
