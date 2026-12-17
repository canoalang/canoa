//! Step 12 of legalization for M1: private TypeScript items and exact source imports.
use canoa_base::{FxHashMap, FxHashSet, IdVec, Target};
use canoa_ir::*;

pub(crate) fn run(ir: &mut FileIr, target: Target) {
    let mut edges = vec![Vec::new(); ir.items.len()];
    let mut kept = vec![target != Target::Ts; ir.items.len()];
    let mut work = Vec::new();
    let copy_targets: FxHashMap<_, _> = ir
        .copy_fns
        .iter()
        .filter_map(|copy| match copy.callee {
            Callee::Fn(reference) => Some((copy.of, reference)),
            _ => None,
        })
        .collect();
    let mut copy_uses = vec![Vec::new(); ir.items.len()];
    for (index, item) in ir.items.iter_mut().enumerate() {
        refs(
            item,
            &mut |reference| {
                if let ItemRef::Own(id) = reference {
                    edges[index].push(*id);
                }
            },
            &mut |ty| copy_uses[index].push(ty),
        );
        for ty in &copy_uses[index] {
            if let Some(ItemRef::Own(id)) = copy_targets.get(ty) {
                edges[index].push(*id);
            }
        }
        let root = match &item.kind {
            ItemKind::Fn(func) | ItemKind::Derived(canoa_ir::Derived { func, .. }) => {
                func.vis != Vis::Private
            }
            ItemKind::State(state) => state.vis != Vis::Private,
            ItemKind::Main(_) => true,
            ItemKind::Type(id) => ir.decls[*id].vis != Vis::Private,
        };
        if root {
            kept[index] = true;
            work.push(ItemId(index as u32));
        }
    }
    let type_items: FxHashMap<_, _> = ir
        .items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| {
            if let ItemKind::Type(id) = item.kind {
                Some((id, ItemId(index as u32)))
            } else {
                None
            }
        })
        .collect();
    for (index, item) in ir.items.iter().enumerate() {
        for declaration in printed_type_uses(ir, std::iter::once(item), Target::Ts) {
            if let Some(id) = type_items.get(&declaration) {
                edges[index].push(*id);
            }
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
    let needed: FxHashSet<_> = copy_uses
        .iter()
        .zip(&kept)
        .filter(|(_, kept)| **kept)
        .flat_map(|(uses, _)| uses.iter().copied())
        .collect();
    ir.copy_fns.retain(|copy| needed.contains(&copy.of));
    let mut own = vec![None; ir.items.len()];
    for (index, item) in std::mem::take(&mut ir.items).into_iter().enumerate() {
        if kept[index] {
            own[index] = Some(ItemId(ir.items.len() as u32));
            ir.items.push(item);
        }
    }
    for index in 0..ir.decls.len() {
        let fields = ir.decls[DeclId(index as u32)].kind.fields_mut();
        for field in fields {
            if let Some(FieldDefault::Hidden(ItemRef::Own(id))) = field.default
                && own[id.0 as usize].is_none()
            {
                field.default = None;
            }
        }
    }
    let previous = std::mem::take(&mut ir.others);
    let mut other_ids = vec![None; previous.len()];
    let mut others = IdVec::new();
    let mut remap = |reference: &mut ItemRef| match reference {
        ItemRef::Own(id) => {
            *id = own[id.0 as usize].expect("every reference from a kept item retains its target")
        }
        ItemRef::Other(id) => {
            let mapped =
                *other_ids[id.0 as usize].get_or_insert_with(|| others.push(previous[*id].clone()));
            *id = mapped;
        }
    };
    remap_references(ir, &mut remap);
    ir.others = others;
    let mut printed_others = FxHashSet::default();
    for item in &mut ir.items {
        refs(
            item,
            &mut |reference| {
                if let ItemRef::Other(id) = reference {
                    printed_others.insert(*id);
                }
            },
            &mut |_| {},
        );
    }
    for copy in &ir.copy_fns {
        if let Callee::Fn(ItemRef::Other(id)) = copy.callee {
            printed_others.insert(id);
        }
    }
    ir.imports.clear();
    for (id, item) in ir.others.iter() {
        if matches!(target, Target::Ts | Target::Rust) && !printed_others.contains(&id) {
            continue;
        }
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
    let printed_types = if matches!(target, Target::Rust | Target::Ts) {
        printed_type_uses(ir, ir.items.iter(), target)
    } else {
        FxHashSet::default()
    };
    for (id, declaration) in ir.decls.iter() {
        if declaration.module == ir.module {
            continue;
        }
        if matches!(target, Target::Rust | Target::Ts) && !printed_types.contains(&id) {
            continue;
        }
        let name = ImportName::Type(id);
        if let Some(import) = ir
            .imports
            .iter_mut()
            .find(|import| import.module == declaration.module)
        {
            import.names.push(name);
        } else {
            ir.imports.push(Import {
                module: declaration.module.clone(),
                source: declaration.source.clone(),
                names: vec![name],
            });
        }
    }
    // An unused lazy state is never first-used, so dropping its initializer executes no effects.
    // A kept state retains every item/import that its initializer names.
}

/// First occurrences in bodies precede copy tables and declaration metadata (IR rule 6).
pub(crate) fn order_others(ir: &mut FileIr) {
    let previous = std::mem::take(&mut ir.others);
    let mut ids = vec![None; previous.len()];
    let mut others = IdVec::new();
    remap_references(ir, &mut |reference| {
        if let ItemRef::Other(id) = reference {
            *id = *ids[id.0 as usize].get_or_insert_with(|| others.push(previous[*id].clone()));
        }
    });
    for import in &mut ir.imports {
        for name in &mut import.names {
            if let ImportName::Item(id) = name {
                *id = ids[id.0 as usize].expect("an import names a referenced item");
            }
        }
    }
    ir.others = others;
}

fn remap_references(ir: &mut FileIr, visit: &mut impl FnMut(&mut ItemRef)) {
    for item in &mut ir.items {
        refs(item, visit, &mut |_| {});
    }
    for copy in &mut ir.copy_fns {
        if let Callee::Fn(reference) = &mut copy.callee {
            visit(reference);
        }
    }
    for index in 0..ir.decls.len() {
        decl_refs(&mut ir.decls[DeclId(index as u32)], visit, &mut |_| {});
    }
}

/// Keep type dependencies aligned with the annotations and constructors the target prints.
fn printed_type_uses<'a>(
    ir: &FileIr,
    items: impl IntoIterator<Item = &'a Item>,
    target: Target,
) -> FxHashSet<DeclId> {
    fn value(
        ir: &FileIr,
        expr: &Expr,
        locals: &IdVec<LocalId, Local>,
        need: &mut impl FnMut(TypeId, bool),
        target: Target,
    ) {
        match &expr.kind {
            ExprKind::Exit(Exit::Return(Some(expr))) => value(ir, expr, locals, need, target),
            ExprKind::Exit(_) => {}
            ExprKind::Array(parts) => {
                need(expr.ty, true);
                for part in parts {
                    value(ir, part.value(), locals, need, target);
                }
            }
            ExprKind::Tuple(parts) => {
                if matches!(target, Target::Swift | Target::Kotlin) {
                    need(expr.ty, true);
                }
                for part in parts {
                    value(ir, part, locals, need, target);
                }
            }
            ExprKind::Variant { ty, payload, .. } => {
                if target != Target::Ts {
                    need(*ty, false);
                }
                for part in payload {
                    value(ir, part, locals, need, target);
                }
            }
            ExprKind::Record { ty, fields } => {
                if target != Target::Ts {
                    need(*ty, false);
                }
                for field in fields {
                    value(ir, &field.value, locals, need, target);
                }
            }
            ExprKind::Call(call) => {
                let mut pending: Vec<_> = call.hidden.iter().collect();
                while let Some(argument) = pending.pop() {
                    need(argument.of, true);
                    pending.extend(&argument.hidden);
                }
                for arg in call.args.iter().flat_map(Arg::children) {
                    value(ir, arg, locals, need, target);
                }
            }
            ExprKind::Unary { operand, .. } | ExprKind::Unwrap { operand, .. } => {
                value(ir, operand, locals, need, target)
            }
            ExprKind::Is { operand, .. } => {
                need(operand.ty, false);
                value(ir, operand, locals, need, target);
            }
            ExprKind::Binary { lhs, rhs, .. }
            | ExprKind::And(lhs, rhs)
            | ExprKind::Coalesce(lhs, rhs)
            | ExprKind::Or(lhs, rhs) => {
                value(ir, lhs, locals, need, target);
                value(ir, rhs, locals, need, target);
            }
            ExprKind::Match { subject, arms, .. } => {
                need(subject.ty, true);
                value(ir, subject, locals, need, target);
                for arm in arms {
                    if let Some(guard) = &arm.guard {
                        value(ir, guard, locals, need, target);
                    }
                    match &arm.value {
                        ArmValue::Expr(expr) => value(ir, expr, locals, need, target),
                        ArmValue::Leave(block) => body(ir, block, locals, need, target),
                    }
                }
            }
            ExprKind::Cond { cond, then, els } => {
                value(ir, cond, locals, need, target);
                value(ir, then, locals, need, target);
                value(ir, els, locals, need, target);
            }
            ExprKind::Template(template) => {
                for part in &template.parts {
                    if let TemplatePart::Hole(expr) = part {
                        value(ir, expr, locals, need, target);
                    }
                }
            }
            ExprKind::Use { place, .. } => {
                let mut ty = match place.root {
                    Root::Local(local) => locals[local].ty,
                    Root::State(ItemRef::Own(item)) => {
                        let ItemKind::State(state) = &ir.items[item.0 as usize].kind else {
                            unreachable!()
                        };
                        state.ty
                    }
                    Root::State(ItemRef::Other(item)) => {
                        let OtherKind::State { ty, .. } = ir.others[item].kind else {
                            unreachable!()
                        };
                        ty
                    }
                };
                for step in &place.steps {
                    if matches!(step, Step::Payload { .. }) {
                        need(ty, false);
                    }
                    if let Step::Index { index, .. } = step {
                        value(ir, index, locals, need, target);
                    }
                    ty = ir.projected_type(ty, std::slice::from_ref(step));
                }
            }
            ExprKind::Lit(_) => {}
        }
    }
    fn body(
        ir: &FileIr,
        block: &Block,
        locals: &IdVec<LocalId, Local>,
        need: &mut impl FnMut(TypeId, bool),
        target: Target,
    ) {
        for statement in &block.stmts {
            match &statement.kind {
                StmtKind::Let { local, init } => {
                    if target == Target::Ts || init.is_none() {
                        need(locals[*local].ty, true);
                    }
                    if let Some(expr) = init {
                        value(ir, expr, locals, need, target);
                    }
                }
                StmtKind::Return(Some(expr)) | StmtKind::Expr(expr) | StmtKind::Drop(expr) => {
                    value(ir, expr, locals, need, target)
                }
                StmtKind::Assign { value: expr, .. } => value(ir, expr, locals, need, target),
                StmtKind::Match { subject, arms, .. } => {
                    need(subject.ty, true);
                    value(ir, subject, locals, need, target);
                    for arm in arms {
                        if let Some(guard) = &arm.guard {
                            value(ir, guard, locals, need, target);
                        }
                        body(ir, &arm.body, locals, need, target);
                    }
                }
                StmtKind::If { cond, then, els } => {
                    value(ir, cond, locals, need, target);
                    body(ir, then, locals, need, target);
                    body(ir, els, locals, need, target);
                }
                StmtKind::While {
                    cond, body: block, ..
                } => {
                    value(ir, cond, locals, need, target);
                    body(ir, block, locals, need, target);
                }
                StmtKind::ForRange {
                    range, body: block, ..
                } => {
                    value(ir, &range.from, locals, need, target);
                    value(ir, &range.to, locals, need, target);
                    body(ir, block, locals, need, target);
                }
                StmtKind::ForEach {
                    over, body: block, ..
                } => {
                    value(ir, over, locals, need, target);
                    body(ir, block, locals, need, target);
                }
                StmtKind::Scope(block) | StmtKind::Labeled { body: block, .. } => {
                    body(ir, block, locals, need, target)
                }
                _ => {}
            }
        }
    }
    let mut used = FxHashSet::default();
    let mut need = |ty, include_args| {
        let mut pending = vec![ty];
        while let Some(ty) = pending.pop() {
            match &ir.types[ty] {
                Type::Optional(inner) => pending.push(*inner),
                Type::Named { decl, args } => {
                    used.insert(*decl);
                    pending.extend(args);
                }
                Type::Shape { args, .. } if include_args => pending.extend(args),
                Type::Tuple(parts) if include_args => pending.extend(parts),
                Type::Array(element) => pending.push(*element),
                _ => {}
            }
        }
    };
    for item in items {
        match &item.kind {
            ItemKind::Type(id) => {
                let fields = ir.decls[*id].kind.fields();
                for field in fields {
                    need(field.ty, true);
                }
            }
            ItemKind::Fn(func)
            | ItemKind::Derived(Derived {
                func,
                native: false,
                ..
            }) => {
                need(func.result, true);
                for param in &func.params {
                    need(func.locals[param.local].ty, true);
                }
                body(ir, &func.body, &func.locals, &mut need, target);
            }
            ItemKind::State(state) => {
                need(state.ty, true);
                match &state.init {
                    StateInit::Constant(expr) => value(ir, expr, &state.locals, &mut need, target),
                    StateInit::Lazy(block) => body(ir, block, &state.locals, &mut need, target),
                }
            }
            ItemKind::Main(_) | ItemKind::Derived(_) => {}
        }
    }
    used
}
fn refs(item: &mut Item, visit: &mut impl FnMut(&mut ItemRef), copy: &mut impl FnMut(TypeId)) {
    match &mut item.kind {
        ItemKind::Fn(func) | ItemKind::Derived(canoa_ir::Derived { func, .. }) => {
            pattern_block_copies(&func.body, &func.locals, copy);
            block(&mut func.body, visit, copy)
        }
        ItemKind::Type(_) => {}
        ItemKind::State(state) => match &mut state.init {
            StateInit::Constant(value) => {
                pattern_expr_copies(value, &state.locals, copy);
                expr(value, visit, copy);
            }
            StateInit::Lazy(body) => {
                pattern_block_copies(body, &state.locals, copy);
                block(body, visit, copy);
            }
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
fn decl_refs(
    declaration: &mut TypeDecl,
    visit: &mut impl FnMut(&mut ItemRef),
    copy: &mut impl FnMut(TypeId),
) {
    let fields = declaration.kind.fields_mut();
    for field in fields {
        match &mut field.default {
            Some(FieldDefault::Hidden(reference)) => visit(reference),
            Some(FieldDefault::Constant(value)) => expr(value, visit, copy),
            None => {}
        }
    }
}
fn place(place: &mut Place, visit: &mut impl FnMut(&mut ItemRef), copy: &mut impl FnMut(TypeId)) {
    for index in place.indices_mut() {
        expr(index, visit, copy);
    }
    if let Root::State(reference) = &mut place.root {
        visit(reference);
    }
}
fn expr(value: &mut Expr, visit: &mut impl FnMut(&mut ItemRef), copy: &mut impl FnMut(TypeId)) {
    match &mut value.kind {
        ExprKind::Exit(Exit::Return(Some(value))) => expr(value, visit, copy),
        ExprKind::Exit(_) => {}
        ExprKind::Array(parts) => {
            for part in parts {
                expr(part.value_mut(), visit, copy);
            }
        }
        ExprKind::Tuple(parts) | ExprKind::Variant { payload: parts, .. } => {
            for part in parts {
                expr(part, visit, copy);
            }
        }
        ExprKind::Record { fields, .. } => {
            for field in fields {
                expr(&mut field.value, visit, copy);
            }
        }
        ExprKind::Use { place: target, how } => {
            place(target, visit, copy);
            if matches!(how, Use::Store(StoreMark::Copy(_))) {
                copy(value.ty);
            }
        }
        ExprKind::Call(call) => {
            // Native collection construction copies containers; TS and Kotlin also copy owned elements.
            if matches!(
                call.callee,
                Callee::Intrinsic(
                    Intrinsic::ArraySlice
                        | Intrinsic::ArrayConcat
                        | Intrinsic::ArrayToReversed
                        | Intrinsic::ArrayEntries
                        | Intrinsic::ArrayToSorted
                        | Intrinsic::ArrayMin
                        | Intrinsic::ArrayMax
                )
            ) {
                copy(value.ty);
            }
            if matches!(call.callee, Callee::Intrinsic(Intrinsic::ArrayFilled)) {
                copy(call.type_args[0]);
            }
            if let Callee::Fn(reference) = &mut call.callee {
                visit(reference);
            }
            fn hidden(argument: &mut HiddenArg, visit: &mut impl FnMut(&mut ItemRef)) {
                if let Some(reference) = &mut argument.item {
                    visit(reference);
                }
                for nested in &mut argument.hidden {
                    hidden(nested, visit);
                }
            }
            for argument in &mut call.hidden {
                hidden(argument, visit);
            }
            for arg in &mut call.args {
                match arg {
                    Arg::Value(value) => expr(value, visit, copy),
                    Arg::Mut(target, _) => place(target, visit, copy),
                }
            }
        }
        ExprKind::Unary { operand, .. }
        | ExprKind::Unwrap { operand, .. }
        | ExprKind::Is { operand, .. } => expr(operand, visit, copy),
        ExprKind::Binary { lhs, rhs, .. }
        | ExprKind::And(lhs, rhs)
        | ExprKind::Or(lhs, rhs)
        | ExprKind::Coalesce(lhs, rhs) => {
            expr(lhs, visit, copy);
            expr(rhs, visit, copy);
        }
        ExprKind::Match { subject, arms, .. } => {
            expr(subject, visit, copy);
            for arm in arms {
                if let Some(guard) = &mut arm.guard {
                    expr(guard, visit, copy);
                }
                match &mut arm.value {
                    ArmValue::Expr(value) => expr(value, visit, copy),
                    ArmValue::Leave(body) => block(body, visit, copy),
                }
            }
        }
        ExprKind::Cond { cond, then, els } => {
            expr(cond, visit, copy);
            expr(then, visit, copy);
            expr(els, visit, copy);
        }
        ExprKind::Template(template) => {
            for part in &mut template.parts {
                if let TemplatePart::Hole(value) = part {
                    expr(value, visit, copy);
                }
            }
        }
        ExprKind::Lit(_) => {}
    }
}
fn block(body: &mut Block, visit: &mut impl FnMut(&mut ItemRef), copy: &mut impl FnMut(TypeId)) {
    for statement in &mut body.stmts {
        match &mut statement.kind {
            StmtKind::Let {
                init: Some(value), ..
            }
            | StmtKind::Return(Some(value))
            | StmtKind::Expr(value)
            | StmtKind::Drop(value) => expr(value, visit, copy),
            StmtKind::Assign {
                place: target,
                value,
                ..
            } => {
                place(target, visit, copy);
                expr(value, visit, copy);
            }
            StmtKind::Match { subject, arms, .. } => {
                expr(subject, visit, copy);
                for arm in arms {
                    if let Some(guard) = &mut arm.guard {
                        expr(guard, visit, copy);
                    }
                    block(&mut arm.body, visit, copy);
                }
            }
            StmtKind::If { cond, then, els } => {
                expr(cond, visit, copy);
                block(then, visit, copy);
                block(els, visit, copy);
            }
            StmtKind::While { cond, body, .. } => {
                expr(cond, visit, copy);
                block(body, visit, copy);
            }
            StmtKind::ForRange { range, body, .. } => {
                expr(&mut range.from, visit, copy);
                expr(&mut range.to, visit, copy);
                block(body, visit, copy);
            }
            StmtKind::ForEach { over, body, .. } => {
                expr(over, visit, copy);
                block(body, visit, copy);
            }
            StmtKind::Scope(body) | StmtKind::Labeled { body, .. } => block(body, visit, copy),
            _ => {}
        }
    }
}

fn pattern_copy(pattern: &Pattern, locals: &IdVec<LocalId, Local>, copy: &mut impl FnMut(TypeId)) {
    match pattern {
        Pattern::Bind {
            local,
            mark: BindMark::Copied(_),
        } => copy(locals[*local].ty),
        Pattern::Tuple(parts)
        | Pattern::Or(parts)
        | Pattern::Variant {
            payload: Some(parts),
            ..
        } => {
            for part in parts {
                pattern_copy(part, locals, copy);
            }
        }
        Pattern::Record(fields) => {
            for (_, part) in fields {
                pattern_copy(part, locals, copy);
            }
        }
        _ => {}
    }
}
fn pattern_expr_copies(
    value: &Expr,
    locals: &IdVec<LocalId, Local>,
    copy: &mut impl FnMut(TypeId),
) {
    if let ExprKind::Match { arms, .. } = &value.kind {
        for arm in arms {
            pattern_copy(&arm.pattern, locals, copy);
            if let ArmValue::Leave(body) = &arm.value {
                pattern_block_copies(body, locals, copy);
            }
        }
    }
    for child in crate::never::children(value, true) {
        pattern_expr_copies(child, locals, copy);
    }
}
fn pattern_block_copies(
    body: &Block,
    locals: &IdVec<LocalId, Local>,
    copy: &mut impl FnMut(TypeId),
) {
    for statement in &body.stmts {
        for value in crate::never::statement_values(statement) {
            pattern_expr_copies(value, locals, copy);
        }
        match &statement.kind {
            StmtKind::Match { arms, .. } => {
                for arm in arms {
                    pattern_copy(&arm.pattern, locals, copy);
                    if let Some(guard) = &arm.guard {
                        pattern_expr_copies(guard, locals, copy);
                    }
                    pattern_block_copies(&arm.body, locals, copy);
                }
            }
            StmtKind::If { then, els, .. } => {
                pattern_block_copies(then, locals, copy);
                pattern_block_copies(els, locals, copy);
            }
            StmtKind::Scope(body)
            | StmtKind::Labeled { body, .. }
            | StmtKind::While { body, .. }
            | StmtKind::ForRange { body, .. }
            | StmtKind::ForEach { body, .. } => pattern_block_copies(body, locals, copy),
            _ => {}
        }
    }
}
