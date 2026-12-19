//! Legalization row 21: keep effects before a diverging expression and remove its continuation.
use canoa_base::IdVec;
use canoa_ir::*;

use crate::locals::Quiet;

pub(crate) fn block(body: &mut Block, types: &IdVec<TypeId, Type>, quiet: &Quiet<'_>) {
    trim(body, types, quiet, &mut Vec::new());
}

pub(crate) fn statement_values(statement: &Stmt) -> Vec<&Expr> {
    match &statement.kind {
        StmtKind::Let {
            init: Some(value), ..
        }
        | StmtKind::Expr(value)
        | StmtKind::Drop(value)
        | StmtKind::Return(Some(value)) => vec![value],
        StmtKind::Assign { place, value, .. } => {
            place.indices().chain(std::iter::once(value)).collect()
        }
        StmtKind::If { cond, .. } | StmtKind::While { cond, .. } => vec![cond],
        StmtKind::ForRange { range, .. } => vec![&range.from, &range.to],
        StmtKind::ForEach { over, .. } => vec![over],
        StmtKind::Match { subject, .. } => vec![subject],
        _ => Vec::new(),
    }
}

pub(crate) fn child_blocks(statement: &Stmt) -> Vec<&Block> {
    match &statement.kind {
        StmtKind::ForEach { body, .. }
        | StmtKind::ForRange { body, .. }
        | StmtKind::While { body, .. }
        | StmtKind::Scope(body)
        | StmtKind::Labeled { body, .. } => vec![body],
        StmtKind::If { then, els, .. } | StmtKind::NativeIf { then, els, .. } => vec![then, els],
        StmtKind::Match { arms, .. } => arms.iter().map(|arm| &arm.body).collect(),
        _ => Vec::new(),
    }
}

fn trim(
    body: &mut Block,
    types: &IdVec<TypeId, Type>,
    quiet: &Quiet<'_>,
    loops: &mut Vec<(Option<LabelId>, bool, bool)>,
) -> bool {
    let mut kept = Vec::new();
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
    for child in children(value, false) {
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

pub(crate) fn children(value: &Expr, conditional: bool) -> Vec<&Expr> {
    match &value.kind {
        ExprKind::Exit(Exit::Return(Some(value))) => vec![value],
        ExprKind::Exit(_) => Vec::new(),
        ExprKind::Foreign(op) => op.operands(),
        ExprKind::FnRef(_, captures) => captures.iter().collect(),
        ExprKind::Call(call) => call.args.iter().flat_map(Arg::children).collect(),
        ExprKind::Record { fields, .. } => fields.iter().map(|field| &field.value).collect(),
        ExprKind::Tuple(parts) | ExprKind::Variant { payload: parts, .. } => parts.iter().collect(),
        ExprKind::Array(parts) => parts.iter().map(ArrayPart::value).collect(),
        ExprKind::Use { place, .. } => place.indices().collect(),
        ExprKind::Try(operand)
        | ExprKind::ToCanoa(operand)
        | ExprKind::Await(operand)
        | ExprKind::Spawn(operand)
        | ExprKind::Unary { operand, .. }
        | ExprKind::Unwrap { operand, .. }
        | ExprKind::Is { operand, .. } => vec![operand],
        ExprKind::Binary { lhs, rhs, .. } => vec![lhs, rhs],
        ExprKind::And(lhs, rhs) | ExprKind::Or(lhs, rhs) | ExprKind::Coalesce(lhs, rhs) => {
            if conditional {
                vec![lhs, rhs]
            } else {
                vec![lhs]
            }
        }
        ExprKind::Match { subject, arms, .. } => {
            let mut values = vec![&**subject];
            if conditional {
                for arm in arms {
                    values.extend(arm.guard.as_ref());
                    if let ArmValue::Expr(value) = &arm.value {
                        values.push(value);
                    }
                }
            }
            values
        }
        ExprKind::Cond { cond, then, els } => {
            if conditional {
                vec![cond, then, els]
            } else {
                vec![cond]
            }
        }
        ExprKind::Template(template) => template
            .parts
            .iter()
            .filter_map(|part| match part {
                TemplatePart::Hole(value) => Some(value),
                _ => None,
            })
            .collect(),
        ExprKind::Lit(_) => Vec::new(),
    }
}

/// Mutable expression children, in evaluation order. Arm blocks keep their own scope.
pub(crate) fn children_mut(value: &mut Expr) -> Vec<&mut Expr> {
    match &mut value.kind {
        ExprKind::Exit(Exit::Return(Some(value))) => vec![value],
        ExprKind::Exit(_) | ExprKind::Lit(_) => Vec::new(),
        ExprKind::Foreign(op) => op.operands_mut(),
        ExprKind::FnRef(_, captures) => captures.iter_mut().collect(),
        ExprKind::Call(call) => call
            .args
            .iter_mut()
            .flat_map(|arg| match arg {
                Arg::Value(value) => vec![value],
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
        ExprKind::Use { place, .. } => place.indices_mut().collect(),
        ExprKind::Try(operand)
        | ExprKind::ToCanoa(operand)
        | ExprKind::Await(operand)
        | ExprKind::Spawn(operand)
        | ExprKind::Unary { operand, .. }
        | ExprKind::Unwrap { operand, .. }
        | ExprKind::Is { operand, .. } => vec![operand],
        ExprKind::Binary { lhs, rhs, .. }
        | ExprKind::And(lhs, rhs)
        | ExprKind::Or(lhs, rhs)
        | ExprKind::Coalesce(lhs, rhs) => vec![lhs, rhs],
        ExprKind::Match { subject, arms, .. } => {
            let mut values = vec![&mut **subject];
            for arm in arms {
                values.extend(arm.guard.as_mut());
                if let ArmValue::Expr(value) = &mut arm.value {
                    values.push(value);
                }
            }
            values
        }
        ExprKind::Cond { cond, then, els } => vec![cond, then, els],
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
pub(crate) fn statement_values_mut(statement: &mut Stmt) -> Vec<&mut Expr> {
    match &mut statement.kind {
        StmtKind::Let {
            init: Some(value), ..
        }
        | StmtKind::Expr(value)
        | StmtKind::Drop(value)
        | StmtKind::Return(Some(value)) => vec![value],
        StmtKind::Assign { place, value, .. } => {
            place.indices_mut().chain(std::iter::once(value)).collect()
        }
        StmtKind::If { cond, .. } | StmtKind::While { cond, .. } => vec![cond],
        StmtKind::ForRange { range, .. } => vec![&mut range.from, &mut range.to],
        StmtKind::ForEach { over, .. } => vec![over],
        StmtKind::Match { subject, .. } => vec![subject],
        _ => Vec::new(),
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
pub(crate) fn expr_blocks(value: &Expr) -> Vec<&Block> {
    let mut blocks = Vec::new();
    if let ExprKind::Match { arms, .. } = &value.kind {
        blocks.extend(arms.iter().filter_map(|arm| match &arm.value {
            ArmValue::Leave(body) => Some(body),
            _ => None,
        }));
    }
    for child in children(value, true) {
        blocks.extend(expr_blocks(child));
    }
    blocks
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
