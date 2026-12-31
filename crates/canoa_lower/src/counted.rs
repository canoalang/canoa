//! Records that Rust holds in an `Rc` (`toolchain/ir.md`, section 11.3, step 20). A copy of a record is a deep clone
//! on Rust. A private record that no code changes can stand behind a reference count, so its copy is one increment.
//!
//! The count costs one more allocation for each new value, so only a type that the program copies gets it:
//!
//! - its values stand in a list, a map or a set that a statement copies, or one value is copied and holds such a part;
//! - the copy can run many times: it is in a loop, or in a function that a loop calls ([`repeated`]).
//!
//! A list that goes from one such record to another gets its own count in both (`rust_lists`), and so does a text
//! (`rust_texts`). A function that gives such a list to a caller that only reads it gives the count too
//! (`counted_results`).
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
    let Counted {
        lists,
        texts,
        results,
    } = listed(ir, &records, &shared, &repeated);
    if !lists.is_empty() || !texts.is_empty() {
        let holders = (lists.iter().copied())
            .chain(texts.iter().map(|(decl, _)| *decl))
            .collect();
        each_body(ir, |ir, body| {
            sink(ir, body, &holders, &|list| match list.text {
                Some((from, _)) => texts.contains(&(list.from, from)),
                None => lists.contains(&list.from),
            });
        });
    }
    if !results.is_empty() {
        each_body(ir, |_, body| name_results(body, &results));
    }
    for decl in &shared {
        ir.decls[*decl].native.rust_shared = true;
    }
    for decl in lists {
        ir.decls[decl].native.rust_lists = true;
    }
    for (decl, field) in texts {
        ir.decls[decl].native.rust_texts |= 1 << field;
    }
    ir.counted_results = results;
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

/// The loops around the body when the statements around it have `around`. A body that ends with a `return` leaves each
/// loop, so it runs one time for each call of the function.
fn often(body: &Block, around: usize, function: usize) -> usize {
    match body.stmts.last().map(|stmt| &stmt.kind) {
        Some(StmtKind::Return(_)) => function,
        _ => around,
    }
}

/// The most loops that stand around a call of each function, those around the calls of its callers too, up to 8. A
/// function value, and a function that another module can call, count as one loop. A function that only straight code
/// from `main` calls has none, because its copies cost less than a count for each value.
fn repeated(ir: &FileIr) -> FxHashMap<ItemId, usize> {
    fn calls(body: &Block, looped: usize, visit: &mut dyn FnMut(ItemId, usize)) {
        for stmt in &body.stmts {
            each_value(stmt, &mut |value| match &value.kind {
                ExprKind::Call(call) => {
                    if let Callee::Fn(ItemRef::Own(id)) = call.callee {
                        visit(id, looped);
                    }
                }
                ExprKind::FnRef(ItemRef::Own(id), _) => visit(*id, looped.max(1)),
                _ => {}
            });
            let looped = looped + usize::from(loops(stmt));
            inner_blocks(stmt, &mut |body| calls(body, often(body, looped, 0), visit));
        }
    }
    let main = ir.items.iter().find_map(|item| match &item.kind {
        ItemKind::Main(main) => Some(main.main),
        _ => None,
    });
    let mut found = FxHashMap::default();
    let mut callees: FxHashMap<ItemId, Vec<(ItemId, usize)>> = FxHashMap::default();
    let mut open = Vec::new();
    for (index, item) in ir.items.iter().enumerate() {
        let id = ItemId::new(index);
        if let ItemKind::Fn(func) = &item.kind
            && func.vis != Vis::Private
            && main != Some(id)
        {
            found.insert(id, 1);
        }
        if let Some((_, body)) = body_of(item) {
            open.push(id);
            calls(body, 0, &mut |callee, looped| {
                callees.entry(id).or_default().push((callee, looped));
            });
        }
    }
    while let Some(id) = open.pop() {
        let around = found.get(&id).copied().unwrap_or(0);
        for (callee, looped) in callees.get(&id).into_iter().flatten() {
            let depth = (around + looped).min(8);
            if depth > found.get(callee).copied().unwrap_or(0) {
                found.insert(*callee, depth);
                open.push(*callee);
            }
        }
    }
    found
}

/// The bodies that a person wrote, with the loops around each statement.
fn each_hot<'b>(
    ir: &'b FileIr,
    repeated: &FxHashMap<ItemId, usize>,
    visit: &mut dyn FnMut(&Typed<'b>, &'b Block, usize, usize),
) {
    fn block<'b>(
        typed: &Typed<'b>,
        body: &'b Block,
        function: usize,
        hot: usize,
        visit: &mut dyn FnMut(&Typed<'b>, &'b Block, usize, usize),
    ) {
        for (at, stmt) in body.stmts.iter().enumerate() {
            visit(typed, body, at, hot);
            let hot = hot + usize::from(loops(stmt));
            inner_blocks(stmt, &mut |body| {
                block(typed, body, function, often(body, hot, function), visit);
            });
        }
    }
    for (index, item) in ir.items.iter().enumerate() {
        if let ItemKind::Fn(_) | ItemKind::State(_) = item.kind
            && let Some((locals, body)) = body_of(item)
        {
            let hot = repeated.get(&ItemId::new(index)).copied().unwrap_or(0);
            let uses = uses(body);
            block(&Typed { ir, locals, uses }, body, hot, hot, visit);
        }
    }
}

/// The most loops around an expression that makes a value of each record.
fn made(ir: &FileIr, repeated: &FxHashMap<ItemId, usize>) -> FxHashMap<DeclId, usize> {
    let mut found = FxHashMap::default();
    each_hot(ir, repeated, &mut |typed, body, at, hot| {
        each_value(&body.stmts[at], &mut |value| {
            if let ExprKind::Record { ty, .. } = value.kind
                && let Type::Named { decl, .. } = typed.ir.types[ty]
            {
                let most = found.entry(decl).or_insert(hot);
                *most = hot.max(*most);
            }
        });
    });
    found
}

/// The records that a copy of the program clones.
fn copied(ir: &FileIr, records: &Decls, repeated: &FxHashMap<ItemId, usize>) -> Decls {
    let mut shared = Decls::default();
    loop {
        let before = shared.len();
        let mut found = Decls::default();
        each_hot(ir, repeated, &mut |typed, body, at, hot| {
            if hot == 0 {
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

/// The positions of the two fields of a text that goes from one record to another; `None` for a list.
type Texts = Option<(u32, u32)>;

/// A list or a `string` field of a record that a new record takes.
struct Taken {
    from: DeclId,
    to: DeclId,
    copy: bool,
    text: Texts,
    /// The statement of the temporary that names the list, when it has one.
    named: Option<usize>,
    local: Option<LocalId>,
}

/// The lists and texts that one statement of the block puts from one record into another.
fn taken(typed: &Typed, block: &Block, at: usize, records: &Decls) -> Vec<Taken> {
    let uses = &typed.uses;
    let list = |value: &Expr, to: u32| -> Option<(DeclId, Place, bool, Texts)> {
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
        let text = match (&typed.ir.types[value.ty], place.steps.last()?) {
            (Type::Array(_), _) => None,
            (Type::String, Step::Field(field)) if *field < 64 && to < 64 => Some((*field, to)),
            _ => return None,
        };
        (whole && last + 1 == place.steps.len()).then(|| (from, place.clone(), copy, text))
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
            if let Some((from, _, copy, text)) = list(&field.value, field.field) {
                found.push(Taken {
                    from,
                    to,
                    copy,
                    text,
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
                && let Some((from, place, copy, text)) = list(init, field.field)
                && let Root::Local(root) = place.root
                && !uses.changed.contains(&root)
                && !(block.stmts[index + 1..=at].iter()).any(|stmt| leaves(stmt, &place))
            {
                found.push(Taken {
                    from,
                    to,
                    copy,
                    text,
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
    /// [`taken_locals`].
    taken: FxHashSet<LocalId>,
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
    Uses {
        count,
        changed,
        taken: taken_locals(body),
    }
}

/// What gets a count besides the records.
#[derive(Default)]
struct Counted {
    lists: Decls,
    texts: FxHashSet<(DeclId, u32)>,
    results: FxHashSet<ItemId>,
}

/// The records whose lists or texts get a count: a list of one goes into a new one by a copy, or out of a shared
/// record, or out of a function to a caller that only reads it.
fn listed(
    ir: &FileIr,
    records: &Decls,
    shared: &Decls,
    repeated: &FxHashMap<ItemId, usize>,
) -> Counted {
    let mut found = Counted::default();
    let mut links = Vec::new();
    let mut text_links = Vec::new();
    // A count is one more allocation for each new value, so a loop that makes more values than copies would lose.
    let made = made(ir, repeated);
    let fits = |decl: &DeclId, copies: usize| made.get(decl).is_none_or(|made| *made <= copies);
    each_hot(ir, repeated, &mut |typed, body, at, hot| {
        if hot == 0 {
            return;
        }
        for list in taken(typed, body, at, records) {
            let counted = list.copy || shared.contains(&list.from);
            if let Some((from, to)) = list.text {
                let ends = [(list.from, from), (list.to, to)];
                if counted && ends.iter().all(|(decl, _)| fits(decl, hot)) {
                    found.texts.extend(ends);
                }
                text_links.push(ends);
                continue;
            }
            if counted {
                found.lists.extend([list.from, list.to]);
            }
            links.push((list.from, list.to));
        }
    });
    for (id, from) in results(ir, records, repeated, &fits) {
        found.results.insert(id);
        found.lists.extend(from);
    }
    // A list that moves on from such a record keeps its count.
    loop {
        let before = found.lists.len() + found.texts.len();
        for (from, to) in &links {
            if found.lists.contains(from) {
                found.lists.insert(*to);
            }
        }
        for [from, to] in &text_links {
            if found.texts.contains(from) {
                found.texts.insert(*to);
            }
        }
        if found.lists.len() + found.texts.len() == before {
            return found;
        }
    }
}

/// The functions that copy a list out of a record for their caller, with the records, when a loop has a call whose
/// list the caller only reads.
fn results(
    ir: &FileIr,
    records: &Decls,
    repeated: &FxHashMap<ItemId, usize>,
    fits: &dyn Fn(&DeclId, usize) -> bool,
) -> Vec<(ItemId, Decls)> {
    let mut found = FxHashMap::default();
    for (index, item) in ir.items.iter().enumerate() {
        let id = ItemId::new(index);
        let ItemKind::Fn(func) = &item.kind else {
            continue;
        };
        let list = match &ir.types[func.result] {
            Type::Optional(inner) => &ir.types[*inner],
            ty => ty,
        };
        if func.vis != Vis::Private
            || func.is_async
            || !func.type_params.is_empty()
            || !matches!(list, Type::Array(_))
            || !repeated.contains_key(&id)
        {
            continue;
        }
        let typed = Typed {
            ir,
            locals: &func.locals,
            uses: uses(&func.body),
        };
        let mut from = Decls::default();
        let mut returned = |value: &Expr| {
            if let ExprKind::Use {
                place,
                how: Use::Store(StoreMark::Copy(_)),
            } = &value.kind
                && matches!(ir.types[value.ty], Type::Array(_))
                && place.counted_holders()
                && let Some((last, decl)) = typed.fields(place, records).last()
                && last + 1 == place.steps.len()
            {
                from.insert(*decl);
            }
        };
        each_statement(&func.body, &mut |stmt| {
            if let StmtKind::Return(Some(value)) = &stmt.kind {
                returned(value);
            }
        });
        if !from.is_empty() {
            found.insert(id, from);
        }
    }
    if found.is_empty() {
        return Vec::new();
    }
    // A function value has the plain type of the list.
    for (_, body) in ir.items.iter().filter_map(body_of) {
        walk::each_expr(body, &mut |value| {
            if let ExprKind::FnRef(ItemRef::Own(id), _) = &value.kind {
                found.remove(id);
            }
        });
    }
    let mut read = FxHashSet::default();
    each_hot(ir, repeated, &mut |typed, block, at, hot| {
        if hot > 0
            && let StmtKind::Let {
                local,
                init: Some(init),
            } = &block.stmts[at].kind
            && let Some(id) = called_own(init)
            && let Some(from) = found.get(&id)
            && from.iter().all(|decl| fits(decl, hot))
            && !(typed.uses.taken).contains(&next_name(block, at).unwrap_or(*local))
        {
            read.insert(id);
        }
    });
    found.retain(|id, _| read.contains(id));
    found.into_iter().collect()
}

/// The local that takes the whole value of the temporary which the statement `at` declares, in the next statement.
fn next_name(block: &Block, at: usize) -> Option<LocalId> {
    let (
        StmtKind::Let { local: temp, .. },
        StmtKind::Let {
            local,
            init: Some(init),
        },
    ) = (&block.stmts[at].kind, &block.stmts.get(at + 1)?.kind)
    else {
        return None;
    };
    (matches!(
        init.kind,
        ExprKind::Use {
            how: Use::Store(StoreMark::Move),
            ..
        }
    ) && init.whole_local() == Some(*temp))
    .then_some(*local)
}

/// `const xs = f()` holds the result of the call with no temporary between them.
fn name_results(body: &mut Block, results: &FxHashSet<ItemId>) {
    let taken = taken_locals(body);
    fn block(body: &mut Block, results: &FxHashSet<ItemId>, taken: &FxHashSet<LocalId>) {
        for at in 0..body.stmts.len() {
            if at < body.stmts.len()
                && let StmtKind::Let {
                    init: Some(init), ..
                } = &body.stmts[at].kind
                && called_own(init).is_some_and(|id| results.contains(&id))
                && next_name(body, at).is_some_and(|name| !taken.contains(&name))
            {
                let StmtKind::Let { init: call, .. } = body.stmts.remove(at).kind else {
                    unreachable!("the declaration of the temporary");
                };
                if let StmtKind::Let { init, .. } = &mut body.stmts[at].kind {
                    *init = call;
                }
            }
        }
        for stmt in &mut body.stmts {
            for inner in blocks_mut(stmt) {
                block(inner, results, taken);
            }
        }
    }
    block(body, results, &taken);
}

/// Puts the read of a counted field into the new record that takes it, so that the list keeps its count.
fn sink(typed: &Typed, body: &mut Block, lists: &Decls, counted: &dyn Fn(&Taken) -> bool) {
    fn block(typed: &Typed, body: &mut Block, lists: &Decls, counted: &dyn Fn(&Taken) -> bool) {
        let mut at = 0;
        while at < body.stmts.len() {
            let mut gone = Vec::new();
            for list in taken(typed, body, at, lists) {
                let (Some(index), Some(local), true) = (list.named, list.local, counted(&list))
                else {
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
                block(typed, inner, lists, counted);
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
    block(typed, body, lists, counted);
}
