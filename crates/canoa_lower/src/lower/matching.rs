//! Checked value matches, with arm-local work and one subject evaluation.
use super::*;

impl Function<'_, '_> {
    fn match_subject(&mut self, id: h::ExprId, on: h::ExprId, out: &mut Vec<i::Stmt>) -> i::Expr {
        let expected = self.ctx.type_ids[self.typed.match_subjects[&id].index()];
        let mut value = self.expr(on, out, false);
        self.ctx.diverged |= self.ctx.out.types[value.ty] == i::Type::Never;
        // Reading a known-present path normally unwraps it. A match tests the
        // declared path type, so retain its outer optional for null patterns.
        if value.ty != expected
            && matches!(self.ctx.out.types[expected], i::Type::Optional(inner) if inner == value.ty)
        {
            match &mut value.kind {
                i::ExprKind::Use { place, .. }
                    if matches!(place.steps.last(), Some(i::Step::Unwrap { proved: true })) =>
                {
                    place.steps.pop();
                    value.ty = expected;
                }
                i::ExprKind::Unwrap {
                    operand,
                    proved: true,
                } => value = (**operand).clone(),
                _ => unreachable!("checked match subject retains its declared type"),
            }
        }
        assert_eq!(value.ty, expected);
        if self.ctx.out.classes[expected] != i::TypeClass::Plain {
            value = self.temp(value, out);
        }
        value
    }
    fn match_pattern(&mut self, pat: h::PatId) -> i::Pattern {
        match self.body.pats[pat].clone() {
            h::Pat::Wild => i::Pattern::Wild,
            h::Pat::Bind(local) => {
                let local = self.local(local);
                self.locals[local].kind = i::LocalKind::PatternBind;
                i::Pattern::Bind {
                    local,
                    mark: i::BindMark::copy(self.ctx.out.classes[self.locals[local].ty]),
                }
            }
            h::Pat::Variant { fields, .. } => i::Pattern::Variant {
                variant: self.typed.pattern_variants[&pat],
                payload: fields.map(|parts| {
                    parts
                        .into_iter()
                        .map(|part| self.match_pattern(part))
                        .collect()
                }),
            },
            h::Pat::Tuple(parts) => i::Pattern::Tuple(
                parts
                    .into_iter()
                    .map(|part| self.match_pattern(part))
                    .collect(),
            ),
            h::Pat::Record(fields) => {
                let indices = self.typed.pattern_fields[&pat].clone();
                let mut fields: Vec<_> = fields
                    .into_iter()
                    .zip(indices)
                    .map(|((_, part), index)| (index, self.match_pattern(part)))
                    .collect();
                fields.sort_by_key(|(index, _)| *index);
                i::Pattern::Record(fields)
            }
            h::Pat::Lit(h::Lit::Null) => i::Pattern::Null,
            h::Pat::Lit(value) => {
                let ty = self.ctx.type_ids[self.typed.pats[pat].index()];
                let base = match self.ctx.out.types[ty] {
                    i::Type::Optional(inner) => inner,
                    _ => ty,
                };
                i::Pattern::Lit(constant_literal(value, &self.ctx.out.types[base]))
            }
            h::Pat::Or(parts) => i::Pattern::Or(
                parts
                    .into_iter()
                    .map(|part| self.match_pattern(part))
                    .collect(),
            ),
            _ => unreachable!("unchecked match execution family"),
        }
    }
    fn match_guard(
        &mut self,
        guard: Option<h::ExprId>,
    ) -> (Option<i::Expr>, crate::matching::Guard) {
        let mut prefix = Vec::new();
        let mut exit = None;
        let guard = guard.map(|id| {
            let condition = self.source_condition(id);
            if condition.structured() {
                let label = self.condition_label();
                let origin = i::Origin::Made(origin_span(condition.origin));
                self.condition_branch(
                    condition,
                    i::Block::default(),
                    i::Block {
                        stmts: vec![stmt(i::StmtKind::Break(Some(label)), origin)],
                    },
                    &mut prefix,
                    origin,
                );
                exit = Some(label);
                return i::Expr {
                    kind: i::ExprKind::Lit(i::Lit::Bool(true)),
                    ty: self.primitive(i::Type::Bool),
                    origin,
                };
            }
            let value = self.condition_expr(condition, &mut prefix);
            if self.ctx.out.types[value.ty] == i::Type::Never {
                let origin = value.origin;
                prefix.push(stmt(i::StmtKind::Expr(value), origin));
                i::Expr {
                    kind: i::ExprKind::Lit(i::Lit::Bool(false)),
                    ty: self.primitive(i::Type::Bool),
                    origin,
                }
            } else {
                value
            }
        });
        (guard, crate::matching::Guard { prefix, exit })
    }
    fn match_fallthrough(
        &mut self,
        subject: i::Expr,
        arms: Vec<i::Arm>,
        guards: Vec<crate::matching::Guard>,
        completes: &[bool],
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) -> i::Stmt {
        let subject = self.temp(subject, out);
        let label = self
            .labels
            .push(i::Name::Label(self.labels.len() as u32 + 1));
        crate::matching::guard_fallthrough(
            subject,
            arms,
            guards,
            label,
            crate::matching::PatternTypes {
                types: &self.ctx.out.types,
                decls: &self.ctx.out.decls,
            },
            i::Origin::Made(origin_span(origin)),
            Some(completes),
            false,
        )
    }
    pub(super) fn match_statement(
        &mut self,
        id: h::ExprId,
        on: h::ExprId,
        arms: Vec<h::Arm>,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) {
        let subject = self.match_subject(id, on, out);
        let mut lowered = Vec::new();
        let mut guards = Vec::new();
        let mut completes = Vec::new();
        for arm in arms {
            let pattern = self.match_pattern(arm.pat);
            let (guard, prefix) = self.match_guard(arm.guard);
            let mut body = Vec::new();
            self.expression_statement(
                arm.body,
                &mut body,
                i::Origin::Source(self.spans.exprs[arm.body]),
            );
            completes.push(self.ctx.types.types[self.typed.exprs[arm.body]] != h::TypeData::Never);
            lowered.push(i::Arm {
                pattern,
                guard,
                body: i::Block { stmts: body },
            });
            guards.push(prefix);
        }
        if guards.iter().any(|prefix| !prefix.prefix.is_empty()) {
            let matched = self.match_fallthrough(subject, lowered, guards, &completes, out, origin);
            out.push(matched);
        } else {
            out.push(stmt(
                i::StmtKind::Match {
                    subject,
                    arms: lowered,
                    consumed: false,
                },
                origin,
            ));
        }
    }
    pub(super) fn match_value(
        &mut self,
        id: h::ExprId,
        on: h::ExprId,
        arms: Vec<h::Arm>,
        out: &mut Vec<i::Stmt>,
        ty: i::TypeId,
    ) -> i::Expr {
        let origin = i::Origin::Source(self.spans.exprs[id]);
        let subject = self.match_subject(id, on, out);
        let mut values = Vec::new();
        let mut bodies = Vec::new();
        let mut guards = Vec::new();
        let mut completes = Vec::new();
        let mut split = false;
        for arm in arms {
            let pattern = self.match_pattern(arm.pat);
            let (guard, guard_prefix) = self.match_guard(arm.guard);
            let mut body = Vec::new();
            let value = if matches!(
                self.body.exprs[arm.body],
                h::Expr::Block(_) | h::Expr::Return(_) | h::Expr::Break(_) | h::Expr::Continue(_)
            ) {
                self.expression_statement(
                    arm.body,
                    &mut body,
                    i::Origin::Source(self.spans.exprs[arm.body]),
                );
                i::ArmValue::Leave(i::Block {
                    stmts: body.clone(),
                })
            } else {
                let value = self.expr(arm.body, &mut body, true);
                split |= !body.is_empty();
                // A match that never completes is a statement (ir 11.5).
                split |= self.ctx.out.types[value.ty] == i::Type::Never
                    && matches!(value.kind, i::ExprKind::Match { .. });
                i::ArmValue::Expr(value)
            };
            completes.push(self.ctx.types.types[self.typed.exprs[arm.body]] != h::TypeData::Never);
            split |= !guard_prefix.prefix.is_empty();
            split |= matches!(value, i::ArmValue::Leave(_));
            values.push(i::ValueArm {
                pattern,
                guard,
                value,
            });
            bodies.push(body);
            guards.push(guard_prefix);
        }
        if !split {
            return i::Expr {
                kind: i::ExprKind::Match {
                    subject: Box::new(subject),
                    arms: values,
                    consumed: false,
                },
                ty,
                origin,
            };
        }
        if self.ctx.out.types[ty] == i::Type::Never {
            let mut lowered = Vec::new();
            for (arm, mut body) in values.into_iter().zip(bodies) {
                if let i::ArmValue::Expr(value) = arm.value {
                    body.push(stmt(i::StmtKind::Expr(value), origin));
                }
                lowered.push(i::Arm {
                    pattern: arm.pattern,
                    guard: arm.guard,
                    body: i::Block { stmts: body },
                });
            }
            let subject = self.temp(subject, out);
            let captured = subject.clone();
            let mut body = Vec::new();
            if guards.iter().any(|prefix| !prefix.prefix.is_empty()) {
                let matched =
                    self.match_fallthrough(subject, lowered, guards, &completes, &mut body, origin);
                body.push(matched);
            } else {
                body.push(stmt(
                    i::StmtKind::Match {
                        subject,
                        arms: lowered,
                        consumed: false,
                    },
                    origin,
                ));
            }
            // A leaving value arm lets callers propagate Never without an
            // uninitialized result local or an invented unreachable value.
            return i::Expr {
                kind: i::ExprKind::Match {
                    subject: Box::new(captured),
                    arms: vec![i::ValueArm {
                        pattern: i::Pattern::Wild,
                        guard: None,
                        value: i::ArmValue::Leave(i::Block { stmts: body }),
                    }],
                    consumed: false,
                },
                ty,
                origin,
            };
        }
        self.temps += 1;
        let local = self.locals.push(i::Local {
            name: i::Name::Temp {
                prefix: i::TempPrefix::T,
                n: self.temps,
            },
            ty,
            kind: i::LocalKind::Temp,
            repr: i::LocalRepr::Plain,
            changed: false,
            unused: false,
            counter: None,
            origin: i::Origin::Made(origin_span(origin)),
        });
        out.push(stmt(i::StmtKind::Let { local, init: None }, origin));
        let mut lowered = Vec::new();
        for (arm, mut body) in values.into_iter().zip(bodies) {
            if let i::ArmValue::Expr(value) = arm.value {
                let kind = if self.ctx.out.types[value.ty] == i::Type::Never {
                    i::StmtKind::Expr(value)
                } else {
                    i::StmtKind::Assign {
                        place: i::Place {
                            root: i::Root::Local(local),
                            steps: Vec::new(),
                        },
                        op: None,
                        value,
                        mark: mark(false, false),
                        scratch: i::Scratch::default(),
                    }
                };
                body.push(stmt(kind, origin));
            }
            lowered.push(i::Arm {
                pattern: arm.pattern,
                guard: arm.guard,
                body: i::Block { stmts: body },
            });
        }
        if guards.iter().any(|prefix| !prefix.prefix.is_empty()) {
            let matched = self.match_fallthrough(subject, lowered, guards, &completes, out, origin);
            out.push(matched);
        } else {
            out.push(stmt(
                i::StmtKind::Match {
                    subject,
                    arms: lowered,
                    consumed: false,
                },
                origin,
            ));
        }
        self.read(local, origin)
    }
}
