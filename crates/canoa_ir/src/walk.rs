//! The expressions and the blocks inside a statement or an expression, in evaluation order.
use canoa_base::{FxHashMap, IdVec, Idx as _, Short};

use crate::*;

pub fn statement_values(statement: &Stmt) -> Short<&Expr> {
    match &statement.kind {
        StmtKind::Let {
            init: Some(value), ..
        }
        | StmtKind::Expr(value)
        | StmtKind::Drop(value)
        | StmtKind::Return(Some(value)) => Short::one(value),
        StmtKind::Assign { place, value, .. } => {
            place.indices().chain(std::iter::once(value)).collect()
        }
        StmtKind::If { cond, .. } | StmtKind::While { cond, .. } => Short::one(cond),
        StmtKind::ForRange { range, .. } => Short::two(&range.from, &range.to),
        StmtKind::ForEach { over, .. } => Short::one(over),
        StmtKind::Match { subject, .. } => Short::one(subject),
        _ => Short::default(),
    }
}

pub fn child_blocks(statement: &Stmt) -> Short<&Block> {
    match &statement.kind {
        StmtKind::ForEach { body, .. }
        | StmtKind::ForRange { body, .. }
        | StmtKind::While { body, .. }
        | StmtKind::Scope(body)
        | StmtKind::Labeled { body, .. } => Short::one(body),
        StmtKind::If { then, els, .. } | StmtKind::NativeIf { then, els, .. } => {
            Short::two(then, els)
        }
        StmtKind::Match { arms, .. } => arms.iter().map(|arm| &arm.body).collect(),
        _ => Short::default(),
    }
}

/// The list whose length is the final length of the array that `stmts` starts with: `let out = []`, then a loop over
/// a whole local that ends with one push on `out` for each element and has no jump. The array can reserve it.
pub fn filled_from<'a>(stmts: &'a [Stmt], types: &IdVec<TypeId, Type>) -> Option<&'a Expr> {
    fn jumps(block: &Block) -> bool {
        block.stmts.iter().any(|stmt| {
            matches!(
                stmt.kind,
                StmtKind::Return(_) | StmtKind::Break(_) | StmtKind::Continue(_)
            ) || child_blocks(stmt).into_iter().any(jumps)
        })
    }
    let [first, second, ..] = stmts else {
        return None;
    };
    let StmtKind::Let {
        local: out,
        init: Some(init),
    } = &first.kind
    else {
        return None;
    };
    let StmtKind::ForEach { over, body, .. } = &second.kind else {
        return None;
    };
    let StmtKind::Expr(Expr {
        kind: ExprKind::Call(push),
        ..
    }) = &body.stmts.last()?.kind
    else {
        return None;
    };
    let (Callee::Intrinsic(Intrinsic::ArrayPush), [Arg::Mut(place, _), Arg::Value(values)]) =
        (&push.callee, push.args.as_slice())
    else {
        return None;
    };
    let empty = matches!(&init.kind, ExprKind::Array(parts) if parts.is_empty());
    let one = matches!(&values.kind, ExprKind::Array(parts) if matches!(parts.as_slice(), [ArrayPart::Elem(_)]));
    (empty
        && one
        && place.root == Root::Local(*out)
        && place.steps.is_empty()
        && matches!(types[over.ty], Type::Array(_))
        && over.whole_local().is_some()
        && !jumps(body))
    .then_some(over)
}

pub fn children(value: &Expr, conditional: bool) -> Short<&Expr> {
    match &value.kind {
        ExprKind::Exit(Exit::Return(Some(value))) => Short::one(value),
        ExprKind::Exit(_) => Short::default(),
        ExprKind::Foreign(op) => op.operands().into_iter().collect(),
        ExprKind::FnRef(_, captures) => captures.iter().collect(),
        ExprKind::Call(call) => call.args.iter().flat_map(Arg::children).collect(),
        ExprKind::Record { fields, .. } => fields.iter().map(|field| &field.value).collect(),
        ExprKind::Tuple(parts) | ExprKind::Variant { payload: parts, .. } => parts.iter().collect(),
        ExprKind::Array(parts) => parts.iter().map(ArrayPart::value).collect(),
        ExprKind::Use { place, .. } if place.steps.is_empty() => Short::default(),
        ExprKind::Use { place, .. } => place.indices().collect(),
        ExprKind::Try(operand)
        | ExprKind::ToCanoa(operand)
        | ExprKind::Await(operand)
        | ExprKind::Spawn(operand)
        | ExprKind::Unary { operand, .. }
        | ExprKind::Unwrap { operand, .. }
        | ExprKind::Is { operand, .. } => Short::one(operand),
        ExprKind::Binary { lhs, rhs, .. } => Short::two(lhs, rhs),
        ExprKind::And(lhs, rhs) | ExprKind::Or(lhs, rhs) | ExprKind::Coalesce(lhs, rhs) => {
            if conditional {
                Short::two(lhs, rhs)
            } else {
                Short::one(lhs)
            }
        }
        ExprKind::Match { subject, arms, .. } => {
            let arms = if conditional { &arms[..] } else { &[] };
            std::iter::once(&**subject)
                .chain(arms.iter().flat_map(|arm| {
                    let value = match &arm.value {
                        ArmValue::Expr(value) => Some(value),
                        ArmValue::Leave(_) => None,
                    };
                    arm.guard.iter().chain(value)
                }))
                .collect()
        }
        ExprKind::Cond { cond, then, els } => {
            if conditional {
                Short::three(cond, then, els)
            } else {
                Short::one(cond)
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
        ExprKind::Lit(_) => Short::default(),
    }
}

/// Mutable expression children, in evaluation order. Arm blocks keep their own scope.
pub fn children_mut(value: &mut Expr) -> Short<&mut Expr> {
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

/// Mutable [`statement_values`].
pub fn statement_values_mut(statement: &mut Stmt) -> Short<&mut Expr> {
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

pub fn expr_blocks(value: &Expr) -> Vec<&Block> {
    fn add<'a>(value: &'a Expr, blocks: &mut Vec<&'a Block>) {
        if let ExprKind::Match { arms, .. } = &value.kind {
            blocks.extend(arms.iter().filter_map(|arm| match &arm.value {
                ArmValue::Leave(body) => Some(body),
                _ => None,
            }));
        }
        for child in children(value, true) {
            add(child, blocks);
        }
    }
    let mut blocks = Vec::new();
    add(value, &mut blocks);
    blocks
}

/// Every expression of `block`, each one before its parts.
pub fn each_expr<'b>(block: &'b Block, visit: &mut dyn FnMut(&'b Expr)) {
    for statement in &block.stmts {
        if let StmtKind::Match { arms, .. } = &statement.kind {
            for guard in arms.iter().filter_map(|arm| arm.guard.as_ref()) {
                each_part(guard, visit);
            }
        }
        for value in statement_values(statement) {
            each_part(value, visit);
        }
        for child in child_blocks(statement) {
            each_expr(child, visit);
        }
    }
}

/// `value`, then every expression inside it.
pub fn each_part<'b>(value: &'b Expr, visit: &mut dyn FnMut(&'b Expr)) {
    visit(value);
    if let ExprKind::Match { arms, .. } = &value.kind {
        for arm in arms {
            if let ArmValue::Leave(body) = &arm.value {
                each_expr(body, visit);
            }
        }
    }
    for child in children(value, true) {
        each_part(child, visit);
    }
}

/// The private functions that the file names one time, in a call of a function that is not recursive: the caller,
/// and the call.
pub fn lone_calls(ir: &FileIr) -> FxHashMap<ItemId, (&Func, &Call)> {
    let mut calls: FxHashMap<ItemId, Option<(&Func, &Call)>> = FxHashMap::default();
    for item in &ir.items {
        let caller = match &item.kind {
            ItemKind::Fn(func) | ItemKind::Derived(Derived { func, .. }) => Some(func),
            _ => None,
        };
        let mut visit = |expr| {
            let Expr { kind, .. }: &Expr = expr;
            let (name, call) = match kind {
                ExprKind::Call(call) => match call.callee {
                    Callee::Fn(ItemRef::Own(name)) => {
                        (name, caller.map(|caller| (caller, &**call)))
                    }
                    _ => return,
                },
                ExprKind::FnRef(ItemRef::Own(name), _) => (*name, None),
                _ => return,
            };
            (calls.entry(name))
                .and_modify(|first| *first = None)
                .or_insert(call);
        };
        match &item.kind {
            ItemKind::Fn(func) | ItemKind::Derived(Derived { func, .. }) => {
                each_expr(&func.body, &mut visit);
            }
            ItemKind::State(cell) => match &cell.init {
                StateInit::Constant(value) => each_part(value, &mut visit),
                StateInit::Lazy(body) => each_expr(body, &mut visit),
            },
            _ => {}
        }
    }
    let private = |name: ItemId| {
        matches!(&ir.items[name.index()].kind, ItemKind::Fn(func)
            if func.vis == Vis::Private && !func.recursive && func.owner.is_none() && func.native.is_none())
    };
    (calls.into_iter())
        .filter_map(|(name, call)| Some((name, call?)))
        .filter(|(name, (caller, _))| private(*name) && !caller.recursive)
        .collect()
}
