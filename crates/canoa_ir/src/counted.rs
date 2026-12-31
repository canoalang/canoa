//! The lists that a function gives in an `Rc` on Rust (`toolchain/ir.md`, section 11.3, step 20).
use canoa_base::FxHashSet;

use crate::*;

/// The locals of the body whose value something can change, take or keep: a local that is not here is only read, so a
/// reference can stand for its value.
pub fn taken_locals(body: &Block) -> FxHashSet<LocalId> {
    let mut found = FxHashSet::default();
    let mut take = |place: &Place| {
        if let Root::Local(local) = place.root {
            found.insert(local);
        }
    };
    let used = |value: &Expr, take: &mut dyn FnMut(&Place)| {
        if let ExprKind::Use { place, .. } = &value.kind {
            take(place);
        }
    };
    walk::each_expr(body, &mut |value| match &value.kind {
        ExprKind::Use { place, how }
            if !matches!(
                how,
                Use::Read | Use::Store(StoreMark::Plain | StoreMark::Alias | StoreMark::Copy(_))
            ) =>
        {
            take(place);
        }
        ExprKind::Call(call) => {
            for arg in &call.args {
                match arg {
                    Arg::Mut(place, _) => take(place),
                    // A generic function takes a `&T` of the whole value.
                    Arg::Value(value)
                        if !call.type_args.is_empty() && matches!(call.callee, Callee::Fn(_)) =>
                    {
                        used(value, &mut take);
                    }
                    Arg::Value(_) => {}
                }
            }
        }
        ExprKind::FnRef(_, captures) => {
            captures.iter().for_each(|value| used(value, &mut take));
        }
        ExprKind::Match { subject, .. } => used(subject, &mut take),
        _ => {}
    });
    let mut blocks = vec![body];
    while let Some(block) = blocks.pop() {
        for stmt in &block.stmts {
            match &stmt.kind {
                StmtKind::Assign { place, .. } => take(place),
                StmtKind::Match { subject, .. } => used(subject, &mut take),
                StmtKind::ForEach { over, kind, .. } if *kind != LoopKind::View => {
                    used(over, &mut take);
                }
                _ => {}
            }
            blocks.extend(walk::child_blocks(stmt));
            for value in walk::statement_values(stmt) {
                blocks.extend(walk::expr_blocks(value));
            }
        }
    }
    found
}

/// The function of the file that the value calls.
pub fn called_own(value: &Expr) -> Option<ItemId> {
    match value.kind.callee() {
        Some(Callee::Fn(ItemRef::Own(id))) => Some(*id),
        _ => None,
    }
}

impl Place {
    /// Whether Rust can take a new count of the last part, a field, through a reference to what holds it.
    pub fn counted_holders(&self) -> bool {
        matches!(self.root, Root::Local(_))
            && matches!(self.steps.last(), Some(Step::Field(_)))
            && (self.steps.iter()).all(|step| {
                matches!(
                    step,
                    Step::Field(_) | Step::Unwrap { .. } | Step::Index { .. } | Step::Elem(_)
                )
            })
    }
}
