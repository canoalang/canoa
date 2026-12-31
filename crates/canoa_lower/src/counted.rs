//! Records that Rust holds in an `Rc` (`toolchain/ir.md`, section 11.3, step 20). A copy of a record is a deep clone
//! on Rust. A private record that no code changes can stand behind a reference count, so its copy is one increment.
//!
//! The count costs one more allocation for each new value, so only a type that the program copies gets it:
//!
//! - its values stand in a list, a map or a set that a statement copies, or one value is copied and holds such a part;
//! - the copy can run many times: it is in a loop, or in a function that a loop calls ([`repeated`]).
//!
//! A list that goes from one such record to another gets its own count in both (`rust_lists`).
use canoa_base::{FxHashMap, FxHashSet, Idx as _};
use canoa_ir::walk::{child_blocks, children_mut, statement_values, statement_values_mut};
use canoa_ir::*;

use crate::frozen::{assigned, candidates, parts};
use crate::legalize::blocks_mut;

type Decls = FxHashSet<DeclId>;

pub(crate) fn run(ir: &mut FileIr) {
    let fits = |class| matches!(class, TypeClass::SharedHeap | TypeClass::Owned);
    let mut records = candidates(ir, fits);
    records.retain(|decl| {
        matches!(ir.decls[*decl].kind, DeclKind::Record { .. }) && !ir.holds_function(*decl)
    });
    if records.is_empty() {
        return;
    }
    for decl in written(ir, &records) {
        records.remove(&decl);
    }
    let repeated = repeated(ir);
    let shared = copied(ir, &records, &repeated);
    let lists = listed(ir, &records, &shared, &repeated);
    if !lists.is_empty() {
        each_body(ir, |ir, body| sink(ir, body, &lists));
    }
    for decl in &shared {
        ir.decls[*decl].native.rust_shared = true;
    }
    for decl in lists {
        ir.decls[decl].native.rust_lists = true;
    }
}

/// The locals and the body of an item.
fn body_of(item: &Item) -> Option<(&canoa_base::IdVec<LocalId, Local>, &Block)> {
    match &item.kind {
        ItemKind::Fn(func) | ItemKind::Derived(Derived { func, .. }) => {
            Some((&func.locals, &func.body))
        }
        ItemKind::State(StateCell {
            init: StateInit::Lazy(body),
            locals,
            ..
        }) => Some((locals, body)),
        _ => None,
    }
}

fn each_body(ir: &mut FileIr, mut visit: impl FnMut(&Typed, &mut Block)) {
    let mut items = std::mem::take(&mut ir.items);
    for item in &mut items {
        let (body, locals) = match &mut item.kind {
            ItemKind::Fn(func) => (&mut func.body, &func.locals),
            ItemKind::State(StateCell {
                init: StateInit::Lazy(body),
                locals,
                ..
            }) => (body, &*locals),
            _ => continue,
        };
        let uses = uses(body);
        visit(&Typed { ir, locals, uses }, body);
    }
    ir.items = items;
}

struct Typed<'a> {
    ir: &'a FileIr,
    locals: &'a canoa_base::IdVec<LocalId, Local>,
    uses: Uses,
}

impl Typed<'_> {
    /// Each step of the place that takes a field of one of the records: its position, and the record. A place that
    /// starts at module state gives none, because no part moves out of it.
    fn fields(&self, place: &Place, records: &Decls) -> Vec<(usize, DeclId)> {
        let Root::Local(root) = place.root else {
            return Vec::new();
        };
        let mut ty = self.locals[root].ty;
        let mut found = Vec::new();
        for (at, step) in place.steps.iter().enumerate() {
            if let (Step::Field(_), Type::Named { decl, .. }) = (step, &self.ir.types[ty])
                && records.contains(decl)
            {
                found.push((at, *decl));
            }
            ty = self.ir.projected_type(ty, std::slice::from_ref(step));
        }
        found
    }
}

/// The records with a value that code changes through one of its parts, and those that a constant of the module makes:
/// a constant of Rust cannot allocate.
fn written(ir: &FileIr, records: &Decls) -> Decls {
    let mut found = Decls::default();
    for item in &ir.items {
        if let ItemKind::State(StateCell {
            init: StateInit::Constant(value),
            ..
        }) = &item.kind
        {
            walk::each_part(value, &mut |part| {
                if let ExprKind::Record { ty, .. } = part.kind {
                    found.extend(ir.among(records, ty));
                }
            });
        }
        let Some((locals, body)) = body_of(item) else {
            continue;
        };
        let changed = uses(body).changed;
        let mut change = |place: &Place| {
            let mut ty = match place.root {
                Root::Local(local) => locals[local].ty,
                Root::State(item) => ir.state_type(item),
            };
            for step in &place.steps {
                if let (Step::Field(_), Type::Named { decl, .. }) = (step, &ir.types[ty]) {
                    found.extend(records.contains(decl).then_some(*decl));
                }
                ty = ir.projected_type(ty, std::slice::from_ref(step));
            }
        };
        each_statement(body, &mut |stmt| {
            match &stmt.kind {
                StmtKind::Assign { place, .. } => change(place),
                StmtKind::ForEach {
                    over,
                    kind: LoopKind::Mut(_),
                    ..
                } => {
                    if let ExprKind::Use { place, .. } = &over.kind {
                        change(place);
                    }
                }
                _ => {}
            }
            each_value(stmt, &mut |value| match &value.kind {
                ExprKind::Call(call) => {
                    for arg in &call.args {
                        if let Arg::Mut(place, _) = arg {
                            change(place);
                        }
                    }
                }
                // One pattern takes the parts of a variable that changes in an optional or a payload, and no pattern
                // goes through an `Rc`.
                ExprKind::Use { place, .. }
                    if matches!(place.root, Root::Local(local) if changed.contains(&local))
                        && (place.steps.iter()).any(|step| {
                            matches!(step, Step::Unwrap { .. } | Step::Payload { .. })
                        }) =>
                {
                    change(place);
                }
                _ => {}
            });
        });
    }
    found
}

/// Each statement of the block, and of the blocks inside it, those in expressions too.
fn each_statement<'b>(block: &'b Block, visit: &mut dyn FnMut(&'b Stmt)) {
    for stmt in &block.stmts {
        visit(stmt);
        inner_blocks(stmt, &mut |body| each_statement(body, visit));
    }
}

fn inner_blocks<'b>(stmt: &'b Stmt, visit: &mut dyn FnMut(&'b Block)) {
    child_blocks(stmt).into_iter().for_each(&mut *visit);
    for value in statement_values(stmt) {
        walk::expr_blocks(value).into_iter().for_each(&mut *visit);
    }
}

/// Each expression of the statement, without those of the statements inside it.
fn each_value<'b>(stmt: &'b Stmt, visit: &mut dyn FnMut(&'b Expr)) {
    fn value<'b>(expr: &'b Expr, visit: &mut dyn FnMut(&'b Expr)) {
        visit(expr);
        for part in walk::children(expr, true) {
            value(part, visit);
        }
    }
    if let StmtKind::Match { arms, .. } = &stmt.kind {
        (arms.iter().filter_map(|arm| arm.guard.as_ref())).for_each(|guard| value(guard, visit));
    }
    (statement_values(stmt).into_iter()).for_each(|expr| value(expr, visit));
}

fn loops(stmt: &Stmt) -> bool {
    matches!(
        stmt.kind,
        StmtKind::ForEach { .. } | StmtKind::ForRange { .. } | StmtKind::While { .. }
    )
}

/// Whether the body runs many times when the statements around it do. A body that ends with a `return` leaves each
/// loop, so it runs one time for each call of the function.
fn often(body: &Block, around: bool, function: bool) -> bool {
    match body.stmts.last().map(|stmt| &stmt.kind) {
        Some(StmtKind::Return(_)) => function,
        _ => around,
    }
}

/// The functions that can run many times: a loop or a function value calls them, another module can, or one of them
/// does. A function that only straight code from `main` calls is not here, because its copies cost less than a count
/// for each value.
fn repeated(ir: &FileIr) -> FxHashSet<ItemId> {
    fn calls(body: &Block, looped: bool, visit: &mut dyn FnMut(ItemId, bool)) {
        for stmt in &body.stmts {
            each_value(stmt, &mut |value| match &value.kind {
                ExprKind::Call(call) => {
                    if let Callee::Fn(ItemRef::Own(id)) = call.callee {
                        visit(id, looped);
                    }
                }
                ExprKind::FnRef(ItemRef::Own(id), _) => visit(*id, true),
                _ => {}
            });
            let looped = looped || loops(stmt);
            inner_blocks(stmt, &mut |body| {
                calls(body, often(body, looped, false), visit)
            });
        }
    }
    let main = ir.items.iter().find_map(|item| match &item.kind {
        ItemKind::Main(main) => Some(main.main),
        _ => None,
    });
    let mut found = FxHashSet::default();
    let mut callees: FxHashMap<ItemId, Vec<ItemId>> = FxHashMap::default();
    for (index, item) in ir.items.iter().enumerate() {
        let id = ItemId::new(index);
        if let ItemKind::Fn(func) = &item.kind
            && func.vis != Vis::Private
            && main != Some(id)
        {
            found.insert(id);
        }
        if let Some((_, body)) = body_of(item) {
            calls(body, false, &mut |callee, looped| {
                callees.entry(id).or_default().push(callee);
                if looped {
                    found.insert(callee);
                }
            });
        }
    }
    let mut open: Vec<_> = found.iter().copied().collect();
    while let Some(id) = open.pop() {
        for callee in callees.get(&id).into_iter().flatten() {
            if found.insert(*callee) {
                open.push(*callee);
            }
        }
    }
    found
}

/// The bodies that a person wrote, with whether each statement can run many times.
fn each_hot<'b>(
    ir: &'b FileIr,
    repeated: &FxHashSet<ItemId>,
    visit: &mut dyn FnMut(&Typed<'b>, &'b Block, usize, bool),
) {
    fn block<'b>(
        typed: &Typed<'b>,
        body: &'b Block,
        function: bool,
        hot: bool,
        visit: &mut dyn FnMut(&Typed<'b>, &'b Block, usize, bool),
    ) {
        for (at, stmt) in body.stmts.iter().enumerate() {
            visit(typed, body, at, hot);
            let hot = hot || loops(stmt);
            inner_blocks(stmt, &mut |body| {
                block(typed, body, function, often(body, hot, function), visit);
            });
        }
    }
    for (index, item) in ir.items.iter().enumerate() {
        if let ItemKind::Fn(_) | ItemKind::State(_) = item.kind
            && let Some((locals, body)) = body_of(item)
        {
            let hot = repeated.contains(&ItemId::new(index));
            let uses = uses(body);
            block(&Typed { ir, locals, uses }, body, hot, hot, visit);
        }
    }
}

/// The records that a copy of the program clones.
fn copied(ir: &FileIr, records: &Decls, repeated: &FxHashSet<ItemId>) -> Decls {
    let mut shared = Decls::default();
    loop {
        let before = shared.len();
        let mut found = Decls::default();
        each_hot(ir, repeated, &mut |typed, body, at, hot| {
            if !hot {
                return;
            }
            each_value(&body.stmts[at], &mut |value| match &value.kind {
                ExprKind::Use {
                    place,
                    how: Use::Store(mark),
                } => {
                    let copy = matches!(mark, StoreMark::Copy(_));
                    // A part that leaves a shared record is a copy, unless the record has one owner.
                    let moved =
                        *mark == StoreMark::Move && !typed.fields(place, &shared).is_empty();
                    if copy || moved {
                        reach(ir, records, value.ty, false, &mut found);
                    }
                }
                ExprKind::Array(parts) => {
                    for part in parts {
                        if let ArrayPart::Spread(list) = part
                            && matches!(&list.kind, ExprKind::Use { how, .. }
                                if *how != Use::Store(StoreMark::Move))
                        {
                            reach(ir, records, list.ty, false, &mut found);
                        }
                    }
                }
                _ => {}
            });
        });
        shared.extend(found);
        if shared.len() == before {
            return shared;
        }
    }
}

/// The records that a clone of a value of the type meets first.
fn reach(ir: &FileIr, records: &Decls, ty: TypeId, many: bool, found: &mut Decls) {
    fn walk(
        ir: &FileIr,
        records: &Decls,
        ty: TypeId,
        many: bool,
        found: &mut Decls,
        seen: &mut FxHashSet<(TypeId, bool)>,
    ) {
        if !seen.insert((ty, many)) {
            return;
        }
        let many = many || matches!(ir.types[ty], Type::Array(_) | Type::Map(..) | Type::Set(_));
        if let Type::Named { decl, .. } = ir.types[ty] {
            if records.contains(&decl) {
                if many || ir.classes[ty] == TypeClass::Owned {
                    found.insert(decl);
                }
                return;
            }
            for field in ir.decls[decl].kind.fields() {
                walk(ir, records, field.ty, many, found, seen);
            }
        }
        for part in parts(&ir.types[ty]) {
            walk(ir, records, part, many, found, seen);
        }
    }
    walk(ir, records, ty, many, found, &mut FxHashSet::default());
}

/// A list field of a record that a new record takes.
struct Taken {
    from: DeclId,
    to: DeclId,
    copy: bool,
    /// The statement of the temporary that names the list, when it has one.
    named: Option<usize>,
    local: Option<LocalId>,
}

/// The lists that one statement of the block puts from one record into another.
fn taken(typed: &Typed, block: &Block, at: usize, records: &Decls) -> Vec<Taken> {
    let uses = &typed.uses;
    let list = |value: &Expr| -> Option<(DeclId, Place, bool)> {
        let ExprKind::Use {
            place,
            how: Use::Store(mark),
        } = &value.kind
        else {
            return None;
        };
        let copy = match mark {
            StoreMark::Copy(_) => true,
            StoreMark::Move => false,
            _ => return None,
        };
        let whole = (place.steps.iter()).all(|step| matches!(step, Step::Field(_)));
        let (last, from) = *typed.fields(place, records).last()?;
        (whole
            && last + 1 == place.steps.len()
            && matches!(typed.ir.types[value.ty], Type::Array(_)))
        .then(|| (from, place.clone(), copy))
    };
    let mut found = Vec::new();
    each_value(&block.stmts[at], &mut |value| {
        let ExprKind::Record { ty, fields } = &value.kind else {
            return;
        };
        let Type::Named { decl: to, .. } = typed.ir.types[*ty] else {
            return;
        };
        if !records.contains(&to) {
            return;
        }
        for field in fields {
            if let Some((from, _, copy)) = list(&field.value) {
                found.push(Taken {
                    from,
                    to,
                    copy,
                    named: None,
                    local: None,
                });
                continue;
            }
            let Some(local) = field.value.whole_local() else {
                continue;
            };
            if uses.count.get(&local) != Some(&1) || uses.changed.contains(&local) {
                continue;
            }
            let named = (0..at)
                .rev()
                .find_map(|index| match &block.stmts[index].kind {
                    StmtKind::Let {
                        local: named,
                        init: Some(init),
                    } if *named == local => Some((index, init)),
                    _ => None,
                });
            if let Some((index, init)) = named
                && let Some((from, place, copy)) = list(init)
                && let Root::Local(root) = place.root
                && !uses.changed.contains(&root)
                && !(block.stmts[index + 1..=at].iter()).any(|stmt| leaves(stmt, &place))
            {
                found.push(Taken {
                    from,
                    to,
                    copy,
                    named: Some(index),
                    local: Some(local),
                });
            }
        }
    });
    found
}

/// Whether the statement moves a value that holds the place.
fn leaves(stmt: &Stmt, place: &Place) -> bool {
    let mut found = false;
    let holder = Block {
        stmts: vec![stmt.clone()],
    };
    walk::each_expr(&holder, &mut |value| {
        found |= matches!(&value.kind, ExprKind::Use { place: moved, how: Use::Store(StoreMark::Move) }
            if moved.root == place.root && moved.steps.len() <= place.steps.len());
    });
    found
}

struct Uses {
    count: FxHashMap<LocalId, usize>,
    changed: FxHashSet<LocalId>,
}

fn uses(body: &Block) -> Uses {
    let mut count = FxHashMap::default();
    let mut changed = FxHashSet::default();
    assigned(body, &mut changed);
    walk::each_expr(body, &mut |value| match &value.kind {
        ExprKind::Use { place, .. } => {
            if let Root::Local(local) = place.root {
                *count.entry(local).or_default() += 1;
            }
        }
        ExprKind::Call(call) => {
            changed.extend(call.args.iter().filter_map(|arg| match arg {
                Arg::Mut(place, _) => match place.root {
                    Root::Local(local) => Some(local),
                    Root::State(_) => None,
                },
                Arg::Value(_) => None,
            }));
        }
        _ => {}
    });
    Uses { count, changed }
}

/// The records whose lists get a count: a list of one goes into a new one by a copy, or out of a shared record.
fn listed(ir: &FileIr, records: &Decls, shared: &Decls, repeated: &FxHashSet<ItemId>) -> Decls {
    let mut lists = Decls::default();
    let mut links = Vec::new();
    each_hot(ir, repeated, &mut |typed, body, at, hot| {
        if !hot {
            return;
        }
        for list in taken(typed, body, at, records) {
            if list.copy || shared.contains(&list.from) {
                lists.extend([list.from, list.to]);
            }
            links.push((list.from, list.to));
        }
    });
    // A list that moves on from such a record keeps its count.
    loop {
        let before = lists.len();
        for (from, to) in &links {
            if lists.contains(from) {
                lists.insert(*to);
            }
        }
        if lists.len() == before {
            return lists;
        }
    }
}

/// Puts the read of a list field into the new record that takes it, so that the list keeps its count.
fn sink(typed: &Typed, body: &mut Block, lists: &Decls) {
    fn block(typed: &Typed, body: &mut Block, lists: &Decls) {
        let mut at = 0;
        while at < body.stmts.len() {
            let mut gone = Vec::new();
            for list in taken(typed, body, at, lists) {
                let (Some(index), Some(local)) = (list.named, list.local) else {
                    continue;
                };
                let StmtKind::Let { init, .. } = &mut body.stmts[index].kind else {
                    continue;
                };
                let mut init = init.take();
                for value in statement_values_mut(&mut body.stmts[at]) {
                    put(value, local, &mut init);
                }
                gone.push(index);
            }
            gone.sort_unstable();
            for index in gone.iter().rev() {
                body.stmts.remove(*index);
            }
            at -= gone.len();
            for inner in blocks_mut(&mut body.stmts[at]) {
                block(typed, inner, lists);
            }
            at += 1;
        }
    }
    fn put(value: &mut Expr, local: LocalId, init: &mut Option<Expr>) {
        if value.whole_local() == Some(local) {
            if let Some(init) = init.take() {
                *value = init;
            }
            return;
        }
        (children_mut(value).into_iter()).for_each(|part| put(part, local, init));
    }
    block(typed, body, lists);
}
