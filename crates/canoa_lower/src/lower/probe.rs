//! The alias probe of TEST7, point 3 (`../toolchain/ir.md`, section 10.1, CD-ir-37).
//!
//! Before the ownership pass, [`Module::mark_probes`] computes the binding liveness of the plain IR, which is the
//! same with the pass and without it, and leaves a mark after each statement that completes: `_ = <n>` with the
//! type `void`, which names no place, so the pass sees nothing there.
//!
//! spec gap: CD-ir-37 probes after each statement of the IR. The statements that lowering makes for one statement
//! of the source hold states between its steps, such as an element taken out of a map before it is stored back,
//! and the plain form and the pass may differ there with the same result. So a mark follows the last statement
//! of the IR that a statement of the source gives, where the source is in a state of its own.
//!
//! spec gap: a value that comes from a clock differs between two runs, with the pass and without it. So a binding
//! that gets a value from `time.now()` or `time.monotonic()`, or from such a binding, has no probe.
//!
//! spec gap: in the body of a loop `for (&x of <place>)` the program cannot read the binding of the place, which the
//! loop changes in place; the plain form writes each element at once and the pass may write them at the end. So
//! that binding has no probe in the body. After the pass, [`Module::expand_probes`]
//! makes each mark one `$Probe("<func>", <line>, "<name>", <text>)` for each binding that was live there.
//!
//! A part of a value can move out while the other parts are still read: after `let xs = state.xs` the new owner
//! changes the list that `state` still holds, and no code reads it there. So a point leaves out a binding when the
//! code stores a part of it and no later code reads that part. [`Parts`] finds these parts in the plain IR, never
//! in the decisions of the pass, so a part that moves too early still shows.
use super::*;
use crate::ownership::graph::{Path, Seg};
use canoa_base::FxHashSet;
use std::collections::hash_map::Entry;

/// A mark: the function, the line of the statement, and the bindings live after it.
pub(super) struct Point {
    func: Box<str>,
    line: u32,
    live: Vec<i::LocalId>,
}

/// A later use of a place. With `own` the use needs only the storage of the place, as an assignment to a part of it.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Need {
    path: Path,
    own: bool,
}

/// The later uses, each with the parts that every way to it assigns first.
#[derive(Clone, Default, PartialEq)]
struct Live(FxHashMap<Need, FxHashSet<Path>>);

impl Live {
    /// On two ways to one use, a part is assigned first only when both ways assign it.
    fn add(&mut self, need: Need, set: FxHashSet<Path>) {
        match self.0.entry(need) {
            Entry::Vacant(entry) => {
                entry.insert(set);
            }
            Entry::Occupied(mut entry) => {
                let old = entry.get();
                let both = |a: &FxHashSet<Path>, b: &FxHashSet<Path>| -> Vec<Path> {
                    (a.iter().filter(|a| b.iter().any(|b| a.within(b))).cloned()).collect()
                };
                let mut kept = both(old, &set);
                kept.extend(both(&set, old));
                entry.insert(kept.into_iter().collect());
            }
        }
    }

    fn extend(&mut self, other: Live) {
        for (need, set) in other.0 {
            self.add(need, set);
        }
    }

    fn need(&mut self, place: &i::Place) {
        if let i::Root::Local(_) = place.root {
            let path = Path::of(place);
            self.add(Need { path, own: false }, FxHashSet::default());
        }
    }

    /// The declaration of the local.
    fn define(&mut self, local: i::LocalId) {
        (self.0).retain(|need, _| need.path.root != i::Root::Local(local));
    }

    /// An assignment to the place, which uses the storage around it.
    fn assign(&mut self, place: &i::Place) {
        let i::Root::Local(_) = place.root else {
            return;
        };
        let mut path = Path::of(place);
        if !path.has_index() {
            self.0.retain(|need, _| !need.path.within(&path));
            for (need, set) in &mut self.0 {
                if !need.own && path.within(&need.path) {
                    set.insert(path.clone());
                }
            }
        }
        if path.pop() {
            self.add(Need { path, own: true }, FxHashSet::default());
        }
    }

    fn locals(&self) -> FxHashSet<i::LocalId> {
        (self.0.keys())
            .filter_map(|need| match need.path.root {
                i::Root::Local(local) => Some(local),
                _ => None,
            })
            .collect()
    }
}

/// The start of the statement of the source that a statement of the IR belongs to.
type Key = Option<u32>;
/// The key after the last statement of a function.
const END: Key = Some(u32::MAX);

impl Module<'_> {
    pub(super) fn mark_probes(&mut self) -> Vec<Point> {
        let void = intern(&mut self.out, i::Type::Void);
        let names = self.probe_names();
        // The statements of the source, by their spans.
        let mut statements: Vec<(u32, u32)> = (self.hir.index.bodies.iter())
            .flat_map(|(_, body)| body.stmts.iter().map(|(_, span)| (span.start, span.end)))
            .collect();
        statements.sort_unstable();
        let mut points = Vec::new();
        let mut items = std::mem::take(&mut self.out.items);
        for (index, item) in items.iter_mut().enumerate() {
            let i::ItemKind::Fn(func) = &mut item.kind else {
                continue;
            };
            let name = match &func.name {
                i::Name::User(name) => name.clone(),
                i::Name::Made(i::MadeName::Test(_)) => {
                    let Some(test) = self
                        .out
                        .tests
                        .iter()
                        .find(|test| test.item.index() == index)
                    else {
                        continue;
                    };
                    format!("test {}", test.name).into()
                }
                i::Name::Made(i::MadeName::Lambda { body, .. }) => {
                    let Some(name) = names.get(body) else {
                        continue;
                    };
                    name.clone()
                }
                _ => continue,
            };
            let clocked = clocked(&mut func.body, func.locals.len());
            let temporary: Vec<bool> = (func.locals.iter())
                .map(|(_, local)| !matches!(local.name, i::Name::User(_)))
                .collect();
            let sources = sources(&mut func.body, func.locals.len());
            let parts = Parts::of(&mut func.body);
            let probed: Vec<bool> = (func.locals.iter())
                .map(|(id, local)| {
                    !clocked[id.index()]
                        && matches!(local.name, i::Name::User(_))
                        && matches!(
                            local.kind,
                            i::LocalKind::Param
                                | i::LocalKind::Const
                                | i::LocalKind::Let
                                | i::LocalKind::LoopVar
                                | i::LocalKind::PatternBind
                        )
                        && self.has_text(local.ty, &[], &mut Vec::new())
                })
                .collect();
            // The text items that the probe calls are made with the others.
            for (id, local) in func.locals.iter() {
                if probed[id.index()] {
                    let read = equality::read(id, local.ty, local.origin);
                    self.show_text(read, local.origin);
                }
            }
            let mut walk = Walk {
                probed: &probed,
                hir: self.hir,
                types: &self.out.types,
                void,
                func: name,
                points: &mut points,
                labels: FxHashMap::default(),
                loops: Vec::new(),
                statements: &statements,
                temporary: &temporary,
                sources: &sources,
                parts: &parts,
                held: Vec::new(),
                locals: &func.locals,
                scope: Vec::new(),
            };
            let live = Live::default();
            walk.block(&mut func.body, live, true, END);
        }
        self.out.items = items;
        points
    }

    /// A binding that the pass replaced by the place it names is read at that place, which holds its value while
    /// it is live.
    pub(super) fn expand_probes(
        &mut self,
        points: &[Point],
        forwarded: &FxHashMap<(i::ItemId, i::LocalId), i::Place>,
    ) {
        let mut items = std::mem::take(&mut self.out.items);
        for (index, item) in items.iter_mut().enumerate() {
            if let i::ItemKind::Fn(func) = &mut item.kind {
                let places = (forwarded.iter())
                    .filter(|((item, _), _)| item.index() == index)
                    .map(|(&(_, local), place)| (local, place))
                    .collect();
                self.expand_block(&mut func.body, &func.locals, points, &places);
            }
        }
        self.out.items = items;
    }

    fn expand_block(
        &mut self,
        block: &mut i::Block,
        locals: &IdVec<i::LocalId, i::Local>,
        points: &[Point],
        places: &FxHashMap<i::LocalId, &i::Place>,
    ) {
        let mut stmts = Vec::with_capacity(block.stmts.len());
        for mut statement in std::mem::take(&mut block.stmts) {
            if let Some(point) = mark_of(&statement, &self.out.types) {
                let point = &points[point];
                // The lines stop after 1 MiB, so the texts of a long run are not made.
                let mut probes = Vec::with_capacity(point.live.len());
                for &local in &point.live {
                    let origin = statement.origin;
                    let ty = locals[local].ty;
                    let mut read = equality::read(local, ty, origin);
                    if let (Some(place), i::ExprKind::Use { place: at, .. }) =
                        (places.get(&local), &mut read.kind)
                    {
                        *at = (*place).clone();
                    }
                    let text = self.show_text(read, origin);
                    let int = intern(&mut self.out, i::Type::Int);
                    let string = intern(&mut self.out, i::Type::String);
                    let void = intern(&mut self.out, i::Type::Void);
                    let lit = |lit, ty| equality::expr(i::ExprKind::Lit(lit), ty, origin);
                    let i::Name::User(name) = &locals[local].name else {
                        unreachable!("a probed binding has a name of the source")
                    };
                    let name = name.clone();
                    let probe = call(
                        i::Callee::Intrinsic(i::Intrinsic::CoreProbe),
                        [
                            lit(i::Lit::Str(point.func.clone()), string),
                            lit(i::Lit::Int(point.line.into()), int),
                            lit(i::Lit::Str(name), string),
                            text,
                        ]
                        .into_iter()
                        .map(i::Arg::Value)
                        .collect(),
                        false,
                        false,
                    );
                    probes.push(stmt(
                        i::StmtKind::Expr(equality::expr(i::ExprKind::call(probe), void, origin)),
                        origin,
                    ));
                }
                let origin = statement.origin;
                let bool = intern(&mut self.out, i::Type::Bool);
                let on = call(
                    i::Callee::Intrinsic(i::Intrinsic::CoreProbeOn),
                    Vec::new(),
                    false,
                    false,
                );
                stmts.push(stmt(
                    i::StmtKind::If {
                        cond: equality::expr(i::ExprKind::call(on), bool, origin),
                        then: i::Block { stmts: probes },
                        els: i::Block { stmts: Vec::new() },
                    },
                    origin,
                ));
                continue;
            }
            for body in blocks(&mut statement) {
                self.expand_block(body, locals, points, places);
            }
            stmts.push(statement);
        }
        block.stmts = stmts;
    }

    /// The function around each lambda body: its name, `test <name>` for a test, or the name of a binding.
    fn probe_names(&self) -> FxHashMap<u32, Box<str>> {
        let mut names = FxHashMap::default();
        for (_, item) in self.hir.items.iter() {
            let name: Box<str> = self.hir.names.name(item.name).into();
            match &item.kind {
                h::ItemKind::Fn { body, .. }
                | h::ItemKind::Const { init: body, .. }
                | h::ItemKind::Let { init: body, .. } => {
                    names.insert(body.0, name);
                }
                h::ItemKind::Test { name, body } => {
                    names.insert(body.0, format!("test {name}").into());
                }
                _ => {}
            }
        }
        names
    }

    /// Whether the type has a text (STR7). A type parameter has one only through a capability, which the probe
    /// does not read.
    fn has_text(&self, ty: i::TypeId, args: &[i::TypeId], seen: &mut Vec<i::DeclId>) -> bool {
        if self.out.is_error(ty) {
            return true;
        }
        match &self.out.types[ty] {
            // A type of the runtime other than `Error`, such as `Task`, has no text.
            i::Type::Named { decl, .. } if self.out.decls[*decl].name.in_runtime() => false,
            i::Type::Bool
            | i::Type::Int
            | i::Type::Float
            | i::Type::Fixed(_)
            | i::Type::String
            | i::Type::Char => true,
            i::Type::Param(index) => args
                .get(*index as usize)
                .is_some_and(|&arg| self.has_text(arg, &[], seen)),
            i::Type::Optional(inner) | i::Type::Array(inner) | i::Type::Set(inner) => {
                self.has_text(*inner, args, seen)
            }
            i::Type::Map(key, value) => {
                self.has_text(*key, args, seen) && self.has_text(*value, args, seen)
            }
            i::Type::Tuple(parts) | i::Type::Shape { args: parts, .. } => {
                (parts.clone().iter()).all(|&part| self.has_text(part, args, seen))
            }
            i::Type::Named { decl, args: own } => {
                let own: Vec<i::TypeId> = own.clone();
                // The fields have their answer already, and the arguments can be others, as in `Box<Box<T>>`.
                if seen.contains(decl) {
                    return own.iter().all(|&arg| self.has_text(arg, args, seen));
                }
                seen.push(*decl);
                let fields: Vec<i::TypeId> = match &self.out.decls[*decl].kind {
                    i::DeclKind::Opaque => Vec::new(),
                    i::DeclKind::Record { fields } => fields.iter().map(|field| field.ty).collect(),
                    i::DeclKind::Enum { variants, .. } => (variants.iter())
                        .flat_map(|variant| variant.fields.iter().map(|field| field.ty))
                        .collect(),
                    i::DeclKind::Foreign { .. } | i::DeclKind::Alias(_) => {
                        seen.pop();
                        return false;
                    }
                };
                // The arguments of the type are read in the context of the binding.
                let own: Vec<i::TypeId> = (own.iter())
                    .map(|&arg| match self.out.types[arg] {
                        i::Type::Param(index) => args.get(index as usize).copied().unwrap_or(arg),
                        _ => arg,
                    })
                    .collect();
                let has = fields
                    .into_iter()
                    .all(|field| self.has_text(field, &own, seen));
                seen.pop();
                has
            }
            _ => false,
        }
    }
}

/// The locals that the declaration of each local reads.
fn sources(body: &mut i::Block, count: usize) -> Vec<Vec<i::LocalId>> {
    fn visit(block: &mut i::Block, sources: &mut [Vec<i::LocalId>]) {
        for statement in &mut block.stmts {
            if let i::StmtKind::Let {
                local,
                init: Some(value),
            } = &mut statement.kind
            {
                let mut read = Live::default();
                uses(value, &mut read);
                sources[local.index()].extend(read.locals());
            }
            for body in blocks(statement) {
                visit(body, sources);
            }
        }
    }
    let mut sources = vec![Vec::new(); count];
    visit(body, &mut sources);
    sources
}

/// The bindings whose value comes from a clock, also through other bindings.
fn clocked(body: &mut i::Block, count: usize) -> Vec<bool> {
    fn visit(block: &mut i::Block, clocked: &mut [bool], changed: &mut bool) {
        for statement in &mut block.stmts {
            let (local, value) = match &mut statement.kind {
                i::StmtKind::Let {
                    local,
                    init: Some(value),
                } => (*local, value),
                i::StmtKind::Assign { place, value, .. } => match place.root {
                    i::Root::Local(local) => (local, value),
                    _ => continue,
                },
                _ => {
                    for body in blocks(statement) {
                        visit(body, clocked, changed);
                    }
                    continue;
                }
            };
            let mut reads = false;
            generics::walk_expr(value, &mut |value| match &value.kind {
                i::ExprKind::Call(call) => {
                    reads |= matches!(
                        call.callee,
                        i::Callee::Intrinsic(i::Intrinsic::TimeNow | i::Intrinsic::TimeMonotonic)
                    );
                }
                i::ExprKind::Use { place, .. } => {
                    reads |= matches!(place.root, i::Root::Local(from) if clocked[from.index()]);
                }
                _ => {}
            });
            if reads && !clocked[local.index()] {
                clocked[local.index()] = true;
                *changed = true;
            }
        }
    }
    let mut clocked = vec![false; count];
    let mut changed = true;
    while changed {
        changed = false;
        visit(body, &mut clocked, &mut changed);
    }
    clocked
}

/// The index of the mark that the statement is.
fn mark_of(statement: &i::Stmt, types: &IdVec<i::TypeId, i::Type>) -> Option<usize> {
    match &statement.kind {
        i::StmtKind::Drop(i::Expr {
            kind: i::ExprKind::Lit(i::Lit::Int(n)),
            ty,
            ..
        }) if types[*ty] == i::Type::Void => usize::try_from(*n).ok(),
        _ => None,
    }
}

/// The blocks of a statement.
fn blocks(statement: &mut i::Stmt) -> Vec<&mut i::Block> {
    match &mut statement.kind {
        i::StmtKind::Scope(body)
        | i::StmtKind::Labeled { body, .. }
        | i::StmtKind::While { body, .. }
        | i::StmtKind::ForRange { body, .. }
        | i::StmtKind::ForEach { body, .. } => vec![body],
        i::StmtKind::If { then, els, .. } | i::StmtKind::NativeIf { then, els, .. } => {
            vec![then, els]
        }
        i::StmtKind::Match { arms, .. } => arms.iter_mut().map(|arm| &mut arm.body).collect(),
        _ => Vec::new(),
    }
}

/// Binding liveness on the statements (`../language/values-and-ownership.md`, section 9.6): a use is every
/// expression that names the binding, a definition its declaration and an assignment of the whole binding.
struct Walk<'a> {
    probed: &'a [bool],
    hir: &'a h::FileHir,
    types: &'a IdVec<i::TypeId, i::Type>,
    void: i::TypeId,
    func: Box<str>,
    points: &'a mut Vec<Point>,
    /// The bindings live after each labeled block.
    labels: FxHashMap<i::LabelId, Live>,
    /// For each loop around: its label, the bindings live after it, and those live at its start.
    loops: Vec<(Option<i::LabelId>, Live, Live)>,
    /// The spans of the statements of the source, sorted.
    statements: &'a [(u32, u32)],
    /// Whether each local is a temporary of lowering.
    temporary: &'a [bool],
    /// The locals that the value of each local reads.
    sources: &'a [Vec<i::LocalId>],
    parts: &'a Parts,
    /// The bindings that the loops around change in place.
    held: Vec<i::LocalId>,
    locals: &'a IdVec<i::LocalId, i::Local>,
    /// The bindings declared around this point, without the parameters.
    scope: Vec<i::LocalId>,
}

impl Walk<'_> {
    /// Holds a binding that a loop changes in place, and the bindings that a temporary of it reads.
    fn hold(&mut self, local: i::LocalId) {
        if self.held.contains(&local) {
            return;
        }
        self.held.push(local);
        if self.temporary[local.index()] {
            for &from in &self.sources[local.index()] {
                self.hold(from);
            }
        }
    }

    /// Whether an inner binding takes the name of the local here, so that no code can read the local.
    fn hidden(&self, local: i::LocalId) -> bool {
        let name = &self.locals[local].name;
        (self.scope.iter().rev())
            .find(|&&other| self.locals[other].name == *name)
            .is_some_and(|&other| other != local)
    }

    /// The innermost statement of the source around a statement of the IR.
    fn key(&self, statement: &i::Stmt) -> Key {
        let at = crate::legalize::span(statement.origin).start;
        let end = self.statements.partition_point(|&(start, _)| start <= at);
        self.statements[..end]
            .iter()
            .rev()
            .find(|&&(_, stop)| at < stop)
            .map(|&(start, _)| start)
    }

    /// The bindings live before the block, given those live after it; with `mark`, the marks go in. `next` is the
    /// key of what runs after the block.
    fn block(&mut self, block: &mut i::Block, after: Live, mark: bool, next: Key) -> Live {
        let mut live = after;
        let mut out = Vec::with_capacity(block.stmts.len() * 2);
        let mut dead = false;
        let stmts = std::mem::take(&mut block.stmts);
        let completes: Vec<bool> = stmts.iter().map(|s| completes(s, self.types)).collect();
        let keys: Vec<Key> = stmts.iter().map(|s| self.key(s)).collect();
        // A statement after one that does not complete is never reached.
        let reached: Vec<bool> = completes
            .iter()
            .scan(true, |reached, &done| {
                let now = *reached;
                *reached &= done;
                Some(now)
            })
            .collect();
        self.scope
            .extend(stmts.iter().filter_map(|s| match &s.kind {
                i::StmtKind::Let { local, .. } => Some(*local),
                _ => None,
            }));
        for (index, mut statement) in stmts.into_iter().enumerate().rev() {
            let following = keys.get(index + 1).copied().unwrap_or(next);
            if mark && reached[index] && completes[index] && !dead && keys[index] != following {
                let mut ids: Vec<i::LocalId> = (live.locals().into_iter())
                    .filter(|local| self.probed[local.index()] && !self.held.contains(local))
                    .filter(|&local| !self.hidden(local) && self.parts.whole(local, &live))
                    .collect();
                ids.sort_unstable();
                if !ids.is_empty() {
                    let origin = statement.origin;
                    let at = crate::legalize::span(origin).start;
                    self.points.push(Point {
                        func: self.func.clone(),
                        line: self.hir.lines.line(at) + 1,
                        live: ids,
                    });
                    let n = (self.points.len() - 1) as i64;
                    out.push(stmt(
                        i::StmtKind::Drop(equality::expr(
                            i::ExprKind::Lit(i::Lit::Int(n.into())),
                            self.void,
                            origin,
                        )),
                        origin,
                    ));
                }
            }
            dead = false;
            if matches!(statement.kind, i::StmtKind::Let { .. }) {
                self.scope.pop();
            }
            live = self.stmt(&mut statement, live, mark, following, keys[index]);
            out.push(statement);
        }
        out.reverse();
        block.stmts = out;
        live
    }

    /// `next` is the key of what runs after the statement, `own` its own key.
    fn stmt(
        &mut self,
        statement: &mut i::Stmt,
        after: Live,
        mark: bool,
        next: Key,
        own: Key,
    ) -> Live {
        match &mut statement.kind {
            i::StmtKind::Let { local, init } => {
                let mut live = after;
                live.define(*local);
                if let Some(init) = init {
                    uses(init, &mut live);
                }
                live
            }
            i::StmtKind::Assign {
                place, op, value, ..
            } => {
                let mut live = after;
                if op.is_some() {
                    live.need(place);
                } else {
                    live.assign(place);
                }
                place_uses(place, &mut live);
                uses(value, &mut live);
                live
            }
            i::StmtKind::Expr(value) | i::StmtKind::Drop(value) => {
                let mut live = after;
                uses(value, &mut live);
                live
            }
            i::StmtKind::Scope(body) => self.block(body, after, mark, next),
            i::StmtKind::Labeled { label, body } => {
                self.labels.insert(*label, after.clone());
                self.block(body, after, mark, next)
            }
            i::StmtKind::If { cond, then, els } => {
                let mut live = self.block(then, after.clone(), mark, next);
                live.extend(self.block(els, after, mark, next));
                uses(cond, &mut live);
                live
            }
            i::StmtKind::NativeIf { then, els, .. } => {
                let mut live = self.block(then, after.clone(), mark, next);
                live.extend(self.block(els, after, mark, next));
                live
            }
            i::StmtKind::Match { subject, arms, .. } => {
                let mut live = Live::default();
                for arm in arms {
                    let around = self.scope.len();
                    self.scope.extend(binds(&arm.pattern));
                    let mut arm_live = self.block(&mut arm.body, after.clone(), mark, next);
                    self.scope.truncate(around);
                    if let Some(guard) = &mut arm.guard {
                        uses(guard, &mut arm_live);
                    }
                    for local in binds(&arm.pattern) {
                        arm_live.define(local);
                    }
                    live.extend(arm_live);
                }
                uses(subject, &mut live);
                live
            }
            i::StmtKind::While { label, cond, body } => {
                let label = *label;
                let mut head = after.clone();
                uses(cond, &mut head);
                loop {
                    let mut more = self.round(label, &after, &head, body, false, own);
                    more.extend(after.clone());
                    uses(cond, &mut more);
                    if more == head {
                        break;
                    }
                    head = more;
                }
                self.round(label, &after, &head, body, mark, own);
                head
            }
            i::StmtKind::ForRange {
                label,
                counter,
                range,
                body,
            } => {
                let head = self.loop_head(*label, &after, body, Some(*counter), mark, own);
                let mut live = head;
                uses(&mut range.from, &mut live);
                uses(&mut range.to, &mut live);
                live
            }
            i::StmtKind::ForEach {
                label,
                binding: i::LoopBinding::One(local),
                over,
                body,
                kind,
                ..
            } => {
                let held = self.held.len();
                if matches!(kind, i::LoopKind::Mut(_))
                    && let i::ExprKind::Use { place, .. } = &over.kind
                    && let i::Root::Local(root) = place.root
                {
                    self.hold(root);
                }
                let head = self.loop_head(*label, &after, body, Some(*local), mark, own);
                self.held.truncate(held);
                let mut live = head;
                uses(over, &mut live);
                live
            }
            i::StmtKind::Return(value) => {
                let mut live = Live::default();
                if let Some(value) = value {
                    uses(value, &mut live);
                }
                live
            }
            i::StmtKind::Break(label) => self.target(*label, true),
            i::StmtKind::Continue(label) => self.target(*label, false),
            i::StmtKind::Unreachable => Live::default(),
        }
    }

    /// The bindings live at the start of a loop over a collection or a range, whose binding each round defines.
    fn loop_head(
        &mut self,
        label: Option<i::LabelId>,
        after: &Live,
        body: &mut i::Block,
        binding: Option<i::LocalId>,
        mark: bool,
        own: Key,
    ) -> Live {
        let around = self.scope.len();
        self.scope.extend(binding);
        let mut head = after.clone();
        loop {
            let mut more = self.round(label, after, &head, body, false, own);
            if let Some(binding) = binding {
                more.define(binding);
            }
            more.extend(after.clone());
            if more == head {
                break;
            }
            head = more;
        }
        self.round(label, after, &head, body, mark, own);
        self.scope.truncate(around);
        head
    }

    /// The bindings live before one round of a loop body, the start of the loop being `head`.
    fn round(
        &mut self,
        label: Option<i::LabelId>,
        after: &Live,
        head: &Live,
        body: &mut i::Block,
        mark: bool,
        own: Key,
    ) -> Live {
        self.loops.push((label, after.clone(), head.clone()));
        // After a round the loop goes back to its own statement.
        let live = self.block(body, head.clone(), mark, own);
        self.loops.pop();
        live
    }

    /// The bindings live where a `break` (`leave`) or a `continue` goes.
    fn target(&self, label: Option<i::LabelId>, leave: bool) -> Live {
        if let Some(label) = label {
            if let Some(live) = self.labels.get(&label) {
                return live.clone();
            }
            if let Some((_, after, head)) =
                self.loops.iter().rev().find(|(l, ..)| *l == Some(label))
            {
                return if leave { after } else { head }.clone();
            }
            return Live::default();
        }
        self.loops
            .last()
            .map(|(_, after, head)| if leave { after } else { head }.clone())
            .unwrap_or_default()
    }
}

/// Whether a statement completes (`../toolchain/ir.md`, section 4.7, rule 3).
fn completes(statement: &i::Stmt, types: &IdVec<i::TypeId, i::Type>) -> bool {
    let value = |value: &i::Expr| types[value.ty] != i::Type::Never;
    let block = |block: &i::Block| block.stmts.iter().all(|s| completes(s, types));
    match &statement.kind {
        i::StmtKind::Return(_)
        | i::StmtKind::Break(_)
        | i::StmtKind::Continue(_)
        | i::StmtKind::Unreachable => false,
        i::StmtKind::Let { init, .. } => init.as_ref().is_none_or(value),
        i::StmtKind::Assign { value: v, .. } => value(v),
        i::StmtKind::Expr(v) | i::StmtKind::Drop(v) => value(v),
        i::StmtKind::Scope(body) => block(body),
        i::StmtKind::Labeled { .. }
        | i::StmtKind::ForRange { .. }
        | i::StmtKind::ForEach { .. } => true,
        i::StmtKind::While { cond, .. } => {
            !matches!(cond.kind, i::ExprKind::Lit(i::Lit::Bool(true)))
        }
        i::StmtKind::If { then, els, .. } | i::StmtKind::NativeIf { then, els, .. } => {
            block(then) || block(els)
        }
        i::StmtKind::Match { arms, .. } => arms.iter().any(|arm| block(&arm.body)),
    }
}

/// Adds the places that the expression names, but not the names of the patterns of a match in it, which live in
/// their arm.
fn uses(value: &mut i::Expr, live: &mut Live) {
    let mut inner = Vec::new();
    generics::walk_expr(value, &mut |value| {
        if let i::ExprKind::Match { arms, .. } = &value.kind {
            inner.extend(arms.iter().flat_map(|arm| binds(&arm.pattern)));
        }
        named(value, &mut |place, _| live.need(place));
    });
    for local in inner {
        live.define(local);
    }
}

/// The places that the expression itself names, each with whether it stores the value.
fn named(value: &i::Expr, visit: &mut impl FnMut(&i::Place, bool)) {
    match &value.kind {
        i::ExprKind::Use { place, how, .. } => visit(
            place,
            matches!(how, i::Use::Store(mark) if *mark != i::StoreMark::Plain),
        ),
        i::ExprKind::Call(call) => {
            for argument in &call.args {
                if let i::Arg::Mut(place, _) = argument {
                    visit(place, false);
                }
            }
        }
        i::ExprKind::FnRef(_, captures) => {
            for capture in captures {
                named(capture, visit);
            }
        }
        _ => {}
    }
}

/// The parts of the values of one function that its code stores.
#[derive(Default)]
struct Parts {
    /// The place that each binding names, when no code changes the binding: the pass can use the place for it.
    places: FxHashMap<i::LocalId, Path>,
    taken: FxHashSet<Path>,
    changed: FxHashSet<i::LocalId>,
}

impl Parts {
    fn of(body: &mut i::Block) -> Self {
        let mut parts = Self::default();
        parts.changes(body);
        parts.block(body);
        parts
    }

    fn changes(&mut self, block: &mut i::Block) {
        generics::walk_block(block, &mut |value| {
            if let i::ExprKind::Call(call) = &value.kind {
                for argument in &call.args {
                    if let i::Arg::Mut(place, _) = argument {
                        self.change(place);
                    }
                }
            }
        });
        for statement in &mut block.stmts {
            match &statement.kind {
                i::StmtKind::Assign { place, .. } => self.change(place),
                i::StmtKind::ForEach {
                    over,
                    kind: i::LoopKind::Mut(_),
                    ..
                } => {
                    if let i::ExprKind::Use { place, .. } = &over.kind {
                        self.change(place);
                    }
                }
                _ => {}
            }
            for body in blocks(statement) {
                self.changes(body);
            }
        }
    }

    fn change(&mut self, place: &i::Place) {
        if let i::Root::Local(local) = place.root {
            self.changed.insert(local);
        }
    }

    /// The names of the place: its own, then the place that each binding on the way names. An element of a loop is
    /// a value with parts of its own, and also a part of the collection.
    fn names(&self, path: Path) -> Vec<Path> {
        let mut names = vec![path];
        while let Some(last) = names.last()
            && let i::Root::Local(local) = last.root
            && let Some(from) = self.places.get(&local)
        {
            let next = from.clone().with(last.segs.iter().copied());
            names.push(next);
        }
        names
    }

    fn take(&mut self, path: Path) {
        let names = self.names(path);
        self.taken.extend(names);
    }

    fn bind(&mut self, local: i::LocalId, path: Path) {
        if self.changed.contains(&local) {
            self.take(path);
        } else {
            self.places.insert(local, path);
        }
    }

    fn pattern(&mut self, pattern: &i::Pattern, path: Path) {
        match pattern {
            i::Pattern::Bind { local, .. } => self.bind(*local, path),
            i::Pattern::Variant {
                variant,
                payload: Some(parts),
            } => {
                for (at, part) in parts.iter().enumerate() {
                    self.pattern(part, path.clone().with([Seg::Payload(*variant, at as u32)]));
                }
            }
            i::Pattern::Tuple(parts) => {
                for (at, part) in parts.iter().enumerate() {
                    self.pattern(part, path.clone().with([Seg::Elem(at as u32)]));
                }
            }
            i::Pattern::Record(fields) => {
                for (field, part) in fields {
                    self.pattern(part, path.clone().with([Seg::Field(*field)]));
                }
            }
            i::Pattern::Or(parts) => {
                for part in parts {
                    self.pattern(part, path.clone());
                }
            }
            _ => {}
        }
    }

    fn named(value: &i::Expr) -> Option<Path> {
        match &value.kind {
            i::ExprKind::Use { place, .. } => Some(Path::of(place)),
            _ => None,
        }
    }

    fn block(&mut self, block: &mut i::Block) {
        for statement in &mut block.stmts {
            match &mut statement.kind {
                i::StmtKind::Let {
                    local,
                    init: Some(value),
                } => {
                    self.expr(value);
                    if let Some(path) = Self::named(value) {
                        self.bind(*local, path);
                    }
                }
                i::StmtKind::Assign { value, .. }
                | i::StmtKind::Expr(value)
                | i::StmtKind::Drop(value)
                | i::StmtKind::Return(Some(value))
                | i::StmtKind::If { cond: value, .. }
                | i::StmtKind::While { cond: value, .. } => self.expr(value),
                i::StmtKind::ForEach {
                    binding: i::LoopBinding::One(local),
                    over,
                    kind,
                    ..
                } => {
                    self.expr(over);
                    if !matches!(kind, i::LoopKind::Mut(_))
                        && let Some(path) = Self::named(over)
                    {
                        self.bind(*local, path.with([Seg::Index]));
                    }
                }
                i::StmtKind::Match { subject, arms, .. } => {
                    self.expr(subject);
                    if let Some(path) = Self::named(subject) {
                        for arm in arms {
                            self.pattern(&arm.pattern, path.clone());
                        }
                    }
                }
                _ => {}
            }
            for body in blocks(statement) {
                self.block(body);
            }
        }
    }

    fn expr(&mut self, value: &mut i::Expr) {
        // The walk visits the arms before the match, so the names of the patterns come first.
        generics::walk_expr(value, &mut |value| {
            if let i::ExprKind::Match { subject, arms, .. } = &value.kind
                && let Some(path) = Self::named(subject)
            {
                for arm in arms {
                    self.pattern(&arm.pattern, path.clone());
                }
            }
        });
        generics::walk_expr(value, &mut |value| {
            named(value, &mut |place, stored| {
                if stored {
                    self.take(Path::of(place));
                }
            });
        });
    }

    /// Whether the binding still holds each of its parts: later code reads every part of it that the code stores.
    fn whole(&self, local: i::LocalId, live: &Live) -> bool {
        let own = self.names(Path::local(local));
        let mut taken = (self.taken.iter())
            .filter(|part| own.iter().any(|own| part.overlaps(own)))
            .peekable();
        if taken.peek().is_none() {
            return true;
        }
        let needs: Vec<(Path, bool, Vec<Path>)> = (live.0.iter())
            .flat_map(|(need, set)| {
                let set: Vec<Path> = (set.iter()).flat_map(|p| self.names(p.clone())).collect();
                (self.names(need.path.clone()).into_iter())
                    .map(move |path| (path, need.own, set.clone()))
            })
            .collect();
        taken.all(|part| {
            (needs.iter()).any(|(path, own, set)| {
                if *own {
                    path.within(part)
                } else {
                    path.overlaps(part) && !set.iter().any(|set| part.within(set))
                }
            })
        })
    }
}

fn place_uses(place: &mut i::Place, live: &mut Live) {
    for step in &mut place.steps {
        if let i::Step::Index { index, .. } = step {
            uses(index, live);
        }
    }
}

/// The locals that a pattern binds.
fn binds(pattern: &i::Pattern) -> Vec<i::LocalId> {
    let mut out = Vec::new();
    let mut stack = vec![pattern];
    while let Some(pattern) = stack.pop() {
        match pattern {
            i::Pattern::Bind { local, .. } => out.push(*local),
            i::Pattern::Variant {
                payload: Some(parts),
                ..
            }
            | i::Pattern::Tuple(parts) => stack.extend(parts),
            i::Pattern::Record(fields) => stack.extend(fields.iter().map(|(_, part)| part)),
            // Each alternative binds the same names.
            i::Pattern::Or(parts) => stack.extend(parts.first()),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use crate::{LowerOptions, source_tests::from_source_options};
    use canoa_ir as i;

    fn lowered(probe: bool) -> String {
        let source = "export fn main() {\n  let xs = [1]\n  xs.push(2)\n  print(xs)\n}\n";
        lowered_source(source, probe)
    }

    fn lowered_source(source: &str, probe: bool) -> String {
        let options = LowerOptions {
            ownership: true,
            conservative_facts: false,
            interval_proof: true,
            chain_nodes: true,
            builders: false,
            append_forms: false,
            primitive_lists: false,
            kotlin_inline: false,
            tests: false,
            probe,
        };
        let ir = from_source_options(source, &[], &options);
        i::validate(&ir);
        i::dump(&ir)
    }

    #[test]
    fn an_ordinary_build_has_no_probe() {
        // Only the runner of TEST7, point 3, sets `probe` (testing, section 6.6).
        assert!(lowered(true).contains("core.probe"), "{}", lowered(true));
        assert!(!lowered(false).contains("core.probe"), "{}", lowered(false));
    }

    #[test]
    fn a_record_whose_part_moved_out_has_no_probe() {
        let probes = |last: &str| {
            let source = format!(
                "type State = {{ xs: int[], n: int }}\nexport fn main() {{\n  \
                 const state: State = {{ xs: [1], n: 0 }}\n  let xs = state.xs\n  xs.push(2)\n  \
                 print(xs)\n  print({last})\n}}\n"
            );
            lowered_source(&source, true).matches("\"state\"").count()
        };
        // `state` has a probe after its declaration only, and after each statement when all of it is read later.
        assert_eq!((probes("state.n"), probes("state")), (1, 4));
    }
}
