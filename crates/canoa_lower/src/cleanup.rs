//! Step 12 of legalization for M1: private TypeScript items and exact source imports.
use canoa_base::{IdVec, Target};
use canoa_ir::*;

pub(crate) fn run(ir: &mut FileIr, target: Target) {
    let mut edges = vec![Vec::new(); ir.items.len()];
    let mut kept = vec![target != Target::Ts; ir.items.len()];
    let mut work = Vec::new();
    for (index, item) in ir.items.iter_mut().enumerate() {
        refs(item, &mut |reference| {
            if let ItemRef::Own(id) = reference {
                edges[index].push(*id);
            }
        });
        let root = match &item.kind {
            ItemKind::Fn(func) => func.vis != Vis::Private,
            ItemKind::State(state) => state.vis != Vis::Private,
            ItemKind::Main(_) => true,
        };
        if root {
            kept[index] = true;
            work.push(ItemId(index as u32));
        }
    }
    while let Some(id) = work.pop() {
        for child in &edges[id.0 as usize] {
            if !kept[child.0 as usize] {
                kept[child.0 as usize] = true;
                work.push(*child);
            }
        }
    }
    let mut own = vec![None; ir.items.len()];
    for (index, item) in std::mem::take(&mut ir.items).into_iter().enumerate() {
        if kept[index] {
            own[index] = Some(ItemId(ir.items.len() as u32));
            ir.items.push(item);
        }
    }
    let previous = std::mem::take(&mut ir.others);
    let mut other_ids = vec![None; previous.len()];
    let mut others = IdVec::new();
    for item in &mut ir.items {
        refs(item, &mut |reference| match reference {
            ItemRef::Own(id) => {
                *id =
                    own[id.0 as usize].expect("every reference from a kept item retains its target")
            }
            ItemRef::Other(id) => {
                let mapped = *other_ids[id.0 as usize]
                    .get_or_insert_with(|| others.push(previous[*id].clone()));
                *id = mapped;
            }
        });
    }
    ir.others = others;
    ir.imports.clear();
    for (id, item) in ir.others.iter() {
        let name = ImportName::Item(id);
        if let Some(import) = ir
            .imports
            .iter_mut()
            .find(|import| import.module == item.module)
        {
            import.names.push(name);
        } else {
            ir.imports.push(Import {
                module: item.module.clone(),
                source: item.source.clone(),
                names: vec![name],
            });
        }
    }
    // An unused lazy state is never first-used, so dropping its initializer executes no effects.
    // A kept state retains every item/import that its initializer names.
}
fn refs(item: &mut Item, visit: &mut impl FnMut(&mut ItemRef)) {
    match &mut item.kind {
        ItemKind::Fn(func) => block(&mut func.body, visit),
        ItemKind::State(state) => match &mut state.init {
            StateInit::Constant(value) => expr(value, visit),
            StateInit::Lazy(body) => block(body, visit),
        },
        ItemKind::Main(main) => {
            let mut reference = ItemRef::Own(main.main);
            visit(&mut reference);
            let ItemRef::Own(id) = reference else {
                unreachable!("main names an item of its module")
            };
            main.main = id;
        }
    }
}
fn place(place: &mut Place, visit: &mut impl FnMut(&mut ItemRef)) {
    if let Root::State(reference) = &mut place.root {
        visit(reference);
    }
}
fn expr(value: &mut Expr, visit: &mut impl FnMut(&mut ItemRef)) {
    match &mut value.kind {
        ExprKind::Use { place: target, .. } => place(target, visit),
        ExprKind::Call(call) => {
            if let Callee::Fn(reference) = &mut call.callee {
                visit(reference);
            }
            for Arg::Value(value) in &mut call.args {
                expr(value, visit);
            }
        }
        ExprKind::Unary { operand, .. } => expr(operand, visit),
        ExprKind::Binary { lhs, rhs, .. } | ExprKind::And(lhs, rhs) | ExprKind::Or(lhs, rhs) => {
            expr(lhs, visit);
            expr(rhs, visit);
        }
        ExprKind::Cond { cond, then, els } => {
            expr(cond, visit);
            expr(then, visit);
            expr(els, visit);
        }
        ExprKind::Template(template) => {
            for part in &mut template.parts {
                if let TemplatePart::Hole(value) = part {
                    expr(value, visit);
                }
            }
        }
        ExprKind::Lit(_) => {}
    }
}
fn block(body: &mut Block, visit: &mut impl FnMut(&mut ItemRef)) {
    for statement in &mut body.stmts {
        match &mut statement.kind {
            StmtKind::Let {
                init: Some(value), ..
            }
            | StmtKind::Return(Some(value))
            | StmtKind::Expr(value)
            | StmtKind::Drop(value) => expr(value, visit),
            StmtKind::Assign {
                place: target,
                value,
                ..
            } => {
                place(target, visit);
                expr(value, visit);
            }
            StmtKind::If { cond, then, els } => {
                expr(cond, visit);
                block(then, visit);
                block(els, visit);
            }
            StmtKind::While { cond, body, .. } => {
                expr(cond, visit);
                block(body, visit);
            }
            StmtKind::ForRange { range, body, .. } => {
                expr(&mut range.from, visit);
                expr(&mut range.to, visit);
                block(body, visit);
            }
            StmtKind::Scope(body) => block(body, visit),
            _ => {}
        }
    }
}
