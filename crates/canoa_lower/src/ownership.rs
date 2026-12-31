//! The ownership pass (`language/values-and-ownership.md`, section 9): it replaces the copies of the plain
//! form by moves, aliases and views where it can prove them, and gives every other copy its reason.
mod effects;
pub(crate) mod graph;
pub(crate) mod whole;

use canoa_base::{FxHashMap, FxHashSet, IdVec, Idx};
use canoa_ir::*;

pub(crate) use effects::Effects;
use effects::Table;
use graph::{
    Choice, DefaultRead, Graph, Live, NodeId, Path, Ran, Seg, Shared, Walk, bindings, stored,
};

/// `known` has the effects of the functions of the source, by the facts.
/// The result is the place of each binding that the pass replaced by the place it names (a forwarded view).
pub(crate) fn run(
    ir: &mut FileIr,
    known: &FxHashMap<ItemRef, Effects>,
    take_overs: &FxHashMap<(ItemId, LocalId), TakeOver>,
) -> FxHashMap<(ItemId, LocalId), Place> {
    let table = Table::new(ir, known);
    let states = binding_types(ir);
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
            forwarded: FxHashMap::default(),
            moved: FxHashSet::default(),
            stored: FxHashSet::default(),
            placed: Vec::new(),
            dying: Vec::new(),
            plan: Plan::default(),
        };
        pass.decide(body);
        let mut plan = pass.plan;
        let sites = std::mem::take(&mut plan.sites);
        let warnings = std::mem::take(&mut plan.warnings);
        let place_changes = std::mem::take(&mut plan.place_changes);
        let mut apply = Apply {
            plan,
            states: &states,
            locals,
            proved: &mut ir.proved_by_facts,
            copies: Vec::new(),
        };
        apply.block(body);
        for local in &apply.plan.parts {
            apply.locals[*local].repr = LocalRepr::Parts;
        }
        ir.place_changes.extend(place_changes);
        forwarded.extend(
            (apply.plan.forwards.into_iter())
                .filter_map(|(local, place)| Some(((id, local), place?))),
        );
        // The copies of a derived item have no entries (V8), and it writes no warning.
        if !derived {
            let only_rust = std::mem::take(&mut apply.copies);
            ir.copies.extend(sites);
            for site in only_rust {
                let what = ir.copied_what(site.ty, type_params).into();
                ir.copies.push(CopySite { what, ..site });
            }
            ir.warnings.extend(warnings);
        }
    }
    ir.items = items;
    forwarded
}

/// The types of the top-level bindings that the file names.
pub(crate) fn binding_types(ir: &FileIr) -> FxHashMap<ItemRef, TypeId> {
    let own = ir.items.iter().enumerate().filter_map(|(index, item)| {
        let ItemKind::State(cell) = &item.kind else {
            return None;
        };
        Some((ItemRef::Own(ItemId(index as u32)), cell.ty))
    });
    let others = ir.others.iter().filter_map(|(id, item)| match item.kind {
        OtherKind::State { ty, .. } => Some((ItemRef::Other(id), ty)),
        _ => None,
    });
    own.chain(others).collect()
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
    /// The root that the text of each forwarded temporary starts at.
    forwarded: FxHashMap<LocalId, Root>,
    /// The locals that give their value, or a part of it, away.
    moved: FxHashSet<LocalId>,
    /// The locals with a part that a store takes, also through another name of it.
    stored: FxHashSet<LocalId>,
    /// The forwarded names, each with the nodes that evaluate and declare it.
    placed: Vec<(LocalId, NodeId, NodeId)>,
    /// The names of an entry of a map that nothing reads again, each with the node that declares it.
    dying: Vec<(LocalId, NodeId, Path)>,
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
    /// The names that give way to a shared variable after the end of its proof (V5): the facts show that it keeps its
    /// value.
    by_facts: FxHashSet<LocalId>,
    /// The forwarded temporaries whose statement stays as a use of the lazy cell that they read, and whether the use
    /// is the whole access when that may trap.
    firsts: FxHashMap<LocalId, bool>,
    /// The names that are references in Rust, with their first value when the place can stand for the name.
    aliases: FxHashMap<LocalId, Option<*const Expr>>,
    /// The forwarded temporaries whose place has an element access.
    indexed: FxHashSet<LocalId>,
    /// The loops that read the elements in place.
    views: FxHashSet<*const Stmt>,
    /// The locals that hold a listing which its loop walks in place, with the listing once its statement is reached.
    walks: FxHashMap<LocalId, Option<Expr>>,
    binds: FxHashMap<LocalId, BindMark>,
    /// The subjects whose value an arm takes over.
    consumed: FxHashSet<*const Expr>,
    /// The statements whose value names a place and needs a copy, and whether Rust reads it through a reference.
    named: FxHashMap<*const Stmt, (CopyReason, LocalRepr)>,
    /// The names of an entry of a map that are references in Rust (`LocalRepr::View`).
    borrowed: FxHashSet<LocalId>,
    /// The variables that Rust borrows by their parts ([`LocalRepr::Parts`]).
    parts: FxHashSet<LocalId>,
    /// The places that change while each name lives, when the name could hold more than its own place.
    beside: FxHashMap<LocalId, Vec<Path>>,
    /// The place of each name that is a reference in Rust.
    names: FxHashMap<LocalId, Path>,
    /// The place that the reference of a name borrows, when it starts at another name and so is more than its own place.
    holds: FxHashMap<LocalId, Path>,
    /// The variable of each such name, also when its place has an index.
    starts: FxHashMap<LocalId, LocalId>,
    /// The names for which Rust copies the part ([`LocalRepr::Copied`]): the variable, whether a loop runs the copy, and
    /// the reason.
    boxed: FxHashMap<LocalId, (LocalId, bool, CopyNote)>,
    sites: Vec<CopySite>,
    /// [`FileIr::place_changes`].
    place_changes: Vec<canoa_base::Span>,
    /// W2 (section 10.2).
    warnings: Vec<canoa_base::Diagnostic>,
}

impl<'a> Pass<'a> {
    fn decide(&mut self, body: &Block) {
        let mut graph = Graph::new(body, self.locals, self.ir, self.table);
        let choices = std::mem::take(&mut graph.choices);
        self.plan.place_changes = std::mem::take(&mut graph.place_changes);
        let copied: FxHashSet<LocalId> = choices
            .iter()
            .filter_map(|choice| match choice {
                Choice::Binding { local, .. }
                | Choice::Named {
                    local: Some((local, _)),
                    ..
                }
                | Choice::Default {
                    read: DefaultRead::Local(local, _),
                    ..
                } => Some(*local),
                _ => None,
            })
            .collect();
        self.stored = self.kept(&graph, &choices);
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
                Choice::Default { value, node, read } => {
                    self.default(&mut graph, value, node, &read);
                }
                Choice::Match { subject, arms } => self.matched(&mut graph, subject, &arms),
                Choice::Consume {
                    call,
                    receiver,
                    node,
                } => self.consume(&mut graph, call, receiver, node),
                Choice::Waited { call, node } => self.waited(&mut graph, call, node),
                Choice::Walked {
                    statement,
                    map,
                    held,
                    variable,
                    nodes,
                } => self.walked(&mut graph, statement, map, held, variable, nodes),
                Choice::Listed {
                    variable: (variable, round),
                    ..
                } if graph.in_walk(&graph.resolve(&Path::local(variable)), round) => {}
                Choice::Listed {
                    call,
                    node,
                    variable,
                    walk,
                } => self.listed(&mut graph, call, node, variable, walk),
            }
        }
        self.parts(&graph);
        let placed = self.placed.clone();
        self.first_uses(&graph);
        self.late_values(&graph, &placed);
        // An entry that moved out of its name is a value of its own.
        for (local, declared, path) in std::mem::take(&mut self.dying) {
            let consumed = graph.loops.contains_key(&local);
            if !consumed
                && !graph.taken[local.index()]
                && !graph.changed[local.index()]
                && !self.moved.contains(&local)
                && (graph.unstable(&path, Shared::No, &graph.range(local, declared))).is_none()
            {
                self.plan.borrowed.insert(local);
            }
        }
    }

    /// The names that live while another part of the same variable changes: the reference of Rust holds only the place of
    /// the name (section 9.8).
    fn parts(&mut self, graph: &Graph<'_>) {
        for (local, path, beside) in graph.names() {
            let Root::Local(root) = path.root else {
                continue;
            };
            if self.kind(path.root).shared() != Shared::No {
                continue;
            }
            // The loop reads the place of a forwarded list itself.
            let holder = match (
                self.plan.forwards.contains_key(&local),
                graph.loops.get(&local),
            ) {
                (true, Some(over)) => over.variable,
                // The place of the forwarded one can start at a name, which lives as long.
                (true, None) => match self.forwarded.get(&local) {
                    Some(&Root::Local(name)) if name != root => name,
                    _ => continue,
                },
                (false, _) => local,
            };
            if holder == local {
                self.plan.starts.insert(local, root);
                if !path.has_index() {
                    self.plan.names.insert(local, self.present(path.clone()));
                }
            }
            if beside.is_empty()
                || matches!(
                    self.ir.classes[self.locals[local].ty],
                    TypeClass::Plain | TypeClass::Handle
                )
            {
                continue;
            }
            for (at, change) in &beside {
                let Some(way) = path.parts_below(change) else {
                    continue;
                };
                self.plan.parts.insert(root);
                let way = self.present(way).steps().expect("a way with no index");
                if self.ir.boxed_below(self.locals[root].ty, &way) {
                    let declared = graph.mentions(Root::Local(local))[0];
                    let view = Some(graph.loops.get(&local).map_or(holder, |over| over.variable));
                    let note = self.note_change(graph, &self.root_name(path.root), view, Some(*at));
                    let in_loop = graph.depth[declared] > 0;
                    self.plan.boxed.insert(holder, (root, in_loop, note));
                }
            }
            let changes = beside.into_iter().map(|(_, change)| change).collect();
            self.plan.beside.insert(local, changes);
        }
    }

    /// The forwarded names that keep a use where the name was, so that an initializer or a trap keeps its place.
    fn first_uses(&mut self, graph: &Graph<'_>) {
        let mut moved = vec![false; graph.nodes.len()];
        for (local, node, declared) in &self.placed {
            if !self.plan.firsts.contains_key(local) {
                moved[*node..=*declared].fill(true);
            }
        }
        // The last name first: a use that stays holds the ones before it.
        let mut placed = std::mem::take(&mut self.placed);
        placed.sort_unstable_by_key(|(.., declared)| std::cmp::Reverse(*declared));
        for (local, node, declared) in placed {
            if !self.plan.firsts.contains_key(&local)
                && let Some(whole) = graph.crosses(local, declared, &moved, self.table)
            {
                self.plan.firsts.insert(local, whole);
                moved[node..=declared].fill(false);
            }
        }
    }

    /// The stores that read a forwarded value after the object of their place, where the program can see that.
    fn late_values(&mut self, graph: &Graph<'_>, placed: &[(LocalId, NodeId, NodeId)]) {
        let names: FxHashMap<_, _> = (placed.iter())
            .map(|(local, node, declared)| (*local, *node..*declared + 1))
            .collect();
        for store in &graph.stores {
            let mut ranges = vec![store.value.clone()];
            while let Some(range) = ranges.pop() {
                for path in graph.reads_of(range) {
                    let Root::Local(local) = path.root else {
                        continue;
                    };
                    let Some(range) = names.get(&local) else {
                        continue;
                    };
                    let ran = self.plan.firsts.get(&local);
                    let late = ran.is_none()
                        && graph.changes_variable(range.clone(), store.place.root)
                        || ran != Some(&true)
                            && !store.compound
                            && graph.reads_of(range.clone()).any(|path| {
                                store.place.traps_apart(path)
                                    || store.entry && path.may_trap()
                                    || ran.is_none()
                                        && store.place.may_trap()
                                        && matches!(path.root, Root::State(state)
                                            if self.table.lazy(state) && self.table.acts(state))
                            });
                    if late {
                        self.plan.place_changes.push(store.span);
                    }
                    ranges.push(range.clone());
                }
            }
        }
    }

    /// The locals that something takes a part of: a store, a move or a capture, also through a later name.
    fn kept(&self, graph: &Graph<'_>, choices: &[Choice<'_>]) -> FxHashSet<LocalId> {
        let mut kept = FxHashSet::default();
        let mut keep = |path: &Path| {
            if let Root::Local(local) = graph.resolve(path).root {
                kept.insert(local);
            }
        };
        for (at, _) in graph.taken.iter().enumerate().filter(|(_, taken)| **taken) {
            keep(&Path::local(LocalId(at as u32)));
        }
        for choice in choices {
            match choice {
                Choice::Store { value, .. } => keep(&Path::of(place(value))),
                Choice::Consume { receiver, .. } => keep(&Path::of(place(receiver))),
                Choice::Named {
                    local: None,
                    places,
                    ..
                } => places.iter().for_each(&mut keep),
                Choice::Match { arms, .. } => {
                    for (pattern, _) in arms {
                        let mut names = Vec::new();
                        bindings(pattern, &mut Vec::new(), &mut names);
                        (names
                            .iter()
                            .filter(|(local, _)| graph.changed[local.index()]))
                        .for_each(|(local, _)| keep(&Path::local(*local)));
                    }
                }
                _ => {}
            }
        }
        // A name comes after the names that its place starts at.
        for choice in choices.iter().rev() {
            let (local, places) = match choice {
                Choice::Binding { local, init, .. } => (local, vec![Path::of(place(init))]),
                Choice::Named {
                    local: Some((local, _)),
                    places,
                    ..
                } => (local, places.clone()),
                Choice::Default {
                    value,
                    read: DefaultRead::Local(local, _),
                    ..
                } => (local, vec![Path::of(place(value))]),
                _ => continue,
            };
            if kept.contains(local) || graph.changed[local.index()] {
                kept.extend(
                    places
                        .iter()
                        .filter_map(|path| match graph.resolve(path).root {
                            Root::Local(local) => Some(local),
                            Root::State(_) => None,
                        }),
                );
            }
        }
        kept
    }

    /// The operand of `x ?? d`: the value is another name of the place of `x`, or of the default, when it is only
    /// read (section 9.8).
    fn default(&mut self, graph: &mut Graph<'_>, value: &Expr, node: NodeId, read: &DefaultRead) {
        let raw = Path::of(place(value));
        let path = graph.resolve(&raw);
        let kind = self.part(graph, path.root, value.ty);
        let handle = self.ir.classes[value.ty] == TypeClass::Handle;
        let mut reason = None;
        if !handle && !(movable(kind, &path) && self.dies(graph, node, &path)) {
            let range = match read {
                DefaultRead::Local(local, _)
                    if self.stored.contains(local) || graph.changed[local.index()] =>
                {
                    None
                }
                DefaultRead::Local(local, declared) => Some(graph.range(*local, *declared)),
                DefaultRead::Call(call) => Some(vec![Live {
                    nodes: node + 1..call + 1,
                    last: None,
                }]),
            };
            if let Some(range) = range {
                let unstable = graph.unstable(&path, kind.shared(), &range);
                if unstable.is_none() {
                    let whole = path.clone().with([Seg::Unwrap(true)]);
                    self.mark(graph, value, node, path, (StoreMark::Alias, None));
                    if let DefaultRead::Local(local, declared) = *read {
                        if let Some(over) = graph.loops.get(&local) {
                            self.plan.views.insert(over.stmt);
                        }
                        if self.lends(graph, local, declared, raw.root, &whole, kind) {
                            self.plan.borrowed.insert(local);
                        }
                        graph.view(local, whole);
                    }
                    return;
                }
                reason = unstable.map(|(reason, at)| (reason, Some(at)));
            }
        }
        if let DefaultRead::Local(local, _) = read
            && let Some(over) = graph.loops.get(local)
        {
            let variable = over.variable;
            graph.own(variable);
        }
        let mark = self.store(graph, node, &path, value, reason);
        self.mark(graph, value, node, path, mark);
    }

    /// Whether Rust can hold a reference to `path` in `local`, whose value starts at the name `root`. Rust reads
    /// module state through a guard, which lives as the guard of an alias does (section 9.8), and a local cell
    /// through a borrow that ends with the statement.
    fn lends(
        &mut self,
        graph: &Graph<'_>,
        local: LocalId,
        declared: NodeId,
        root: Root,
        path: &Path,
        kind: Kind,
    ) -> bool {
        if self.held_entry(graph, root, path, declared) {
            return true;
        }
        if let Kind::Shared(Shared::Cell(_)) = kind {
            return false;
        }
        let guarded = match root {
            Root::Local(root) => match self.forwarded.get(&root) {
                Some(Root::State(_)) => true,
                Some(Root::Local(root)) => self.guarded.contains(root),
                None => self.guarded.contains(&root),
            },
            Root::State(_) => true,
        };
        if guarded {
            let held = [graph.held(local, declared)];
            if graph.unstable(path, kind.shared(), &held).is_some() {
                return false;
            }
            self.guarded.insert(local);
        }
        true
    }

    /// Whether `path`, whose text starts at the name `root`, is in an entry that a loop around `node` holds.
    fn held_entry(&self, graph: &Graph<'_>, root: Root, path: &Path, node: NodeId) -> bool {
        let text = match root {
            Root::Local(local) => self.forwarded.get(&local).copied().unwrap_or(root),
            Root::State(_) => root,
        };
        !self.hidden(text) && graph.in_walk(path, node)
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
                        self.placed.push((local, node, declared));
                        let root = place(init).root;
                        if matches!(kind, Kind::Shared(_)) && graph.proof_ends(local, declared)
                            || matches!(root, Root::Local(root) if self.plan.by_facts.contains(&root))
                        {
                            self.plan.by_facts.insert(local);
                        }
                        let from = match root {
                            Root::Local(root) => self.forwarded.get(&root).copied(),
                            Root::State(_) => None,
                        };
                        self.forwarded.insert(local, from.unwrap_or(root));
                        if let View::Append = view {
                            self.plan.firsts.insert(local, false);
                        }
                        if self.accesses(&Path::of(place(init))) > 0 {
                            self.plan.indexed.insert(local);
                        }
                    }
                    View::Alias => {
                        let plain = self.locals[local].ty == init.ty && !path.may_trap();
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
        let mut repr = LocalRepr::Plain;
        let whole = place.clone();
        if let Some(path) = place {
            let kind = self.part(graph, path.root, value.ty);
            if kind == Kind::Owner && !graph.live_after(node, &path) {
                // Nothing else holds the value.
                if let Some((_, variable)) = over {
                    graph.own(variable);
                }
                if let Some((local, declared)) = local
                    && value.is_entry()
                {
                    self.dying.push((local, declared, path));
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
                    if value.is_entry()
                        && self.lends(graph, local, declared, places[0].root, &path, kind)
                    {
                        self.plan.borrowed.insert(local);
                    }
                    return graph.view(local, path);
                }
            }
            // A write of the statement would meet the guard of a shared map.
            if value.is_entry() && !matches!(kind, Kind::Shared(_)) {
                repr = LocalRepr::View;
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
            .insert(std::ptr::from_ref(statement), (reason.0, repr));
    }

    /// Rust reads the root through a guard, so no name of a part of it outlives a statement. A `const` needs none.
    fn hidden(&self, root: Root) -> bool {
        matches!(self.kind(root), Kind::Shared(_))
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
        let kind = self.kind(path.root);
        let shared = self.hidden(path.root);
        // Only a name can be called.
        if graph.called[local.index()] && (shared || !path.is_root()) {
            return None;
        }
        // The read may trap or run an initializer, so it keeps its place in the order.
        let traps = path.may_trap();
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
            temporary || shared || kind == Kind::Fixed
        } && (shared || self.accesses(&path) < 2);
        if forward {
            return Some(View::Forward);
        }
        let handle = self.ir.classes[init.ty] == TypeClass::Handle;
        // Rust takes an alias of module state from a guard of its cell (section 9.8); a local cell has no guard.
        let state = matches!(kind, Kind::Shared(Shared::State(_)));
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
        if let (StoreMark::Move, Root::Local(local)) = (mark, path.root) {
            self.moved.insert(local);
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
                self.note_change(graph, &name, copied.view, copied.witness)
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

    /// The variable `name` changes at `witness` while `view` still reads a part of it.
    fn note_change(
        &self,
        graph: &Graph<'_>,
        name: &str,
        view: Option<LocalId>,
        witness: Option<NodeId>,
    ) -> CopyNote {
        let view = match view {
            Some(local) if self.locals[local].kind == LocalKind::LoopVar => {
                "the loop runs".to_string()
            }
            Some(local) => match &self.locals[local].name {
                Name::User(view) => format!("`{view}` lives"),
                _ => "the view lives".into(),
            },
            None => "the view lives".into(),
        };
        match witness {
            Some(at) => CopyNote::line("", graph.at[at], format!(" changes {name} while {view}")),
            None => CopyNote::text(format!("{name} changes while {view}")),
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

    /// A loop over a map or a set that nothing changes, moves or can reach before the loop ends walks it in place, and
    /// each name of an entry is another name of its place (section 9.8).
    fn walked(
        &mut self,
        graph: &mut Graph<'_>,
        statement: &Stmt,
        map: &Place,
        held: Option<(LocalId, NodeId)>,
        variable: LocalId,
        nodes: std::ops::Range<NodeId>,
    ) {
        let path = graph.resolve(&Path::of(map));
        let shared = self.kind(path.root).shared();
        let range = match held {
            Some((held, declared)) if shared == Shared::No => graph.range(held, declared),
            // Rust holds the borrow of a shared map to the end of the loop, also in a round that leaves it.
            _ => vec![Live {
                nodes: nodes.clone(),
                last: None,
            }],
        };
        if graph.unstable(&path, shared, &range).is_some() {
            return;
        }
        if let Some((held, _)) = held {
            graph.view(held, path.clone());
            self.plan.walks.insert(held, None);
        }
        graph.enter(variable, path, nodes);
        self.plan.views.insert(statement);
    }

    /// A loop over a map walks a listing that names the values of the map, so it copies them when one may change in
    /// place before the loop ends (section 9.8).
    fn listed(
        &mut self,
        graph: &mut Graph<'_>,
        call: &Expr,
        node: NodeId,
        (variable, round): (LocalId, NodeId),
        walk: Walk,
    ) {
        let Type::Array(entry) = self.ir.types[call.ty] else {
            return;
        };
        let ExprKind::Call(listing) = &call.kind else {
            return;
        };
        let Some(Arg::Value(map)) = listing.args.first() else {
            return;
        };
        let (Type::Map(..), ExprKind::Use { place, .. }) = (&self.ir.types[map.ty], &map.kind)
        else {
            return;
        };
        if !self.ir.needs_value_copy(entry) {
            return;
        }
        let path = graph.resolve(&Path::of(place));
        let shared = self.kind(path.root).shared();
        // The names of a round live to their last use, also in a round that leaves the loop.
        let mut range = graph.range(variable, round);
        match walk {
            Walk::Local(local, declared) => range.extend(graph.range(local, declared)),
            Walk::Nodes(nodes) => range.push(Live { nodes, last: None }),
        }
        let Some((reason, witness)) = graph.entry_changes(&path, shared, &range) else {
            return;
        };
        let what = format!(
            "each element: {}",
            self.ir.source_type(entry, self.type_params)
        );
        self.site(
            graph,
            Copied {
                origin: map.origin,
                ty: entry,
                reason,
                witness: Some(witness),
                path: &path,
                node,
                view: Some(variable),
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
        let shared = self.hidden(place.root) || self.hidden(whole.root);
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
                self.moved.extend(match whole.root {
                    Root::Local(local) => Some(local),
                    Root::State(_) => None,
                });
                continue;
            }
            for (local, segs) in names {
                let ty = self.locals[local].ty;
                let path = whole.clone().with(segs);
                let range = graph.range(local, *node);
                let hidden = shared && !self.held_entry(graph, place.root, &path, *node);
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
    states: &'a FxHashMap<ItemRef, TypeId>,
    locals: &'a mut IdVec<LocalId, Local>,
    /// [`FileIr::proved_by_facts`].
    proved: &'a mut FxHashSet<canoa_base::Span>,
    /// The copies that only Rust makes.
    copies: Vec<CopySite>,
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
            if let StmtKind::Let { local, .. } = &statement.kind
                && self.plan.walks.contains_key(local)
            {
                continue;
            }
            if let StmtKind::Let { local, init } = &mut statement.kind
                && self.plan.forwards.contains_key(local)
            {
                if let Some(whole) = self.plan.firsts.get(local)
                    && let Some(mut value) = init.take()
                    && let ExprKind::Use { place, how } = &mut value.kind
                {
                    *how = Use::Read;
                    if *whole && Path::of(place).may_trap() {
                        statement.kind = StmtKind::Drop(value);
                        stmts.push(statement);
                    } else if let Root::State(item) = place.root {
                        place.steps.clear();
                        value.ty = self.states[&item];
                        statement.kind = StmtKind::Expr(value);
                        stmts.push(statement);
                    }
                }
                continue;
            }
            if let Some((reason, repr)) = copy {
                let (StmtKind::Let {
                    init: Some(value), ..
                }
                | StmtKind::Assign { value, .. }
                | StmtKind::Return(Some(value))) = &mut statement.kind
                else {
                    unreachable!("a statement that keeps a value")
                };
                stmts.push(self.copied(value, reason, repr));
            }
            stmts.push(statement);
        }
        block.stmts = stmts;
    }

    /// Gives the value a name, and puts a copy of that name in its place.
    fn copied(&mut self, value: &mut Expr, reason: CopyReason, repr: LocalRepr) -> Stmt {
        let origin = Origin::Made(crate::legalize::span(value.origin));
        let local = self.locals.push(Local {
            name: Name::Temp {
                prefix: TempPrefix::T,
                n: 0,
            },
            ty: value.ty,
            kind: LocalKind::Temp,
            repr,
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
        if let StmtKind::Let {
            local,
            init: Some(value),
        }
        | StmtKind::ForEach {
            binding: LoopBinding::One(local),
            over: value,
            ..
        } = &mut statement.kind
        {
            if let Some(beside) = self.plan.beside.get(local) {
                self.direct(value, beside);
            }
            if let ExprKind::Use { place, .. } = &value.kind
                && let Root::Local(name) = place.root
                && let Some(held) = self.held(name)
            {
                let held = held.clone();
                self.plan.holds.insert(*local, held);
            }
            self.boxed(*local, value);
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
                if let Some(listing) = self.plan.walks.get_mut(local) {
                    *listing = Some(init.clone());
                }
                if self.plan.borrowed.contains(local)
                    && self.locals[*local].repr != LocalRepr::Copied
                {
                    self.locals[*local].repr = LocalRepr::View;
                }
            }
            StmtKind::ForEach {
                binding,
                over,
                kind,
                body,
                ..
            } => {
                if view {
                    *kind = LoopKind::View;
                }
                if let Some(held) = over.whole_local()
                    && let Some(listing) = self.plan.walks.get_mut(&held)
                {
                    if self.locals[held].repr == LocalRepr::Copied
                        && let LoopBinding::One(variable) = binding
                    {
                        self.locals[*variable].repr = LocalRepr::Copied;
                        self.locals[held].repr = LocalRepr::Plain;
                    }
                    *over = listing.take().expect("a loop comes after its listing");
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
                    self.boxed_names(subject, &arm.pattern);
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

    /// Whether a reference to `place` starts at `root`, itself or through a name that Rust does not copy.
    fn starts_at(&self, place: &Place, root: LocalId) -> bool {
        matches!(place.root, Root::Local(local) if local == root
            || self.plan.starts.get(&local) == Some(&root)
                && self.locals[local].repr != LocalRepr::Copied)
    }

    /// Marks the name whose part Rust copies, when its reference would start at the variable.
    fn boxed(&mut self, local: LocalId, value: &Expr) {
        if self.plan.boxed.is_empty() {
            return;
        }
        let copied = self.plan.boxed.get(&local).map(|(root, ..)| *root);
        let Some(root) = copied.or_else(|| self.plan.starts.get(&local).copied()) else {
            return;
        };
        let mut source = None;
        canoa_ir::walk::each_part(value, &mut |part| {
            if matches!(&part.kind, ExprKind::Use { place, .. } if self.starts_at(place, root)) {
                source = source.or(Some(part));
            }
        });
        match source {
            Some(source) if copied.is_some() => {
                // A loop copies the map or the list, not the listing that it walks.
                let whole =
                    self.locals[local].ty == value.ty && !self.plan.walks.contains_key(&local);
                let part = if whole { value } else { source };
                self.copied_part(local, part.origin, part.ty);
            }
            Some(_) => {}
            // It starts at a copy, which borrows nothing of the variable.
            None => {
                self.plan.starts.remove(&local);
            }
        }
    }

    /// The same for the names that an arm gives to parts of the subject.
    fn boxed_names(&mut self, subject: &Expr, pattern: &Pattern) {
        let ExprKind::Use { place, .. } = &subject.kind else {
            return;
        };
        let mut names = Vec::new();
        bindings(pattern, &mut Vec::new(), &mut names);
        for (local, _) in names {
            if (self.plan.boxed.get(&local)).is_some_and(|(root, ..)| self.starts_at(place, *root))
            {
                let Local { origin, ty, .. } = self.locals[local];
                self.copied_part(local, origin, ty);
            }
        }
    }

    fn copied_part(&mut self, local: LocalId, origin: Origin, ty: TypeId) {
        if let Some((_, in_loop, note)) = self.plan.boxed.get(&local) {
            self.locals[local].repr = LocalRepr::Copied;
            self.copies.push(CopySite {
                origin,
                ty,
                reason: CopyReason::ChangesWhileViewed,
                in_loop: *in_loop,
                targets: TargetSet(1 << canoa_base::Target::Rust.index()),
                what: Box::default(),
                note: note.clone(),
                fix: None,
            });
        }
    }

    /// The place that the reference of `name` borrows.
    fn held(&self, name: LocalId) -> Option<&Path> {
        (self.plan.holds.get(&name)).or_else(|| self.plan.names.get(&name))
    }

    /// Names each place in `value` from its variable where a name on the way to it holds a part that changes: the
    /// reference that Rust makes from a name holds all of that name.
    fn direct(&self, value: &mut Expr, beside: &[Path]) {
        if let ExprKind::Use { place, .. } = &mut value.kind
            && let Root::Local(name) = place.root
            && let Some(path) = self.plan.names.get(&name)
            && let Some(held) = self.held(name)
            && beside.iter().any(|change| change.within(held))
            && let Some(steps) = path.steps()
        {
            place.root = path.root;
            place.steps.splice(0..0, steps);
        }
        for child in crate::never::children_mut(value) {
            self.direct(child, beside);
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
                if matches!(place.root, Root::Local(local) if self.plan.by_facts.contains(&local)) {
                    self.proved.insert(crate::legalize::span(value.origin));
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
                    self.boxed_names(subject, &arm.pattern);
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
