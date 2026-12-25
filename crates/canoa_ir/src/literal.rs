//! Literal data: a value that has no effect and reads no name, so the time when it is made cannot be seen.

use canoa_base::{FxHashMap, FxHashSet, IdVec, Short};

use crate::*;

/// Whether a value of this kind is literal data when its parts are.
fn can_be_data(value: &Expr) -> bool {
    match &value.kind {
        ExprKind::Lit(_)
        | ExprKind::Array(_)
        | ExprKind::Tuple(_)
        | ExprKind::Variant { .. }
        | ExprKind::Record { .. } => true,
        ExprKind::FnRef(_, captures) => captures.is_empty(),
        ExprKind::Call(call) => matches!(
            call.callee,
            Callee::Intrinsic(
                Intrinsic::MapConstruct
                    | Intrinsic::MapConstructEntries
                    | Intrinsic::SetConstruct
                    | Intrinsic::SetConstructValues
            )
        ),
        _ => false,
    }
}

pub fn is_data(value: &Expr) -> bool {
    can_be_data(value) && walk::children(value, true).into_iter().all(is_data)
}

fn data_parts(value: &mut Expr) -> Short<&mut Expr> {
    match &mut value.kind {
        ExprKind::Array(parts) => (parts.iter_mut())
            .map(|part| match part {
                ArrayPart::Elem(value) | ArrayPart::Spread(value) => value,
            })
            .collect(),
        ExprKind::Tuple(parts) | ExprKind::Variant { payload: parts, .. } => {
            parts.iter_mut().collect()
        }
        ExprKind::Record { fields, .. } => {
            fields.iter_mut().map(|field| &mut field.value).collect()
        }
        ExprKind::Call(call) => (call.args.iter_mut())
            .filter_map(|arg| match arg {
                Arg::Value(value) => Some(value),
                Arg::Mut(..) => None,
            })
            .collect(),
        _ => Short::default(),
    }
}

/// Puts the literal data that lowering holds in a local back at its one use, inside other literal data or as the value
/// of a statement. The result is the number of these locals.
pub fn fold_data(
    body: &mut Block,
    locals: &IdVec<LocalId, Local>,
    types: &IdVec<TypeId, Type>,
) -> usize {
    let mut named = FxHashMap::default();
    walk::each_expr(body, &mut |value| {
        let mut name = |place: &Place| {
            if let Root::Local(local) = place.root {
                *named.entry(local).or_insert(0) += 1;
            }
        };
        match &value.kind {
            ExprKind::Use { place, .. } => name(place),
            ExprKind::Call(call) => {
                for arg in &call.args {
                    if let Arg::Mut(place, _) = arg {
                        name(place);
                    }
                }
                if let Callee::Local(local) = call.callee {
                    *named.entry(local).or_insert(0) += 1;
                }
            }
            _ => {}
        }
    });
    let once = (named.into_iter())
        .filter(|&(local, count)| count == 1 && !locals[local].changed)
        .map(|(local, _)| local)
        .collect();
    let mut fold = Fold {
        types,
        once,
        used: FxHashSet::default(),
    };
    fold.block(body, &mut FxHashMap::default());
    fold.used.len()
}

struct Fold<'a> {
    types: &'a IdVec<TypeId, Type>,
    /// The locals that never change and have one use.
    once: FxHashSet<LocalId>,
    used: FxHashSet<LocalId>,
}

impl Fold<'_> {
    fn block(&mut self, block: &mut Block, held: &mut FxHashMap<LocalId, Expr>) {
        for stmt in &mut block.stmts {
            match &mut stmt.kind {
                StmtKind::Let {
                    local,
                    init: Some(value),
                } => {
                    if self.put_back(value, held) && self.once.contains(local) {
                        held.insert(*local, value.clone());
                    }
                }
                StmtKind::Return(Some(value)) | StmtKind::Assign { value, .. } => {
                    self.put_back(value, held);
                }
                StmtKind::Scope(body) => self.block(body, held),
                StmtKind::Labeled { body, .. }
                | StmtKind::While { body, .. }
                | StmtKind::ForRange { body, .. }
                | StmtKind::ForEach { body, .. } => self.block(body, &mut FxHashMap::default()),
                StmtKind::If { then, els, .. } => {
                    self.block(then, &mut FxHashMap::default());
                    self.block(els, &mut FxHashMap::default());
                }
                StmtKind::Match { arms, .. } => {
                    for arm in arms {
                        self.block(&mut arm.body, &mut FxHashMap::default());
                    }
                }
                _ => {}
            }
        }
        block.stmts.retain(
            |stmt| !matches!(&stmt.kind, StmtKind::Let { local, .. } if self.used.contains(local)),
        );
    }

    /// Whether `value` is literal data after the locals of `held` are back in it.
    fn put_back(&mut self, value: &mut Expr, held: &mut FxHashMap<LocalId, Expr>) -> bool {
        if let Some(local) = value.whole_local() {
            let float = |ty: TypeId| self.types[ty] == Type::Float;
            if (held.get(&local)).is_none_or(|data| float(data.ty) != float(value.ty)) {
                return false;
            }
            *value = held.remove(&local).expect("a held value");
            self.used.insert(local);
            return true;
        }
        if !can_be_data(value) {
            return false;
        }
        let mut data = true;
        for part in data_parts(value) {
            data &= self.put_back(part, held);
        }
        data
    }
}
