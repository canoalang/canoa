//! Legalization row 21: keep effects before a diverging expression and remove its continuation.
use canoa_base::{IdVec, Short};
pub(crate) use canoa_ir::walk::{child_blocks, children, expr_blocks, statement_values};
use canoa_ir::*;

use crate::locals::Quiet;

pub(crate) fn block(body: &mut Block, types: &IdVec<TypeId, Type>, quiet: &Quiet<'_>) {
    trim(body, types, quiet, &mut Vec::new());
}

fn trim(
    body: &mut Block,
    types: &IdVec<TypeId, Type>,
    quiet: &Quiet<'_>,
    loops: &mut Vec<(Option<LabelId>, bool, bool)>,
) -> bool {
    let mut kept = Vec::with_capacity(body.stmts.len());
    let mut ended = false;
    let mut rest = std::mem::take(&mut body.stmts).into_iter();
    while let Some(mut statement) = rest.next() {
        for value in statement_values_mut(&mut statement) {
            expr_blocks_mut(value, &mut |body| {
                trim(body, types, quiet, loops);
            });
        }
        let values = statement_values(&statement);
        let mut before = Vec::new();
        let mut stopped = None;
        for value in values {
            note_breaks(value, loops);
            if let Some(never) = first(value, types, &mut before) {
                stopped = Some(never);
                break;
            }
            before.push(value);
        }
        if let Some(never) = stopped {
            for value in before.into_iter().filter(|value| !quiet.expr(value)) {
                kept.push(Stmt {
                    origin: value.origin,
                    split: false,
                    kind: StmtKind::Drop(value.clone()),
                });
            }
            kept.push(Stmt {
                origin: never.origin,
                split: false,
                kind: StmtKind::Expr(never.clone()),
            });
            ended = true;
            break;
        }
        let native = matches!(statement.kind, StmtKind::NativeIf { .. });
        ended = match &mut statement.kind {
            StmtKind::Match { arms, .. } => {
                let mut all_leave = true;
                for arm in arms {
                    if let Some(guard) = &mut arm.guard {
                        expr_blocks_mut(guard, &mut |body| {
                            trim(body, types, quiet, loops);
                        });
                        note_breaks(guard, loops);
                    }
                    all_leave &= trim(&mut arm.body, types, quiet, loops);
                }
                all_leave
            }
            StmtKind::If { then, els, .. } | StmtKind::NativeIf { then, els, .. } => {
                let left = trim(then, types, quiet, loops);
                let right = trim(els, types, quiet, loops);
                // The code after a native branch that leaves belongs to the other branch.
                if native && left != right {
                    let completing = if left { els } else { then };
                    completing.stmts.extend(rest.by_ref());
                    trim(completing, types, quiet, loops);
                    kept.push(statement);
                    break;
                }
                left && right
            }
            StmtKind::Labeled { label, body } => {
                loops.push((Some(*label), false, false));
                let ended = trim(body, types, quiet, loops);
                let (_, exits, _) = loops.pop().expect("block scope");
                ended && !exits
            }
            StmtKind::Scope(body) => trim(body, types, quiet, loops),
            StmtKind::While { label, cond, body } => {
                loops.push((*label, false, true));
                trim(body, types, quiet, loops);
                let (_, exits, _) = loops.pop().expect("loop scope");
                matches!(cond.kind, ExprKind::Lit(Lit::Bool(true))) && !exits
            }
            StmtKind::ForRange { label, body, .. } | StmtKind::ForEach { label, body, .. } => {
                loops.push((*label, false, true));
                trim(body, types, quiet, loops);
                loops.pop();
                false
            }
            StmtKind::Break(label) => {
                if let Some((_, exits, _)) = loops.iter_mut().rev().find(|(current, _, is_loop)| {
                    label.map_or(*is_loop, |label| *current == Some(label))
                }) {
                    *exits = true;
                }
                true
            }
            StmtKind::Return(_) | StmtKind::Continue(_) | StmtKind::Unreachable => true,
            _ => false,
        };
        kept.push(statement);
        if ended {
            break;
        }
    }
    body.stmts = kept;
    ended
}

/// Only unconditional children participate: short-circuit right sides and branches keep their scope.
fn first<'a>(
    value: &'a Expr,
    types: &IdVec<TypeId, Type>,
    before: &mut Vec<&'a Expr>,
) -> Option<&'a Expr> {
    let start = before.len();
    // The type of an async call is the one that its `await` gives: the call itself completes.
    let parts = match &value.kind {
        ExprKind::Await(call) | ExprKind::Spawn(call) if matches!(call.kind, ExprKind::Call(_)) => {
            call
        }
        _ => value,
    };
    for child in children(parts, false) {
        if let Some(never) = first(child, types, before) {
            return Some(never);
        }
        before.push(child);
    }
    before.truncate(start);
    (types[value.ty] == Type::Never).then_some(value)
}

fn note_breaks(value: &Expr, loops: &mut [(Option<LabelId>, bool, bool)]) {
    let mut pending = vec![value];
    while let Some(value) = pending.pop() {
        if let ExprKind::Exit(Exit::Break(label)) = &value.kind
            && let Some((_, exits, _)) = loops.iter_mut().rev().find(|(current, _, is_loop)| {
                label.map_or(*is_loop, |label| *current == Some(label))
            })
        {
            *exits = true;
        }
        pending.extend(children(value, true));
    }
}

/// Mutable expression children, in evaluation order. Arm blocks keep their own scope.
pub(crate) fn children_mut(value: &mut Expr) -> Short<&mut Expr> {
    match &mut value.kind {
        ExprKind::Exit(Exit::Return(Some(value))) => Short::one(value),
        ExprKind::Exit(_) | ExprKind::Lit(_) => Short::default(),
        ExprKind::Foreign(op) => op.operands_mut().into_iter().collect(),
        ExprKind::FnRef(_, captures) => captures.iter_mut().collect(),
        ExprKind::Call(call) => call
            .args
            .iter_mut()
            .flat_map(|arg| match arg {
                Arg::Value(value) => Short::one(value),
                Arg::Mut(place, _) => place.indices_mut().collect(),
            })
            .collect(),
        ExprKind::Record { fields, .. } => {
            fields.iter_mut().map(|field| &mut field.value).collect()
        }
        ExprKind::Tuple(parts) | ExprKind::Variant { payload: parts, .. } => {
            parts.iter_mut().collect()
        }
        ExprKind::Array(parts) => parts.iter_mut().map(ArrayPart::value_mut).collect(),
        ExprKind::Use { place, .. } if place.steps.is_empty() => Short::default(),
        ExprKind::Use { place, .. } => place.indices_mut().collect(),
        ExprKind::Try(operand)
        | ExprKind::ToCanoa(operand)
        | ExprKind::Await(operand)
        | ExprKind::Spawn(operand)
        | ExprKind::Unary { operand, .. }
        | ExprKind::Unwrap { operand, .. }
        | ExprKind::Is { operand, .. } => Short::one(operand),
        ExprKind::Binary { lhs, rhs, .. }
        | ExprKind::And(lhs, rhs)
        | ExprKind::Or(lhs, rhs)
        | ExprKind::Coalesce(lhs, rhs) => Short::two(lhs, rhs),
        ExprKind::Match { subject, arms, .. } => std::iter::once(&mut **subject)
            .chain(arms.iter_mut().flat_map(|arm| {
                let value = match &mut arm.value {
                    ArmValue::Expr(value) => Some(value),
                    ArmValue::Leave(_) => None,
                };
                arm.guard.iter_mut().chain(value)
            }))
            .collect(),
        ExprKind::Cond { cond, then, els } => Short::three(cond, then, els),
        ExprKind::Template(template) => template
            .parts
            .iter_mut()
            .filter_map(|part| match part {
                TemplatePart::Hole(value) => Some(value),
                _ => None,
            })
            .collect(),
    }
}
pub(crate) fn statement_values_mut(statement: &mut Stmt) -> Short<&mut Expr> {
    match &mut statement.kind {
        StmtKind::Let {
            init: Some(value), ..
        }
        | StmtKind::Expr(value)
        | StmtKind::Drop(value)
        | StmtKind::Return(Some(value)) => Short::one(value),
        StmtKind::Assign { place, value, .. } => {
            place.indices_mut().chain(std::iter::once(value)).collect()
        }
        StmtKind::If { cond, .. } | StmtKind::While { cond, .. } => Short::one(cond),
        StmtKind::ForRange { range, .. } => Short::two(&mut range.from, &mut range.to),
        StmtKind::ForEach { over, .. } => Short::one(over),
        StmtKind::Match { subject, .. } => Short::one(subject),
        _ => Short::default(),
    }
}
/// Visit the directly nested block arms of an expression. The callback owns block recursion.
pub(crate) fn expr_blocks_mut(value: &mut Expr, visit: &mut impl FnMut(&mut Block)) {
    if let ExprKind::Match { arms, .. } = &mut value.kind {
        for arm in arms {
            if let ArmValue::Leave(body) = &mut arm.value {
                visit(body);
            }
        }
    }
    for child in children_mut(value) {
        expr_blocks_mut(child, visit);
    }
}
/// A nonreturning match must reach native preparation as a statement root;
/// enclosing calls/stores cannot execute after it. Other functions keep row 21.
pub(crate) fn has_exit_match(body: &Block, types: &IdVec<TypeId, Type>) -> bool {
    fn value(expr: &Expr, types: &IdVec<TypeId, Type>) -> bool {
        if let ExprKind::Match { arms, .. } = &expr.kind {
            if types[expr.ty] == Type::Never {
                return true;
            }
            if arms.iter().any(
                |arm| matches!(&arm.value, ArmValue::Leave(body) if has_exit_match(body, types)),
            ) {
                return true;
            }
        }
        children(expr, true)
            .into_iter()
            .any(|expr| value(expr, types))
    }
    body.stmts.iter().any(|stmt| {
        if statement_values(stmt)
            .into_iter()
            .any(|expr| value(expr, types))
        {
            return true;
        }
        match &stmt.kind {
            StmtKind::If { then, els, .. } | StmtKind::NativeIf { then, els, .. } => {
                has_exit_match(then, types) || has_exit_match(els, types)
            }
            StmtKind::Scope(body)
            | StmtKind::Labeled { body, .. }
            | StmtKind::While { body, .. }
            | StmtKind::ForRange { body, .. }
            | StmtKind::ForEach { body, .. } => has_exit_match(body, types),
            StmtKind::Match { arms, .. } => arms.iter().any(|arm| {
                arm.guard.as_ref().is_some_and(|guard| value(guard, types))
                    || has_exit_match(&arm.body, types)
            }),
            _ => false,
        }
    })
}
