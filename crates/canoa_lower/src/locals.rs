//! Step 12's unused-local forms. A discarded initializer still runs when it can act or trap.
use canoa_base::IdVec;
use canoa_ir::*;

pub(crate) fn run(ir: &mut FileIr) {
    let own: Vec<_> = ir
        .items
        .iter()
        .map(|item| {
            matches!(
                &item.kind,
                ItemKind::State(StateCell {
                    init: StateInit::Constant(_),
                    ..
                })
            )
        })
        .collect();
    let others: Vec<_> = ir
        .others
        .iter()
        .map(|(_, item)| matches!(item.kind, OtherKind::State { constant: true, .. }))
        .collect();
    let quiet = Quiet {
        types: &ir.types,
        own,
        others,
    };
    for item in &mut ir.items {
        match &mut item.kind {
            ItemKind::Fn(func) => clean(&mut func.body, &mut func.locals, &quiet),
            ItemKind::State(state) => {
                if let StateInit::Lazy(body) = &mut state.init {
                    clean(body, &mut state.locals, &quiet);
                }
            }
            ItemKind::Main(_) => {}
        }
    }
}
struct Quiet<'a> {
    types: &'a IdVec<TypeId, Type>,
    own: Vec<bool>,
    others: Vec<bool>,
}
impl Quiet<'_> {
    fn expr(&self, value: &Expr) -> bool {
        match &value.kind {
            ExprKind::Lit(_) => true,
            ExprKind::Use { place, .. } => match place.root {
                Root::Local(_) => true,
                Root::State(ItemRef::Own(id)) => self.own[id.0 as usize],
                Root::State(ItemRef::Other(id)) => self.others[id.0 as usize],
            },
            ExprKind::Call(call) => {
                matches!(
                    call.callee,
                    Callee::Intrinsic(
                        Intrinsic::FloatNaN
                            | Intrinsic::FloatInfinity
                            | Intrinsic::FloatConstruct
                            | Intrinsic::StringCount
                    )
                ) && call.args.iter().all(|Arg::Value(value)| self.expr(value))
            }
            ExprKind::Unary { operand, .. } => self.expr(operand),
            ExprKind::Binary {
                op, lhs, rhs, mark, ..
            } => {
                !(self.types[value.ty] == Type::String
                    || self.types[lhs.ty] == Type::Int
                        && mark.proof == Proof::Checked
                        && matches!(
                            op,
                            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Rem | BinOp::Pow
                        ))
                    && self.expr(lhs)
                    && self.expr(rhs)
            }
            ExprKind::And(lhs, rhs) | ExprKind::Or(lhs, rhs) => self.expr(lhs) && self.expr(rhs),
            ExprKind::Cond { cond, then, els } => {
                self.expr(cond) && self.expr(then) && self.expr(els)
            }
            ExprKind::Template(_) => false,
        }
    }
}
fn clean(body: &mut Block, locals: &mut IdVec<LocalId, Local>, quiet: &Quiet<'_>) {
    loop {
        let mut read = vec![false; locals.len()];
        reads(body, &mut read);
        for (index, &read) in read.iter().enumerate() {
            let local = &mut locals[LocalId(index as u32)];
            local.unused = local.kind != LocalKind::Scratch && !read;
        }
        if !prune(body, locals, quiet) {
            break;
        }
    }
    renumber(body, locals);
}
pub(crate) fn renumber(body: &Block, locals: &mut IdVec<LocalId, Local>) {
    let mut next = 0;
    numbers(body, locals, &mut next);
}
fn numbers(body: &Block, locals: &mut IdVec<LocalId, Local>, next: &mut u32) {
    for statement in &body.stmts {
        match &statement.kind {
            StmtKind::Let { local, .. } => {
                if let Name::Temp { n, .. } = &mut locals[*local].name {
                    *next += 1;
                    *n = *next;
                }
            }
            StmtKind::If { then, els, .. } => {
                numbers(then, locals, next);
                numbers(els, locals, next);
            }
            StmtKind::While { body, .. }
            | StmtKind::ForRange { body, .. }
            | StmtKind::Scope(body) => numbers(body, locals, next),
            _ => {}
        }
    }
}
fn read_place(place: &Place, read: &mut [bool]) {
    if let Root::Local(local) = place.root {
        read[local.0 as usize] = true;
    }
}
fn read_expr(value: &Expr, read: &mut [bool]) {
    match &value.kind {
        ExprKind::Use { place, .. } => read_place(place, read),
        ExprKind::Call(call) => {
            for Arg::Value(value) in &call.args {
                read_expr(value, read);
            }
        }
        ExprKind::Unary { operand, .. } => read_expr(operand, read),
        ExprKind::Binary { lhs, rhs, .. } | ExprKind::And(lhs, rhs) | ExprKind::Or(lhs, rhs) => {
            read_expr(lhs, read);
            read_expr(rhs, read);
        }
        ExprKind::Cond { cond, then, els } => {
            read_expr(cond, read);
            read_expr(then, read);
            read_expr(els, read);
        }
        ExprKind::Template(template) => {
            for part in &template.parts {
                if let TemplatePart::Hole(value) = part {
                    read_expr(value, read);
                }
            }
        }
        ExprKind::Lit(_) => {}
    }
}
fn reads(body: &Block, read: &mut [bool]) {
    for statement in &body.stmts {
        match &statement.kind {
            StmtKind::Let {
                init: Some(value), ..
            }
            | StmtKind::Return(Some(value))
            | StmtKind::Expr(value)
            | StmtKind::Drop(value) => read_expr(value, read),
            StmtKind::Assign {
                place, value, op, ..
            } => {
                if op.is_some() {
                    read_place(place, read);
                }
                read_expr(value, read);
            }
            StmtKind::If { cond, then, els } => {
                read_expr(cond, read);
                reads(then, read);
                reads(els, read);
            }
            StmtKind::While { cond, body, .. } => {
                read_expr(cond, read);
                reads(body, read);
            }
            StmtKind::ForRange { range, body, .. } => {
                read_expr(&range.from, read);
                read_expr(&range.to, read);
                reads(body, read);
            }
            StmtKind::Scope(body) => reads(body, read),
            _ => {}
        }
    }
}
fn prune(body: &mut Block, locals: &IdVec<LocalId, Local>, quiet: &Quiet<'_>) -> bool {
    let mut changed = false;
    body.stmts = std::mem::take(&mut body.stmts)
        .into_iter()
        .filter_map(|mut statement| {
            let unused = match &statement.kind {
                StmtKind::Let { local, .. } => locals[*local].unused,
                StmtKind::Assign {
                    place:
                        Place {
                            root: Root::Local(local),
                        },
                    op: None,
                    ..
                } => locals[*local].unused,
                _ => false,
            };
            if unused {
                changed = true;
                let value = match statement.kind {
                    StmtKind::Let { init, .. } => init,
                    StmtKind::Assign { value, .. } => Some(value),
                    _ => unreachable!("unused local write"),
                };
                return value.filter(|value| !quiet.expr(value)).map(|value| Stmt {
                    kind: StmtKind::Drop(value),
                    ..statement
                });
            }
            match &mut statement.kind {
                StmtKind::If { then, els, .. } => {
                    changed |= prune(then, locals, quiet);
                    changed |= prune(els, locals, quiet);
                }
                StmtKind::While { body, .. }
                | StmtKind::ForRange { body, .. }
                | StmtKind::Scope(body) => changed |= prune(body, locals, quiet),
                _ => {}
            }
            Some(statement)
        })
        .collect();
    changed
}
