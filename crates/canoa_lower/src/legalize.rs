use crate::Caps;
use canoa_base::{FxHashMap, IdVec, Span, Target};
use canoa_ir::*;

pub(crate) fn legalize(input: &FileIr, caps: &Caps) -> FileIr {
    let mut ir = input.clone();
    let types = ir.types.clone();
    for index in 0..ir.decls.len() {
        let declaration = &mut ir.decls[DeclId(index as u32)];
        declaration.native.rust_clone = caps.target == Target::Rust;
    }
    for item in &mut ir.items {
        if let ItemKind::Derived(derived) = &mut item.kind {
            derived.native = derived.kind == DerivedKind::Copy
                && matches!(caps.target, Target::Rust | Target::Swift);
        }
        match &mut item.kind {
            ItemKind::Fn(func) | ItemKind::Derived(canoa_ir::Derived { func, .. }) => {
                let mut pass = Pass {
                    target: caps.target,
                    types: &types,
                    locals: &mut func.locals,
                    next: 0,
                    loop_places: FxHashMap::default(),
                };
                pass.next = pass
                    .locals
                    .iter()
                    .filter_map(|(_, l)| {
                        if let Name::Temp { n, .. } = l.name {
                            Some(n)
                        } else {
                            None
                        }
                    })
                    .max()
                    .unwrap_or(0);
                pass.block(&mut func.body);
                pass.finish(&mut func.body);
            }
            ItemKind::State(state) => match &mut state.init {
                StateInit::Constant(expr) => {
                    let mut pass = Pass {
                        target: caps.target,
                        types: &types,
                        locals: &mut state.locals,
                        next: 0,
                        loop_places: FxHashMap::default(),
                    };
                    let mut prefix = Vec::new();
                    pass.expr(expr, &mut prefix);
                    assert!(
                        prefix.is_empty(),
                        "a plain constant needs no runtime statements"
                    );
                }
                StateInit::Lazy(body) => {
                    let mut pass = Pass {
                        target: caps.target,
                        types: &types,
                        locals: &mut state.locals,
                        next: 0,
                        loop_places: FxHashMap::default(),
                    };
                    pass.block(body);
                    pass.finish(body);
                }
            },
            ItemKind::Main(_) | ItemKind::Type(_) => {}
        }
    }
    for index in 0..ir.others.len() {
        if let OtherKind::Derived(derived) = &mut ir.others[OtherId(index as u32)].kind {
            derived.native = derived.kind == DerivedKind::Copy
                && matches!(caps.target, Target::Rust | Target::Swift);
        }
    }
    crate::locals::run(&mut ir, !caps.code_after_never);
    crate::cleanup::run(&mut ir, caps.target);
    ir.legal_for = Some(caps.target);
    ir
}
struct Pass<'a> {
    target: Target,
    types: &'a IdVec<TypeId, Type>,
    locals: &'a mut IdVec<LocalId, Local>,
    next: u32,
    loop_places: FxHashMap<LocalId, Place>,
}
impl Pass<'_> {
    fn capture(&mut self, value: Expr, prefix: &mut Vec<Stmt>) -> Expr {
        if crate::lower::stable_read(&value) {
            return value;
        }
        self.next += 1;
        let ty = value.ty;
        let origin = Origin::Made(span(value.origin));
        let local = self.locals.push(Local {
            name: Name::Temp {
                prefix: TempPrefix::T,
                n: self.next,
            },
            ty,
            kind: LocalKind::Temp,
            repr: LocalRepr::Plain,
            changed: false,
            unused: false,
            counter: None,
            origin,
        });
        prefix.push(statement(
            StmtKind::Let {
                local,
                init: Some(value),
            },
            origin,
        ));
        Expr {
            kind: ExprKind::Use {
                place: Place {
                    root: Root::Local(local),
                    steps: Vec::new(),
                },
                how: Use::Read,
            },
            ty,
            origin,
        }
    }
    fn scratch(&mut self, ty: TypeId, prefix: TempPrefix, origin: Origin) -> LocalId {
        self.next += 1;
        self.locals.push(Local {
            name: Name::Temp {
                prefix,
                n: self.next,
            },
            ty,
            kind: LocalKind::Scratch,
            repr: LocalRepr::Plain,
            changed: true,
            unused: false,
            counter: None,
            origin: Origin::Made(span(origin)),
        })
    }
    fn block(&mut self, block: &mut Block) {
        let mut result = Vec::new();
        for mut statement in std::mem::take(&mut block.stmts) {
            let mut prefix = Vec::new();
            if !matches!(self.target, Target::Rust | Target::Kotlin)
                && let StmtKind::ForEach {
                    label,
                    binding: LoopBinding::One(local),
                    over,
                    kind: LoopKind::Mut(MutPass::InPlace),
                    body,
                    ..
                } = &mut statement.kind
            {
                self.expr(over, &mut prefix);
                let replacement = self.indexed_mut_loop(
                    *label,
                    *local,
                    over.clone(),
                    std::mem::take(body),
                    statement.origin,
                    &mut prefix,
                );
                statement.kind = replacement;
                result.extend(prefix);
                result.push(statement);
                continue;
            }
            match &mut statement.kind {
                StmtKind::Let {
                    init: Some(expr), ..
                }
                | StmtKind::Expr(expr)
                | StmtKind::Drop(expr)
                | StmtKind::Return(Some(expr)) => self.expr(expr, &mut prefix),
                StmtKind::Assign { place, value, .. } => {
                    self.indices(place, &mut prefix);
                    self.expr(value, &mut prefix);
                }
                StmtKind::If { cond, then, els } => {
                    self.expr(cond, &mut prefix);
                    self.block(then);
                    self.block(els);
                }
                StmtKind::While { cond, body, .. } => {
                    self.expr(cond, &mut prefix);
                    self.block(body);
                }
                StmtKind::ForRange { range, body, .. } => {
                    self.expr(&mut range.from, &mut prefix);
                    self.expr(&mut range.to, &mut prefix);
                    self.block(body);
                }
                StmtKind::ForEach { over, body, .. } => {
                    self.expr(over, &mut prefix);
                    self.block(body);
                }
                StmtKind::Scope(body) => self.block(body),
                _ => {}
            }
            // An unused declaration still evaluates its initializer, in its original order.

            result.extend(prefix);
            result.push(statement);
        }
        block.stmts = result;
    }
    fn indexed_mut_loop(
        &mut self,
        label: Option<LabelId>,
        binding: LocalId,
        over: Expr,
        mut body: Block,
        origin: Origin,
        prefix: &mut Vec<Stmt>,
    ) -> StmtKind {
        let ExprKind::Use { mut place, .. } = over.kind.clone() else {
            unreachable!("mutable array place")
        };
        let int = self
            .types
            .iter()
            .find_map(|(ty, kind)| (*kind == Type::Int).then_some(ty))
            .expect("integer type");
        let length = Expr {
            origin,
            ty: int,
            kind: ExprKind::Call(Call {
                callee: Callee::Intrinsic(Intrinsic::ArrayLength),
                type_args: Vec::new(),
                hidden: Vec::new(),
                args: vec![Arg::Value(over)],
                mark: OpMark {
                    proof: Proof::NoCheck,
                    zero_test: false,
                    non_negative: false,
                    in_index: false,
                },
                fit_test: false,
                scratch: Scratch::default(),
            }),
        };
        let end = self.capture(length, prefix);
        self.next += 1;
        let counter = self.locals.push(Local {
            name: Name::Temp {
                prefix: TempPrefix::I,
                n: self.next,
            },
            ty: int,
            kind: LocalKind::LoopVar,
            repr: LocalRepr::Plain,
            changed: false,
            unused: false,
            counter: Some(CounterMark::Counter64),
            origin: Origin::Made(span(origin)),
        });
        place.steps.push(Step::Index {
            index: Box::new(Expr {
                origin,
                ty: int,
                kind: ExprKind::Use {
                    place: Place {
                        root: Root::Local(counter),
                        steps: Vec::new(),
                    },
                    how: Use::Read,
                },
            }),
            check: IndexCheck {
                elem_may_be_null: matches!(self.types[self.locals[binding].ty], Type::Optional(_)),
            },
        });
        self.locals[binding].kind = LocalKind::Const;
        body.stmts.insert(
            0,
            statement(
                StmtKind::Scope(Block {
                    stmts: vec![statement(
                        StmtKind::Let {
                            local: binding,
                            init: None,
                        },
                        origin,
                    )],
                }),
                origin,
            ),
        );
        let previous = self.loop_places.insert(binding, place);
        self.block(&mut body);
        self.loop_places.remove(&binding);
        if let Some(previous) = previous {
            self.loop_places.insert(binding, previous);
        }
        StmtKind::ForRange {
            label,
            counter,
            range: RangeExpr {
                from: Box::new(Expr {
                    origin,
                    ty: int,
                    kind: ExprKind::Lit(Lit::Int(0)),
                }),
                to: Box::new(end),
                closed: false,
            },
            body,
        }
    }
    fn finish(&mut self, body: &mut Block) {
        let mut declarations: Vec<_> = self
            .locals
            .iter()
            .filter(|(_, l)| l.kind == LocalKind::Scratch)
            .map(|(local, l)| statement(StmtKind::Let { local, init: None }, l.origin))
            .collect();
        declarations.append(&mut body.stmts);
        body.stmts = declarations;
        crate::locals::renumber(body, self.locals);
    }
    fn indices(&mut self, place: &mut Place, prefix: &mut Vec<Stmt>) {
        if let Root::Local(local) = place.root
            && let Some(alias) = self.loop_places.get(&local)
        {
            let mut rewritten = alias.clone();
            rewritten.steps.append(&mut place.steps);
            *place = rewritten;
        }
        crate::lower::check_indexed_unwraps(place);
        for index in place.indices_mut() {
            self.expr(index, prefix);
            *index = self.capture(index.clone(), prefix);
        }
    }
    fn expr(&mut self, expr: &mut Expr, prefix: &mut Vec<Stmt>) {
        if self.target == Target::Rust
            && let ExprKind::Binary {
                op: BinOp::Add,
                lhs,
                rhs,
                ..
            } = &expr.kind
            && self.types[lhs.ty] == Type::String
        {
            expr.kind = ExprKind::Template(Template {
                parts: vec![
                    TemplatePart::Hole((**lhs).clone()),
                    TemplatePart::Hole((**rhs).clone()),
                ],
                scratch: Scratch::default(),
            });
        }
        if let ExprKind::Use { place, .. } = &mut expr.kind {
            self.indices(place, prefix);
        }
        let logic_or = matches!(expr.kind, ExprKind::Or(..));
        match &mut expr.kind {
            ExprKind::Array(parts) => {
                for part in parts {
                    self.expr(part.value_mut(), prefix);
                }
            }
            ExprKind::Tuple(parts) => {
                for part in parts {
                    self.expr(part, prefix);
                }
            }
            ExprKind::Record { fields, .. } => {
                let reorder = matches!(self.target, Target::Ts | Target::Swift)
                    && fields.windows(2).any(|pair| pair[0].field > pair[1].field);
                for field in fields.iter_mut() {
                    self.expr(&mut field.value, prefix);
                    let stable = match &field.value.kind {
                        ExprKind::Lit(_) => true,
                        ExprKind::Use {
                            place:
                                Place {
                                    root: Root::Local(local),
                                    steps,
                                },
                            ..
                        } => steps.is_empty() && self.locals[*local].kind == LocalKind::Temp,
                        _ => false,
                    };
                    if reorder && !stable {
                        let value = field.value.clone();
                        let ty = value.ty;
                        let origin = Origin::Made(span(value.origin));
                        self.next += 1;
                        let local = self.locals.push(Local {
                            name: Name::Temp {
                                prefix: TempPrefix::T,
                                n: self.next,
                            },
                            ty,
                            kind: LocalKind::Temp,
                            repr: LocalRepr::Plain,
                            changed: false,
                            unused: false,
                            counter: None,
                            origin,
                        });
                        prefix.push(statement(
                            StmtKind::Let {
                                local,
                                init: Some(value),
                            },
                            origin,
                        ));
                        field.value = Expr {
                            kind: ExprKind::Use {
                                place: Place {
                                    root: Root::Local(local),
                                    steps: Vec::new(),
                                },
                                how: Use::Store(
                                    if matches!(
                                        self.types[ty],
                                        Type::Named { .. }
                                            | Type::Shape { .. }
                                            | Type::Tuple(_)
                                            | Type::String
                                    ) {
                                        StoreMark::Move
                                    } else {
                                        StoreMark::Plain
                                    },
                                ),
                            },
                            ty,
                            origin,
                        };
                    }
                }
                if reorder {
                    fields.sort_by_key(|field| field.field);
                }
            }
            ExprKind::Call(call) => {
                for arg in &mut call.args {
                    match arg {
                        Arg::Value(value) => self.expr(value, prefix),
                        Arg::Mut(place, _) => self.indices(place, prefix),
                    }
                }
                if self.target == Target::Ts
                    && matches!(call.callee, Callee::Intrinsic(Intrinsic::IntDiv))
                {
                    let a = call.args.first().and_then(Arg::as_value).map(|e| e.ty);
                    let b = call.args.get(1).and_then(Arg::as_value).map(|e| e.ty);
                    if let Some(ty) = a {
                        call.scratch.x = Some(self.scratch(ty, TempPrefix::T, expr.origin));
                    }
                    if let Some(ty) = b {
                        call.scratch.y = Some(self.scratch(ty, TempPrefix::T, expr.origin));
                    }
                }
            }
            ExprKind::Unary { operand, .. } => self.expr(operand, prefix),
            ExprKind::Unwrap { operand, proved } => {
                self.expr(operand, prefix);
                if matches!(&operand.kind, ExprKind::Use { place, .. } if place.indices().next().is_some())
                {
                    *proved = false;
                }
            }
            ExprKind::Binary {
                op,
                lhs,
                rhs,
                mark,
                scratch,
            } => {
                self.expr(lhs, prefix);
                self.expr(rhs, prefix);
                if self.target == Target::Ts && self.types[lhs.ty] == Type::Int {
                    if mark.proof == Proof::Checked
                        && matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul)
                    {
                        scratch.t = Some(self.scratch(lhs.ty, TempPrefix::T, expr.origin));
                    }
                    if *op == BinOp::Mul {
                        scratch.p = Some(self.scratch(lhs.ty, TempPrefix::T, expr.origin));
                    }
                    if matches!(op, BinOp::Mul | BinOp::Rem | BinOp::Pow) {
                        scratch.x = Some(self.scratch(lhs.ty, TempPrefix::T, expr.origin));
                        scratch.y = Some(self.scratch(rhs.ty, TempPrefix::T, expr.origin));
                    }
                }
            }
            ExprKind::Coalesce(left, right) => {
                self.expr(left, prefix);
                let mut branch = Vec::new();
                let leave = if !crate::caps(self.target).exit_in_expr
                    && let ExprKind::Exit(exit) = &mut right.kind
                {
                    Some(match exit {
                        Exit::Return(value) => {
                            if let Some(value) = value {
                                self.expr(value, &mut branch);
                            }
                            StmtKind::Return(value.take().map(|value| *value))
                        }
                        Exit::Break(label) => StmtKind::Break(*label),
                        Exit::Continue(label) => StmtKind::Continue(*label),
                    })
                } else {
                    self.expr(right, &mut branch);
                    (self.target == Target::Swift && self.types[right.ty] == Type::Never)
                        .then(|| StmtKind::Expr((**right).clone()))
                };
                let Some(leave) = leave else {
                    assert!(
                        branch.is_empty(),
                        "lowering hoists effects inside lazy branches"
                    );
                    return;
                };
                let mut source = (**left).clone();
                let source_how = if crate::lower::stable_place(&source) {
                    let ExprKind::Use { how, .. } = &mut source.kind else {
                        unreachable!()
                    };
                    Some(std::mem::replace(how, Use::Read))
                } else {
                    None
                };
                let captured = self.capture(source, prefix);
                branch.push(statement(leave, right.origin));
                let boolean = self
                    .types
                    .iter()
                    .find_map(|(id, ty)| (*ty == Type::Bool).then_some(id))
                    .expect("bool type");
                let origin = Origin::Made(span(expr.origin));
                let cond = Expr {
                    kind: ExprKind::Binary {
                        op: BinOp::Eq,
                        lhs: Box::new(captured.clone()),
                        rhs: Box::new(Expr {
                            kind: ExprKind::Lit(Lit::Null),
                            ty: captured.ty,
                            origin,
                        }),
                        mark: plain(),
                        scratch: Scratch::default(),
                    },
                    ty: boolean,
                    origin,
                };
                prefix.push(statement(
                    StmtKind::If {
                        cond,
                        then: Block { stmts: branch },
                        els: Block::default(),
                    },
                    origin,
                ));
                let Type::Optional(inner) = self.types[captured.ty] else {
                    unreachable!("optional exit receiver")
                };
                let ExprKind::Use { mut place, how } = captured.kind else {
                    unreachable!()
                };
                place.steps.push(Step::Unwrap { proved: true });
                expr.kind = ExprKind::Use {
                    place,
                    how: source_how.unwrap_or(how),
                };
                expr.ty = inner;
            }
            ExprKind::Exit(Exit::Return(Some(value))) => self.expr(value, prefix),
            ExprKind::And(left, right) | ExprKind::Or(left, right) => {
                self.expr(left, prefix);
                let mut later = Vec::new();
                self.expr(right, &mut later);
                if self.target == Target::Swift && self.types[right.ty] == Type::Never {
                    if let ExprKind::Lit(Lit::Bool(value)) = left.kind {
                        if value == logic_or {
                            *expr = (**left).clone();
                        } else {
                            prefix.extend(later);
                            *expr = (**right).clone();
                        }
                        return;
                    }
                    let captured = self.capture((**left).clone(), prefix);
                    let origin = Origin::Made(span(expr.origin));
                    let cond = if logic_or {
                        Expr {
                            kind: ExprKind::Unary {
                                op: UnOp::Not,
                                operand: Box::new(captured.clone()),
                                mark: plain(),
                                scratch: Scratch::default(),
                            },
                            ty: captured.ty,
                            origin,
                        }
                    } else {
                        captured.clone()
                    };
                    later.push(statement(StmtKind::Expr((**right).clone()), right.origin));
                    prefix.push(statement(
                        StmtKind::If {
                            cond,
                            then: Block { stmts: later },
                            els: Block::default(),
                        },
                        origin,
                    ));
                    *expr = captured;
                    return;
                }
                assert!(
                    later.is_empty(),
                    "lowering hoists effects inside lazy branches"
                );
            }
            ExprKind::Cond { cond, then, els } => {
                self.expr(cond, prefix);
                let mut a = Vec::new();
                let mut b = Vec::new();
                self.expr(then, &mut a);
                self.expr(els, &mut b);
                assert!(
                    a.is_empty() && b.is_empty(),
                    "lowering hoists nontrivial branch expressions"
                );
            }
            ExprKind::Template(template) => {
                for part in &mut template.parts {
                    if let TemplatePart::Hole(hole) = part {
                        self.expr(hole, prefix);
                    }
                }
                if self.target == Target::Rust {
                    template.scratch.s = Some(self.scratch(expr.ty, TempPrefix::S, expr.origin));
                }
                if self.target == Target::Swift {
                    self.next += 1;
                    let origin = Origin::Made(span(expr.origin));
                    let writer = self.locals.push(Local {
                        name: Name::Temp {
                            prefix: TempPrefix::W,
                            n: self.next,
                        },
                        ty: expr.ty,
                        kind: LocalKind::Temp,
                        repr: LocalRepr::Builder,
                        changed: true,
                        unused: false,
                        counter: None,
                        origin,
                    });
                    prefix.push(statement(
                        StmtKind::Let {
                            local: writer,
                            init: Some(Expr {
                                kind: ExprKind::Lit(Lit::Str("".into())),
                                ty: expr.ty,
                                origin,
                            }),
                        },
                        origin,
                    ));
                    prefix.push(statement(
                        StmtKind::Assign {
                            place: Place {
                                steps: Vec::new(),
                                root: Root::Local(writer),
                            },
                            op: Some(AssignOp::Add),
                            value: expr.clone(),
                            mark: plain(),
                            scratch: Scratch::default(),
                        },
                        origin,
                    ));
                    expr.kind = ExprKind::Use {
                        place: Place {
                            steps: Vec::new(),
                            root: Root::Local(writer),
                        },
                        how: Use::Store(StoreMark::Move),
                    };
                }
            }
            _ => {}
        }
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
fn span(origin: Origin) -> Span {
    match origin {
        Origin::Source(s) | Origin::Made(s) | Origin::Raw(s) | Origin::Host(s) => s,
    }
}
