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
            BindMark::View if self.classes[subject.ty] == TypeClass::Handle => {
                let ExprKind::Use { how, .. } = &mut init.kind else {
                    unreachable!("captured subject")
                };
                *how = Use::Store(StoreMark::Share);
            }
            BindMark::Copied(reason) => {
                let ExprKind::Use { how, .. } = &mut init.kind else {
                    unreachable!("captured subject")
                };
                *how = Use::Read;
                if let Type::Param(param) = self.types[subject.ty] {
                    init.kind = ExprKind::call(Call {
                        callee: Callee::Hidden {
                            kind: DerivedKind::Copy,
                            param,
                        },
                        type_args: Vec::new(),
                        hidden: Vec::new(),
                        args: vec![Arg::Value(init.clone())],
                        mark: plain(),
                        fit_test: false,
                        scratch: Scratch::default(),
                    });
                } else {
                    let ExprKind::Use { how, .. } = &mut init.kind else {
                        unreachable!()
                    };
                    *how = Use::Store(StoreMark::Copy(reason));
                }
            }
            BindMark::View => {
                let ExprKind::Use { how, .. } = &mut init.kind else {
                    unreachable!("captured subject")
                };
                *how = Use::Store(StoreMark::Alias);
            }
            BindMark::Moved => {
                let ExprKind::Use { how, .. } = &mut init.kind else {
                    unreachable!("captured subject")
                };
                *how = Use::Store(StoreMark::Move);
            }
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

    pub(super) fn pattern_bindings(&mut self, pattern: &mut Pattern, subject: &Expr) -> Vec<Stmt> {
        if !crate::matching::has_bindings(pattern) {
            return Vec::new();
        }
        let schema = crate::matching::PatternTypes {
            types: self.types,
            decls: self.decls,
        };
        match pattern {
            Pattern::Or(parts) => {
                // Bind each name once, then initialize it from the first
                // matching alternative. The arm guard runs after this choice.
                let mut locals = Vec::new();
                let mut choices = Vec::new();
                for part in parts {
                    let test = crate::matching::pattern_test(schema, part, subject, subject.origin);
                    let mut bindings = self.pattern_bindings(part, subject);
                    Self::binding_assignments(&mut bindings, &mut locals);
                    choices.push((test, Block { stmts: bindings }));
                }
                let mut otherwise = Block {
                    stmts: vec![statement(StmtKind::Unreachable, subject.origin)],
                };
                for (index, (cond, then)) in choices.into_iter().rev().enumerate() {
                    if index == 0 && matches!(cond.kind, ExprKind::Lit(Lit::Bool(true))) {
                        otherwise = then;
                        continue;
                    }
                    otherwise = Block {
                        stmts: vec![statement(
                            StmtKind::If {
                                cond,
                                then,
                                els: otherwise,
                            },
                            subject.origin,
                        )],
                    };
                }
                let mut declarations: Vec<_> = locals
                    .into_iter()
                    .map(|local| {
                        self.locals[local].kind = LocalKind::Temp;
                        statement(
                            StmtKind::Let { local, init: None },
                            self.locals[local].origin,
                        )
                    })
                    .collect();
                declarations.extend(otherwise.stmts);
                declarations
            }
            Pattern::Tuple(parts) => parts
                .iter_mut()
                .enumerate()
                .flat_map(|(index, part)| {
                    self.pattern_bindings(part, &schema.project(subject, Step::Elem(index as u32)))
                })
                .collect(),
            Pattern::Record(fields) => fields
                .iter_mut()
                .flat_map(|(index, part)| {
                    self.pattern_bindings(part, &schema.project(subject, Step::Field(*index)))
                })
                .collect(),
            Pattern::Variant {
                variant,
                payload: Some(parts),
            } => parts
                .iter_mut()
                .enumerate()
                .flat_map(|(index, part)| {
                    self.pattern_bindings(
                        part,
                        &schema.project(
                            subject,
                            Step::Payload {
                                variant: *variant,
                                field: index as u32,
                            },
                        ),
                    )
                })
                .collect(),
            _ => self.scalar_binding(pattern, subject).into_iter().collect(),
        }
    }

    fn binding_assignments(stmts: &mut Vec<Stmt>, locals: &mut Vec<LocalId>) {
        let mut kept = Vec::new();
        for mut stmt in std::mem::take(stmts) {
            match &mut stmt.kind {
                StmtKind::Let { local, init } => {
                    if !locals.contains(local) {
                        locals.push(*local);
                    }
                    let Some(value) = init.take() else { continue };
                    stmt.kind = StmtKind::Assign {
                        place: Place {
                            root: Root::Local(*local),
                            steps: Vec::new(),
                        },
                        op: None,
                        value,
                        mark: plain(),
                        scratch: Scratch::default(),
                    };
                }
                StmtKind::If { then, els, .. } | StmtKind::NativeIf { then, els, .. } => {
                    Self::binding_assignments(&mut then.stmts, locals);
                    Self::binding_assignments(&mut els.stmts, locals);
                }
                _ => {}
            }
            kept.push(stmt);
        }
        *stmts = kept;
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
        let origin = Origin::Made(span(origin));
        // Binding projections and their presence tests must use the same
        // captured path, including optional record/tuple subjects.
        let captured = matches!(&subject.kind,
            ExprKind::Use { place: Place { root: Root::Local(local), steps }, how: Use::Read }
            if steps.is_empty() && self.locals[*local].kind == LocalKind::Temp && !self.locals[*local].changed)
            || self.stays(&subject);
        let subject = if captured {
            subject
        } else {
            self.capture_value(subject, prefix)
        };
        let labels = self
            .labels
            .as_mut()
            .expect("V6: labeled match belongs to a function");
        let label = labels.push(Name::Label(labels.len() as u32 + 1));
        let matched = crate::matching::guard_fallthrough(
            subject,
            arms,
            guards
                .into_iter()
                .map(|prefix| crate::matching::Guard { prefix, exit: None })
                .collect(),
            label,
            crate::matching::PatternTypes {
                types: self.types,
                decls: self.decls,
            },
            origin,
            None,
            self.target == Target::Ts,
        );
        // A newly introduced labeled block must preserve enclosing loop exits.
        let mut matched = vec![matched];
        if !self.loops.is_empty() && matches!(self.target, Target::Rust | Target::Swift) {
            self.header_jumps(&mut matched);
        }
        matched.pop().expect("prepared match")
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
