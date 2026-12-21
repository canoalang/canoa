//! The expressions and the blocks inside a statement or an expression, in evaluation order.
use crate::*;

pub fn statement_values(statement: &Stmt) -> Vec<&Expr> {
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

pub fn child_blocks(statement: &Stmt) -> Vec<&Block> {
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

pub fn children(value: &Expr, conditional: bool) -> Vec<&Expr> {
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

pub fn expr_blocks(value: &Expr) -> Vec<&Block> {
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
