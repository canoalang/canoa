//! Step 12 of legalization for M1: private TypeScript items and exact source imports.
use canoa_base::{Configuration, FxHashMap, FxHashSet, IdVec, Target};
use canoa_ir::*;

pub(crate) fn run(ir: &mut FileIr, caps: &crate::Caps) {
    let target = caps.target;
    let mut edges = vec![Vec::new(); ir.items.len()];
    // Row 22: a target that cannot print an unused private item keeps only what a root reaches.
    let mut kept = vec![caps.unused_private_items; ir.items.len()];
    let mut work = Vec::new();
    let copy_targets: FxHashMap<_, _> = ir
        .copy_fns
        .iter()
        .map(|copy| {
            let mut references = Vec::new();
            if let Callee::Fn(reference) = copy.callee {
                references.push(reference);
            }
            for argument in &copy.hidden {
                dictionary_items(argument, &mut |reference| references.push(reference));
            }
            (copy.of, references)
        })
        .collect();
    let mut copy_uses = vec![Vec::new(); ir.items.len()];
    // A listing of a map or a set prints the copy of its result where the pass recorded a copy of its parts at
    // the receiver (values-and-ownership, section 7.7).
    let sites = ir.listing_sites();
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
        let mut listing = |value: &mut Expr| {
            if let ExprKind::Call(call) = &value.kind
                && listing_copies(&sites, &ir.types, call, value.ty)
            {
                copy_uses[index].push(value.ty);
            }
        };
        match &mut item.kind {
            ItemKind::Fn(func) => crate::lower::generics::walk_block(&mut func.body, &mut listing),
            ItemKind::State(StateCell {
                init: StateInit::Lazy(body),
                ..
            }) => crate::lower::generics::walk_block(body, &mut listing),
            ItemKind::State(StateCell {
                init: StateInit::Constant(value),
                ..
            }) => crate::lower::generics::walk_expr(value, &mut listing),
            _ => {}
        }
        for ty in &copy_uses[index] {
            if let Some(references) = copy_targets.get(ty) {
                edges[index].extend(references.iter().filter_map(|reference| match reference {
                    ItemRef::Own(id) => Some(*id),
                    _ => None,
                }));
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
        if root || ir.tests.iter().any(|test| test.item.0 as usize == index) {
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
        for declaration in printed_type_uses(ir, std::iter::once(item), Printing::all(Target::Ts)) {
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
    for test in &mut ir.tests {
        test.item = own[test.item.0 as usize].expect("test root retained");
    }
    remap_references(ir, &mut remap);
    ir.others = others;
    let native_copies: FxHashSet<_> = ir.others.iter().filter_map(|(id, item)| matches!(&item.kind, OtherKind::Derived(derived) if derived.native && derived.kind == DerivedKind::Copy).then_some(id)).collect();
    let mut printed = |ir: &mut FileIr, at: Printing| {
        let mut printed = FxHashSet::default();
        for item in &mut ir.items {
            if at.holds(item.cfg.as_ref()) == Some(false) {
                continue;
            }
            refs_for(
                item,
                &mut |reference| {
                    if let ItemRef::Other(id) = reference
                        && (target != Target::Rust || !native_copies.contains(id))
                    {
                        printed.insert(*id);
                    }
                },
                &mut |_| {},
                Some(at),
            );
        }
        printed
    };
    let mut printed_others = printed(ir, Printing::all(target));
    for copy in ir.copy_fns.iter().filter(|_| target != Target::Rust) {
        if let Callee::Fn(ItemRef::Other(id)) = copy.callee {
            printed_others.insert(id);
        }
        for argument in &copy.hidden {
            dictionary_items(argument, &mut |reference| {
                if let ItemRef::Other(id) = reference {
                    printed_others.insert(id);
                }
            });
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
        printed_type_uses(ir, ir.items.iter(), Printing::all(target))
    } else {
        FxHashSet::default()
    };
    for (id, declaration) in ir.decls.iter() {
        if declaration.module == ir.module || declaration.name.in_runtime() {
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
    if target == Target::Rust && ir.imports.iter().any(|import| !import.names.is_empty()) {
        native_imports(ir, &mut printed);
    }
    foreign_imports(ir, target);
    // An unused lazy state is never first-used, so dropping its initializer executes no effects.
    // A kept state retains every item/import that its initializer names.
}

/// The code of a target, or the part of it that one native build has.
#[derive(Clone, Copy)]
struct Printing {
    target: Target,
    build: Option<Configuration>,
}

impl Printing {
    fn all(target: Target) -> Self {
        Self {
            target,
            build: None,
        }
    }

    /// Whether the build has a part with this condition; `None` when it is no single build.
    fn holds(&self, cfg: Option<&NativeCond>) -> Option<bool> {
        self.build
            .map(|build| cfg.is_none_or(|cond| build.eval(cond)))
    }
}

/// A module that only some native builds have is there for no other one, so an import carries the condition of the
/// code that uses it.
fn native_imports(
    ir: &mut FileIr,
    printed: &mut impl FnMut(&mut FileIr, Printing) -> FxHashSet<OtherId>,
) {
    let mut conds: Vec<NativeCond> = Vec::new();
    for item in &ir.items {
        native_conditions(item, &mut conds);
    }
    let mut seen = FxHashSet::default();
    conds.retain(|cond| *cond != NativeCond::True && seen.insert(cond.clone()));
    if conds.is_empty() {
        return;
    }
    let builds: Vec<_> = crate::native_builds().collect();
    let mut items: FxHashMap<OtherId, Vec<bool>> = FxHashMap::default();
    let mut types: FxHashMap<DeclId, Vec<bool>> = FxHashMap::default();
    for (index, &build) in builds.iter().enumerate() {
        let at = Printing {
            target: Target::Rust,
            build: Some(build),
        };
        let absent = || vec![false; builds.len()];
        for id in printed(ir, at) {
            items.entry(id).or_insert_with(absent)[index] = true;
        }
        for id in printed_type_uses(ir, ir.items.iter(), at) {
            types.entry(id).or_insert_with(absent)[index] = true;
        }
    }
    let cond = |used: Option<&Vec<bool>>, own: &Option<NativeCond>| {
        let used = used.filter(|used| used.contains(&false))?;
        let values = |cond: &NativeCond| -> Vec<bool> {
            builds.iter().map(|build| build.eval(cond)).collect()
        };
        let exact = own.iter().chain(&conds).find(|cond| values(cond) == *used);
        exact.cloned().or_else(|| {
            // Each use stands in a part with one of the conditions, so those of the uses cover the set.
            let mut left = used.clone();
            let mut found: Option<NativeCond> = None;
            for cond in &conds {
                let values = values(cond);
                if values.iter().zip(used).all(|(value, used)| *used || !value)
                    && values
                        .iter()
                        .zip(&left)
                        .any(|(value, left)| *value && *left)
                {
                    left.iter_mut()
                        .zip(values)
                        .for_each(|(left, value)| *left &= !value);
                    found = Some(match found {
                        Some(found) => NativeCond::Or(Box::new(found), Box::new(cond.clone())),
                        None => cond.clone(),
                    });
                }
            }
            found.filter(|_| !left.contains(&true))
        })
    };
    for import in &ir.imports {
        for name in &import.names {
            match name {
                ImportName::Item(id) => {
                    let found = cond(items.get(id), &ir.others[*id].cfg);
                    let own = &mut ir.others[*id].cfg;
                    *own = found.or(own.take());
                }
                ImportName::Type(id) => {
                    let found = cond(types.get(id), &ir.decls[*id].cfg);
                    let own = &mut ir.decls[*id].cfg;
                    *own = found.or(own.take());
                }
            }
        }
    }
}

/// The condition of each part of an item that a native build has or leaves out.
fn native_conditions(item: &Item, found: &mut Vec<NativeCond>) {
    let around = item.cfg.clone().unwrap_or(NativeCond::True);
    found.push(around.clone());
    let mut blocks = Vec::new();
    let mut pending = Vec::new();
    match &item.kind {
        ItemKind::Fn(func) | ItemKind::Derived(Derived { func, .. }) => {
            blocks.push((&func.body, around));
        }
        ItemKind::State(state) => match &state.init {
            StateInit::Constant(value) => pending.push((value, around)),
            StateInit::Lazy(block) => blocks.push((block, around)),
        },
        ItemKind::Main(_) | ItemKind::Type(_) => {}
    }
    loop {
        while let Some((value, around)) = pending.pop() {
            let inner = crate::never::expr_blocks(value).into_iter();
            blocks.extend(inner.map(|block| (block, around.clone())));
            let inner = crate::never::children(value, true).into_iter();
            pending.extend(inner.map(|value| (value, around.clone())));
        }
        let Some((block, around)) = blocks.pop() else {
            return;
        };
        for statement in &block.stmts {
            if let StmtKind::NativeIf { cond, then, els } = &statement.kind {
                for (block, cond) in [(then, cond.clone()), (els, cond.negated())] {
                    let cond = around.and(&cond);
                    found.push(cond.clone());
                    blocks.push((block, cond));
                }
                continue;
            }
            let inner = crate::never::statement_values(statement).into_iter();
            pending.extend(inner.map(|value| (value, around.clone())));
            let inner = crate::never::child_blocks(statement).into_iter();
            blocks.extend(inner.map(|block| (block, around.clone())));
        }
    }
}

/// Keeps the foreign names that the native texts of the target name (interop, section 5.3, rule 4).
fn foreign_imports(ir: &mut FileIr, target: Target) {
    let mut imports = std::mem::take(&mut ir.foreign_imports);
    imports.retain(|import| {
        import.target == target && (target != Target::Ts || &*import.spec != "global")
    });
    let blocks = ir.raw.iter().filter(|block| block.target == target);
    let texts = ir.items.iter().filter_map(|item| match &item.kind {
        ItemKind::Fn(func) => func.inline_text(target),
        _ => None,
    });
    let mut values: FxHashSet<String> = blocks
        .map(|block| &block.text)
        .chain(texts)
        .flat_map(|text| raw_names(&text.text))
        .map(Into::into)
        .collect();
    let mut types: FxHashSet<String> = ir
        .items
        .iter()
        .filter_map(|item| match item.kind {
            ItemKind::Type(id) => Some(ir.decls[id].kind.foreign(target)),
            _ => None,
        })
        .flatten()
        .flat_map(|entry| raw_names(&entry.text.text))
        .map(Into::into)
        .collect();
    if !imports.is_empty() {
        for item in &ir.items {
            foreign_names(item, &mut values, &mut types);
        }
    }
    imports.retain_mut(|import| {
        let written = import.names.is_empty();
        import.names.retain_mut(|name| {
            name.type_only = !values.contains(&*name.local);
            !name.type_only || types.contains(&*name.local)
        });
        written || !import.names.is_empty()
    });
    ir.foreign_imports = imports;
}

/// The names of the operations on foreign values: values, and the types of `as`.
fn foreign_names(item: &Item, values: &mut FxHashSet<String>, types: &mut FxHashSet<String>) {
    let mut blocks = Vec::new();
    let mut pending = Vec::new();
    match &item.kind {
        ItemKind::Fn(func) | ItemKind::Derived(Derived { func, .. }) => blocks.push(&func.body),
        ItemKind::State(state) => match &state.init {
            StateInit::Constant(value) => pending.push(value),
            StateInit::Lazy(block) => blocks.push(block),
        },
        ItemKind::Main(_) | ItemKind::Type(_) => {}
    }
    loop {
        while let Some(value) = pending.pop() {
            if let ExprKind::Foreign(op) = &value.kind {
                match &**op {
                    ForeignOp::Name(name) => {
                        // `m.x` of `import * as m` is one name.
                        let first = name.split('.').next().expect("a name");
                        values.insert(first.to_owned());
                    }
                    ForeignOp::As { name, .. } => {
                        let first = name.split('.').next().expect("a name");
                        types.insert(first.to_owned());
                    }
                    _ => {}
                }
            }
            blocks.extend(crate::never::expr_blocks(value));
            pending.extend(crate::never::children(value, true));
        }
        let Some(block) = blocks.pop() else {
            return;
        };
        for statement in &block.stmts {
            pending.extend(crate::never::statement_values(statement));
            blocks.extend(crate::never::child_blocks(statement));
        }
    }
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

pub(crate) fn remap_references(ir: &mut FileIr, visit: &mut impl FnMut(&mut ItemRef)) {
    for item in &mut ir.items {
        refs(item, visit, &mut |_| {});
    }
    for copy in &mut ir.copy_fns {
        if let Callee::Fn(reference) = &mut copy.callee {
            visit(reference);
        }
        for argument in &mut copy.hidden {
            dictionary_references(argument, visit);
        }
    }
    for index in 0..ir.decls.len() {
        decl_refs(&mut ir.decls[DeclId(index as u32)], visit, &mut |_| {});
    }
}

/// A lambda that calls a made function of the main actor, such as the default of a field that reads module
/// state, belongs to the main actor too. The body of the lambda names no function there, so the checker
/// facts of its names do not show it.
pub(crate) fn isolate_lambdas(ir: &mut FileIr) {
    let made = |func: &Func| {
        func.isolation == Isolation::MainActor
            && matches!(&func.name, Name::Made(name) if !matches!(name, MadeName::Lambda { .. }))
    };
    let mut main: FxHashSet<ItemRef> = FxHashSet::default();
    for (index, item) in ir.items.iter().enumerate() {
        if matches!(&item.kind, ItemKind::Fn(func) if made(func)) {
            main.insert(ItemRef::Own(ItemId(index as u32)));
        }
    }
    for (id, other) in ir.others.iter() {
        if matches!(&other.kind, OtherKind::Fn(func) if made(func)) {
            main.insert(ItemRef::Other(id));
        }
    }
    let mut changed = !main.is_empty();
    while std::mem::take(&mut changed) {
        for (index, item) in ir.items.iter_mut().enumerate() {
            let free = matches!(&item.kind, ItemKind::Fn(func)
                if func.isolation == Isolation::Nonisolated
                    && matches!(func.name, Name::Made(MadeName::Lambda { .. })));
            let mut calls = false;
            if free {
                refs(
                    item,
                    &mut |found| calls |= main.contains(found),
                    &mut |_| {},
                );
            }
            if calls && let ItemKind::Fn(func) = &mut item.kind {
                func.isolation = Isolation::MainActor;
                main.insert(ItemRef::Own(ItemId(index as u32)));
                changed = true;
            }
        }
    }
}

/// Keep type dependencies aligned with the annotations and constructors the target prints.
fn printed_type_uses<'a>(
    ir: &FileIr,
    items: impl IntoIterator<Item = &'a Item>,
    at: Printing,
) -> FxHashSet<DeclId> {
    fn value(
        ir: &FileIr,
        expr: &Expr,
        locals: &IdVec<LocalId, Local>,
        need: &mut impl FnMut(TypeId, bool),
        at: Printing,
    ) {
        match &expr.kind {
            ExprKind::Exit(Exit::Return(Some(expr))) => value(ir, expr, locals, need, at),
            ExprKind::Exit(_) => {}
            ExprKind::FnRef(_, captures) => {
                // Rust writes the type of the function, with the parameters that the lambda leaves out.
                if at.target == Target::Rust {
                    need(expr.ty, true);
                }
                for capture in captures {
                    value(ir, capture, locals, need, at);
                }
            }
            ExprKind::Array(parts) => {
                need(expr.ty, true);
                for part in parts {
                    value(ir, part.value(), locals, need, at);
                }
            }
            ExprKind::Tuple(parts) => {
                if matches!(at.target, Target::Swift | Target::Kotlin) {
                    need(expr.ty, true);
                }
                for part in parts {
                    value(ir, part, locals, need, at);
                }
            }
            ExprKind::Variant { ty, payload, .. } => {
                if at.target != Target::Ts {
                    need(*ty, false);
                }
                for part in payload {
                    value(ir, part, locals, need, at);
                }
            }
            ExprKind::Record { ty, fields } => {
                if at.target != Target::Ts {
                    need(*ty, false);
                }
                for field in fields {
                    value(ir, &field.value, locals, need, at);
                }
            }
            ExprKind::Call(call) => {
                for argument in &call.type_args {
                    need(*argument, true);
                }
                if at.target != Target::Rust {
                    let mut pending: Vec<_> = call.hidden.iter().collect();
                    while let Some(argument) = pending.pop() {
                        need(argument.of, true);
                        pending.extend(&argument.hidden);
                    }
                }
                for arg in call.args.iter().flat_map(Arg::children) {
                    value(ir, arg, locals, need, at);
                }
            }
            ExprKind::Try(operand)
            | ExprKind::Await(operand)
            | ExprKind::Spawn(operand)
            | ExprKind::Unary { operand, .. }
            | ExprKind::Unwrap { operand, .. } => value(ir, operand, locals, need, at),
            ExprKind::ToCanoa(operand) => {
                let mut seen = FxHashSet::default();
                let mut pending = vec![expr.ty];
                while let Some(ty) = pending.pop() {
                    if seen.insert(ty) {
                        need(ty, true);
                        pending.extend(ir.type_parts(ty));
                    }
                }
                value(ir, operand, locals, need, at);
            }
            ExprKind::Foreign(op) => {
                if let ForeignOp::Call { type_args, .. } | ForeignOp::New { type_args, .. } = &**op
                {
                    for argument in type_args {
                        need(*argument, true);
                    }
                }
                for operand in op.operands() {
                    value(ir, operand, locals, need, at);
                }
            }
            ExprKind::Is { operand, .. } => {
                need(operand.ty, false);
                value(ir, operand, locals, need, at);
            }
            ExprKind::Binary { lhs, rhs, .. }
            | ExprKind::And(lhs, rhs)
            | ExprKind::Coalesce(lhs, rhs)
            | ExprKind::Or(lhs, rhs) => {
                value(ir, lhs, locals, need, at);
                value(ir, rhs, locals, need, at);
            }
            ExprKind::Match { subject, arms, .. } => {
                need(subject.ty, true);
                value(ir, subject, locals, need, at);
                for arm in arms {
                    if let Some(guard) = &arm.guard {
                        value(ir, guard, locals, need, at);
                    }
                    match &arm.value {
                        ArmValue::Expr(expr) => value(ir, expr, locals, need, at),
                        ArmValue::Leave(block) => body(ir, block, locals, need, at),
                    }
                }
            }
            ExprKind::Cond { cond, then, els } => {
                value(ir, cond, locals, need, at);
                value(ir, then, locals, need, at);
                value(ir, els, locals, need, at);
            }
            ExprKind::Template(template) => {
                for part in &template.parts {
                    if let TemplatePart::Hole(expr) = part {
                        value(ir, expr, locals, need, at);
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
                    if let Step::Index { index, .. } | Step::Entry { key: index } = step {
                        value(ir, index, locals, need, at);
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
        at: Printing,
    ) {
        for statement in &block.stmts {
            match &statement.kind {
                StmtKind::Let { local, init } => {
                    let written = init
                        .as_ref()
                        .is_none_or(|init| init.is_alias() || init.leaves_type_open());
                    if at.target == Target::Ts || written {
                        need(locals[*local].ty, true);
                    }
                    if let Some(expr) = init {
                        value(ir, expr, locals, need, at);
                    }
                }
                StmtKind::Return(Some(expr)) | StmtKind::Expr(expr) | StmtKind::Drop(expr) => {
                    value(ir, expr, locals, need, at)
                }
                StmtKind::Assign { value: expr, .. } => value(ir, expr, locals, need, at),
                StmtKind::Match { subject, arms, .. } => {
                    need(subject.ty, true);
                    value(ir, subject, locals, need, at);
                    for arm in arms {
                        if let Some(guard) = &arm.guard {
                            value(ir, guard, locals, need, at);
                        }
                        body(ir, &arm.body, locals, need, at);
                    }
                }
                StmtKind::If { cond, then, els } => {
                    value(ir, cond, locals, need, at);
                    body(ir, then, locals, need, at);
                    body(ir, els, locals, need, at);
                }
                StmtKind::NativeIf { cond, then, els } => {
                    if at.holds(Some(cond)) != Some(false) {
                        body(ir, then, locals, need, at);
                    }
                    if at.holds(Some(cond)) != Some(true) {
                        body(ir, els, locals, need, at);
                    }
                }
                StmtKind::While {
                    cond, body: block, ..
                } => {
                    value(ir, cond, locals, need, at);
                    body(ir, block, locals, need, at);
                }
                StmtKind::ForRange {
                    range, body: block, ..
                } => {
                    value(ir, &range.from, locals, need, at);
                    value(ir, &range.to, locals, need, at);
                    body(ir, block, locals, need, at);
                }
                StmtKind::ForEach {
                    over, body: block, ..
                } => {
                    value(ir, over, locals, need, at);
                    body(ir, block, locals, need, at);
                }
                StmtKind::Scope(block) | StmtKind::Labeled { body: block, .. } => {
                    body(ir, block, locals, need, at)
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
                Type::Array(element) | Type::Set(element) | Type::Cell(element) => {
                    pending.push(*element)
                }
                Type::Fn { params, result, .. } => {
                    pending.extend(params);
                    pending.push(*result);
                }
                Type::Map(key, value) => {
                    pending.push(*key);
                    pending.push(*value);
                }
                _ => {}
            }
        }
    };
    for item in items {
        if at.holds(item.cfg.as_ref()) == Some(false) {
            continue;
        }
        match &item.kind {
            ItemKind::Type(id) => {
                let fields = ir.decls[*id].kind.fields();
                for field in fields {
                    need(field.ty, true);
                }
                if let DeclKind::Alias(ty) = ir.decls[*id].kind {
                    need(ty, true);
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
                body(ir, &func.body, &func.locals, &mut need, at);
            }
            ItemKind::State(state) => {
                need(state.ty, true);
                match &state.init {
                    StateInit::Constant(expr) => value(ir, expr, &state.locals, &mut need, at),
                    StateInit::Lazy(block) => body(ir, block, &state.locals, &mut need, at),
                }
            }
            ItemKind::Main(_) | ItemKind::Derived(_) => {}
        }
    }
    used
}
fn refs(item: &mut Item, visit: &mut impl FnMut(&mut ItemRef), copy: &mut impl FnMut(TypeId)) {
    refs_for(item, visit, copy, None);
}
fn refs_for(
    item: &mut Item,
    visit: &mut impl FnMut(&mut ItemRef),
    copy: &mut impl FnMut(TypeId),
    printing: Option<Printing>,
) {
    match &mut item.kind {
        ItemKind::Fn(func) | ItemKind::Derived(canoa_ir::Derived { func, .. }) => {
            pattern_block_copies(&func.body, &func.locals, copy);
            block(&mut func.entry.checks, visit, copy, printing);
            for (_, value) in &mut func.entry.params {
                expr(value, visit, copy, printing);
            }
            if let Some((_, value)) = &mut func.entry.result {
                expr(value, visit, copy, printing);
            }
            block(&mut func.body, visit, copy, printing)
        }
        ItemKind::Type(_) => {}
        ItemKind::State(state) => match &mut state.init {
            StateInit::Constant(value) => {
                pattern_expr_copies(value, &state.locals, copy);
                expr(value, visit, copy, printing);
            }
            StateInit::Lazy(body) => {
                pattern_block_copies(body, &state.locals, copy);
                block(body, visit, copy, printing);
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
    let printing = None;
    let fields = declaration.kind.fields_mut();
    for field in fields {
        match &mut field.default {
            Some(FieldDefault::Hidden(reference)) => visit(reference),
            Some(FieldDefault::Constant(value)) => expr(value, visit, copy, printing),
            None => {}
        }
    }
}
fn place(
    place: &mut Place,
    visit: &mut impl FnMut(&mut ItemRef),
    copy: &mut impl FnMut(TypeId),
    printing: Option<Printing>,
) {
    for index in place.indices_mut() {
        expr(index, visit, copy, printing);
    }
    if let Root::State(reference) = &mut place.root {
        visit(reference);
    }
}
fn expr(
    value: &mut Expr,
    visit: &mut impl FnMut(&mut ItemRef),
    copy: &mut impl FnMut(TypeId),
    printing: Option<Printing>,
) {
    match &mut value.kind {
        ExprKind::Exit(Exit::Return(Some(value))) => expr(value, visit, copy, printing),
        ExprKind::Exit(_) => {}
        ExprKind::FnRef(reference, captures) => {
            visit(reference);
            for capture in captures {
                expr(capture, visit, copy, printing);
            }
        }
        ExprKind::Array(parts) => {
            for part in parts {
                expr(part.value_mut(), visit, copy, printing);
            }
        }
        ExprKind::Tuple(parts) | ExprKind::Variant { payload: parts, .. } => {
            for part in parts {
                expr(part, visit, copy, printing);
            }
        }
        ExprKind::Record { fields, .. } => {
            for field in fields {
                expr(&mut field.value, visit, copy, printing);
            }
        }
        ExprKind::Use { place: target, how } => {
            place(target, visit, copy, printing);
            if matches!(how, Use::Store(StoreMark::Plain | StoreMark::Copy(_))) {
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
                        | Intrinsic::ResultOk
                        | Intrinsic::ResultErr
                        | Intrinsic::TaskWait
                        | Intrinsic::TaskAll
                )
            ) && !call.takes_payload()
            {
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
            for arg in &mut call.args {
                match arg {
                    Arg::Value(value) => expr(value, visit, copy, printing),
                    Arg::Mut(target, _) => place(target, visit, copy, printing),
                }
            }
            if printing.is_some_and(|at| at.target == Target::Rust) {
                if matches!(
                    call.callee,
                    Callee::Intrinsic(
                        Intrinsic::ArrayIncludes
                            | Intrinsic::ArrayIndexOf
                            | Intrinsic::ArrayLastIndexOf
                            | Intrinsic::ArraySort
                            | Intrinsic::ArrayToSorted
                            | Intrinsic::ArrayMin
                            | Intrinsic::ArrayMax
                    )
                ) && let Some(reference) = call
                    .hidden
                    .first_mut()
                    .and_then(|argument| argument.item.as_mut())
                {
                    visit(reference);
                }
            } else {
                for argument in &mut call.hidden {
                    hidden(argument, visit);
                }
            }
        }
        ExprKind::Try(operand)
        | ExprKind::ToCanoa(operand)
        | ExprKind::Await(operand)
        | ExprKind::Spawn(operand)
        | ExprKind::Unary { operand, .. }
        | ExprKind::Unwrap { operand, .. }
        | ExprKind::Is { operand, .. } => expr(operand, visit, copy, printing),
        ExprKind::Foreign(op) => {
            for operand in op.operands_mut() {
                expr(operand, visit, copy, printing);
            }
        }
        ExprKind::Binary { lhs, rhs, .. }
        | ExprKind::And(lhs, rhs)
        | ExprKind::Or(lhs, rhs)
        | ExprKind::Coalesce(lhs, rhs) => {
            expr(lhs, visit, copy, printing);
            expr(rhs, visit, copy, printing);
        }
        ExprKind::Match { subject, arms, .. } => {
            expr(subject, visit, copy, printing);
            for arm in arms {
                if let Some(guard) = &mut arm.guard {
                    expr(guard, visit, copy, printing);
                }
                match &mut arm.value {
                    ArmValue::Expr(value) => expr(value, visit, copy, printing),
                    ArmValue::Leave(body) => block(body, visit, copy, printing),
                }
            }
        }
        ExprKind::Cond { cond, then, els } => {
            expr(cond, visit, copy, printing);
            expr(then, visit, copy, printing);
            expr(els, visit, copy, printing);
        }
        ExprKind::Template(template) => {
            for part in &mut template.parts {
                if let TemplatePart::Hole(value) = part {
                    expr(value, visit, copy, printing);
                }
            }
        }
        ExprKind::Lit(_) => {}
    }
}
fn block(
    body: &mut Block,
    visit: &mut impl FnMut(&mut ItemRef),
    copy: &mut impl FnMut(TypeId),
    printing: Option<Printing>,
) {
    for statement in &mut body.stmts {
        match &mut statement.kind {
            StmtKind::Let {
                init: Some(value), ..
            }
            | StmtKind::Return(Some(value))
            | StmtKind::Expr(value)
            | StmtKind::Drop(value) => expr(value, visit, copy, printing),
            StmtKind::Assign {
                place: target,
                value,
                ..
            } => {
                place(target, visit, copy, printing);
                expr(value, visit, copy, printing);
            }
            StmtKind::Match { subject, arms, .. } => {
                expr(subject, visit, copy, printing);
                for arm in arms {
                    if let Some(guard) = &mut arm.guard {
                        expr(guard, visit, copy, printing);
                    }
                    block(&mut arm.body, visit, copy, printing);
                }
            }
            StmtKind::If { cond, then, els } => {
                expr(cond, visit, copy, printing);
                block(then, visit, copy, printing);
                block(els, visit, copy, printing);
            }
            StmtKind::NativeIf { cond, then, els } => {
                let holds = printing.and_then(|at| at.holds(Some(cond)));
                if holds != Some(false) {
                    block(then, visit, copy, printing);
                }
                if holds != Some(true) {
                    block(els, visit, copy, printing);
                }
            }
            StmtKind::While { cond, body, .. } => {
                expr(cond, visit, copy, printing);
                block(body, visit, copy, printing);
            }
            StmtKind::ForRange { range, body, .. } => {
                expr(&mut range.from, visit, copy, printing);
                expr(&mut range.to, visit, copy, printing);
                block(body, visit, copy, printing);
            }
            StmtKind::ForEach { over, body, .. } => {
                expr(over, visit, copy, printing);
                block(body, visit, copy, printing);
            }
            StmtKind::Scope(body) | StmtKind::Labeled { body, .. } => {
                block(body, visit, copy, printing)
            }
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
            StmtKind::If { then, els, .. } | StmtKind::NativeIf { then, els, .. } => {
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

fn dictionary_items(argument: &HiddenArg, visit: &mut impl FnMut(ItemRef)) {
    if let Some(reference) = argument.item {
        visit(reference);
    }
    for nested in &argument.hidden {
        dictionary_items(nested, visit);
    }
}
fn dictionary_references(argument: &mut HiddenArg, visit: &mut impl FnMut(&mut ItemRef)) {
    if let Some(reference) = &mut argument.item {
        visit(reference);
    }
    for nested in &mut argument.hidden {
        dictionary_references(nested, visit);
    }
}
