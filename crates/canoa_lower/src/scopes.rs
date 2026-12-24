//! Step 13 of legalization (CD-ir-49): the statements of a very long block of Rust or Swift get scopes of their own.
use canoa_base::{FxHashMap, IdVec, Target};
use canoa_ir::*;

/// The number of `Let` statements of one block from which the block is split.
const LONG: usize = 100;
/// The largest number of statements that one scope takes.
const SPAN: usize = 64;

/// The time of swiftc and rustc grows faster than the number of locals that live to the end of one block.
pub(crate) fn run(ir: &mut FileIr) {
    let swift = ir.legal_for == Some(Target::Swift);
    for item in &mut ir.items {
        let (body, locals) = match &mut item.kind {
            ItemKind::Fn(func) | ItemKind::Derived(Derived { func, .. }) => {
                (&mut func.body, &func.locals)
            }
            ItemKind::State(StateCell {
                init: StateInit::Lazy(body),
                locals,
                ..
            }) => (body, &*locals),
            _ => continue,
        };
        split(body, &|statement| {
            swift && later(statement, locals, &ir.types)
        });
    }
}

/// Whether the `Let` can stand without its value, which a scope after it assigns: a constant of the program with the result
/// of a declared function. The printers give a cell, an alias, a part of a `split`, a writer and a function a form of
/// their own at the `Let`.
fn later(statement: &Stmt, locals: &IdVec<LocalId, Local>, types: &IdVec<TypeId, Type>) -> bool {
    let StmtKind::Let {
        local,
        init: Some(init),
    } = &statement.kind
    else {
        return false;
    };
    let local = &locals[*local];
    matches!(init.kind.callee(), Some(Callee::Fn(_)))
        && matches!(local.kind, LocalKind::Const | LocalKind::Let)
        // The temporaries keep their numbers in the order of the program.
        && matches!(local.name, Name::User(_))
        && local.repr == LocalRepr::Plain
        && local.counter.is_none()
        && !local.changed
        && !local.unused
        && !matches!(types[local.ty], Type::Fn { .. } | Type::Void | Type::Never)
}

fn split(block: &mut Block, later: &impl Fn(&Stmt) -> bool) {
    for statement in &mut block.stmts {
        for value in crate::never::statement_values_mut(statement) {
            crate::never::expr_blocks_mut(value, &mut |block| split(block, later));
        }
        match &mut statement.kind {
            StmtKind::Match { arms, .. } => {
                for arm in arms {
                    if let Some(guard) = &mut arm.guard {
                        crate::never::expr_blocks_mut(guard, &mut |block| split(block, later));
                    }
                    split(&mut arm.body, later);
                }
            }
            StmtKind::If { then, els, .. } | StmtKind::NativeIf { then, els, .. } => {
                split(then, later);
                split(els, later);
            }
            StmtKind::While { body, .. }
            | StmtKind::ForRange { body, .. }
            | StmtKind::ForEach { body, .. }
            | StmtKind::Scope(body)
            | StmtKind::Labeled { body, .. } => split(body, later),
            _ => {}
        }
    }
    let lets = (block.stmts.iter()).filter(|statement| declared(statement).is_some());
    if lets.count() < LONG {
        return;
    }
    let last = last_uses(&block.stmts);
    let mut runs = Vec::new();
    let mut held = Vec::new();
    let mut start = 0;
    while start < block.stmts.len() {
        // A scope that went on after the end of a guard would hold it during a write of the state.
        let end = closed(&block.stmts, start, &last, later)
            .filter(|end| !held.iter().any(|at| (start..*end).contains(at)));
        if end.is_none() {
            held.extend(guard_end(&block.stmts, start, &last));
        }
        let end = end.unwrap_or(start) + 1;
        runs.push(end - start);
        start = end;
    }
    let mut rest = std::mem::take(&mut block.stmts).into_iter();
    let mut at = 0;
    for run in runs {
        let mut stmts: Vec<_> = rest.by_ref().take(run).collect();
        at += run;
        if run == 1 {
            block.stmts.extend(stmts);
        } else {
            let origin = stmts[0].origin;
            if let Some(statement) = stmts.last_mut()
                && later(statement)
                && let StmtKind::Let { local, init } = &mut statement.kind
                && last.get(local).is_some_and(|last| *last >= at)
                && let Some(value) = init.take()
            {
                let (local, origin) = (*local, statement.origin);
                let declared = std::mem::replace(statement, assign(local, value, origin));
                block.stmts.push(declared);
            }
            let scope = StmtKind::Scope(Block { stmts });
            block.stmts.push(crate::legalize::statement(scope, origin));
        }
    }
}

fn declared(statement: &Stmt) -> Option<LocalId> {
    match statement.kind {
        StmtKind::Let { local, .. } => Some(local),
        _ => None,
    }
}

fn assign(local: LocalId, value: Expr, origin: Origin) -> Stmt {
    crate::legalize::statement(
        StmtKind::Assign {
            place: Place {
                root: Root::Local(local),
                steps: Vec::new(),
            },
            op: None,
            value,
            mark: crate::legalize::plain(),
            scratch: Scratch::default(),
        },
        origin,
    )
}

/// The last statement of the shortest run from `start` that holds every use of the locals it declares. The last
/// `Let` of a run may have a longer life where its value can come `later`.
fn closed(
    stmts: &[Stmt],
    start: usize,
    last: &FxHashMap<LocalId, usize>,
    later: &impl Fn(&Stmt) -> bool,
) -> Option<usize> {
    declared(&stmts[start])?;
    let (mut index, mut end) = (start, start);
    while index <= end {
        if let Some(local) = declared(&stmts[index]) {
            let before = end;
            end = end.max(last.get(&local).copied().unwrap_or(index));
            if end - start >= SPAN {
                return (start < index && index == before && later(&stmts[index])).then_some(index);
            }
        }
        index += 1;
    }
    Some(end)
}

/// The last statement that names the alias of module state that `stmts[start]` declares, or an alias of that alias:
/// Rust ends the guard of the alias after it (rust.md, section 7.5, rule 6).
fn guard_end(stmts: &[Stmt], start: usize, last: &FxHashMap<LocalId, usize>) -> Option<usize> {
    let (first, Root::State(_)) = alias(&stmts[start])? else {
        return None;
    };
    let mut names = vec![first];
    let mut end = last.get(&first).copied()?;
    let mut index = start + 1;
    while index <= end {
        if let Some((local, Root::Local(of))) = alias(&stmts[index])
            && names.contains(&of)
        {
            names.push(local);
            end = end.max(last.get(&local).copied().unwrap_or(index));
        }
        index += 1;
    }
    Some(end)
}

/// The alias that `statement` declares, and the root of the place that it names.
fn alias(statement: &Stmt) -> Option<(LocalId, Root)> {
    match &statement.kind {
        StmtKind::Let {
            local,
            init:
                Some(Expr {
                    kind:
                        ExprKind::Use {
                            place,
                            how: Use::Store(StoreMark::Alias),
                        },
                    ..
                }),
        } => Some((*local, place.root)),
        _ => None,
    }
}

/// The index of the last statement that reads or writes each local.
fn last_uses(stmts: &[Stmt]) -> FxHashMap<LocalId, usize> {
    let mut last = FxHashMap::default();
    for (index, statement) in stmts.iter().enumerate() {
        let mut note = |local| {
            last.insert(local, index);
        };
        crate::locals::read_statement(statement, &mut note);
        writes(statement, &mut note);
    }
    last
}

fn writes(statement: &Stmt, note: &mut impl FnMut(LocalId)) {
    if let StmtKind::Assign {
        place: Place {
            root: Root::Local(local),
            ..
        },
        ..
    } = &statement.kind
    {
        note(*local);
    }
    let guards = match &statement.kind {
        StmtKind::Match { arms, .. } => &arms[..],
        _ => &[],
    };
    let blocks = (walk::statement_values(statement).into_iter())
        .chain(guards.iter().filter_map(|arm| arm.guard.as_ref()))
        .flat_map(walk::expr_blocks)
        .chain(walk::child_blocks(statement));
    for inner in blocks.flat_map(|block| &block.stmts) {
        writes(inner, note);
    }
}
