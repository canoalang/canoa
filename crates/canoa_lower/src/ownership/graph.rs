//! The places that one function reads, changes and declares, in the order of evaluation
//! (`language/values-and-ownership.md`, sections 4 and 9.6).
use canoa_base::{FxHashMap, FxHashSet, IdVec, Idx};
use canoa_ir::*;

use super::effects::{Effects, Table};

pub(super) type NodeId = usize;

/// One step of a path, without the index that an element access computes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Seg {
    Field(u32),
    Payload(u32, u32),
    Elem(u32),
    /// `x!`: the bit says that the value is known to be there.
    Unwrap(bool),
    Index,
    /// Each element that a prelude call walks: an element access for overlap, and a part of the receiver for
    /// the reason of a store (section 7.7).
    Each,
    /// One of some parts: what a name in the alternatives of a pattern has when each one binds another part.
    Either,
    Cell,
}

impl Seg {
    fn is_index(self) -> bool {
        matches!(self, Seg::Index | Seg::Each)
    }
}

/// A place: the root and the path from it.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Path {
    pub root: Root,
    pub segs: Vec<Seg>,
}

impl Path {
    pub fn of(place: &Place) -> Self {
        Self {
            root: place.root,
            segs: place
                .steps
                .iter()
                .map(|step| match step {
                    Step::Field(field) => Seg::Field(*field),
                    Step::Payload { variant, field } => Seg::Payload(*variant, *field),
                    Step::Elem(index) => Seg::Elem(*index),
                    Step::Index { .. } | Step::Entry { .. } => Seg::Index,
                    Step::Unwrap { proved } => Seg::Unwrap(*proved),
                    Step::Cell => Seg::Cell,
                })
                .collect(),
        }
    }
    pub fn local(local: LocalId) -> Self {
        Self {
            root: Root::Local(local),
            segs: Vec::new(),
        }
    }
    pub fn with(mut self, segs: impl IntoIterator<Item = Seg>) -> Self {
        self.segs.extend(segs);
        self
    }
    /// The path up to and with its first element access, or up to a part that is one of some. An unwrap names the
    /// same storage.
    fn cut(&self) -> impl Iterator<Item = Seg> {
        let end = (self.segs.iter())
            .position(|seg| seg.is_index() || *seg == Seg::Either)
            .map_or(self.segs.len(), |at| {
                at + usize::from(self.segs[at].is_index())
            });
        self.segs[..end]
            .iter()
            .filter(|seg| !matches!(seg, Seg::Unwrap(_) | Seg::Cell))
            .map(|seg| if seg.is_index() { Seg::Index } else { *seg })
    }
    /// How many steps of the path name a part. An unwrap and a cell name the same storage.
    fn names(&self) -> usize {
        (self.segs.iter())
            .filter(|seg| !matches!(seg, Seg::Unwrap(_) | Seg::Cell))
            .count()
    }
    /// One place holds the other, or they share an element access.
    pub fn overlaps(&self, other: &Path) -> bool {
        self.root == other.root && self.cut().zip(other.cut()).all(|(a, b)| a == b)
    }
    /// The common way of the two places when it goes through an unwrap or into a payload, so that each is a part of its
    /// own that Rust borrows only through a pattern.
    pub fn parts_below(&self, other: &Path) -> Option<Path> {
        let mut inside = false;
        let mut next =
            |segs: &mut std::iter::Enumerate<std::iter::Copied<std::slice::Iter<'_, Seg>>>| {
                segs.find(|(_, seg)| {
                    inside |= matches!(seg, Seg::Unwrap(_) | Seg::Payload(..));
                    !matches!(seg, Seg::Unwrap(_))
                })
            };
        let mut own = self.segs.iter().copied().enumerate();
        let mut others = other.segs.iter().copied().enumerate();
        while let (Some((at, a)), Some((_, b))) = (next(&mut own), next(&mut others)) {
            if a != b {
                return (self.root == other.root && inside).then(|| Path {
                    root: self.root,
                    segs: self.segs[..at].to_vec(),
                });
            }
            if a.is_index() || a == Seg::Cell {
                return None;
            }
        }
        None
    }
    /// The place is `whole` or a part of it.
    pub fn within(&self, whole: &Path) -> bool {
        self.root == whole.root
            && self.names() >= whole.names()
            && self.cut().zip(whole.cut()).all(|(a, b)| a == b)
    }
    /// Takes the last step that names a part away, and all after it. False for a whole root.
    pub fn pop(&mut self) -> bool {
        let last = (self.segs.iter()).rposition(|seg| !matches!(seg, Seg::Unwrap(_) | Seg::Cell));
        self.segs.truncate(last.unwrap_or(0));
        last.is_some()
    }
    pub fn is_root(&self) -> bool {
        self.segs.is_empty()
    }
    /// The steps as they are in the IR, when no step needs the value of an index.
    pub fn steps(&self) -> Option<Vec<Step>> {
        self.segs
            .iter()
            .map(|seg| {
                Some(match *seg {
                    Seg::Field(field) => Step::Field(field),
                    Seg::Payload(variant, field) => Step::Payload { variant, field },
                    Seg::Elem(index) => Step::Elem(index),
                    Seg::Unwrap(proved) => Step::Unwrap { proved },
                    Seg::Cell => Step::Cell,
                    Seg::Index | Seg::Each | Seg::Either => return None,
                })
            })
            .collect()
    }
    /// An assignment of this place gives the whole of `other` a new value.
    pub fn covers(&self, other: &Path) -> bool {
        self.root == other.root
            && !(self.segs.iter()).any(|seg| seg.is_index() || *seg == Seg::Either)
            && self.cut().count() <= other.cut().count()
            && self.cut().zip(other.cut()).all(|(a, b)| a == b)
    }
    /// Whether a read of the place may trap.
    pub fn may_trap(&self) -> bool {
        (self.segs.iter()).any(|seg| matches!(seg, Seg::Index | Seg::Unwrap(false)))
    }
    /// Whether the program can see which of the two places is read first: both may trap, with different texts.
    pub fn traps_apart(&self, other: &Path) -> bool {
        let unwraps = |path: &Path| path.segs.contains(&Seg::Unwrap(false));
        self.may_trap() && other.may_trap() && (unwraps(self) || unwraps(other))
    }
    pub fn has_index(&self) -> bool {
        (self.segs.iter()).any(|seg| matches!(seg, Seg::Index | Seg::Either))
    }
    /// The path with its last element access as an element of a prelude call.
    pub fn each(mut self) -> Self {
        if let Some(at) = self.segs.iter().rposition(|seg| *seg == Seg::Index) {
            self.segs[at] = Seg::Each;
        }
        self
    }
    /// The receiver of a prelude call whose element this path names.
    pub fn receiver(&self) -> Option<Path> {
        let at = self.segs.iter().rposition(|seg| *seg == Seg::Each)?;
        Some(Path {
            root: self.root,
            segs: self.segs[..at].to_vec(),
        })
    }
}

/// What a node runs that may change a variable it does not name.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Ran {
    Fn(ItemRef),
    Value(LocalId),
    Await,
    Other,
}

/// What the builder gives for one node.
#[derive(Clone, Default)]
struct Node {
    uses: Vec<Path>,
    /// Changes in place.
    changes: Vec<Path>,
    /// Assignments of a whole place.
    assigns: Vec<Path>,
    declares: Vec<LocalId>,
    effects: Effects,
    /// The node may trap or write output, so a read that may trap does not cross it.
    acts: bool,
}

/// The nodes in the order of evaluation. A function has several nodes for each expression, so the parts of all
/// nodes stand in shared lists, and a node holds only where its parts end (architecture, section 17, point 6).
#[derive(Default)]
pub(super) struct Nodes {
    ends: Vec<Ends>,
    /// The uses, the changes and the assignments of each node, in this order.
    paths: Vec<Path>,
    declares: Vec<LocalId>,
    /// The nodes with effects, in order.
    effects: Vec<(NodeId, Effects)>,
}

#[derive(Clone, Copy, Default)]
struct Ends {
    uses: u32,
    changes: u32,
    assigns: u32,
    declares: u32,
    acts: bool,
}

/// One node of [`Nodes`].
struct NodeView<'g> {
    /// The uses, then the changes.
    reads: &'g [Path],
    changes: &'g [Path],
    assigns: &'g [Path],
    declares: &'g [LocalId],
    acts: bool,
}

impl Nodes {
    pub fn len(&self) -> usize {
        self.ends.len()
    }
    fn push(&mut self, node: Node) -> NodeId {
        let id = self.ends.len();
        self.paths.extend(node.uses);
        let uses = self.paths.len() as u32;
        self.paths.extend(node.changes);
        let changes = self.paths.len() as u32;
        self.paths.extend(node.assigns);
        self.declares.extend(node.declares);
        if !node.effects.is_none() {
            self.effects.push((id, node.effects));
        }
        self.ends.push(Ends {
            uses,
            changes,
            assigns: self.paths.len() as u32,
            declares: self.declares.len() as u32,
            acts: node.acts,
        });
        id
    }
    fn get(&self, node: NodeId) -> NodeView<'_> {
        let before = node
            .checked_sub(1)
            .map_or(Ends::default(), |at| self.ends[at]);
        let ends = self.ends[node];
        let paths = |from: u32, to: u32| &self.paths[from as usize..to as usize];
        NodeView {
            reads: paths(before.assigns, ends.changes),
            changes: paths(ends.uses, ends.changes),
            assigns: paths(ends.changes, ends.assigns),
            declares: &self.declares[before.declares as usize..ends.declares as usize],
            acts: ends.acts,
        }
    }
    /// What the node may change without a name for it, if anything.
    pub fn effects(&self, node: NodeId) -> Option<&Effects> {
        let at = self.effects.binary_search_by_key(&node, |(id, _)| *id);
        at.ok().map(|at| &self.effects[at].1)
    }
}

struct Run {
    start: NodeId,
    end: NodeId,
    next: Vec<usize>,
    before: Vec<usize>,
}

/// A part of the nodes where a binding is live. `last` is the last use, when the binding ends there.
pub(super) struct Live {
    pub nodes: std::ops::Range<NodeId>,
    pub last: Option<NodeId>,
}

/// What the pass decides, in the order of the program.
pub(super) enum Choice<'a> {
    /// A binding whose first value is a copy of a place.
    Binding {
        local: LocalId,
        init: &'a Expr,
        node: NodeId,
        declared: NodeId,
    },
    /// A store of a place elsewhere.
    Store { value: &'a Expr, node: NodeId },
    /// `x ?? d` with a default that names no place, bound to a name or read by a call: the operand `x`.
    Default {
        value: &'a Expr,
        node: NodeId,
        read: DefaultRead,
    },
    /// A statement that keeps a value which still names places, as the result of `map.get` does.
    Named {
        statement: &'a Stmt,
        /// The binding of the value, with the node that declares it.
        local: Option<(LocalId, NodeId)>,
        value: &'a Expr,
        places: Vec<Path>,
        node: NodeId,
    },
    Match {
        subject: &'a Expr,
        /// The pattern of each arm with the node that binds its names.
        arms: Vec<(&'a Pattern, NodeId)>,
    },
    /// The receiver of a prelude call with a consuming form (section 7.7).
    Consume {
        call: &'a Expr,
        receiver: &'a Expr,
        node: NodeId,
    },
    /// The result of a task: `await t` or `Task.all` (section 9.14).
    Waited { call: &'a Expr, node: NodeId },
    /// A loop over the entries of the map or the set at `map`, before the choices of its body.
    Walked {
        statement: &'a Stmt,
        map: &'a Place,
        /// The local that holds the listing, with the node that declares it.
        held: Option<(LocalId, NodeId)>,
        variable: LocalId,
        nodes: std::ops::Range<NodeId>,
    },
    /// A loop over the entries of a map, listed by `call`.
    Listed {
        call: &'a Expr,
        node: NodeId,
        /// The variable of the loop, with the node that declares it in each round.
        variable: (LocalId, NodeId),
        walk: Walk,
    },
}

/// Where a loop still reads its listing.
pub(super) enum Walk {
    /// While the local that holds it lives, with the node that declares it.
    Local(LocalId, NodeId),
    /// In the nodes of the loop.
    Nodes(std::ops::Range<NodeId>),
}

/// Who reads the value of an `x ?? d`.
pub(super) enum DefaultRead {
    /// A binding, with the node that declares it.
    Local(LocalId, NodeId),
    /// A call that only reads it: its node.
    Call(NodeId),
}

/// A loop over a local that holds a copy of the collection.
pub(super) struct Over<'a> {
    pub stmt: &'a Stmt,
    pub variable: LocalId,
}

pub(super) struct PartStore {
    pub span: canoa_base::Span,
    pub place: Path,
    /// The place goes through an entry of a map, whose check traps with `null value`.
    pub entry: bool,
    pub compound: bool,
    pub value: std::ops::Range<NodeId>,
}

pub(super) struct Graph<'a> {
    pub nodes: Nodes,
    runs: Vec<Run>,
    run_of: Vec<u32>,
    pub choices: Vec<Choice<'a>>,
    /// How many loops are around each node.
    pub depth: Vec<u32>,
    /// The byte offset of the source of each node.
    pub at: Vec<u32>,
    /// What each call node runs.
    pub ran: FxHashMap<NodeId, Ran>,
    /// The nodes that end what a test proves for module state and shared variables (V5), in order: a call, or a use of a
    /// lazy cell.
    ending: Vec<NodeId>,
    /// The call node that gets each `&` temporary.
    pub lent: FxHashMap<LocalId, NodeId>,
    /// The node that still reads each local while it borrows another place to change it.
    until: FxHashMap<LocalId, NodeId>,
    /// The stores that give a whole local a new value.
    pub assigned: FxHashSet<*const Expr>,
    /// The locals whose whole value an assignment stores: a temporary of copy-in-out goes back.
    pub stored_back: FxHashSet<LocalId>,
    /// The nodes of each loop.
    pub spans: Vec<std::ops::Range<NodeId>>,
    /// [`FileIr::place_changes`].
    pub place_changes: Vec<canoa_base::Span>,
    /// Each assignment to a part of a variable: its place, whether the place is also read, and the nodes of its value.
    pub stores: Vec<PartStore>,
    /// The loops over a local, by the local.
    pub loops: FxHashMap<LocalId, Over<'a>>,
    /// The locals that hold a listing which lowering makes (`made_listing`), and the variables of the loops over
    /// one. The listing copies nothing, so a part that they name still stands in the map.
    pub listed: FxHashSet<LocalId>,
    /// The listing of a map that each local holds, with its node and the one that declares the local.
    listings: FxHashMap<LocalId, (&'a Expr, NodeId, NodeId)>,
    /// The locals of each loop over a map, its listing and its variable, with the place of the map. They name values
    /// of the map, so the map stays while one is live.
    walked: Vec<(LocalId, Path)>,
    /// The entries that each loop walks in place, with the nodes of the loop.
    entries: Vec<(Path, std::ops::Range<NodeId>)>,
    /// The nodes that name each root, in order.
    mentions: FxHashMap<Root, Vec<NodeId>>,
    /// The nodes that assign or change each root in place, in order.
    changes: FxHashMap<Root, Vec<NodeId>>,
    /// The runs that a use of a root reaches backward.
    reached: FxHashMap<Root, FxHashSet<usize>>,
    /// The nodes that may change a variable that they do not name.
    pub wild: Vec<NodeId>,
    /// The bindings that are another name of a place. A loop variable and a name of a pattern start as one.
    views: FxHashMap<LocalId, Path>,
    /// The variables of the loops over elements.
    elements: FxHashSet<LocalId>,
    /// The locals that something takes as a value of its own: a move, a capture, a task.
    pub taken: Vec<bool>,
    /// The locals that a function value captures.
    pub captured: Vec<bool>,
    /// The locals that a call runs as a function.
    pub called: Vec<bool>,
    /// How often the function names each local.
    pub reads: Vec<u32>,
    /// The locals that change after their first value.
    pub changed: Vec<bool>,
    /// The node after each statement, by block.
    ends: Vec<Vec<NodeId>>,
    /// The block of each `let`.
    homes: FxHashMap<LocalId, usize>,
}

struct Frame {
    label: Option<LabelId>,
    /// `None` for a labeled block, which `continue` does not reach.
    next: Option<usize>,
    /// The runs that leave the loop.
    exits: Vec<usize>,
}

struct Builder<'a, 'b> {
    graph: Graph<'a>,
    ir: &'b FileIr,
    locals: &'b IdVec<LocalId, Local>,
    table: &'b Table,
    /// The value that the operation around it keeps.
    kept: Option<*const Expr>,
    /// The function values that a constant local holds.
    functions: FxHashMap<LocalId, &'a Expr>,
    frames: Vec<Frame>,
    /// Code after a statement that does not complete.
    dead: bool,
    loops: u32,
    /// The byte offset of the code that makes the next node.
    pos: u32,
}

/// The places that the value of an expression still names.
type Held = Vec<Path>;

impl<'a> Graph<'a> {
    pub fn new(
        body: &'a Block,
        locals: &IdVec<LocalId, Local>,
        ir: &FileIr,
        table: &Table,
    ) -> Self {
        let mut builder = Builder {
            graph: Graph {
                nodes: Nodes::default(),
                runs: vec![Run {
                    start: 0,
                    end: 0,
                    next: Vec::new(),
                    before: Vec::new(),
                }],
                run_of: Vec::new(),
                choices: Vec::new(),
                depth: Vec::new(),
                at: Vec::new(),
                ran: FxHashMap::default(),
                ending: Vec::new(),
                lent: FxHashMap::default(),
                until: FxHashMap::default(),
                assigned: FxHashSet::default(),
                stored_back: FxHashSet::default(),
                spans: Vec::new(),
                place_changes: Vec::new(),
                stores: Vec::new(),
                loops: FxHashMap::default(),
                listed: FxHashSet::default(),
                listings: FxHashMap::default(),
                walked: Vec::new(),
                entries: Vec::new(),
                mentions: FxHashMap::default(),
                changes: FxHashMap::default(),
                reached: FxHashMap::default(),
                wild: Vec::new(),
                views: FxHashMap::default(),
                elements: FxHashSet::default(),
                taken: vec![false; locals.len()],
                captured: vec![false; locals.len()],
                called: vec![false; locals.len()],
                reads: vec![0; locals.len()],
                changed: vec![false; locals.len()],
                ends: Vec::new(),
                homes: FxHashMap::default(),
            },
            ir,
            locals,
            table,
            kept: None,
            functions: FxHashMap::default(),
            frames: Vec::new(),
            dead: false,
            loops: 0,
            pos: 0,
        };
        builder.block(body);
        let mut graph = builder.graph;
        let count = graph.nodes.len();
        graph.runs.last_mut().expect("the entry").end = count;
        for id in 0..count {
            let node = graph.nodes.get(id);
            let places = node.reads.iter().chain(node.assigns);
            let roots = places
                .map(|path| path.root)
                .chain(node.declares.iter().map(|local| Root::Local(*local)));
            for root in roots {
                let list = graph.mentions.entry(root).or_default();
                if list.last() != Some(&id) {
                    list.push(id);
                }
            }
            for path in node.changes.iter().chain(node.assigns) {
                if let Root::Local(local) = path.root {
                    graph.changed[local.index()] = true;
                }
                let list = graph.changes.entry(path.root).or_default();
                if list.last() != Some(&id) {
                    list.push(id);
                }
            }
        }
        graph.wild = graph.nodes.effects.iter().map(|(id, _)| *id).collect();
        for run in 0..graph.runs.len() {
            for next in graph.runs[run].next.clone() {
                graph.runs[next].before.push(run);
            }
        }
        let mut views: Vec<_> = graph.views.drain().collect();
        // An inner name comes after the names that its place starts at, so its uses move outward.
        views.sort_unstable_by_key(|(local, _)| std::cmp::Reverse(*local));
        for (local, place) in &views {
            graph.merge(*local, place.root);
        }
        graph.views = views.into_iter().collect();
        graph
    }

    fn run(&self, node: NodeId) -> usize {
        self.run_of[node] as usize
    }

    /// The place behind the views of a path.
    pub fn resolve(&self, path: &Path) -> Path {
        let mut path = path.clone();
        while let Root::Local(local) = path.root
            && let Some(place) = self.views.get(&local)
        {
            path = place.clone().with(path.segs);
        }
        path
    }

    fn merge(&mut self, local: LocalId, root: Root) {
        for lists in [&mut self.mentions, &mut self.changes] {
            let Some(more) = lists.get(&Root::Local(local)).cloned() else {
                continue;
            };
            let list = lists.entry(root).or_default();
            list.extend(more);
            // Two sorted parts, which a stable sort only merges.
            list.sort();
            list.dedup();
        }
        // More uses only add runs, so the runs that are known stay.
        if let Some(mut found) = self.reached.remove(&root) {
            self.reach(root, self.mentions(Root::Local(local)), &mut found);
            self.reached.insert(root, found);
        }
    }

    /// Makes a binding another name of `place`: each use of it is a use of the place.
    pub fn view(&mut self, local: LocalId, place: Path) {
        let place = self.resolve(&place);
        self.merge(local, place.root);
        self.views.insert(local, place);
    }

    /// Makes the variable of the loop over `nodes` a name of an entry of the map or the set at `map`.
    pub fn enter(&mut self, variable: LocalId, map: Path, nodes: std::ops::Range<NodeId>) {
        let entry = map.with([Seg::Index]);
        self.view(variable, entry.clone());
        self.entries.push((entry, nodes));
    }

    /// Whether `node` stands in a loop that walks the entries which `place` is in, and holds them to its end.
    pub fn in_walk(&self, place: &Path, node: NodeId) -> bool {
        self.entries.iter().any(|(entry, nodes)| {
            nodes.contains(&node) && place.root == entry.root && place.segs.starts_with(&entry.segs)
        })
    }

    /// Gives a binding a value of its own.
    pub fn own(&mut self, local: LocalId) {
        self.views.remove(&local);
    }

    pub fn mentions(&self, root: Root) -> &[NodeId] {
        self.mentions.get(&root).map_or(&[], Vec::as_slice)
    }

    /// The runs at whose start a use of `root` may still come.
    fn reached(&mut self, root: Root) -> &FxHashSet<usize> {
        if !self.reached.contains_key(&root) {
            let mut found = FxHashSet::default();
            self.reach(root, self.mentions(root), &mut found);
            self.reached.insert(root, found);
        }
        &self.reached[&root]
    }

    /// Adds the runs from which a path leads to one of `uses`, which are uses of `root`.
    fn reach(&self, root: Root, uses: &[NodeId], found: &mut FxHashSet<usize>) {
        let mut work = Vec::new();
        for &node in uses {
            let run = self.run(node);
            if found.insert(run) {
                work.push(run);
            }
        }
        let mentions = self.mentions(root);
        let declared = |run: usize| {
            let Root::Local(local) = root else {
                return false;
            };
            let Run { start, end, .. } = self.runs[run];
            let first = mentions.partition_point(|&at| at < start);
            mentions[first..]
                .iter()
                .take_while(|&&at| at < end)
                .any(|&at| self.nodes.get(at).declares.contains(&local))
        };
        while let Some(run) = work.pop() {
            if declared(run) {
                continue;
            }
            for &before in &self.runs[run].before {
                if found.insert(before) {
                    work.push(before);
                }
            }
        }
    }

    /// Whether nothing but `local`, a name in an arm that starts at `node`, reads `whole` from there on.
    pub fn gives(&mut self, node: NodeId, local: LocalId, whole: &Path) -> bool {
        let view = self.views.remove(&local);
        let gives = !self.live_after(node, whole);
        if !gives && let Some(view) = view {
            self.views.insert(local, view);
        }
        gives
    }

    /// Whether a path from the end of `node` reads `place` before it gets a new value.
    pub fn live_after(&mut self, node: NodeId, place: &Path) -> bool {
        self.live_at(node, place).is_some()
    }

    /// A node that reads `place` after `node`, before it gets a new value.
    pub fn live_at(&mut self, node: NodeId, place: &Path) -> Option<NodeId> {
        let read = self.live_outside(node, place, 0..0);
        if read.is_some() || self.walked.is_empty() {
            return read;
        }
        let names: Vec<_> = (self.walked.iter())
            .filter(|(_, map)| self.resolve(map).overlaps(place))
            .map(|(name, _)| Path::local(*name))
            .collect();
        names.iter().find_map(|name| self.live_at(node, name))
    }

    /// A node outside `skip` that reads `place` after `node`, before it gets a new value.
    pub fn live_outside(
        &mut self,
        node: NodeId,
        place: &Path,
        skip: std::ops::Range<NodeId>,
    ) -> Option<NodeId> {
        self.reached(place.root);
        let reached = &self.reached[&place.root];
        let mentions = self.mentions(place.root);
        let mut seen = FxHashSet::default();
        let mut work = vec![(self.run(node), node + 1)];
        while let Some((run, from)) = work.pop() {
            let Run { end, next, .. } = &self.runs[run];
            let first = mentions.partition_point(|&at| at < from);
            let found = mentions[first..]
                .iter()
                .take_while(|&&at| at < *end)
                .filter(|at| !skip.contains(at))
                .find_map(|&at| self.reads(at, place).map(|reads| (at, reads)));
            match found {
                Some((at, true)) => return Some(at),
                Some((_, false)) => {}
                None => {
                    for &next in next {
                        if reached.contains(&next) && seen.insert(next) {
                            work.push((next, self.runs[next].start));
                        }
                    }
                }
            }
        }
        None
    }

    /// The nodes from a declaration on where a binding that never changes is live.
    pub fn range(&self, local: LocalId, declared: NodeId) -> Vec<Live> {
        let mentions = self.mentions(Root::Local(local));
        let home = self.run(declared);
        let last = |run: usize| {
            let Run { start, end, .. } = self.runs[run];
            let start = if run == home { declared + 1 } else { start };
            let first = mentions.partition_point(|&at| at < start);
            let after = mentions.partition_point(|&at| at < end);
            (first < after).then(|| mentions[after - 1])
        };
        // The runs, with whether the binding is live at the end.
        let mut found: FxHashMap<usize, bool> = FxHashMap::default();
        let mut work = Vec::new();
        for &at in &mentions[mentions.partition_point(|&at| at <= declared)..] {
            let run = self.run(at);
            if found.insert(run, false).is_none() {
                work.push(run);
            }
        }
        while let Some(run) = work.pop() {
            if run == home {
                continue;
            }
            for &before in &self.runs[run].before {
                if found.insert(before, true).is_none() {
                    work.push(before);
                }
            }
        }
        let until = self.until.get(&local).map(|&node| Live {
            nodes: node..node + 1,
            last: None,
        });
        found
            .into_iter()
            .map(|(run, through)| {
                let Run { start, end, .. } = self.runs[run];
                let start = if run == home { declared + 1 } else { start };
                let last = if through { None } else { last(run) };
                Live {
                    nodes: start..last.map_or(end, |last| last + 1),
                    last,
                }
            })
            .chain(until)
            .collect()
    }

    /// The nodes from the declaration of a `let` to the end of the statement of its block that holds its last
    /// use, where Rust ends the guard of an alias of module state (section 9.8).
    pub fn held(&self, local: LocalId, declared: NodeId) -> Live {
        let ends = &self.ends[self.homes[&local]];
        let last = self
            .mentions(Root::Local(local))
            .last()
            .map_or(declared, |&at| at.max(declared));
        Live {
            nodes: declared + 1..ends[ends.partition_point(|&end| end <= last)],
            last: None,
        }
    }

    /// `true` when the node needs the value of `place`, `false` when it replaces the value.
    fn reads(&self, node: NodeId, place: &Path) -> Option<bool> {
        let node = self.nodes.get(node);
        let touches = |path: &Path| self.resolve(path).overlaps(place);
        if node.reads.iter().any(touches) {
            return Some(true);
        }
        if let Root::Local(root) = place.root
            && node.declares.contains(&root)
        {
            return Some(false);
        }
        for path in node.assigns {
            let path = self.resolve(path);
            if path.covers(place) {
                return Some(false);
            }
            // An assignment below the place writes into its storage.
            if path.overlaps(place) {
                return Some(true);
            }
        }
        None
    }

    /// Why a view of `place` is not valid over `range` (section 9.7), with the node that changes it.
    pub fn unstable(
        &self,
        place: &Path,
        shared: Shared,
        range: &[Live],
    ) -> Option<(CopyReason, NodeId)> {
        let inside = |list: &[NodeId], live: &Live, check: &mut dyn FnMut(NodeId) -> bool| {
            let first = list.partition_point(|&at| at < live.nodes.start);
            list[first..]
                .iter()
                .take_while(|&&at| at < live.nodes.end)
                .copied()
                .find(|&at| check(at))
        };
        let touches = |path: &Path| {
            let path = self.resolve(path);
            path.overlaps(place) || shared != Shared::No && path.root == place.root
        };
        let changes = self.changes.get(&place.root).map_or(&[][..], Vec::as_slice);
        let direct = range.iter().find_map(|live| {
            inside(changes, live, &mut |at| {
                let node = self.nodes.get(at);
                node.changes.iter().any(touches)
                    // The last use reads the value before the assignment of its statement.
                    || live.last != Some(at) && node.assigns.iter().any(touches)
            })
        });
        if let Some(at) = direct {
            return Some((CopyReason::ChangesWhileViewed, at));
        }
        self.called(shared, range)
    }

    /// The node of `range` that may change the variable `shared` without a name for it.
    fn called(&self, shared: Shared, range: &[Live]) -> Option<(CopyReason, NodeId)> {
        if shared == Shared::No {
            return None;
        }
        let called = range.iter().find_map(|live| {
            let first = self.wild.partition_point(|&at| at < live.nodes.start);
            (self.wild[first..].iter())
                .take_while(|&&at| at < live.nodes.end)
                .find(|&&at| {
                    let effects = self.nodes.effects(at).expect("a node with effects");
                    effects.wild
                        || match shared {
                            Shared::No => false,
                            Shared::State(state) => effects.writes.contains(&state),
                            Shared::Cell(cell) => effects.cells.contains(&cell),
                        }
                })
        });
        called.map(|&at| (CopyReason::SharedAcrossCall, at))
    }

    /// Whether a node ends what a test proves for shared variables while the binding is live.
    pub fn proof_ends(&self, local: LocalId, declared: NodeId) -> bool {
        (self.range(local, declared).iter()).any(|live| {
            let first = self.ending.partition_point(|&at| at < live.nodes.start);
            (self.ending.get(first)).is_some_and(|at| live.nodes.contains(at))
        })
    }

    /// The names of a place that hold a reference in Rust, each with the place, and with the places of the same variable
    /// that change while the name lives. None of them overlaps the place, or the name is not valid.
    pub fn names(&self) -> impl Iterator<Item = (LocalId, Path, Vec<(NodeId, Path)>)> {
        self.views.iter().filter_map(|(local, path)| {
            // A name of a pattern starts at the subject, which can be a name itself.
            let path = self.resolve(path);
            let walk = (self.entries.iter()).find(|(entry, _)| *entry == path);
            // The local with the list holds the reference, not the variable of the loop over it.
            if walk.is_none() && self.elements.contains(local) {
                return None;
            }
            let changes = self.changes.get(&path.root).map_or(&[][..], Vec::as_slice);
            let mut range = match self.mentions(Root::Local(*local)).first() {
                Some(declared) if !changes.is_empty() => self.range(*local, *declared),
                _ => Vec::new(),
            };
            range.extend(walk.map(|(_, nodes)| Live {
                nodes: nodes.clone(),
                last: None,
            }));
            let beside = (range.iter())
                .flat_map(|live| {
                    let first = changes.partition_point(|&at| at < live.nodes.start);
                    (changes[first..].iter()).take_while(|&&at| at < live.nodes.end)
                })
                .flat_map(|&at| {
                    let node = self.nodes.get(at);
                    (node.changes.iter().chain(node.assigns)).map(move |path| (at, path))
                })
                .map(|(at, change)| (at, self.resolve(change)))
                .filter(|(_, change)| change.root == path.root && !change.overlaps(&path))
                .collect();
            Some((*local, path, beside))
        })
    }

    /// Why the entries of the map at `map` may change in place over `range`, with the node that changes them. A call
    /// that sets, deletes or clears entries, and an assignment of a whole entry, leave the old values alone.
    pub fn entry_changes(
        &self,
        map: &Path,
        shared: Shared,
        range: &[Live],
    ) -> Option<(CopyReason, NodeId)> {
        let below = |path: &Path, entry: usize| {
            let path = self.resolve(path);
            path.overlaps(map) && path.names() > map.names() + entry
        };
        let changes = self.changes.get(&map.root).map_or(&[][..], Vec::as_slice);
        let direct = (range.iter())
            .flat_map(|live| changes.iter().filter(|at| live.nodes.contains(at)))
            .find(|&&at| {
                let node = self.nodes.get(at);
                // A prelude call changes the collection that it names, and no value inside it.
                let named = usize::from(self.ran.get(&at) == Some(&Ran::Other));
                node.changes.iter().any(|path| match named {
                    0 => self.resolve(path).overlaps(map),
                    _ => below(path, 0),
                }) || node.assigns.iter().any(|path| below(path, 1))
            });
        match direct {
            Some(&at) => Some((CopyReason::ChangesWhileViewed, at)),
            None => self.called(shared, range),
        }
    }

    /// Whether the statement of `node` assigns `place` next, and no code of the program runs before that.
    pub fn assigned_next(&self, node: NodeId, place: &Path) -> bool {
        let end = self.runs[self.run(node)].end;
        (node + 1..end)
            .take_while(|&at| self.nodes.effects(at).is_none())
            .map(|at| self.nodes.get(at))
            .take_while(|node| node.changes.is_empty())
            .find(|node| !node.assigns.is_empty())
            .is_some_and(|node| node.assigns.contains(place))
    }

    /// Whether the nodes between two nodes neither act nor can trap before a read that can.
    pub fn quiet(&self, after: NodeId, before: NodeId) -> bool {
        self.run(after) == self.run(before)
            && (after + 1..before).all(|at| {
                let node = self.nodes.get(at);
                self.nodes.effects(at).is_none()
                    && !node.acts
                    && node.changes.is_empty()
                    && node.assigns.is_empty()
            })
    }

    /// Whether the code of the nodes may change the variable by its name.
    pub fn changes_variable(&self, nodes: std::ops::Range<NodeId>, variable: Root) -> bool {
        (nodes.filter_map(|node| self.nodes.effects(node))).any(|effects| {
            effects.wild
                || match variable {
                    Root::State(state) => effects.writes.contains(&state),
                    Root::Local(local) => effects.cells.contains(&local),
                }
        })
    }

    /// The places that the nodes read.
    pub fn reads_of(&self, nodes: std::ops::Range<NodeId>) -> impl Iterator<Item = &Path> {
        nodes.flat_map(|node| self.nodes.get(node).reads)
    }

    /// Whether the program can see that the access of the forwarded name `local` moves from `declared` to its uses
    /// (VAL12): a node between them reads what the initializer of the lazy cell changes, or runs another initializer.
    /// The call or the store that borrows its place before it reads `local` counts too. `Some(true)` when the order
    /// against another initializer matters, so a trap of the access itself has to stay. `moved` has the nodes that
    /// move too.
    pub fn crosses(
        &self,
        local: LocalId,
        declared: NodeId,
        moved: &[bool],
        table: &Table,
    ) -> Option<bool> {
        let source = self.resolve(&Path::local(local));
        let traps = source.may_trap();
        let state = match source.root {
            Root::State(state) if table.lazy(state) => Some(state),
            _ => None,
        };
        if state.is_none() && !traps {
            return None;
        }
        let nothing = Effects::default();
        let first = state.map_or(&nothing, |state| table.read(state));
        let meets = |path: &Path, borrowed: bool| {
            let path = self.resolve(path);
            let (touched, runs) = match path.root {
                Root::State(other) => (
                    first.wild && table.is_let(other)
                        || first.writes.contains(&other)
                        || borrowed && first.reads.contains(&other),
                    table.ordered(state, traps, other),
                ),
                Root::Local(_) => (first.wild && path.segs.contains(&Seg::Cell), false),
            };
            (touched || runs).then_some(runs)
        };
        let last = self.mentions(Root::Local(local)).last().copied()?;
        let crossed = (declared + 1..last)
            .filter(|at| !moved[*at])
            .flat_map(|at| {
                let node = self.nodes.get(at);
                node.reads.iter().chain(node.assigns)
            })
            .filter_map(|path| meets(path, false));
        let borrows = (self.until.get(&local).into_iter())
            .flat_map(|&at| {
                let node = self.nodes.get(at);
                node.changes.iter().chain(node.assigns)
            })
            .filter_map(|path| {
                // The access may trap, and it starts after the initializer and after a trap of this one.
                if self.resolve(path).traps_apart(&source) {
                    return Some(true);
                }
                let after = || path.may_trap() && state.is_some_and(|state| table.acts(state));
                meets(path, true).or_else(|| after().then_some(false))
            });
        crossed.chain(borrows).reduce(|a, b| a || b)
    }
}

/// How code outside the function text reaches a variable that can change.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Shared {
    No,
    State(ItemRef),
    Cell(LocalId),
}

impl<'a> Builder<'a, '_> {
    fn node(&mut self, node: Node) -> NodeId {
        self.graph.run_of.push(self.graph.runs.len() as u32 - 1);
        self.graph.depth.push(self.loops);
        self.graph.at.push(self.pos);
        self.graph.nodes.push(node)
    }
    /// The node of an access, also where the access names nothing.
    fn uses(&mut self, uses: Held) -> NodeId {
        self.node(Node {
            uses,
            ..Node::default()
        })
    }
    /// Starts a run of nodes that no edge enters yet, and gives the one that ends.
    fn run(&mut self) -> usize {
        let at = self.graph.nodes.len();
        let last = self.graph.runs.len() - 1;
        self.graph.runs[last].end = at;
        self.graph.runs.push(Run {
            start: at,
            end: at,
            next: Vec::new(),
            before: Vec::new(),
        });
        last
    }
    fn edge(&mut self, from: usize, to: usize) {
        if !self.graph.runs[from].next.contains(&to) {
            self.graph.runs[from].next.push(to);
        }
    }
    fn current(&self) -> usize {
        self.graph.runs.len() - 1
    }
    /// Starts a run after the current one.
    fn follow(&mut self) -> usize {
        let from = self.run();
        let to = self.current();
        if !self.dead {
            self.edge(from, to);
        }
        to
    }

    fn block(&mut self, block: &'a Block) {
        let home = self.graph.ends.len();
        self.graph.ends.push(Vec::with_capacity(block.stmts.len()));
        for statement in &block.stmts {
            if let StmtKind::Let { local, .. } = statement.kind {
                self.graph.homes.insert(local, home);
            }
            self.stmt(statement);
            let end = self.graph.nodes.len();
            self.graph.ends[home].push(end);
        }
    }

    /// Each branch starts after the current run; the next code follows those that complete.
    fn branches(&mut self, count: usize, mut branch: impl FnMut(&mut Self, usize)) {
        let start = self.current();
        let dead = self.dead;
        let mut ends = Vec::new();
        for index in 0..count {
            self.run();
            let entry = self.current();
            if !dead {
                self.edge(start, entry);
            }
            self.dead = dead;
            branch(self, index);
            if !self.dead {
                ends.push(self.current());
            }
        }
        self.run();
        let join = self.current();
        self.dead = ends.is_empty();
        for end in ends {
            self.edge(end, join);
        }
    }

    /// Another way around a part that only some paths run.
    fn maybe(&mut self, part: impl FnOnce(&mut Self)) {
        let mut part = Some(part);
        self.branches(2, |this, index| {
            if index == 0 {
                (part.take().expect("one branch"))(this);
            }
        });
    }

    fn jump(&mut self, label: Option<LabelId>, again: bool) {
        if self.dead {
            return;
        }
        let current = self.current();
        let frame = self.frames.iter_mut().rev().find(|frame| match label {
            Some(label) => frame.label == Some(label),
            None => frame.next.is_some(),
        });
        if let Some(frame) = frame {
            if again {
                let next = frame.next.expect("a loop");
                self.edge(current, next);
            } else {
                frame.exits.push(current);
            }
        }
        self.dead = true;
    }

    /// Ends a loop or a labeled block: the code after it follows every exit.
    fn leave(&mut self, completes: bool) {
        let frame = self.frames.pop().expect("a frame");
        let last = self.run();
        let after = self.current();
        if completes {
            self.edge(last, after);
        }
        self.dead = !completes && frame.exits.is_empty();
        for exit in frame.exits {
            self.edge(exit, after);
        }
    }

    /// A loop: `head` runs before each round, and the loop may end there.
    fn looped(
        &mut self,
        label: Option<LabelId>,
        head: impl FnOnce(&mut Self),
        body: impl FnOnce(&mut Self),
    ) {
        self.loops += 1;
        let start = self.graph.nodes.len();
        let entry = self.follow();
        self.frames.push(Frame {
            label,
            next: Some(entry),
            exits: Vec::new(),
        });
        head(self);
        let test = self.current();
        let reached = !self.dead;
        self.follow();
        body(self);
        if !self.dead {
            let last = self.current();
            self.edge(last, entry);
        }
        self.loops -= 1;
        self.graph.spans.push(start..self.graph.nodes.len());
        if reached {
            self.frames.last_mut().expect("the loop").exits.push(test);
        }
        self.leave(false);
    }

    fn stmt(&mut self, statement: &'a Stmt) {
        self.pos = crate::legalize::span(statement.origin).start;
        match &statement.kind {
            StmtKind::Let { local, init } => {
                let Some(init) = init else {
                    self.node(Node {
                        declares: vec![*local],
                        ..Node::default()
                    });
                    return;
                };
                if let ExprKind::FnRef(..) = init.kind {
                    self.functions.insert(*local, init);
                }
                if self.lists(init) {
                    self.graph.listed.insert(*local);
                }
                let before = self.graph.choices.len();
                let held = self.keep(init);
                let node = self.uses(held.clone());
                let declared = self.node(Node {
                    declares: vec![*local],
                    ..Node::default()
                });
                if self.lists(init) && matches!(init.kind, ExprKind::Call(_)) {
                    (self.graph.listings).insert(*local, (init, node, declared));
                }
                self.named(statement, Some((*local, declared)), init, held, node);
                // The choice of the store is the one of the binding.
                if let [.., Choice::Store { value, node }] = self.graph.choices.as_slice()
                    && self.graph.choices.len() == before + 1
                    && std::ptr::eq(*value, stored(init))
                {
                    let (init, node) = (*value, *node);
                    self.graph.choices[before] = Choice::Binding {
                        local: *local,
                        init,
                        node,
                        declared,
                    };
                }
                self.default(init, before, DefaultRead::Local(*local, declared));
            }
            StmtKind::Assign {
                place, op, value, ..
            } => {
                self.indices(place);
                if let ExprKind::Use { place: from, .. } = &value.kind
                    && let (Root::Local(local), []) = (from.root, from.steps.as_slice())
                {
                    self.graph.stored_back.insert(local);
                }
                let before = self.graph.choices.len();
                let first = self.graph.nodes.len();
                let mut held = self.keep(value);
                let span = crate::legalize::span(statement.origin);
                let end = self.graph.nodes.len();
                if crate::legalize::in_variable(place)
                    && (self.graph).changes_variable(first..end, place.root)
                {
                    self.graph.place_changes.push(span);
                }
                if place.steps.is_empty()
                    && let [.., Choice::Store { value: stored, .. }] = self.graph.choices.as_slice()
                    && self.graph.choices.len() == before + 1
                    && std::ptr::eq(*stored, value)
                {
                    self.graph.assigned.insert(std::ptr::from_ref(value));
                }
                let node = self.uses(held.clone());
                self.named(statement, None, value, held.clone(), node);
                let target = Path::of(place);
                let node = if op.is_some() {
                    held.push(target.clone());
                    Node {
                        uses: held,
                        changes: vec![target],
                        ..Node::default()
                    }
                } else {
                    Node {
                        uses: held,
                        assigns: vec![target],
                        ..Node::default()
                    }
                };
                let node = self.node(node);
                if !place.steps.is_empty() {
                    self.graph.stores.push(PartStore {
                        span,
                        place: Path::of(place),
                        entry: (place.steps.iter()).any(|step| matches!(step, Step::Entry { .. })),
                        compound: op.is_some(),
                        value: first..node + 1,
                    });
                }
                let keys = self.keys(place);
                (self.graph.until).extend(keys.into_iter().map(|local| (local, node)));
            }
            StmtKind::Expr(value) | StmtKind::Drop(value) => {
                let held = self.value(value);
                self.uses(held);
            }
            StmtKind::Scope(body) => self.block(body),
            StmtKind::Labeled { label, body } => {
                self.frames.push(Frame {
                    label: Some(*label),
                    next: None,
                    exits: Vec::new(),
                });
                self.block(body);
                let completes = !self.dead;
                self.leave(completes);
            }
            StmtKind::If { cond, then, els } => {
                let held = self.value(cond);
                self.uses(held);
                self.branches(2, |this, index| {
                    this.block(if index == 0 { then } else { els });
                });
            }
            StmtKind::NativeIf { then, els, .. } => {
                self.branches(2, |this, index| {
                    this.block(if index == 0 { then } else { els });
                });
            }
            StmtKind::Match { subject, arms, .. } => {
                let heads = arms.iter().map(|arm| (&arm.pattern, arm.guard.as_ref()));
                self.matched(subject, heads, |this, index| this.block(&arms[index].body));
            }
            StmtKind::While { label, cond, body } => {
                let always = matches!(cond.kind, ExprKind::Lit(Lit::Bool(true)));
                self.while_loop(*label, cond, body, always);
            }
            StmtKind::ForRange {
                label,
                counter,
                range,
                body,
            } => {
                let mut held = self.value(&range.from);
                held.extend(self.value(&range.to));
                self.uses(held);
                self.looped(
                    *label,
                    |_| {},
                    |this| {
                        this.node(Node {
                            declares: vec![*counter],
                            ..Node::default()
                        });
                        this.block(body);
                    },
                );
            }
            StmtKind::ForEach {
                label,
                binding: LoopBinding::One(local),
                over,
                kind,
                body,
                ..
            } => {
                if self.lists(over) {
                    self.graph.listed.insert(*local);
                }
                self.graph.elements.insert(*local);
                let held = self.value(over);
                let node = Node {
                    uses: held.clone(),
                    changes: match kind {
                        LoopKind::Mut(_) => held.clone(),
                        _ => Vec::new(),
                    },
                    ..Node::default()
                };
                self.node(node.clone());
                if let [place] = held.as_slice() {
                    let each = matches!(
                        self.locals[*local].name,
                        Name::Temp {
                            prefix: TempPrefix::E,
                            ..
                        }
                    );
                    let element = place
                        .clone()
                        .with([if each { Seg::Each } else { Seg::Index }]);
                    self.graph.views.insert(*local, element);
                    if let (Root::Local(root), true, LoopKind::Consume) =
                        (place.root, place.is_root(), kind)
                    {
                        let over = Over {
                            stmt: statement,
                            variable: *local,
                        };
                        self.graph.loops.insert(root, over);
                    }
                }
                let start = self.graph.nodes.len();
                let held = match &over.kind {
                    ExprKind::Use { place, .. } => match place.root {
                        Root::Local(held) => self
                            .graph
                            .listings
                            .get(&held)
                            .map(|listing| (held, *listing)),
                        Root::State(_) => None,
                    },
                    _ => None,
                };
                let listing = match held {
                    Some((_, (call, node, _))) => Some((call, node)),
                    None => (self.lists(over) && matches!(over.kind, ExprKind::Call(_)))
                        .then_some((over, start)),
                };
                let map = listing.and_then(|(call, _)| listed_place(call));
                let choice = self.graph.choices.len();
                if let Some(map) = map {
                    self.graph.choices.push(Choice::Walked {
                        statement,
                        map,
                        held: held.map(|(held, (_, _, declared))| (held, declared)),
                        variable: *local,
                        nodes: start..start,
                    });
                }
                let mut round = start;
                self.looped(
                    *label,
                    // Each round reads the collection.
                    |this| {
                        this.node(node);
                    },
                    |this| {
                        round = this.node(Node {
                            declares: vec![*local],
                            ..Node::default()
                        });
                        this.block(body);
                    },
                );
                let all = start..self.graph.nodes.len();
                if let Some(map) = map {
                    let names = held.map(|(held, _)| held).into_iter().chain([*local]);
                    (self.graph.walked).extend(names.map(|name| (name, Path::of(map))));
                    if let Choice::Walked { nodes, .. } = &mut self.graph.choices[choice] {
                        nodes.clone_from(&all);
                    }
                }
                if let Some((call, node)) = listing {
                    let walk = match held {
                        Some((held, (_, _, declared))) => Walk::Local(held, declared),
                        None => Walk::Nodes(all),
                    };
                    self.graph.choices.push(Choice::Listed {
                        call,
                        node,
                        variable: (*local, round),
                        walk,
                    });
                }
            }
            StmtKind::Return(value) => {
                if let Some(value) = value {
                    let held = self.keep(value);
                    let node = self.uses(held.clone());
                    self.named(statement, None, value, held, node);
                }
                self.dead = true;
            }
            StmtKind::Break(label) => self.jump(*label, false),
            StmtKind::Continue(label) => self.jump(*label, true),
            StmtKind::Unreachable => self.dead = true,
        }
    }

    /// Whether the value is a listing that lowering makes, or the local that holds one. The variable of a loop over
    /// a listing names an entry, and a local with a copy of the entry owns its value.
    fn lists(&self, value: &Expr) -> bool {
        match &value.kind {
            ExprKind::Call(call) => {
                matches!(call.callee, Callee::Intrinsic(key) if made_listing(key, value.origin))
            }
            ExprKind::Use { place, .. } => {
                matches!(place.root, Root::Local(local) if place.steps.is_empty()
                    && self.graph.listed.contains(&local)
                    && self.locals[local].kind != LocalKind::LoopVar)
            }
            _ => false,
        }
    }

    /// The choice of the operand of an `x ?? d` whose value `read` only looks at. The choices from `before` on are
    /// those of the value and of what follows it.
    fn default(&mut self, value: &'a Expr, before: usize, read: DefaultRead) {
        if let ExprKind::Coalesce(left, right) = &value.kind
            && (matches!(right.kind, ExprKind::Lit(_) | ExprKind::Exit(_))
                || matches!(&right.kind, ExprKind::Array(parts) if parts.is_empty()))
            && let Some(choice) = (self.graph.choices[before..].iter_mut())
                .find(|choice| matches!(choice, Choice::Store { value, .. } if std::ptr::eq(*value, stored(left))))
            && let Choice::Store { value, node } = *choice
        {
            *choice = Choice::Default { value, node, read };
        }
    }

    /// A value that a statement keeps and that names the places `held`.
    fn named(
        &mut self,
        statement: &'a Stmt,
        local: Option<(LocalId, NodeId)>,
        value: &'a Expr,
        places: Held,
        node: NodeId,
    ) {
        if !places.is_empty() && !matches!(value.kind, ExprKind::Use { .. }) {
            self.graph.choices.push(Choice::Named {
                statement,
                local,
                value,
                places,
                node,
            });
        }
    }

    fn while_loop(
        &mut self,
        label: Option<LabelId>,
        cond: &'a Expr,
        body: &'a Block,
        always: bool,
    ) {
        self.loops += 1;
        let start = self.graph.nodes.len();
        let entry = self.follow();
        self.frames.push(Frame {
            label,
            next: Some(entry),
            exits: Vec::new(),
        });
        let held = self.value(cond);
        self.uses(held);
        if !always && !self.dead {
            let test = self.current();
            self.frames.last_mut().expect("the loop").exits.push(test);
        }
        self.follow();
        self.block(body);
        if !self.dead {
            let last = self.current();
            self.edge(last, entry);
        }
        self.loops -= 1;
        self.graph.spans.push(start..self.graph.nodes.len());
        self.leave(false);
    }

    /// A match: each arm comes after the subject, and after each guard before it.
    fn matched(
        &mut self,
        subject: &'a Expr,
        arms: impl Iterator<Item = (&'a Pattern, Option<&'a Expr>)>,
        mut body: impl FnMut(&mut Self, usize),
    ) {
        let held = self.value(subject);
        self.uses(held.clone());
        // The choice of the match comes before those of its arms.
        let at = self.graph.choices.len();
        self.graph.choices.push(Choice::Match {
            subject,
            arms: Vec::new(),
        });
        let dead = self.dead;
        let mut from = vec![self.current()];
        let mut ends = Vec::new();
        for (index, (pattern, guard)) in arms.enumerate() {
            self.run();
            let entry = self.current();
            self.dead = dead;
            if !dead {
                for from in &from {
                    self.edge(*from, entry);
                }
            }
            let mut names = Vec::new();
            bindings(pattern, &mut Vec::new(), &mut names);
            let node = self.node(Node {
                uses: held.clone(),
                declares: names.iter().map(|(local, _)| *local).collect(),
                ..Node::default()
            });
            if let [place] = held.as_slice() {
                for (local, segs) in names {
                    self.graph.views.insert(local, place.clone().with(segs));
                }
            }
            if let Some(guard) = guard {
                let held = self.value(guard);
                self.uses(held);
                if !self.dead {
                    from.push(self.current());
                }
                self.follow();
            }
            let Choice::Match { arms, .. } = &mut self.graph.choices[at] else {
                unreachable!("the choice of the match")
            };
            arms.push((pattern, node));
            body(self, index);
            if !self.dead {
                ends.push(self.current());
            }
        }
        self.run();
        let join = self.current();
        self.dead = ends.is_empty();
        for end in ends {
            self.edge(end, join);
        }
    }

    fn indices(&mut self, place: &'a Place) {
        for index in place.indices() {
            let held = self.value(index);
            self.uses(held);
        }
    }

    /// The locals that are the keys of map entries on the way to a place: Rust reads them while it borrows the map.
    fn keys(&self, place: &Place) -> Vec<LocalId> {
        (place.indices())
            .filter(|index| self.ir.classes[index.ty] != TypeClass::Plain)
            .filter_map(Expr::whole_local)
            .collect()
    }

    /// The effects of the function value in `value` when a call runs it.
    fn passed(&self, value: &Expr, effects: &mut Effects) {
        let captures = (self.table).passed(self.ir, value, &self.functions, effects);
        self.cells(captures, effects);
    }
    /// A function may change each cell that it gets.
    fn cells<'e>(&self, values: impl IntoIterator<Item = &'e Expr>, effects: &mut Effects) {
        for value in values {
            if let ExprKind::Use { place, .. } = &value.kind
                && let Root::Local(local) = place.root
                && matches!(self.ir.types[value.ty], Type::Cell(_))
            {
                effects.cells.insert(local);
            }
        }
    }

    fn value(&mut self, value: &'a Expr) -> Held {
        self.pos = crate::legalize::span(value.origin).start;
        match &value.kind {
            ExprKind::Lit(_) => Vec::new(),
            ExprKind::Use { place, how } => {
                self.indices(place);
                let path = Path::of(place);
                let mut effects = Effects::default();
                match place.root {
                    Root::State(state) => effects.join(self.table.read(state)),
                    Root::Local(local) => self.graph.reads[local.index()] += 1,
                }
                let acts = path.may_trap();
                let node = self.node(Node {
                    uses: vec![path.clone()],
                    effects,
                    acts,
                    ..Node::default()
                });
                if matches!(place.root, Root::State(state) if self.table.lazy(state)) {
                    self.graph.ending.push(node);
                }
                let kept = self.kept == Some(std::ptr::from_ref(value))
                    && self.ir.classes[value.ty] != TypeClass::Plain
                    && !matches!(self.ir.types[value.ty], Type::Cell(_));
                match how {
                    Use::Read if kept => {
                        self.graph.choices.push(Choice::Store { value, node });
                        Vec::new()
                    }
                    Use::Read | Use::Store(StoreMark::Alias | StoreMark::Plain) => vec![path],
                    Use::Store(StoreMark::Copy(_) | StoreMark::Share) => {
                        self.graph.choices.push(Choice::Store { value, node });
                        Vec::new()
                    }
                    Use::Store(StoreMark::Move) => {
                        if let Root::Local(local) = place.root {
                            self.graph.taken[local.index()] = true;
                        }
                        Vec::new()
                    }
                }
            }
            ExprKind::Call(call) => {
                // A store of a value of a type parameter: the copy function of `T` copies it (section 3.3).
                if let Callee::Hidden {
                    kind: DerivedKind::Copy,
                    ..
                } = call.callee
                    && let [Arg::Value(inner)] = call.args.as_slice()
                    && let ExprKind::Use { how: Use::Read, .. } = inner.kind
                {
                    self.value(inner);
                    let node = self.graph.nodes.len() - 1;
                    self.graph
                        .choices
                        .push(Choice::Store { value: inner, node });
                    return Vec::new();
                }
                let mut held = self.call(call);
                self.prelude(value, call);
                // The result names a part of the receiver.
                if !matches!(call.callee, Callee::Intrinsic(key) if info(key).view_result) {
                    return Vec::new();
                }
                held.truncate(1);
                held.into_iter()
                    .map(|path| path.with([Seg::Index]))
                    .collect()
            }
            ExprKind::FnRef(_, captures) => {
                for capture in captures {
                    let ExprKind::Use { place, .. } = &capture.kind else {
                        self.take(capture);
                        continue;
                    };
                    let Root::Local(local) = place.root else {
                        self.take(capture);
                        continue;
                    };
                    self.graph.captured[local.index()] = true;
                    if self.locals[local].kind == LocalKind::Temp {
                        self.take(capture);
                    } else {
                        // TypeScript code keeps the variable itself.
                        self.graph.taken[local.index()] = true;
                        let held = self.value(capture);
                        self.uses(held);
                    }
                }
                Vec::new()
            }
            ExprKind::And(lhs, rhs) | ExprKind::Or(lhs, rhs) => {
                let held = self.value(lhs);
                self.uses(held);
                self.maybe(|this| {
                    let held = this.value(rhs);
                    this.uses(held);
                });
                Vec::new()
            }
            ExprKind::Coalesce(lhs, rhs) => {
                let mut held = self.value(lhs);
                self.uses(held.clone());
                self.maybe(|this| {
                    let more = this.value(rhs);
                    held.extend(more);
                });
                held
            }
            ExprKind::Cond { cond, then, els } => {
                let test = self.value(cond);
                self.uses(test);
                let mut held = Vec::new();
                self.branches(2, |this, index| {
                    held.extend(this.value(if index == 0 { then } else { els }));
                });
                held
            }
            ExprKind::Match { subject, arms, .. } => {
                let heads = arms.iter().map(|arm| (&arm.pattern, arm.guard.as_ref()));
                let mut results = Vec::new();
                self.matched(subject, heads, |this, index| match &arms[index].value {
                    ArmValue::Expr(value) => results.extend(this.value(value)),
                    ArmValue::Leave(body) => this.block(body),
                });
                results
            }
            ExprKind::Unwrap { operand, .. } => {
                let held = self.value(operand);
                self.node(Node {
                    uses: held.clone(),
                    acts: true,
                    ..Node::default()
                });
                held.into_iter()
                    .map(|path| path.with([Seg::Unwrap(false)]))
                    .collect()
            }
            ExprKind::Exit(exit) => {
                match exit {
                    Exit::Return(value) => {
                        let held = value.as_ref().map(|value| self.value(value));
                        self.uses(held.unwrap_or_default());
                        self.dead = true;
                    }
                    Exit::Break(label) => self.jump(*label, false),
                    Exit::Continue(label) => self.jump(*label, true),
                }
                Vec::new()
            }
            ExprKind::Try(operand) => {
                let held = self.value(operand);
                self.uses(held);
                Vec::new()
            }
            ExprKind::Await(operand) | ExprKind::ToCanoa(operand) => {
                // The arguments of an `async` function live to the end of the `await`.
                let held = match &operand.kind {
                    ExprKind::Call(call) => {
                        let held = self.call(call);
                        self.prelude(operand, call);
                        held
                    }
                    _ => self.value(operand),
                };
                let node = self.node(Node {
                    uses: held,
                    effects: Effects::wild(),
                    ..Node::default()
                });
                self.graph.ran.insert(node, Ran::Await);
                Vec::new()
            }
            ExprKind::Spawn(operand) => {
                // The task takes its function value and every argument, and runs later.
                if let ExprKind::Call(call) = &operand.kind {
                    if let Callee::Local(local) = call.callee {
                        self.graph.taken[local.index()] = true;
                        self.uses(vec![Path::local(local)]);
                    }
                    for arg in call.args.iter().filter_map(Arg::as_value) {
                        self.take(arg);
                    }
                } else {
                    self.take(operand);
                }
                Vec::new()
            }
            ExprKind::Foreign(op) => {
                let mut held = Vec::new();
                for operand in op.operands() {
                    held.extend(self.value(operand));
                }
                self.node(Node {
                    uses: held,
                    effects: Effects::wild(),
                    ..Node::default()
                });
                Vec::new()
            }
            ExprKind::Record { .. } | ExprKind::Tuple(_) | ExprKind::Variant { .. } => {
                for child in crate::never::children(value, true) {
                    let held = self.keep(child);
                    self.uses(held);
                }
                Vec::new()
            }
            ExprKind::Array(parts) => {
                for part in parts {
                    let held = match part {
                        ArrayPart::Elem(value) => self.keep(value),
                        ArrayPart::Spread(value) => self.value(value),
                    };
                    self.uses(held);
                }
                Vec::new()
            }
            ExprKind::Is { .. }
            | ExprKind::Unary { .. }
            | ExprKind::Binary { .. }
            | ExprKind::Template(_) => {
                let mut held = Vec::new();
                for child in crate::never::children(value, true) {
                    held.extend(self.value(child));
                }
                self.node(Node {
                    uses: held,
                    acts: matches!(value.kind, ExprKind::Unary { .. } | ExprKind::Binary { .. }),
                    ..Node::default()
                });
                Vec::new()
            }
        }
    }

    /// The choice of a prelude call that stores parts of its receiver or the result of a task. The call is
    /// the last node.
    fn prelude(&mut self, value: &'a Expr, call: &'a Call) {
        let node = self.graph.nodes.len() - 1;
        let Callee::Intrinsic(key) = call.callee else {
            return;
        };
        match (key, call.args.first()) {
            (Intrinsic::TaskWait | Intrinsic::TaskAll, _) => {
                self.graph
                    .choices
                    .push(Choice::Waited { call: value, node });
            }
            (_, _) if made_listing(key, value.origin) => {}
            (_, Some(Arg::Value(receiver)))
                if info(key).consuming && matches!(receiver.kind, ExprKind::Use { .. }) =>
            {
                self.graph.choices.push(Choice::Consume {
                    call: value,
                    receiver,
                    node,
                });
            }
            _ => {}
        }
    }

    /// A value that the operation keeps.
    fn take(&mut self, value: &'a Expr) {
        if let ExprKind::Use { place, .. } = &value.kind
            && let Root::Local(local) = place.root
        {
            self.graph.taken[local.index()] = true;
        }
        let held = self.keep(value);
        self.uses(held);
    }

    /// The value of an expression that gets an owner of its own here.
    fn keep(&mut self, value: &'a Expr) -> Held {
        self.kept = Some(value);
        self.value(value)
    }

    /// The places that the call reads to its end.
    fn call(&mut self, call: &'a Call) -> Held {
        let mut held = Vec::new();
        let mut changes = Vec::new();
        let mut lent = Vec::new();
        let mut effects = Effects::default();
        let mut read = Vec::new();
        let mut until = Vec::new();
        let (receiver, params) = match call.callee {
            Callee::Intrinsic(key) => (info(key).receiver, info(key).params),
            _ => (false, &[][..]),
        };
        // A call that takes parts of its receiver over, or gives a view of it, keeps a value of its own.
        let reads = match call.callee {
            Callee::Intrinsic(key) => !info(key).consuming && !info(key).view_result,
            Callee::Fn(_) => true,
            _ => false,
        };
        for (index, arg) in call.args.iter().enumerate() {
            let param = match (receiver, index) {
                (true, 0) => None,
                // The last parameter may take a list.
                (true, index) => params.get(index - 1).or(params.last()),
                (false, index) => params.get(index).or(params.last()),
            };
            match arg {
                Arg::Value(value) if param.is_some_and(|param| param.stored) => {
                    self.take(value);
                    self.passed(value, &mut effects);
                }
                Arg::Value(value) => {
                    // Rust borrows the place of an `&` argument before it reads a later argument (row 23).
                    if !changes.is_empty() {
                        until.extend(stored(value).whole_local());
                    }
                    if reads {
                        read.push((value, self.graph.choices.len()));
                    }
                    held.extend(self.value(value));
                    self.passed(value, &mut effects);
                }
                Arg::Mut(place, _) => {
                    self.indices(place);
                    until.extend(self.keys(place));
                    changes.push(Path::of(place));
                    match place.root {
                        Root::Local(local) => lent.push(local),
                        // The access starts after every argument, and with it the initializer (VAL12, point 4).
                        Root::State(state) => effects.join(self.table.read(state)),
                    }
                }
            }
        }
        let ran = match call.callee {
            Callee::Fn(item) => Ran::Fn(item),
            Callee::Local(local) => Ran::Value(local),
            _ => Ran::Other,
        };
        match call.callee {
            Callee::Local(local) => {
                held.push(Path::local(local));
                self.graph.called[local.index()] = true;
                match self.functions.get(&local).map(|value| &value.kind) {
                    Some(ExprKind::FnRef(item, captures)) => {
                        effects.join(self.table.call(*item));
                        self.cells(captures, &mut effects);
                    }
                    _ => effects.wild = true,
                }
            }
            Callee::Fn(item) => {
                effects.join(self.table.call(item));
                self.cells(call.args.iter().filter_map(Arg::as_value), &mut effects);
            }
            Callee::Intrinsic(key) => {
                effects.wild |= matches!(
                    key,
                    Intrinsic::TaskWait | Intrinsic::TaskAll | Intrinsic::HttpServe
                );
            }
            Callee::Hidden { .. } => {}
        }
        let node = self.node(Node {
            uses: held.clone(),
            changes,
            effects,
            acts: !matches!(call.callee, Callee::Intrinsic(key) if info(key).effect == Effect::Pure),
            ..Node::default()
        });
        self.graph.ran.insert(node, ran);
        if (self.ir).ends_proofs(call, |item| self.table.derived(item)) {
            self.graph.ending.push(node);
        }
        self.graph
            .until
            .extend(until.into_iter().map(|local| (local, node)));
        for (value, before) in read {
            self.default(value, before, DefaultRead::Call(node));
        }
        for local in lent {
            self.graph.lent.insert(local, node);
        }
        held
    }
}

/// The map or the set that a listing reads, where it is a place.
fn listed_place(call: &Expr) -> Option<&Place> {
    if let ExprKind::Call(listing) = &call.kind
        && let Some(Arg::Value(map)) = listing.args.first()
        && let ExprKind::Use { place, .. } = &map.kind
    {
        return Some(place);
    }
    None
}

/// The place read under a store: a store of a value of a type parameter goes through the copy function of `T`.
pub(super) fn stored(value: &Expr) -> &Expr {
    if let ExprKind::Call(call) = &value.kind
        && let Callee::Hidden {
            kind: DerivedKind::Copy,
            ..
        } = call.callee
        && let [Arg::Value(inner)] = call.args.as_slice()
    {
        return inner;
    }
    value
}

/// The names that a pattern binds, each with its path in the matched value.
pub(super) fn bindings(pattern: &Pattern, path: &mut Vec<Seg>, out: &mut Vec<(LocalId, Vec<Seg>)>) {
    let mut inside = |step: Seg, part: &Pattern| {
        path.push(step);
        bindings(part, path, out);
        path.pop();
    };
    match pattern {
        Pattern::Bind { local, .. } => {
            // One name in two alternatives has one of the parts of what the two paths share.
            match out.iter_mut().find(|(found, _)| found == local) {
                Some((_, found)) => {
                    let common = found.iter().zip(&*path).take_while(|(a, b)| a == b).count();
                    if common < found.len().max(path.len()) {
                        found.truncate(common);
                        found.push(Seg::Either);
                    }
                }
                None => out.push((*local, path.clone())),
            }
        }
        Pattern::Variant {
            variant,
            payload: Some(parts),
        } => (0..)
            .zip(parts)
            .for_each(|(field, part)| inside(Seg::Payload(*variant, field), part)),
        Pattern::Tuple(parts) => (0..)
            .zip(parts)
            .for_each(|(index, part)| inside(Seg::Elem(index), part)),
        Pattern::Record(fields) => fields
            .iter()
            .for_each(|(field, part)| inside(Seg::Field(*field), part)),
        Pattern::Or(parts) => parts.iter().for_each(|part| bindings(part, path, out)),
        Pattern::Wild
        | Pattern::Lit(_)
        | Pattern::Null
        | Pattern::Variant { payload: None, .. } => {}
    }
}
