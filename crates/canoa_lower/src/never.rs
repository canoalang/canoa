//! Legalization row 21: keep effects before a diverging expression and remove its continuation.
use canoa_base::IdVec;
use canoa_ir::*;

use crate::locals::Quiet;

pub(crate) fn block(body: &mut Block, types: &IdVec<TypeId, Type>, quiet: &Quiet<'_>) {
    trim(body, types, quiet, &mut Vec::new());
}

fn trim(
    body: &mut Block,
    types: &IdVec<TypeId, Type>,
    quiet: &Quiet<'_>,
    loops: &mut Vec<(Option<LabelId>, bool)>,
) -> bool {
    let mut kept = Vec::new();
    let mut ended = false;
    for mut statement in std::mem::take(&mut body.stmts) {
        let values: Vec<&Expr> = match &statement.kind {
            StmtKind::Let {
                init: Some(value), ..
            }
            | StmtKind::Assign { value, .. }
            | StmtKind::Expr(value)
            | StmtKind::Drop(value)
            | StmtKind::Return(Some(value)) => vec![value],
            StmtKind::If { cond, .. } | StmtKind::While { cond, .. } => vec![cond],
            StmtKind::ForRange { range, .. } => vec![&range.from, &range.to],
            _ => Vec::new(),
        };
        let mut before = Vec::new();
        let mut stopped = None;
        for value in values {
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
        ended = match &mut statement.kind {
            StmtKind::If { then, els, .. } => {
                let left = trim(then, types, quiet, loops);
                let right = trim(els, types, quiet, loops);
                left && right
            }
            StmtKind::Scope(body) => trim(body, types, quiet, loops),
            StmtKind::While { label, cond, body } => {
                loops.push((*label, false));
                trim(body, types, quiet, loops);
                let (_, exits) = loops.pop().expect("loop scope");
                matches!(cond.kind, ExprKind::Lit(Lit::Bool(true))) && !exits
            }
            StmtKind::ForRange { label, body, .. } => {
                loops.push((*label, false));
                trim(body, types, quiet, loops);
                loops.pop();
                false
            }
            StmtKind::Break(label) => {
                if let Some((_, exits)) = loops
                    .iter_mut()
                    .rev()
                    .find(|(current, _)| label.is_none() || current == label)
                {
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
    let children: Vec<&Expr> = match &value.kind {
        ExprKind::Call(call) => call.args.iter().map(|Arg::Value(value)| value).collect(),
        ExprKind::Record { fields, .. } => fields.iter().map(|field| &field.value).collect(),
        ExprKind::Unary { operand, .. } | ExprKind::Unwrap { operand, .. } => vec![operand],
        ExprKind::Binary { lhs, rhs, .. } => vec![lhs, rhs],
        ExprKind::And(lhs, _) | ExprKind::Or(lhs, _) | ExprKind::Coalesce(lhs, _) => vec![lhs],
        ExprKind::Cond { cond, .. } => vec![cond],
        ExprKind::Template(template) => template
            .parts
            .iter()
            .filter_map(|part| match part {
                TemplatePart::Hole(value) => Some(value),
                _ => None,
            })
            .collect(),
        ExprKind::Lit(_) | ExprKind::Use { .. } => Vec::new(),
    };
    for child in children {
        if let Some(never) = first(child, types, before) {
            return Some(never);
        }
        before.push(child);
    }
    before.truncate(start);
    (types[value.ty] == Type::Never).then_some(value)
}
