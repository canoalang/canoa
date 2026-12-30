//! The last forms of a `match` that became a labeled block (`toolchain/ir.md`, section 11.3, step 19):
//!
//! - where the function returns the result, each arm returns its value, so there is no temporary, label or jump;
//! - the subject is the variable itself, when it is an enum in a variable that never changes.
use canoa_base::{FxHashMap, FxHashSet, IdVec, Target};
use canoa_ir::*;

use crate::legalize::{Seen, blocks_mut, walk_names};
use crate::lower::generics::{walk_block, walk_captures};

pub(crate) struct Names<'a> {
    pub(crate) target: Target,
    pub(crate) types: &'a IdVec<TypeId, Type>,
    pub(crate) decls: &'a IdVec<DeclId, TypeDecl>,
    pub(crate) classes: &'a IdVec<TypeId, TypeClass>,
    pub(crate) locals: &'a IdVec<LocalId, Local>,
    /// The locals that code writes after their `let`.
    pub(crate) changed: &'a [bool],
}

pub(crate) fn run(body: &mut Block, names: &Names<'_>) {
    returns(body, names.locals);
    let mut subjects = FxHashMap::default();
    let captured = captured(body);
    names.subjects(body, &captured, &mut subjects);
    if !subjects.is_empty() {
        walk_captures(body, &mut |value| {
            if let ExprKind::Use { place, .. } = &mut value.kind
                && let Root::Local(local) = place.root
                && let Some(subject) = subjects.get(&local)
            {
                place.root = Root::Local(*subject);
            }
        });
    }
}

/// The locals that a function value keeps. The name of a parameter that is a reference on Rust makes its own value.
fn captured(body: &mut Block) -> FxHashSet<LocalId> {
    let mut found = FxHashSet::default();
    walk_block(body, &mut |value| {
        if let ExprKind::FnRef(_, captures) = &value.kind {
            found.extend(captures.iter().filter_map(Expr::whole_local));
        }
    });
    found
}

impl Names<'_> {
    /// Takes away each `const t = subject`.
    fn subjects(
        &self,
        block: &mut Block,
        captured: &FxHashSet<LocalId>,
        found: &mut FxHashMap<LocalId, LocalId>,
    ) {
        block.stmts.retain_mut(|stmt| {
            for body in blocks_mut(stmt) {
                self.subjects(body, captured, found);
            }
            let StmtKind::Let {
                local,
                init: Some(init),
            } = &stmt.kind
            else {
                return true;
            };
            let Some(subject) = init
                .whole_local()
                .filter(|_| !captured.contains(local) && self.is_name(*local, init))
            else {
                return true;
            };
            // A subject can be the temporary of a `match` around this one.
            let subject = found.get(&subject).copied().unwrap_or(subject);
            found.insert(*local, subject);
            false
        });
    }

    fn is_name(&self, local: LocalId, init: &Expr) -> bool {
        let Some(subject) = init.whole_local() else {
            return false;
        };
        let (name, source) = (&self.locals[local], &self.locals[subject]);
        let copied = matches!(
            init.kind,
            ExprKind::Use {
                how: Use::Store(StoreMark::Copy(_)),
                ..
            }
        );
        let class = self.classes[name.ty];
        name.kind == LocalKind::Temp
            && [name.repr, source.repr] == [LocalRepr::Plain; 2]
            && name.ty == source.ty
            && ![local, subject].map(|local| self.changed[local.0 as usize]).contains(&true)
            && !copied
            && matches!(self.types[name.ty], Type::Named { decl, .. }
                if matches!(self.decls[decl].kind, DeclKind::Enum { .. }))
            // On Rust and Swift the temporary can own what the variable gave up.
            && (class == TypeClass::Plain || matches!(self.target, Target::Ts | Target::Kotlin))
    }
}

/// Turns `let t; <a statement that sets t on each path>; return t` into a statement that returns.
fn returns(block: &mut Block, locals: &IdVec<LocalId, Local>) {
    for stmt in &mut block.stmts {
        for body in blocks_mut(stmt) {
            returns(body, locals);
        }
    }
    let [.., last, end] = &mut block.stmts[..] else {
        return;
    };
    let StmtKind::Return(Some(value)) = &end.kind else {
        return;
    };
    let ExprKind::Use {
        how: Use::Store(StoreMark::Plain | StoreMark::Move | StoreMark::Alias),
        ..
    } = value.kind
    else {
        return;
    };
    let Some(result) = value.whole_local() else {
        return;
    };
    let local = &locals[result];
    if local.kind != LocalKind::Temp
        || local.repr != LocalRepr::Plain
        || local.ty != value.ty
        || !ends(std::slice::from_ref(last), result)
    {
        return;
    }
    let mut exits = Exits {
        result,
        labels: Vec::new(),
        found: 0,
        change: false,
    };
    exits.stmt(last, true);
    let declared =
        |stmt: &Stmt| matches!(stmt.kind, StmtKind::Let { local, init: None } if local == result);
    let names: usize = block.stmts.iter().map(|stmt| named(stmt, result)).sum();
    // One more name is the `return`.
    if !block.stmts.iter().any(declared) || names != exits.found + 1 {
        return;
    }
    block.stmts.pop();
    exits.change = true;
    exits.stmts(&mut block.stmts, true);
    block.stmts.retain(|stmt| !declared(stmt));
}

fn named(stmt: &Stmt, local: LocalId) -> usize {
    let mut count = 0;
    walk_names(stmt, &mut |seen| {
        count += usize::from(matches!(seen, Seen::Name(name) if name == local));
    });
    count
}

fn stores(stmt: &Stmt, result: LocalId) -> bool {
    matches!(&stmt.kind, StmtKind::Assign { place, op: None, value, .. }
        if place.root == Root::Local(result) && place.steps.is_empty()
            && !matches!(value.kind, ExprKind::Use { how: Use::Read, .. }))
}

/// Whether each path through the statements stores the result at its end, or jumps.
fn ends(stmts: &[Stmt], result: LocalId) -> bool {
    let Some(last) = stmts.last() else {
        return false;
    };
    match &last.kind {
        StmtKind::Return(_)
        | StmtKind::Break(_)
        | StmtKind::Continue(_)
        | StmtKind::Unreachable => true,
        StmtKind::If { then, els, .. } | StmtKind::NativeIf { then, els, .. } => {
            ends(&then.stmts, result) && ends(&els.stmts, result)
        }
        StmtKind::Match { arms, .. } => arms.iter().all(|arm| ends(&arm.body.stmts, result)),
        StmtKind::Scope(body) | StmtKind::Labeled { body, .. } => ends(&body.stmts, result),
        _ => stores(last, result),
    }
}

struct Exits {
    result: LocalId,
    /// The labels whose end is the `return` of the result.
    labels: Vec<LabelId>,
    /// The stores that the `return` comes after.
    found: usize,
    change: bool,
}

impl Exits {
    fn stmts(&mut self, stmts: &mut Vec<Stmt>, tail: bool) {
        let mut index = 0;
        while index < stmts.len() {
            let last = index + 1 == stmts.len();
            let leaves = matches!(stmts.get(index + 1).map(|next| &next.kind),
                Some(StmtKind::Break(Some(label))) if self.labels.contains(label));
            if stores(&stmts[index], self.result) && (leaves || last && tail) {
                self.found += 1;
                if self.change {
                    if leaves {
                        stmts.remove(index + 1);
                    }
                    let stmt = &mut stmts[index];
                    let StmtKind::Assign { value, .. } =
                        std::mem::replace(&mut stmt.kind, StmtKind::Unreachable)
                    else {
                        unreachable!("a store")
                    };
                    stmt.kind = StmtKind::Return(Some(value));
                }
            } else {
                self.stmt(&mut stmts[index], last && tail);
                if self.change {
                    unlabel(stmts, index);
                }
            }
            index += 1;
        }
    }

    fn stmt(&mut self, stmt: &mut Stmt, tail: bool) {
        match &mut stmt.kind {
            StmtKind::Labeled { label, body } => {
                self.labels.extend(tail.then_some(*label));
                self.stmts(&mut body.stmts, tail);
            }
            StmtKind::Scope(body) => self.stmts(&mut body.stmts, tail),
            StmtKind::If { then, els, .. } | StmtKind::NativeIf { then, els, .. } => {
                self.stmts(&mut then.stmts, tail);
                self.stmts(&mut els.stmts, tail);
            }
            StmtKind::Match { arms, .. } => {
                for arm in arms {
                    self.stmts(&mut arm.body.stmts, tail);
                }
            }
            StmtKind::While { body, .. }
            | StmtKind::ForRange { body, .. }
            | StmtKind::ForEach { body, .. } => self.stmts(&mut body.stmts, false),
            _ => {}
        }
    }
}

/// Puts the statements of a labeled block that nothing leaves by its label in the place of the block.
fn unlabel(stmts: &mut Vec<Stmt>, index: usize) {
    let StmtKind::Labeled { label, body } = &mut stmts[index].kind else {
        return;
    };
    let label = *label;
    let mut left = false;
    for stmt in &body.stmts {
        walk_names(stmt, &mut |seen| {
            left |= matches!(seen, Seen::Start(stmt)
                if matches!(stmt.kind, StmtKind::Break(Some(to)) if to == label));
        });
    }
    if !left {
        let body = std::mem::take(&mut body.stmts);
        stmts.splice(index..=index, body);
    }
}
