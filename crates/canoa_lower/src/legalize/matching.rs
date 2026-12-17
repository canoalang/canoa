//! Conditional guard statements need the arm fallthrough of IR11.4.
use super::*;

impl Pass<'_> {
    /// Plain and copied bindings become a scoped local before guard work or body.
    /// Borrowed bindings keep their separate ownership preparation gate.
    pub(super) fn scalar_binding(&mut self, pattern: &mut Pattern, subject: &Expr) -> Option<Stmt> {
        let Pattern::Bind { local, mark } = *pattern else {
            return None;
        };
        let mut init = subject.clone();
        match mark {
            BindMark::View if self.classes[subject.ty] == TypeClass::Plain => {}
            BindMark::Copied(reason) => {
                let ExprKind::Use { how, .. } = &mut init.kind else {
                    unreachable!("captured subject")
                };
                *how = Use::Store(StoreMark::Copy(reason));
            }
            _ => panic!("V14: borrowed pattern binding preparation is pending"),
        }
        init.origin = self.locals[local].origin;
        self.locals[local].kind = LocalKind::Const;
        let origin = self.locals[local].origin;
        *pattern = Pattern::Wild;
        Some(statement(
            StmtKind::Let {
                local,
                init: Some(init),
            },
            origin,
        ))
    }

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
        if arms
            .iter()
            .any(|arm| crate::matching::variant_test(&arm.pattern))
        {
            let base = match self.types[subject.ty] {
                Type::Optional(inner) => inner,
                _ => subject.ty,
            };
            assert!(
                self.unit_enums[base.0 as usize],
                "V14: payload variant preparation is pending"
            );
        }

        assert!(
            self.classes[subject.ty] == TypeClass::Plain || !self.ownership,
            "V14: borrowed match subjects need view preparation before guard fallthrough"
        );
        let origin = Origin::Made(span(origin));
        let subject = self.capture_value(subject, prefix);
        let labels = self
            .labels
            .as_mut()
            .expect("V6: labeled match belongs to a function");
        let label = labels.push(Name::Label(labels.len() as u32 + 1));
        crate::matching::guard_fallthrough(subject, arms, guards, label, self.types, origin, None)
    }

    /// Prefixes moved into a while body must keep the loop targets they had
    /// in its header. Nested loop bodies already have their own targets.
    pub(super) fn header_jumps(&mut self, prefix: &mut Vec<Stmt>) {
        let mut body = Block {
            stmts: std::mem::take(prefix),
        };
        crate::matching::header_jumps(&mut body, &mut |label| {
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
