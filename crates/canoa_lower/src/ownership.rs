//! The ownership pass (`language/values-and-ownership.md`, section 9): it replaces the copies of the plain
//! form by moves, aliases and views where it can prove them, and gives every other copy its reason.
mod effects;
mod graph;

use canoa_base::{FxHashMap, FxHashSet, IdVec, Idx};
use canoa_ir::*;

pub(crate) use effects::Effects;
use effects::Table;
use graph::{Choice, Graph, NodeId, Path, Ran, Seg, Shared, bindings, stored};

/// `known` has the effects of the functions of the source, by the facts.
/// The result is the place of each binding that the pass replaced by the place it names (a forwarded view).
pub(crate) fn run(
    ir: &mut FileIr,
    known: &FxHashMap<ItemRef, Effects>,
    take_overs: &FxHashMap<(ItemId, LocalId), TakeOver>,
) -> FxHashMap<(ItemId, LocalId), Place> {
    let table = Table::new(ir, known);
    let states = crate::builders::states(ir);
    let mut forwarded = FxHashMap::default();
    let mut items = std::mem::take(&mut ir.items);
    for (index, item) in items.iter_mut().enumerate() {
        let id = ItemId(index as u32);
        let derived = matches!(item.kind, ItemKind::Derived(_));
        let (body, locals, params, type_params): (_, _, &[Param], &[TypeParam]) =
            match &mut item.kind {
                ItemKind::Fn(func) | ItemKind::Derived(Derived { func, .. }) => (
                    &mut func.body,
                    &mut func.locals,
                    &func.params,
                    &func.type_params,
                ),
                ItemKind::State(StateCell {
                    init: StateInit::Lazy(body),
                    locals,
                    ..
                }) => (body, locals, &[], &[]),
                _ => continue,
            };
        let mut pass = Pass {
            ir,
            locals,
            params: params.iter().map(|p| (p.local, p.mode)).collect(),
            type_params,
            table: &table,
            take_overs: (params.iter())
                .filter_map(|param| Some((param.local, take_overs.get(&(id, param.local))?)))
                .collect(),
            guarded: FxHashSet::default(),
            plan: Plan::default(),
        };
        pass.decide(body);
        let mut plan = pass.plan;
        let sites = std::mem::take(&mut plan.sites);
        let warnings = std::mem::take(&mut plan.warnings);
        let mut apply = Apply {
            plan,
            states: &states,
            locals,
        };
        apply.block(body);
        forwarded.extend(
            (apply.plan.forwards.into_iter())
                .filter_map(|(local, place)| Some(((id, local), place?))),
        );
        // The copies of a derived item have no entries (V8), and it writes no warning.
        if !derived {
            ir.copies.extend(sites);
            ir.warnings.extend(warnings);
        }
    }
    ir.items = items;
    forwarded
}

/// The kind of a root (section 1.1).
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Owner,
    ReadParam,
    /// An `&` parameter: the caller reads it later.
    MutParam,
    /// A top-level `const`.
    Fixed,
    /// A part of a map or a set that a loop over it names.
    Entry,
    Shared(Shared),
}

struct Pass<'a> {
    ir: &'a FileIr,
    locals: &'a IdVec<LocalId, Local>,
    params: FxHashMap<LocalId, ParamMode>,
    type_params: &'a [TypeParam],
    table: &'a Table,
    /// The take-over fix of each parameter that the function stores on some paths (section 11.3).
    take_overs: FxHashMap<LocalId, &'a TakeOver>,
    /// The aliases of module state that Rust holds in a guard, and the views through them (section 9.8).
    guarded: FxHashSet<LocalId>,
    plan: Plan,
}

/// A copy that the pass decides, with what explains it.
struct Copied<'p> {
    origin: Origin,
    ty: TypeId,
    reason: CopyReason,
    /// The node that changes the source, for a reason of section 9.7.
    witness: Option<NodeId>,
    /// The source, or the receiver of a prelude call.
    path: &'p Path,
    node: NodeId,
    /// The binding that views the source, or the temporary of an `&` argument.
    view: Option<LocalId>,
    /// `<what>` when it is not the type of one value.
    what: Option<String>,
}

/// The decisions, by the node or the local that they change.
#[derive(Default)]
struct Plan {
    /// The mark of a store, and the place that it takes the value from when a view stands there.
    stores: FxHashMap<*const Expr, (StoreMark, Option<Path>)>,
    /// The temporaries that give way to their place, which is known once their statement is reached.
    forwards: FxHashMap<LocalId, Option<Place>>,
    /// The forwarded temporaries whose statement stays as a use of the lazy cell that they read.
    firsts: FxHashSet<LocalId>,
    /// The names that are references in Rust, with their first value when the place can stand for the name.
    aliases: FxHashMap<LocalId, Option<*const Expr>>,
    /// The forwarded temporaries whose place has an element access.
    indexed: FxHashSet<LocalId>,
    /// The loops that read the elements in place.
    views: FxHashSet<*const Stmt>,
    binds: FxHashMap<LocalId, BindMark>,
    /// The subjects whose value an arm takes over.
    consumed: FxHashSet<*const Expr>,
    /// The statements whose value names a place and needs a copy.
    named: FxHashMap<*const Stmt, CopyReason>,
    sites: Vec<CopySite>,
    /// W2 (section 10.2).
    warnings: Vec<canoa_base::Diagnostic>,
}

impl<'a> Pass<'a> {
    fn decide(&mut self, body: &Block) {
        let mut graph = Graph::new(body, self.locals, self.ir, self.table);
        let choices = std::mem::take(&mut graph.choices);
        let copied: FxHashSet<LocalId> = choices
            .iter()
            .filter_map(|choice| match choice {
                Choice::Binding { local, .. }
                | Choice::Named {
                    local: Some((local, _)),
                    ..
                } => Some(*local),
                _ => None,
            })
            .collect();
        // A loop over a value that nothing else holds takes its elements.
        let taken: Vec<_> = (graph.loops.iter())
            .filter(|(over, _)| !copied.contains(over))
            .map(|(_, over)| over.variable)
            .collect();
        for variable in taken {
            graph.own(variable);
        }
        for choice in choices {
            match choice {
                Choice::Binding {
                    local,
                    init,
                    node,
                    declared,
                } => self.binding(&mut graph, local, init, node, declared),
                Choice::Store { value, node } => {
                    let path = graph.resolve(&Path::of(place(value)));
                    let mark = self.store(&mut graph, node, &path, value, None);
                    self.mark(&mut graph, value, node, path, mark);
                }
                Choice::Named {
                    statement,
                    local,
                    value,
                    places,
                    node,
                } => self.named(&mut graph, statement, local, value, &places, node),
                Choice::Match { subject, arms } => self.matched(&mut graph, subject, &arms),
                Choice::Consume {
                    call,
                    receiver,
                    node,
                } => self.consume(&mut graph, call, receiver, node),
                Choice::Waited { call, node } => self.waited(&mut graph, call, node),
            }
        }
    }

    fn kind(&self, root: Root) -> Kind {
        match root {
            Root::State(state) if self.table.is_let(state) => Kind::Shared(Shared::State(state)),
            Root::State(_) => Kind::Fixed,
            Root::Local(local) => {
                if let Type::Cell(_) = self.ir.types[self.locals[local].ty] {
                    return Kind::Shared(Shared::Cell(local));
                }
                match self.params.get(&local) {
                    Some(ParamMode::Read) => Kind::ReadParam,
                    Some(ParamMode::Mut) => Kind::MutParam,
                    Some(ParamMode::Owned) | None => Kind::Owner,
                }
            }
        }
    }

    /// The kind of the root for a value of the type `ty`. A listing that lowering makes copies nothing, so an owned
    /// part of it still stands in the map (section 9.8). A shared type needs no copy: the listing holds a reference
    /// of its own.
    fn part(&self, graph: &Graph<'_>, root: Root, ty: TypeId) -> Kind {
        match root {
            Root::Local(local) if graph.listed.contains(&local) && self.ir.needs_value_copy(ty) => {
                Kind::Entry
            }
            _ => self.kind(root),
        }
    }

    /// A local with a copy of a place: another name of the place, its new owner, or a copy (section 9.8).
    fn binding(
        &mut self,
        graph: &mut Graph<'_>,
        local: LocalId,
        init: &Expr,
        node: NodeId,
        declared: NodeId,
    ) {
        let path = graph.resolve(&Path::of(place(init)));
        // The name of an element that a prelude call keeps.
        let path = if matches!(
            self.locals[local].name,
            Name::Temp {
                prefix: TempPrefix::E,
                ..
            }
        ) {
            path.each()
        } else {
            path
        };
        let kind = self.part(graph, path.root, init.ty);
        let at = local.index();
        let over = graph
            .loops
            .get(&local)
            .map(|over| (over.stmt, over.variable));
        let only_read = !graph.taken[at] && !graph.changed[at];
        let temporary = self.locals[local].kind == LocalKind::Temp;
        // A name that outlives its source, and a loop, take the value over. A loop over a string takes no part of
        // it, so it reads the place itself.
        if only_read
            && (!temporary || over.is_some() && self.ir.types[init.ty] != Type::String)
            && movable(kind, &path)
            && self.dies(graph, node, &path)
        {
            if let Some((_, variable)) = over {
                graph.own(variable);
            }
            return self.mark(graph, init, node, path, (StoreMark::Move, None));
        }
        let mut unstable = None;
        if only_read {
            let range = graph.range(local, declared);
            unstable = graph.unstable(&path, kind.shared(), &range);
            let view = (unstable.is_none())
                .then(|| self.view(graph, local, init, declared))
                .flatten();
            // Rust holds an alias of module state in a guard to the end of the statement of its last use, and a
            // view through such an alias keeps the guard (section 9.8).
            let through = matches!(Path::of(place(init)).root, Root::Local(root) if self.guarded.contains(&root));
            let guarded = match (&view, kind) {
                (Some(View::Alias), Kind::Shared(Shared::State(_))) => true,
                (view, _) => view.is_some() && through,
            };
            if guarded {
                unstable = graph.unstable(&path, kind.shared(), &[graph.held(local, declared)]);
            }
            if unstable.is_none()
                && let Some(view) = view
            {
                if guarded {
                    self.guarded.insert(local);
                }
                match view {
                    View::Forward | View::Append => {
                        self.plan.forwards.insert(local, None);
                        if let View::Append = view {
                            self.plan.firsts.insert(local);
                        }
                        if self.accesses(&Path::of(place(init))) > 0 {
                            self.plan.indexed.insert(local);
                        }
                    }
                    View::Alias => {
                        let plain = self.locals[local].ty == init.ty
                            && !path
                                .segs
                                .iter()
                                .any(|seg| matches!(seg, Seg::Index | Seg::Unwrap(false)));
                        let init_node = plain.then_some(std::ptr::from_ref(init));
                        self.plan.aliases.insert(local, init_node);
                        self.mark(graph, init, node, path.clone(), (StoreMark::Alias, None));
                    }
                }
                if let Some((statement, _)) = over {
                    self.plan.views.insert(statement);
                }
                return graph.view(local, path);
            }
        }
        if let Some((_, variable)) = over {
            graph.own(variable);
        }
        let reason = if graph.captured[at] && kind != Kind::ReadParam {
            Some((CopyReason::Capture, None))
        } else if temporary && graph.changed[at] && graph.stored_back.contains(&local) {
            Some((CopyReason::CopyInOut, None))
        } else {
            unstable.map(|(reason, at)| (reason, Some(at)))
        };
        let mark = self.store(graph, node, &path, init, reason);
        self.marked(graph, init, node, path, mark, Some(local));
    }

    /// A value that names places: another name of its place, or a copy of it.
    fn named(
        &mut self,
        graph: &mut Graph<'_>,
        statement: &Stmt,
        local: Option<(LocalId, NodeId)>,
        value: &Expr,
        places: &[Path],
        node: NodeId,
    ) {
        if matches!(
            self.ir.classes[value.ty],
            TypeClass::Plain | TypeClass::Handle
        ) {
            return;
        }
        let over = local
            .and_then(|(local, _)| graph.loops.get(&local))
            .map(|over| (over.stmt, over.variable));
        let place = match places {
            [place] => Some(graph.resolve(place)),
            _ => None,
        };
        let mut reason = (CopyReason::CannotMove, None);
        let whole = place.clone();
        if let Some(path) = place {
            let kind = self.part(graph, path.root, value.ty);
            if kind == Kind::Owner && !graph.live_after(node, &path) {
                // Nothing else holds the value.
                if let Some((_, variable)) = over {
                    graph.own(variable);
                }
                return;
            }
            let mut unstable = None;
            if let Some((local, declared)) = local
                && !graph.taken[local.index()]
                && !graph.changed[local.index()]
            {
                let range = graph.range(local, declared);
                unstable = graph.unstable(&path, kind.shared(), &range);
                if unstable.is_none() {
                    if let Some((statement, _)) = over {
                        self.plan.views.insert(statement);
                    }
                    return graph.view(local, path);
                }
            }
            reason = self.reason(kind, &path, unstable.map(|(why, at)| (why, Some(at))));
        }
        if let Some((_, variable)) = over {
            graph.own(variable);
        }
        let path = whole.unwrap_or_else(|| places[0].clone());
        self.site(
            graph,
            Copied {
                origin: value.origin,
                ty: value.ty,
                reason: reason.0,
                witness: reason.1,
                path: &path,
                node,
                view: local.map(|(local, _)| local),
                what: None,
            },
        );
        self.plan
            .named
            .insert(std::ptr::from_ref(statement), reason.0);
    }

    /// Rust reads the root through a guard, so no name of a part of it outlives a statement.
    fn hidden(&self, root: Root) -> bool {
        matches!(self.kind(root), Kind::Shared(_) | Kind::Fixed)
    }

    /// How many element accesses the text of the place has, up to two. A target may print the collection of
    /// an access twice, so a longer chain gets names.
    fn accesses(&self, path: &Path) -> usize {
        let own = path.segs.iter().filter(|seg| **seg == Seg::Index).count();
        let root = matches!(path.root, Root::Local(local) if self.plan.indexed.contains(&local));
        own + usize::from(root)
    }

    /// How the program names a place whose view is valid.
    fn view(
        &self,
        graph: &Graph<'_>,
        local: LocalId,
        init: &Expr,
        declared: NodeId,
    ) -> Option<View> {
        // A view in the path is a name of its own, also where it names a part of a cell.
        let path = Path::of(place(init));
        let shared = self.hidden(path.root);
        // Only a name can be called.
        if graph.called[local.index()] && (shared || !path.is_root()) {
            return None;
        }
        // The read may trap or run an initializer, so it keeps its place in the order.
        let traps = path
            .segs
            .iter()
            .any(|seg| matches!(seg, Seg::Index | Seg::Unwrap(false)));
        let lazy = matches!(path.root, Root::State(state) if self.table.lazy(state));
        let ordered = traps || lazy;
        let same = self.locals[local].ty == init.ty;
        let temporary = self.locals[local].kind == LocalKind::Temp;
        // The text that an append reads: a use of the cell keeps the place of its initializer in the order.
        if lazy
            && !traps
            && same
            && temporary
            && self.ir.types[init.ty] == Type::String
            && graph.reads[local.index()] == 1
            && (graph.mentions(Root::Local(local)).last())
                .is_some_and(|last| graph.assigned_next(*last, &path))
        {
            return Some(View::Append);
        }
        let forward = if !same {
            false
        } else if ordered {
            temporary
                && graph.reads[local.index()] == 1
                && graph
                    .mentions(Root::Local(local))
                    .last()
                    .is_some_and(|last| graph.quiet(declared, *last))
        } else {
            temporary || shared
        } && (shared || self.accesses(&path) < 2);
        if forward {
            return Some(View::Forward);
        }
        let handle = self.ir.classes[init.ty] == TypeClass::Handle;
        // Rust takes an alias of module state from a guard of its cell (section 9.8); a local cell has no guard.
        let state = matches!(self.kind(path.root), Kind::Shared(Shared::State(_)));
        ((!shared || state) && !handle).then_some(View::Alias)
    }

    /// The decision for a store (section 9.10), with the node that changes the source of a copy.
    fn store(
        &mut self,
        graph: &mut Graph<'_>,
        node: NodeId,
        path: &Path,
        value: &Expr,
        reason: Option<(CopyReason, Option<NodeId>)>,
    ) -> (StoreMark, Option<NodeId>) {
        let kind = self.part(graph, path.root, value.ty);
        if movable(kind, path) && self.dies(graph, node, path) {
            return (StoreMark::Move, None);
        }
        if self.ir.classes[value.ty] == TypeClass::Handle {
            return (StoreMark::Share, None);
        }
        let (reason, witness) = self.reason(kind, path, reason);
        (StoreMark::Copy(reason), witness)
    }

    /// Whether the value of `path` can leave it at `node`: nothing reads the place again. In Rust a part of
    /// an optional or of a payload leaves with the whole value around it, or an optional gives its value
    /// and stays in a value that can change.
    fn dies(&mut self, graph: &mut Graph<'_>, node: NodeId, path: &Path) -> bool {
        self.unread(graph, node, path) && self.unnamed(graph, node, path)
    }

    /// Rust moves no part of a value that an alias still names after `node`. So each such name gives way to its
    /// place, or the value stays when the name does more than that.
    fn unnamed(&mut self, graph: &Graph<'_>, node: NodeId, path: &Path) -> bool {
        let named: Vec<_> = (self.plan.aliases.iter())
            .filter(|(local, _)| {
                (graph.resolve(&Path::local(**local))).covers(path)
                    && (graph.mentions(Root::Local(**local)).last())
                        .is_some_and(|last| *last > node)
            })
            .map(|(local, alias)| (*local, *alias))
            .collect();
        if named.iter().any(|(_, init)| init.is_none()) {
            return false;
        }
        for (local, init) in named {
            self.plan.aliases.remove(&local);
            self.plan.stores.remove(&init.expect("a plain name"));
            self.plan.forwards.insert(local, None);
        }
        true
    }

    fn unread(&self, graph: &mut Graph<'_>, node: NodeId, path: &Path) -> bool {
        let mut live = |segs: &[Seg]| {
            graph.live_after(
                node,
                &Path {
                    root: path.root,
                    segs: segs.to_vec(),
                },
            )
        };
        let part = |seg: &Seg| matches!(seg, Seg::Unwrap(_) | Seg::Payload(..));
        let Some(whole) = path.segs.iter().position(part) else {
            return !live(&path.segs);
        };
        !live(&path.segs[..whole])
            || matches!(path.root, Root::Local(local) if self.locals[local].changed)
                && matches!(&path.segs[..], [outer @ .., Seg::Unwrap(_)] if outer.iter().any(part) && !live(outer))
    }

    fn reason(
        &self,
        kind: Kind,
        path: &Path,
        reason: Option<(CopyReason, Option<NodeId>)>,
    ) -> (CopyReason, Option<NodeId>) {
        match (kind, reason) {
            (Kind::ReadParam, _) => (CopyReason::ParamStored, None),
            (_, Some(reason)) => reason,
            (Kind::Owner, None) if !path.has_index() => (CopyReason::UsedLater, None),
            (_, None) => (CopyReason::CannotMove, None),
        }
    }

    fn mark(
        &mut self,
        graph: &mut Graph<'_>,
        value: &Expr,
        node: NodeId,
        path: Path,
        mark: (StoreMark, Option<NodeId>),
    ) {
        self.marked(graph, value, node, path, mark, None);
    }

    /// Records the mark of a store; `view` is the binding that the store gives a value.
    fn marked(
        &mut self,
        graph: &mut Graph<'_>,
        value: &Expr,
        node: NodeId,
        path: Path,
        (mark, witness): (StoreMark, Option<NodeId>),
        view: Option<LocalId>,
    ) {
        if let StoreMark::Copy(reason) = mark {
            // A part of the receiver that a prelude call keeps (section 7.7).
            let receiver = path.receiver();
            let what = receiver.as_ref().map(|_| {
                let ty = self.ir.source_type(value.ty, self.type_params);
                if graph.assigned.contains(&std::ptr::from_ref(value)) {
                    format!("one {ty}")
                } else {
                    format!("each kept element: {ty}")
                }
            });
            self.site(
                graph,
                Copied {
                    origin: value.origin,
                    ty: value.ty,
                    reason,
                    witness,
                    path: receiver.as_ref().unwrap_or(&path),
                    node,
                    view,
                    what,
                },
            );
        }
        // A move takes the value from its owner, not from another name of it.
        let from =
            (mark == StoreMark::Move && path.root != place(value).root).then(|| self.present(path));
        self.plan
            .stores
            .insert(std::ptr::from_ref(value), (mark, from));
    }

    /// The path without the unwraps that only the type of a name asked for, and with those of a pattern, which
    /// looks through an optional without a step.
    fn present(&self, path: Path) -> Path {
        let Root::Local(local) = path.root else {
            return path;
        };
        let mut ty = self.locals[local].ty;
        let mut segs = Vec::with_capacity(path.segs.len());
        for seg in path.segs {
            let inner = match self.ir.types[ty] {
                Type::Optional(inner) => Some(inner),
                _ => None,
            };
            if let Seg::Unwrap(_) = seg {
                let Some(inner) = inner else { continue };
                ty = inner;
            } else {
                if let Some(inner) = inner {
                    segs.push(Seg::Unwrap(true));
                    ty = inner;
                }
                let step = Path {
                    root: path.root,
                    segs: vec![seg],
                }
                .steps();
                ty = self
                    .ir
                    .projected_type(ty, &step.expect("a move has no index"));
            }
            segs.push(seg);
        }
        Path { segs, ..path }
    }

    fn site(&mut self, graph: &mut Graph<'_>, copied: Copied<'_>) {
        let note = self.note(graph, &copied);
        // The loop of a prelude call runs its stores one time for the call (section 10.2).
        let made = u32::from(copied.what.is_some() && graph.depth[copied.node] > 0);
        let fix = self.take_over(&copied).map(|fix| Box::new(fix.clone()));
        let in_loop = graph.depth[copied.node] > made;
        // A copy of a shared type, `string` and `Bytes` included, gives no W2.
        if in_loop && self.ir.classes[copied.ty] == TypeClass::Owned {
            self.plan.warnings.push(canoa_check::copy_in_loop(
                crate::legalize::span(copied.origin),
                &self.ir.source_type(copied.ty, self.type_params),
                note.render(&self.ir.source.line_starts),
            ));
        }
        let what =
            (copied.what).unwrap_or_else(|| self.ir.copied_what(copied.ty, self.type_params));
        self.plan.sites.push(CopySite {
            origin: copied.origin,
            ty: copied.ty,
            reason: copied.reason,
            in_loop,
            targets: TargetSet::ALL,
            what: what.into(),
            note,
            fix,
        });
    }

    /// The take-over fix of a copy of a whole parameter that the function stores on some paths.
    fn take_over(&self, copied: &Copied<'_>) -> Option<&'a TakeOver> {
        match (copied.reason, copied.path.root) {
            (CopyReason::ParamStored, Root::Local(local)) if copied.path.segs.is_empty() => {
                self.take_overs.get(&local).copied()
            }
            _ => None,
        }
    }

    /// The explanation of a copy (section 11.2).
    fn note(&self, graph: &mut Graph<'_>, copied: &Copied<'_>) -> CopyNote {
        let path = copied.path;
        let name = self.root_name(path.root);
        let line =
            |at: NodeId, before: String, after: String| CopyNote::line(before, graph.at[at], after);
        match copied.reason {
            CopyReason::UsedLater => {
                // The loop of a prelude call reads its receiver again: the witness stands after it.
                let skip = (copied.what.is_some())
                    .then(|| {
                        (graph.spans.iter())
                            .filter(|span| span.contains(&copied.node))
                            .max_by_key(|span| span.start)
                            .cloned()
                    })
                    .flatten()
                    .unwrap_or(0..0);
                match graph.live_outside(copied.node, path, skip) {
                    Some(at) => {
                        CopyNote::line(format!("{name} is used later at "), graph.at[at], "")
                    }
                    None => CopyNote::text(format!("{name} is used later")),
                }
            }
            CopyReason::CannotMove => CopyNote::text(self.fixed_place(path, &name)),
            CopyReason::ChangesWhileViewed => {
                let view = match copied.view {
                    Some(local) if self.locals[local].kind == LocalKind::LoopVar => {
                        "the loop runs".to_string()
                    }
                    Some(local) => match &self.locals[local].name {
                        Name::User(view) => format!("`{view}` lives"),
                        _ => "the view lives".into(),
                    },
                    None => "the view lives".into(),
                };
                match copied.witness {
                    Some(at) => line(at, String::new(), format!(" changes {name} while {view}")),
                    None => CopyNote::text(format!("{name} changes while {view}")),
                }
            }
            CopyReason::ParamStored => match self.take_over(copied) {
                Some(fix) => CopyNote::text(format!(
                    "{name} is a read-only parameter, and only some paths of `{}` store it",
                    fix.function
                )),
                None => CopyNote::text(format!("{name} is a read-only parameter")),
            },
            CopyReason::SharedAcrossCall => match copied.witness {
                Some(at) => {
                    let call = match graph.ran.get(&at) {
                        Some(Ran::Fn(item)) => format!("`{}()`", self.table.name(*item)),
                        Some(Ran::Value(local)) => match &self.locals[*local].name {
                            Name::User(callee) => format!("`{callee}()`"),
                            _ => "a call".into(),
                        },
                        Some(Ran::Await) => "the `await`".into(),
                        _ => "a call".into(),
                    };
                    line(at, format!("{call} at "), format!(" may change {name}"))
                }
                None => CopyNote::text(format!("a call may change {name}")),
            },
            CopyReason::CopyInOut => {
                let callee = (copied.view)
                    .and_then(|local| graph.lent.get(&local))
                    .and_then(|at| graph.ran.get(at));
                let callee = match callee {
                    Some(Ran::Fn(item)) => format!("`{}`", self.table.name(*item)),
                    _ => "the callee".into(),
                };
                CopyNote::text(format!("{callee} may use {name} by name"))
            }
            CopyReason::Capture => {
                CopyNote::text(format!("the lambda keeps its own value of {name}"))
            }
            CopyReason::FrozenCapture => CopyNote::text(format!(
                "nobody changes {name} after the capture: only Rust copies it"
            )),
            _ => CopyNote::default(),
        }
    }

    /// Why a place cannot give its value away (section 11.2, `cannot-move`).
    fn fixed_place(&self, path: &Path, name: &str) -> String {
        if path
            .segs
            .iter()
            .any(|seg| matches!(seg, Seg::Index | Seg::Each))
        {
            return "an element does not move".into();
        }
        match self.kind(path.root) {
            Kind::MutParam if name == "`self`" => "`self` is changed in place (`&self`)".into(),
            Kind::MutParam => format!("{name} is an `&` parameter"),
            Kind::Shared(Shared::State(_)) => format!("{name} is module state"),
            Kind::Shared(Shared::Cell(_)) => format!("{name} is shared with a lambda"),
            Kind::Fixed => format!("{name} is a top-level `const`"),
            _ => "the value does not move".into(),
        }
    }

    /// The name of a root in an explanation: the name in backticks, or "the value" for a temporary.
    fn root_name(&self, root: Root) -> String {
        match root {
            Root::Local(local) => match &self.locals[local].name {
                Name::User(name) => format!("`{name}`"),
                _ => "the value".into(),
            },
            Root::State(state) => format!("`{}`", self.table.name(state)),
        }
    }

    /// A prelude call that stores the parts of its receiver into its result, or moves them when it is the
    /// last use of a movable receiver (section 7.7).
    fn consume(&mut self, graph: &mut Graph<'_>, call: &Expr, receiver: &Expr, node: NodeId) {
        let Some(&Callee::Intrinsic(key)) = call.kind.callee() else {
            return;
        };
        // A plain receiver needs no mark.
        if self.ir.classes[receiver.ty] == TypeClass::Plain {
            return;
        }
        let path = graph.resolve(&Path::of(place(receiver)));
        let kind = self.part(graph, path.root, receiver.ty);
        if movable(kind, &path) && self.dies(graph, node, &path) {
            return self.mark(graph, receiver, node, path, (StoreMark::Move, None));
        }
        let element = |ty: TypeId| match &self.ir.types[ty] {
            Type::Array(element) | Type::Optional(element) => Some(*element),
            _ => None,
        };
        let (stored, single) = match key {
            Intrinsic::TextwriterToString => return,
            Intrinsic::ArrayEntries => (element(receiver.ty), false),
            Intrinsic::ResultOk | Intrinsic::ResultErr => (element(call.ty), true),
            _ => (element(call.ty), false),
        };
        let Some(stored) = stored else {
            return;
        };
        if matches!(
            self.ir.classes[stored],
            TypeClass::Plain | TypeClass::Handle
        ) {
            return;
        }
        let (reason, witness) = self.reason(kind, &path, None);
        let ty = self.ir.source_type(stored, self.type_params);
        let what = if single {
            format!("one {ty}")
        } else {
            format!("each element: {ty}")
        };
        self.site(
            graph,
            Copied {
                origin: receiver.origin,
                ty: stored,
                reason,
                witness,
                path: &path,
                node,
                view: None,
                what: Some(what),
            },
        );
    }

    /// The result of a task never moves: another holder can await it again (section 9.14).
    fn waited(&mut self, graph: &mut Graph<'_>, call: &Expr, node: NodeId) {
        let ExprKind::Call(waited) = &call.kind else {
            return;
        };
        let (Callee::Intrinsic(key), args) = (&waited.callee, &waited.args) else {
            return;
        };
        let all = *key == Intrinsic::TaskAll;
        let result = match (all, &self.ir.types[call.ty]) {
            (true, Type::Array(element)) => *element,
            _ => call.ty,
        };
        if matches!(
            self.ir.classes[result],
            TypeClass::Plain | TypeClass::Handle
        ) {
            return;
        }
        let Some(Arg::Value(task)) = args.first() else {
            return;
        };
        let ty = self.ir.source_type(result, self.type_params);
        let what = if all {
            format!("each element: {ty}")
        } else {
            self.ir.copied_what(result, self.type_params)
        };
        self.plan.sites.push(CopySite {
            origin: task.origin,
            ty: result,
            reason: CopyReason::CannotMove,
            in_loop: graph.depth[node] > 0,
            targets: TargetSet::ALL,
            what: what.into(),
            note: CopyNote::text("a task can be awaited again"),
            fix: None,
        });
    }

    /// The names of the patterns of a match (section 9.9).
    fn matched(&mut self, graph: &mut Graph<'_>, subject: &Expr, arms: &[(&Pattern, NodeId)]) {
        // Lowering gives a name to each subject that is not plain.
        let ExprKind::Use { place, .. } = &subject.kind else {
            return;
        };
        let whole = graph.resolve(&Path::of(place));
        let kind = self.part(graph, whole.root, subject.ty);
        // The subject may be a name of a shared place: its root decides.
        let hidden = self.hidden(place.root) || self.hidden(whole.root);
        for (pattern, node) in arms {
            let mut names = Vec::new();
            bindings(pattern, &mut Vec::new(), &mut names);
            names.retain(|(local, _)| {
                let class = self.ir.classes[self.locals[*local].ty];
                let decided = matches!(BindMark::copy(class), BindMark::Copied(_));
                if !decided {
                    // It gets its value at the start of the arm.
                    graph.own(*local);
                }
                decided
            });
            // The only name of the arm takes its part over when nothing reads the subject again.
            if let [(local, _)] = names[..]
                && (graph.taken[local.index()] || graph.changed[local.index()])
                && kind == Kind::Owner
                && whole.is_root()
                && graph.gives(*node, local, &whole)
            {
                self.plan.binds.insert(local, BindMark::Moved);
                self.plan.consumed.insert(std::ptr::from_ref(subject));
                continue;
            }
            for (local, segs) in names {
                let ty = self.locals[local].ty;
                let path = whole.clone().with(segs);
                let range = graph.range(local, *node);
                let mark = match graph.unstable(&path, kind.shared(), &range) {
                    None if !graph.changed[local.index()] && !hidden => BindMark::View,
                    unstable => {
                        graph.own(local);
                        let unstable = unstable.map(|(reason, at)| (reason, Some(at)));
                        let (reason, witness) = self.reason(kind, &path, unstable);
                        self.site(
                            graph,
                            Copied {
                                origin: self.locals[local].origin,
                                ty,
                                reason,
                                witness,
                                path: &path,
                                node: *node,
                                view: Some(local),
                                what: None,
                            },
                        );
                        BindMark::Copied(reason)
                    }
                };
                self.plan.binds.insert(local, mark);
            }
        }
    }
}

impl Kind {
    fn shared(self) -> Shared {
        match self {
            Self::Shared(shared) => shared,
            _ => Shared::No,
        }
    }
}

enum View {
    /// Each use names the place itself.
    Forward,
    /// The same, and a use of the lazy cell stays where the name was: the text that an append reads.
    Append,
    Alias,
}

/// A value moves out of a local, also out of a field or a payload of it, and of nothing else (section 4.8).
fn movable(kind: Kind, path: &Path) -> bool {
    kind == Kind::Owner
        && path.segs.iter().all(|seg| {
            matches!(
                seg,
                Seg::Field(_) | Seg::Payload(..) | Seg::Elem(_) | Seg::Unwrap(_)
            )
        })
}

fn place(value: &Expr) -> &Place {
    let ExprKind::Use { place, .. } = &value.kind else {
        unreachable!("a copy reads a place")
    };
    place
}

struct Apply<'a> {
    plan: Plan,
    states: &'a FxHashMap<ItemRef, (TypeId, bool)>,
    locals: &'a mut IdVec<LocalId, Local>,
}

impl Apply<'_> {
    fn block(&mut self, block: &mut Block) {
        let copies: Vec<_> = (block.stmts.iter())
            .map(|statement| self.plan.named.get(&std::ptr::from_ref(statement)).copied())
            .collect();
        for statement in &mut block.stmts {
            self.stmt(statement);
        }
        let mut stmts = Vec::with_capacity(block.stmts.len());
        for (mut statement, copy) in std::mem::take(&mut block.stmts).into_iter().zip(copies) {
            if let StmtKind::Let { local, init } = &mut statement.kind
                && self.plan.forwards.contains_key(local)
            {
                if self.plan.firsts.contains(local)
                    && let Some(mut value) = init.take()
                    && let ExprKind::Use { place, how } = &mut value.kind
                    && let Root::State(item) = place.root
                {
                    place.steps.clear();
                    *how = Use::Read;
                    value.ty = self.states[&item].0;
                    statement.kind = StmtKind::Expr(value);
                    stmts.push(statement);
                }
                continue;
            }
            if let Some(reason) = copy {
                let (StmtKind::Let {
                    init: Some(value), ..
                }
                | StmtKind::Assign { value, .. }
                | StmtKind::Return(Some(value))) = &mut statement.kind
                else {
                    unreachable!("a statement that keeps a value")
                };
                stmts.push(self.copied(value, reason));
            }
            stmts.push(statement);
        }
        block.stmts = stmts;
    }

    /// Gives the value a name, and puts a copy of that name in its place.
    fn copied(&mut self, value: &mut Expr, reason: CopyReason) -> Stmt {
        let origin = Origin::Made(crate::legalize::span(value.origin));
        let local = self.locals.push(Local {
            name: Name::Temp {
                prefix: TempPrefix::T,
                n: 0,
            },
            ty: value.ty,
            kind: LocalKind::Temp,
            repr: LocalRepr::Plain,
            changed: false,
            unused: false,
            counter: None,
            origin,
        });
        let copy = Expr {
            kind: ExprKind::Use {
                place: Place {
                    root: Root::Local(local),
                    steps: Vec::new(),
                },
                how: Use::Store(StoreMark::Copy(reason)),
            },
            ty: value.ty,
            origin: value.origin,
        };
        let init = Some(std::mem::replace(value, copy));
        Stmt {
            kind: StmtKind::Let { local, init },
            origin,
            split: false,
        }
    }

    fn stmt(&mut self, statement: &mut Stmt) {
        let view = self.plan.views.contains(&std::ptr::from_ref(&*statement));
        if let StmtKind::Assign { place, .. } = &mut statement.kind {
            self.place(place);
        }
        for value in crate::never::statement_values_mut(statement) {
            self.value(value);
        }
        match &mut statement.kind {
            StmtKind::Let {
                local,
                init: Some(init),
            } => {
                if let Some(place) = self.plan.forwards.get_mut(local)
                    && let ExprKind::Use { place: source, .. } = &stored(init).kind
                {
                    *place = Some(source.clone());
                }
            }
            StmtKind::ForEach { kind, body, .. } => {
                if view {
                    *kind = LoopKind::View;
                }
                self.block(body);
            }
            StmtKind::ForRange { body, .. }
            | StmtKind::While { body, .. }
            | StmtKind::Scope(body)
            | StmtKind::Labeled { body, .. } => self.block(body),
            StmtKind::If { then, els, .. } | StmtKind::NativeIf { then, els, .. } => {
                self.block(then);
                self.block(els);
            }
            StmtKind::Match {
                subject,
                arms,
                consumed,
            } => {
                *consumed = self.plan.consumed.contains(&std::ptr::from_ref(subject));
                for arm in arms {
                    self.pattern(&mut arm.pattern);
                    if let Some(guard) = &mut arm.guard {
                        self.value(guard);
                    }
                    self.block(&mut arm.body);
                }
            }
            _ => {}
        }
    }

    fn place(&self, place: &mut Place) {
        if let Root::Local(local) = place.root
            && let Some(source) = self.plan.forwards.get(&local)
        {
            let source = source.clone().expect("a use comes after its binding");
            place.root = source.root;
            place.steps.splice(0..0, source.steps);
        }
    }

    fn value(&mut self, value: &mut Expr) {
        let store = self.plan.stores.remove(&std::ptr::from_ref(&*value));
        for child in crate::never::children_mut(value) {
            self.value(child);
        }
        match &mut value.kind {
            ExprKind::Use { place, how } => {
                if let Some((mark, from)) = store {
                    *how = Use::Store(mark);
                    if let Some(from) = from {
                        place.root = from.root;
                        place.steps = from.steps().expect("a move has no index");
                    }
                }
                self.place(place);
            }
            ExprKind::Call(call) => {
                if let Callee::Hidden {
                    kind: DerivedKind::Copy,
                    ..
                } = call.callee
                    && let [Arg::Value(inner)] = call.args.as_mut_slice()
                    && let ExprKind::Use { how, .. } = &mut inner.kind
                {
                    match how {
                        // The copy function copies the value.
                        Use::Store(StoreMark::Copy(_)) => *how = Use::Read,
                        Use::Store(_) => {
                            let inner = inner.clone();
                            *value = inner;
                            return;
                        }
                        Use::Read => {}
                    }
                }
                if let Callee::Local(local) = &mut call.callee
                    && let Some(Some(source)) = self.plan.forwards.get(local)
                    && let Root::Local(root) = source.root
                {
                    *local = root;
                }
                for arg in &mut call.args {
                    if let Arg::Mut(place, _) = arg {
                        self.place(place);
                    }
                }
            }
            ExprKind::Match {
                subject,
                arms,
                consumed,
            } => {
                *consumed = self.plan.consumed.contains(&std::ptr::from_ref(&**subject));
                for arm in arms {
                    self.pattern(&mut arm.pattern);
                    if let ArmValue::Leave(body) = &mut arm.value {
                        self.block(body);
                    }
                }
            }
            _ => {}
        }
    }

    fn pattern(&self, pattern: &mut Pattern) {
        match pattern {
            Pattern::Bind { local, mark } => {
                if let Some(decided) = self.plan.binds.get(local) {
                    *mark = *decided;
                }
            }
            Pattern::Variant {
                payload: Some(parts),
                ..
            }
            | Pattern::Tuple(parts)
            | Pattern::Or(parts) => parts.iter_mut().for_each(|part| self.pattern(part)),
            Pattern::Record(fields) => fields.iter_mut().for_each(|(_, part)| self.pattern(part)),
            Pattern::Wild
            | Pattern::Lit(_)
            | Pattern::Null
            | Pattern::Variant { payload: None, .. } => {}
        }
    }
}
