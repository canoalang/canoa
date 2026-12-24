//! Step 13 of legalization (CD-ir-49): the statements of a very long block of Rust or Swift get scopes of their own.
use canoa_base::FxHashMap;
use canoa_ir::*;

/// The number of `Let` statements of one block from which the block is split.
const LONG: usize = 100;
/// The largest number of statements that one scope takes.
const SPAN: usize = 64;

/// The time of swiftc and rustc grows faster than the number of locals that live to the end of one block.
pub(crate) fn run(ir: &mut FileIr) {
    for item in &mut ir.items {
        match &mut item.kind {
            ItemKind::Fn(func) | ItemKind::Derived(Derived { func, .. }) => split(&mut func.body),
            ItemKind::State(StateCell {
                init: StateInit::Lazy(body),
                ..
            }) => split(body),
            _ => {}
        }
    }
}

fn split(block: &mut Block) {
    for statement in &mut block.stmts {
        for value in crate::never::statement_values_mut(statement) {
            crate::never::expr_blocks_mut(value, &mut split);
        }
        match &mut statement.kind {
            StmtKind::Match { arms, .. } => {
                for arm in arms {
                    if let Some(guard) = &mut arm.guard {
                        crate::never::expr_blocks_mut(guard, &mut split);
                    }
                    split(&mut arm.body);
                }
            }
            StmtKind::If { then, els, .. } | StmtKind::NativeIf { then, els, .. } => {
                split(then);
                split(els);
            }
            StmtKind::While { body, .. }
            | StmtKind::ForRange { body, .. }
            | StmtKind::ForEach { body, .. }
            | StmtKind::Scope(body)
            | StmtKind::Labeled { body, .. } => split(body),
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
        let end = closed(&block.stmts, start, &last)
            .filter(|end| !held.iter().any(|at| (start..*end).contains(at)));
        if end.is_none() {
            held.extend(guard_end(&block.stmts, start, &last));
        }
        let end = end.unwrap_or(start) + 1;
        runs.push(end - start);
        start = end;
    }
    let mut rest = std::mem::take(&mut block.stmts).into_iter();
    for run in runs {
        let stmts: Vec<_> = rest.by_ref().take(run).collect();
        if run == 1 {
            block.stmts.extend(stmts);
        } else {
            let origin = stmts[0].origin;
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

/// The last statement of the shortest run from `start` that holds every use of the locals it declares.
fn closed(stmts: &[Stmt], start: usize, last: &FxHashMap<LocalId, usize>) -> Option<usize> {
    declared(&stmts[start])?;
    let (mut index, mut end) = (start, start);
    while index <= end {
        if let Some(local) = declared(&stmts[index]) {
            end = end.max(last.get(&local).copied().unwrap_or(index));
            if end - start >= SPAN {
                return None;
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
