//! `m.set(k, E[m.get(k)])` with one key: one hash lookup on Rust and Swift (TGT3; rust.md row 193, swift.md
//! section 7.6, CD-swift-29).
use canoa_base::IdVec;

use crate::*;

/// The statements of one map update: `start` is the read of the map and `end` the write. The statements before
/// `start` are copies of the key, which the update does not need.
pub struct MapUpdate {
    pub start: usize,
    pub end: usize,
    /// The key, read once.
    pub key: LocalId,
    /// The local of the read.
    pub got: LocalId,
    /// The local of the new value.
    pub last: LocalId,
    pub value_ty: TypeId,
}

/// The update that `stmts` starts with: at most two copies of the key (one for the read, one for the write), the
/// read, the bindings that compute the new value from it with pure operations, and the write. The map and the key
/// are whole locals, the value of the map is not optional, and no binding is named after the write.
pub fn map_update(
    stmts: &[Stmt],
    locals: &IdVec<LocalId, Local>,
    types: &IdVec<TypeId, Type>,
) -> Option<MapUpdate> {
    let bind = |stmt| bound(stmt, locals);
    let get = |value: &Expr| match &value.kind {
        ExprKind::Call(call) if matches!(call.callee, Callee::Intrinsic(Intrinsic::MapGet)) => {
            Some((
                whole(value_arg(call, 0)?)?,
                whole(value_arg(call, 1)?)?,
                value_arg(call, 0)?.ty,
            ))
        }
        _ => None,
    };
    let start = (0..3).find(|&i| {
        stmts
            .get(i)
            .and_then(bind)
            .is_some_and(|(_, init)| get(init).is_some())
    })?;
    let copies = (stmts[..start].iter())
        .map(|stmt| bind(stmt).and_then(|(local, init)| Some((Root::Local(local), whole(init)?))))
        .collect::<Option<Vec<_>>>()?;
    let resolve = |root| {
        copies
            .iter()
            .find(|(copy, _)| *copy == root)
            .map_or(root, |(_, of)| *of)
    };
    let (got, read) = bind(&stmts[start])?;
    let (map, read_key, map_ty) = get(read)?;
    let key = resolve(read_key);
    let Type::Map(_, value_ty) = &types[map_ty] else {
        return None;
    };
    if matches!(types[*value_ty], Type::Optional(_)) {
        return None;
    }
    let mut end = start + 1;
    let mut last = got;
    while let Some((local, init)) = stmts.get(end).and_then(bind)
        && pure(init, map, key)
    {
        last = local;
        end += 1;
    }
    let StmtKind::Expr(Expr {
        kind: ExprKind::Call(call),
        ..
    }) = &stmts.get(end)?.kind
    else {
        return None;
    };
    let (Callee::Intrinsic(Intrinsic::MapSet), Some(Arg::Mut(target, _))) =
        (&call.callee, call.args.first())
    else {
        return None;
    };
    let write_key = whole(value_arg(call, 1)?)?;
    let fits = target.root == map
        && target.steps.is_empty()
        && resolve(write_key) == key
        && key != map
        && copies
            .iter()
            .all(|(copy, _)| [read_key, write_key].contains(copy) && *copy != key)
        && whole(value_arg(call, 2)?)? == Root::Local(last)
        && last != got;
    let Root::Local(key) = key else {
        return None;
    };
    let mut bound_locals = stmts[..end].iter().filter_map(bind).map(|(local, _)| local);
    (fits && !bound_locals.any(|local| mentions(&stmts[end + 1..], local))).then_some(MapUpdate {
        start,
        end,
        key,
        got,
        last,
        value_ty: *value_ty,
    })
}

/// Whether a statement of `stmts` names `local`.
pub fn mentions(stmts: &[Stmt], local: LocalId) -> bool {
    fn names(value: &Expr, local: LocalId) -> bool {
        let here = match &value.kind {
            ExprKind::Use { place, .. } => place.root == Root::Local(local),
            ExprKind::Call(call) => (call.args.iter())
                .any(|arg| matches!(arg, Arg::Mut(place, _) if place.root == Root::Local(local))),
            _ => false,
        };
        here || walk::children(value, true)
            .into_iter()
            .any(|child| names(child, local))
    }
    stmts.iter().any(|stmt| {
        matches!(&stmt.kind, StmtKind::Assign { place, .. } if place.root == Root::Local(local))
            || walk::statement_values(stmt)
                .into_iter()
                .any(|value| names(value, local))
            || walk::child_blocks(stmt)
                .into_iter()
                .any(|block| mentions(&block.stmts, local))
    })
}

/// A `let` of a local that is never changed and is used.
fn bound<'s>(stmt: &'s Stmt, locals: &IdVec<LocalId, Local>) -> Option<(LocalId, &'s Expr)> {
    match &stmt.kind {
        StmtKind::Let {
            local,
            init: Some(init),
        } if !locals[*local].changed && !locals[*local].unused => Some((*local, init)),
        _ => None,
    }
}

/// A whole local.
fn whole(value: &Expr) -> Option<Root> {
    match &value.kind {
        ExprKind::Use { place, .. }
            if place.steps.is_empty() && matches!(place.root, Root::Local(_)) =>
        {
            Some(place.root)
        }
        _ => None,
    }
}

fn value_arg(call: &Call, index: usize) -> Option<&Expr> {
    match call.args.get(index)? {
        Arg::Value(value) => Some(value),
        _ => None,
    }
}

/// A value that reads no part of the map, changes nothing, makes no alias and does not move the key, so the update
/// may compute it while it holds the map.
fn pure(value: &Expr, map: Root, key: Root) -> bool {
    let here = match &value.kind {
        ExprKind::Lit(_)
        | ExprKind::Binary { .. }
        | ExprKind::Unary { .. }
        | ExprKind::Coalesce(..)
        | ExprKind::Unwrap { .. } => true,
        ExprKind::Use { place, how } => {
            place.root != map
                && matches!(place.root, Root::Local(_))
                && *how != Use::Store(StoreMark::Alias)
                && (place.root != key || *how != Use::Store(StoreMark::Move))
        }
        ExprKind::Call(call) => {
            matches!(call.callee, Callee::Intrinsic(key) if info(key).effect != Effect::Effect)
                && call.args.iter().all(|arg| matches!(arg, Arg::Value(_)))
        }
        _ => false,
    };
    here && walk::children(value, true)
        .into_iter()
        .all(|child| pure(child, map, key))
}
