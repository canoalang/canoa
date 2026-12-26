//! Sparse path versions for NARROW. Branches journal changed paths; loops get
//! phis only for paths written in the loop. No edge stores a whole environment.
use super::changes::Access;
use super::*;
use canoa_base::{FxHashSet, Short};

type PathId = usize;
type Version = usize;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Root {
    Local(LocalId),
    Global(DefId),
}
#[derive(Clone, PartialEq, Eq, Debug)]
struct Cases {
    /// A path with at most 63 variants needs no memory of its own.
    first: u64,
    rest: Box<[u64]>,
}
impl Cases {
    fn all(count: usize) -> Self {
        let word = |index: usize| match count - index * 64 {
            0..64 => (1 << (count % 64)) - 1,
            _ => u64::MAX,
        };
        Self {
            first: word(0),
            rest: (1..count.div_ceil(64)).map(word).collect(),
        }
    }
    fn empty(&self) -> Self {
        Self {
            first: 0,
            rest: vec![0; self.rest.len()].into(),
        }
    }
    fn only(&self, bit: usize) -> Self {
        let mut result = self.empty();
        *result.word(bit / 64) |= 1 << (bit % 64);
        result
    }
    fn without(&self, bit: usize) -> Self {
        let mut result = self.clone();
        *result.word(bit / 64) &= !(1 << (bit % 64));
        result
    }
    fn word(&mut self, index: usize) -> &mut u64 {
        match index {
            0 => &mut self.first,
            _ => &mut self.rest[index - 1],
        }
    }
    fn words(&self) -> impl Iterator<Item = u64> {
        std::iter::once(self.first).chain(self.rest.iter().copied())
    }
    fn has(&self, bit: usize) -> bool {
        (self.words().nth(bit / 64)).is_some_and(|word| word & (1 << (bit % 64)) != 0)
    }
    fn has_null(&self) -> bool {
        self.first & 1 != 0
    }
    fn intersect(&self, mask: &Self) -> Self {
        self.zip(mask, |a, b| a & b)
    }
    fn minus(&self, mask: &Self) -> Self {
        self.zip(mask, |a, b| a & !b)
    }
    fn zip(&self, other: &Self, word: impl Fn(u64, u64) -> u64) -> Self {
        Self {
            first: word(self.first, other.first),
            rest: (self.rest.iter().zip(&other.rest))
                .map(|(a, b)| word(*a, *b))
                .collect(),
        }
    }
    fn grow(&mut self, other: &Self) -> bool {
        let mut changed = self.first | other.first != self.first;
        self.first |= other.first;
        for (a, b) in self.rest.iter_mut().zip(&other.rest) {
            changed |= *a | *b != *a;
            *a |= *b;
        }
        changed
    }
}
struct Path {
    root: Root,
    parent: Option<PathId>,
    field: Option<Symbol>,
    descendants: Vec<PathId>,
    tracked: bool,
    shared: bool,
    variants: Vec<Box<str>>,
    all: Cases,
    initial: Version,
}
enum Rule {
    All,
    Join(Vec<Version>),
    LoopPhi(Vec<Version>),
    Restrict(Version, Cases),
    /// The value, and the version before the write.
    Write(ExprId, Version),
    /// As `All`, where the facts of a version end.
    Ended(Version, Cause),
    /// The version, up to a call whose method only typing can find.
    Open(Version, Open),
}
/// A call of a method on a narrowed value: before typing it has no declaration. Until it has one, the facts hold.
#[derive(Clone, Copy)]
enum Open {
    /// A `&self` method ends the facts of its receiver; `whole` for the receiver itself, which stays a value.
    Receiver { callee: ExprId, whole: bool },
    /// `m.get(k)!` as a step of a place is a lookup and no call node (section 8.2). `outer` is the callee
    /// whose `&self` receiver the place is.
    Entry {
        callee: ExprId,
        outer: Option<ExprId>,
    },
}
impl Rule {
    fn is_all(&self) -> bool {
        matches!(self, Rule::All | Rule::Ended(..))
    }
}
#[derive(Clone, Copy)]
enum Cause {
    Write(Span),
    Call(ExprId),
    /// The callee of a call that takes the place itself: with `&`, or as the receiver of a `&self` method.
    Taken(ExprId),
}
struct Value {
    path: PathId,
    rule: Rule,
    cases: Cases,
    users: Few<Version>,
    reads: Few<ExprId>,
    test: Option<Span>,
}
/// The one source graph, created after lexical resolution and before expression typing.
pub(super) struct Control {
    graph: Cfg,
    edges: Vec<(BlockId, BlockId)>,
    shape: ControlShape,
}
struct ControlShape {
    reads: Vec<Option<BlockId>>,
    writes: Vec<Option<BlockId>>,
    completes: bool,
}
/// A member of a place, and the facts of the value before it where the access of the place starts.
struct PayloadAccess {
    place: ExprId,
    member: ExprId,
    version: Version,
    receiver: ExprId,
    /// The callee, when the place is the receiver of a method.
    receiver_of: Option<ExprId>,
}
/// Type checking and flow propagation have separate sparse work lists. Each
/// queues only the actual users of an input that changed.
pub(super) struct Flow {
    paths: Vec<Path>,
    shared_locals: FxHashSet<LocalId>,
    values: Vec<Value>,
    reads: Vec<Option<Version>>,
    store_reads: Vec<Option<Version>>,
    payload_accesses: Vec<PayloadAccess>,
    type_users: Vec<Few<Version>>,
    pending: std::collections::VecDeque<Version>,
    queued: Vec<bool>,
    writes_started: bool,
    storage: Vec<bool>,
    suppressed: Vec<bool>,
    unreachable: Vec<Option<Span>>,
    pub(super) completes: bool,
    pub(super) graph: Cfg,
    edges: Vec<(BlockId, BlockId)>,
    read_blocks: Vec<Option<BlockId>>,
    write_blocks: Vec<Option<BlockId>>,
    pub(super) accesses: Vec<(BlockId, Access)>,
    /// The values of all paths at the place that the editor asks for.
    at_place: Vec<Version>,
}
impl Flow {
    pub(super) fn possible_cases(&self, expression: ExprId) -> Option<Vec<bool>> {
        if self.suppressed[expression.index()] {
            return None;
        }
        let value = &self.values[self.reads[expression.index()]?];
        if value.cases.words().all(|word| word == 0) {
            return None;
        }
        let count = self.paths[value.path].variants.len().max(1) + 1;
        Some((0..count).map(|bit| value.cases.has(bit)).collect())
    }
    pub(super) fn possible_variants(&self, expression: ExprId) -> Option<Vec<&str>> {
        let cases = self.possible_cases(expression)?;
        let value = &self.values[self.reads[expression.index()]?];
        Some(
            self.paths[value.path]
                .variants
                .iter()
                .enumerate()
                .filter_map(|(index, name)| cases[index + 1].then_some(name.as_ref()))
                .collect(),
        )
    }
    fn enqueue(&mut self, version: Version) {
        if !self.queued[version] {
            self.queued[version] = true;
            self.pending.push_back(version);
        }
    }
    fn value(&mut self, path: PathId, rule: Rule) -> Version {
        let id = self.values.len();
        let cases = if rule.is_all() {
            self.paths[path].all.clone()
        } else {
            self.paths[path].all.empty()
        };
        match &rule {
            Rule::Join(inputs) | Rule::LoopPhi(inputs) => {
                for &input in inputs {
                    self.values[input].users.push(id);
                }
            }
            Rule::Restrict(input, _) => self.values[*input].users.push(id),
            Rule::Write(expr, _) => self.type_users[expr.index()].push(id),
            &Rule::Open(input, open) => {
                self.values[input].users.push(id);
                let (callee, outer) = match open {
                    Open::Receiver { callee, .. } => (callee, None),
                    Open::Entry { callee, outer } => (callee, outer),
                };
                for callee in std::iter::once(callee).chain(outer) {
                    self.type_users[callee.index()].push(id);
                }
            }
            Rule::All | Rule::Ended(..) => {}
        }
        self.values.push(Value {
            path,
            rule,
            cases,
            users: Few::default(),
            reads: Few::default(),
            test: None,
        });
        self.queued.push(false);
        self.enqueue(id);
        id
    }
    fn join(&mut self, path: PathId, mut inputs: Vec<Version>) -> Version {
        let all = self.paths[path].initial;
        if inputs.contains(&all) {
            return all;
        }
        let mut seen = FxHashSet::default();
        inputs.retain(|input| seen.insert(*input));
        if inputs.len() == 1 {
            return inputs[0];
        }
        self.value(path, Rule::Join(inputs))
    }
    fn add_input(&mut self, phi: Version, input: Version) {
        let Rule::LoopPhi(inputs) = &mut self.values[phi].rule else {
            unreachable!("loop phi")
        };
        if input != phi && !inputs.contains(&input) {
            inputs.push(input);
            self.values[input].users.push(phi);
            self.enqueue(phi);
        }
    }
    fn start_writes(&mut self) {
        self.writes_started = true;
        for version in 0..self.values.len() {
            if matches!(self.values[version].rule, Rule::Write(..)) {
                self.enqueue(version);
            }
        }
    }
    fn type_changed(&mut self, expression: ExprId) {
        for i in 0..self.type_users[expression.index()].len() {
            self.enqueue(self.type_users[expression.index()][i]);
        }
    }
    fn propagate(
        &mut self,
        typed: &BodyTypes,
        types: &IdVec<TypeId, TypeData>,
        sigs: &Signatures,
    ) -> Vec<ExprId> {
        let mut reads = Vec::new();
        while let Some(id) = self.pending.pop_front() {
            self.queued[id] = false;
            let value = &self.values[id];
            let all = &self.paths[value.path].all;
            let next = match &value.rule {
                Rule::All | Rule::Ended(..) => all.clone(),
                Rule::Join(inputs) | Rule::LoopPhi(inputs) => {
                    let mut result = all.empty();
                    for &input in inputs {
                        result.grow(&self.values[input].cases);
                    }
                    result
                }
                Rule::Restrict(input, mask) => self.values[*input].cases.intersect(mask),
                &Rule::Open(input, open) => {
                    let before = &self.values[input].cases;
                    let method = |callee: ExprId| match typed.res[callee] {
                        Some(Res::Def(def)) => Some(&sigs.defs[&def].kind),
                        _ => None,
                    };
                    match open {
                        Open::Receiver { callee, whole } => {
                            match method(callee).is_some_and(replaces) {
                                true if whole && !before.has_null() => all.without(0),
                                true => all.clone(),
                                false => before.clone(),
                            }
                        }
                        Open::Entry { callee, outer } => {
                            let lookup = method(callee).is_none_or(|kind| {
                                matches!(kind, DefKind::Fn { intrinsic: Some(key), .. } if key.as_ref() == "map.get")
                            });
                            let place = outer.and_then(method).is_none_or(changes_receiver);
                            match lookup && place {
                                true => before.clone(),
                                false => all.clone(),
                            }
                        }
                    }
                }
                Rule::Write(..) if !self.writes_started => continue,
                // Section 8.3, rule 4: the type of the value says whether it can be `null`, and nothing else.
                Rule::Write(expr, _) => {
                    let mut result = all.clone();
                    if !matches!(
                        types[typed.uncoerced[*expr]],
                        TypeData::Optional(_) | TypeData::Error | TypeData::Foreign
                    ) {
                        result = result.without(0);
                    }
                    result
                }
            };
            if self.values[id].cases.grow(&next) {
                reads.extend_from_slice(&self.values[id].reads);
                for i in 0..self.values[id].users.len() {
                    self.enqueue(self.values[id].users[i]);
                }
            }
        }
        reads
    }
    fn ended_facts(
        &self,
        typed: &BodyTypes,
        types: &IdVec<TypeId, TypeData>,
        sigs: &Signatures,
    ) -> Vec<Option<(Span, Cause)>> {
        fn spread<T: Copy>(values: &mut [Option<T>], users: &[Vec<Version>]) {
            let mut pending: std::collections::VecDeque<_> = values
                .iter()
                .enumerate()
                .filter_map(|(id, value)| value.is_some().then_some(id))
                .collect();
            while let Some(id) = pending.pop_front() {
                for &user in &users[id] {
                    if values[user].is_none() {
                        values[user] = values[id];
                        pending.push_back(user);
                    }
                }
            }
        }
        let mut tests: Vec<_> = self.values.iter().map(|value| value.test).collect();
        let mut users = vec![Vec::new(); self.values.len()];
        for (id, value) in self.values.iter().enumerate() {
            if value.test.is_none() {
                match &value.rule {
                    Rule::Join(inputs) | Rule::LoopPhi(inputs) => {
                        for &input in inputs {
                            users[input].push(id);
                        }
                    }
                    Rule::Restrict(input, _) | Rule::Open(input, _) => users[*input].push(id),
                    _ => {}
                }
            }
        }
        spread(&mut tests, &users);
        // A call that takes the place itself, known from the start or only after typing.
        let taken = |rule: &Rule| match *rule {
            Rule::Ended(before, cause @ Cause::Taken(_)) => Some((before, cause)),
            Rule::Open(before, Open::Receiver { callee, .. }) => match typed.res[callee] {
                Some(Res::Def(def)) if replaces(&sigs.defs[&def].kind) => {
                    Some((before, Cause::Taken(callee)))
                }
                _ => None,
            },
            _ => None,
        };
        let mut calls = Vec::new();
        let mut ended = vec![None; self.values.len()];
        for list in &mut users {
            list.clear();
        }
        for (id, value) in self.values.iter().enumerate() {
            if value.test.is_some() {
                continue;
            }
            if let Some((before, cause)) = taken(&value.rule)
                && let Some(test) = tests[before]
            {
                calls.push((id, (test, cause)));
            }
            match &value.rule {
                Rule::Ended(_, Cause::Taken(_)) => {}
                &Rule::Ended(before, cause) => {
                    if let Some(test) = tests[before] {
                        ended[id] = Some((test, cause));
                    } else {
                        users[before].push(id);
                    }
                }
                Rule::Join(inputs) | Rule::LoopPhi(inputs) => {
                    for &input in inputs {
                        users[input].push(id);
                    }
                }
                Rule::Restrict(input, _) | Rule::Open(input, _) => users[*input].push(id),
                Rule::Write(expr, prior)
                    if matches!(
                        types[typed.uncoerced[*expr]],
                        TypeData::Optional(_) | TypeData::Error | TypeData::Foreign
                    ) =>
                {
                    users[*prior].push(id);
                }
                _ => {}
            }
        }
        spread(&mut ended, &users);
        for (id, cause) in calls {
            ended[id].get_or_insert(cause);
        }
        spread(&mut ended, &users);
        ended
    }
    #[cfg(test)]
    pub(super) fn version_counts(&self) -> (usize, usize) {
        (
            self.values.len(),
            self.values
                .iter()
                .filter(|value| matches!(value.rule, Rule::LoopPhi(_)))
                .count(),
        )
    }
    /// The first member of each place whose value can be another variant where the access starts.
    fn ended_accesses(&self, out: &BodyTypes, sigs: &Signatures) -> Vec<(ExprId, Version)> {
        let mut found: FxHashMap<ExprId, (ExprId, Version)> = FxHashMap::default();
        for access in &self.payload_accesses {
            let Some(Res::Payload(_, variant, _)) = out.res[access.member] else {
                continue;
            };
            if access.receiver_of.is_some_and(|callee| {
                !matches!(out.res[callee], Some(Res::Def(def)) if changes_receiver(&sigs.defs[&def].kind))
            }) {
                continue;
            }
            // `null` is no other variant: a test against another variant keeps it, and an optional has its own check.
            let only = |cases: &Cases| {
                let value = &self.values[access.version];
                (1..=self.paths[value.path].variants.len().max(1))
                    .all(|bit| !cases.has(bit) || bit == variant as usize + 1)
            };
            let receiver = match self.reads[access.receiver.index()] {
                Some(read) => only(&self.values[read].cases),
                None => false,
            };
            if receiver && !only(&self.values[access.version].cases) {
                found.insert(access.place, (access.member, access.version));
            }
        }
        let mut found: Vec<_> = found.into_values().collect();
        found.sort_unstable();
        found
    }
    fn non_null(&self, expression: ExprId) -> bool {
        !self.storage[expression.index()]
            && self.reads[expression.index()]
                .is_some_and(|value| !self.values[value].cases.has_null())
    }
}

/// A `&self` method.
fn changes_receiver(kind: &DefKind) -> bool {
    matches!(
        kind,
        DefKind::Fn {
            receiver: Some(crate::Written::Mut),
            ..
        }
    )
}
/// A `&self` method that can give its receiver a new value. A method of an array changes only what the array holds.
fn replaces(kind: &DefKind) -> bool {
    changes_receiver(kind)
        && !matches!(kind, DefKind::Fn { intrinsic: Some(key), .. } if key.starts_with("array."))
}

#[derive(Clone)]
struct Exit {
    live: bool,
    block: BlockId,
    changes: Vec<(PathId, Version)>,
}
struct Branches {
    yes: Exit,
    no: Exit,
}
#[derive(Default)]
struct LoopEffect {
    writes: FxHashSet<PathId>,
    calls: bool,
}
struct Loop {
    label: Option<Symbol>,
    checkpoint: usize,
    cutoff: u32,
    phis: Vec<(PathId, Version)>,
    breaks: Vec<Exit>,
    header: BlockId,
}
struct Builder<'a, 'b, 'c> {
    check: &'a BodyCheck<'b, 'c>,
    flow: Flow,
    roots: FxHashMap<Root, PathId>,
    fields: FxHashMap<(PathId, Symbol), PathId>,
    expression_paths: Vec<Option<PathId>>,
    write_paths: Vec<Option<PathId>>,
    /// The tracked paths of variables that can change.
    mutable_paths: Vec<PathId>,
    environment: Vec<Version>,
    journal: Vec<(PathId, Version)>,
    refined_shared: FxHashSet<PathId>,
    live: bool,
    suppressed: bool,
    loops: Vec<Loop>,
    effects: FxHashMap<StmtId, LoopEffect>,
    hidden_calls: FxHashSet<Span>,
    /// Each `m.get(k)` that is a step of a place, with the callee of the method whose receiver the place is.
    entries: FxHashMap<ExprId, Option<ExprId>>,
    /// The calls that a task runs.
    spawned: FxHashSet<ExprId>,
    current: BlockId,
    expected: Option<ControlShape>,
    next_block: usize,
    next_edge: usize,
}
impl<'a, 'b, 'c> Builder<'a, 'b, 'c> {
    fn new(check: &'a BodyCheck<'b, 'c>) -> Self {
        Self::with_control(check, None)
    }
    fn with_control(check: &'a BodyCheck<'b, 'c>, control: Option<Control>) -> Self {
        let body = check.body;
        let (graph, edges, expected) = if let Some(control) = control {
            (control.graph, control.edges, Some(control.shape))
        } else {
            let mut blocks = IdVec::new();
            let entry = blocks.push(CfgBlock {
                events: Vec::new(),
                succ: Vec::new(),
            });
            (Cfg { blocks, entry }, Vec::new(), None)
        };
        let entry = graph.entry;
        let hidden_calls = check
            .calls
            .iter()
            .filter_map(|(key, span)| matches!(key, FnKey::Default(..)).then_some(*span))
            .collect();
        Self {
            check,
            hidden_calls,
            entries: FxHashMap::default(),
            spawned: FxHashSet::default(),
            current: entry,
            expected,
            next_block: 1,
            next_edge: 0,
            flow: Flow {
                paths: Vec::new(),
                shared_locals: FxHashSet::default(),
                values: Vec::new(),
                reads: vec![None; body.exprs.len()],
                store_reads: vec![None; body.exprs.len()],
                payload_accesses: Vec::new(),
                type_users: Few::lists(body.exprs.len()),
                pending: std::collections::VecDeque::new(),
                queued: Vec::new(),
                writes_started: false,
                storage: vec![false; body.exprs.len()],
                suppressed: vec![false; body.exprs.len() + body.stmts.len()],
                unreachable: vec![None; body.stmts.len()],
                completes: true,
                graph,
                edges,
                read_blocks: vec![None; body.exprs.len()],
                write_blocks: vec![None; body.exprs.len()],
                accesses: Vec::new(),
                at_place: Vec::new(),
            },
            roots: FxHashMap::default(),
            fields: FxHashMap::default(),
            expression_paths: vec![None; body.exprs.len()],
            write_paths: vec![None; body.exprs.len()],
            mutable_paths: Vec::new(),
            environment: Vec::new(),
            journal: Vec::new(),
            refined_shared: FxHashSet::default(),
            live: true,
            suppressed: false,
            loops: Vec::new(),
            effects: FxHashMap::default(),
        }
    }
    fn graph_block(&mut self) -> BlockId {
        if self.expected.is_some() {
            let id = BlockId::new(self.next_block);
            self.next_block += 1;
            assert!(
                id.index() < self.flow.graph.blocks.len(),
                "typing must not add control blocks"
            );
            return id;
        }
        self.flow.graph.blocks.push(CfgBlock {
            events: Vec::new(),
            succ: Vec::new(),
        })
    }
    fn graph_edge(&mut self, from: BlockId, to: BlockId) {
        if self.expected.is_some() {
            assert_eq!(
                self.flow.edges.get(self.next_edge),
                Some(&(from, to)),
                "typing must not change source edges"
            );
            self.next_edge += 1;
            return;
        }
        self.flow.edges.push((from, to));
        if !self.flow.graph.blocks[from].succ.contains(&to) {
            self.flow.graph.blocks[from].succ.push(to);
        }
    }
    fn split(&mut self) -> (BlockId, BlockId) {
        let yes = self.graph_block();
        let no = self.graph_block();
        if self.live {
            self.graph_edge(self.current, yes);
            self.graph_edge(self.current, no);
        }
        (yes, no)
    }
    fn mark_store(&mut self, mut expression: ExprId) {
        while self.live {
            expression = match self.check.body.exprs[expression] {
                Expr::Member { receiver, .. } | Expr::Index { receiver, .. } => receiver,
                Expr::Force(value) => value,
                _ => break,
            };
            if let Some(path) = self.expression_paths[expression.index()]
                && self.flow.paths[path].tracked
            {
                self.flow.store_reads[expression.index()] = Some(self.environment[path]);
            }
        }
    }
    /// The value that holds the part that `expression` names, when `expression` is a step of a place.
    fn place_step(&self, expression: ExprId) -> Option<ExprId> {
        match self.check.body.exprs[expression] {
            Expr::Member { receiver, .. } | Expr::Index { receiver, .. } => Some(receiver),
            Expr::Force(value) => match self.check.body.exprs[value] {
                Expr::Call { callee, .. } => match self.check.body.exprs[callee] {
                    Expr::Member { receiver, name, .. } if self.check.name(name) == "get" => {
                        Some(receiver)
                    }
                    _ => None,
                },
                _ => Some(value),
            },
            _ => None,
        }
    }
    fn find_entries(&mut self, mut place: ExprId, outer: Option<ExprId>) {
        while let Some(next) = self.place_step(place) {
            if let Expr::Force(value) = self.check.body.exprs[place]
                && matches!(self.check.body.exprs[value], Expr::Call { .. })
            {
                self.entries.insert(value, outer);
            }
            place = next;
        }
    }
    /// The access of a place starts here: after its indexes, the value and the other arguments (VAL12).
    fn start_access(&mut self, place: ExprId, receiver_of: Option<ExprId>) {
        let mut step = place;
        while self.live
            && let Some(receiver) = self.place_step(step)
        {
            if matches!(self.check.body.exprs[step], Expr::Member { .. })
                && let Some(path) = self.expression_paths[receiver.index()]
                && self.flow.paths[path].tracked
            {
                self.flow.payload_accesses.push(PayloadAccess {
                    place,
                    member: step,
                    version: self.environment[path],
                    receiver,
                    receiver_of,
                });
            }
            step = receiver;
        }
    }
    fn access(&mut self, access: Access) {
        if self.live {
            self.flow.accesses.push((self.current, access));
        }
    }
    fn mark_write(&mut self, expression: ExprId) {
        if self.live {
            self.flow.write_blocks[expression.index()] = Some(self.current);
        }
    }
    fn root(&mut self, root: Root) -> PathId {
        if let Some(&path) = self.roots.get(&root) {
            return path;
        }
        let shared = matches!(root, Root::Global(def) if matches!(self.check.sigs.defs[&def].kind, DefKind::Let(_)));
        let id = self.flow.paths.len();
        self.flow.paths.push(Path {
            root,
            parent: None,
            field: None,
            descendants: Vec::new(),
            tracked: false,
            shared,
            variants: Vec::new(),
            all: Cases::all(2),
            initial: 0,
        });
        self.roots.insert(root, id);
        id
    }
    fn field(&mut self, parent: PathId, field: Symbol) -> PathId {
        if let Some(&path) = self.fields.get(&(parent, field)) {
            return path;
        }
        let id = self.flow.paths.len();
        let root = self.flow.paths[parent].root;
        let shared = self.flow.paths[parent].shared;
        self.flow.paths.push(Path {
            root,
            parent: Some(parent),
            field: Some(field),
            descendants: Vec::new(),
            tracked: false,
            shared,
            variants: Vec::new(),
            all: Cases::all(2),
            initial: 0,
        });
        self.fields.insert((parent, field), id);
        id
    }
    fn path(&mut self, expression: ExprId, strip_unwrap: bool, optional: bool) -> Option<PathId> {
        let global_read = match self.check.body.exprs[expression] {
            Expr::Name(_) => true,
            Expr::Member {
                optional: marker, ..
            } => !marker || optional,
            _ => false,
        };
        if global_read
            && let Some(Res::Def(def)) = self.check.out.res[expression]
            && matches!(
                self.check.sigs.defs[&def].kind,
                DefKind::Const(_) | DefKind::Let(_)
            )
        {
            return Some(self.root(Root::Global(def)));
        }
        match self.check.body.exprs[expression] {
            Expr::Name(_) => match self.check.out.res[expression] {
                Some(Res::Local(local)) => Some(self.root(Root::Local(local))),
                _ => None,
            },
            Expr::Member {
                receiver,
                name,
                optional: marker,
            } if (!marker || optional)
                && !matches!(
                    self.check.out.res[expression],
                    Some(Res::Def(_) | Res::Module(_) | Res::Variant(..) | Res::Foreign)
                ) =>
            {
                let parent = self.path(receiver, strip_unwrap, optional)?;
                Some(self.field(parent, name))
            }
            Expr::Force(value) if strip_unwrap => self.path(value, true, optional),
            _ => None,
        }
    }
    fn track(&mut self, path: PathId) {
        if self.flow.paths[path].tracked {
            return;
        }
        self.flow.paths[path].tracked = true;
        let mut ancestor = Some(path);
        while let Some(id) = ancestor {
            self.flow.paths[id].descendants.push(path);
            ancestor = self.flow.paths[id].parent;
        }
    }
    fn tested_paths(&mut self, expression: ExprId) -> Vec<PathId> {
        let Some(path) = self.path(expression, false, true) else {
            return Vec::new();
        };
        let mut result = vec![path];
        let mut expr = expression;
        while let Expr::Member {
            receiver, optional, ..
        } = self.check.body.exprs[expr]
        {
            if optional && let Some(parent) = self.path(receiver, false, true) {
                result.push(parent);
            }
            expr = receiver;
        }
        result
    }
    fn discover_binding(&mut self, pat: PatId, track: bool) {
        match self.check.body.pats[pat].clone() {
            Pat::Bind(local) => {
                let path = self.root(Root::Local(local));
                if track {
                    self.track(path);
                }
            }
            Pat::Tuple(parts) => {
                for part in parts {
                    self.discover_binding(part, track);
                }
            }
            _ => {}
        }
    }

    fn write_binding(&mut self, pat: PatId, init: Option<ExprId>) {
        match self.check.body.pats[pat].clone() {
            Pat::Bind(local) => {
                let path = self.roots[&Root::Local(local)];
                if self.live && init.is_none() {
                    self.set(path, self.flow.paths[path].initial);
                }
                self.write(path, init);
            }
            Pat::Tuple(parts) => {
                let values = init.and_then(|init| match &self.check.body.exprs[init] {
                    Expr::Array(values) if parts.len() == values.len() => Some(values.clone()),
                    _ => None,
                });
                for (index, part) in parts.into_iter().enumerate() {
                    let value = values.as_ref().and_then(|values| match values[index] {
                        crate::ArrayPart::Item(value) => Some(value),
                        crate::ArrayPart::Spread(_) => None,
                    });
                    self.write_binding(part, value);
                }
            }
            _ => {}
        }
    }
    /// Locals that a lambda value captures and that change inside a lambda, or in code that
    /// can run after the lambda is made, are shared variables (VAL1).
    fn mark_shared_locals(&mut self) {
        let spans = self.check.spans;
        let inside = |outer: Span, span: Span| outer.start <= span.start && span.end <= outer.end;
        let lambdas: FxHashSet<_> = self
            .check
            .local_lambdas
            .values()
            .chain(&self.check.out.lambda_values)
            .collect();
        // The spans of the lambdas that name each variable.
        let mut captured: FxHashMap<LocalId, Vec<Span>> = FxHashMap::default();
        for &lambda in lambdas {
            for (_, local) in self.check.captured_names(lambda) {
                if matches!(self.check.body.locals[local].kind, crate::LocalKind::Let) {
                    captured.entry(local).or_default().push(spans.exprs[lambda]);
                }
            }
        }
        if captured.is_empty() {
            return;
        }
        let mut writes = Vec::new();
        let mut loops = Vec::new();
        for (id, statement) in self.check.body.stmts.iter() {
            let place = match statement {
                Stmt::Assign { place, .. } | Stmt::Step { place, .. } => Some(*place),
                Stmt::For { over, in_place, .. } => {
                    loops.push(spans.stmts[id]);
                    in_place.then_some(*over)
                }
                Stmt::While { .. } => {
                    loops.push(spans.stmts[id]);
                    None
                }
                _ => None,
            };
            writes.extend(place.map(|place| (spans.stmts[id], place)));
        }
        let mut lambdas = Vec::new();
        for (id, expression) in self.check.body.exprs.iter() {
            if matches!(expression, Expr::Lambda { .. }) {
                lambdas.push(spans.exprs[id]);
            }
            if let Expr::Call { args, .. } | Expr::New { args, .. } = expression {
                let changed = args.iter().filter_map(|arg| match arg {
                    Arg::Mut(place) => Some(*place),
                    _ => None,
                });
                let receiver = (self.changed_receiver(id)).or_else(|| self.open_receiver(id));
                let changed = changed.chain(receiver);
                writes.extend(changed.map(|place| (spans.exprs[id], place)));
            }
        }
        for (write, place) in writes {
            let Some((_, local)) = self.check.local_root(place) else {
                continue;
            };
            let declared = spans.locals[local];
            let shared = captured.get(&local).into_iter().flatten().any(|&lambda| {
                write.start >= lambda.end
                    || lambdas
                        .iter()
                        .any(|&other| inside(other, write) && !inside(other, declared))
                    || loops.iter().any(|&repeated| {
                        inside(repeated, write)
                            && inside(repeated, lambda)
                            && !inside(repeated, declared)
                    })
            });
            if shared {
                self.flow.shared_locals.insert(local);
                for path in &mut self.flow.paths {
                    path.shared |= path.root == Root::Local(local);
                }
            }
        }
    }
    fn discover(&mut self) {
        for (id, _) in self.check.body.exprs.iter() {
            self.expression_paths[id.index()] = self.path(id, false, false);
            self.write_paths[id.index()] = self.path(id, true, false);
        }
        for (_, statement) in self.check.body.stmts.iter() {
            match statement {
                Stmt::Bind { pat, ty, .. } => {
                    self.discover_binding(*pat, ty.is_some());
                }
                Stmt::Assign { place, op, .. } => {
                    self.find_entries(*place, None);
                    if let Some(path) = self.write_paths[place.index()] {
                        self.track(path);
                    }
                    self.flow.storage[place.index()] = op.is_none() || *op == Some(BinOp::Coalesce);
                }
                Stmt::Step { place, .. } => {
                    self.find_entries(*place, None);
                    if let Some(path) = self.write_paths[place.index()] {
                        self.track(path);
                    }
                }
                Stmt::For {
                    over,
                    in_place: true,
                    ..
                } => self.find_entries(*over, None),
                _ => {}
            }
        }
        for (id, expression) in self.check.body.exprs.iter() {
            if let Expr::Call { args, .. } | Expr::New { args, .. } = expression {
                for arg in args {
                    if let Arg::Mut(place) = arg {
                        self.find_entries(*place, None);
                    }
                }
            }
            // The lookup of an entry is no method of the entries before it: `m.get(a)!.get(b)!`.
            if let Expr::Call { callee, .. } = expression
                && !self.entries.contains_key(&id)
                && let Expr::Member { receiver, .. } = self.check.body.exprs[*callee]
            {
                self.find_entries(receiver, Some(*callee));
            }
            match expression {
                Expr::Binary(BinOp::Eq | BinOp::Ne, a, b) => {
                    let value = if matches!(self.check.body.exprs[*a], Expr::Lit(Lit::Null)) {
                        Some(*b)
                    } else if matches!(self.check.body.exprs[*b], Expr::Lit(Lit::Null)) {
                        Some(*a)
                    } else {
                        None
                    };
                    if let Some(value) = value {
                        for path in self.tested_paths(value) {
                            self.track(path);
                        }
                    }
                }
                Expr::Member { receiver, .. } => {
                    if let Some(path) = self.expression_paths[receiver.index()] {
                        self.track(path);
                    }
                }
                Expr::Is { value, .. } => {
                    for path in self.tested_paths(*value) {
                        self.track(path);
                    }
                }
                Expr::Binary(BinOp::Coalesce | BinOp::And, a, _) | Expr::Match { on: a, .. } => {
                    if let Some(path) = self.expression_paths[a.index()] {
                        self.track(path);
                    }
                }
                _ => {}
            }
        }
        self.mark_shared_locals();
        let sources = self.sources();
        for path in 0..self.flow.paths.len() {
            let variants = self.variants(path, &sources);
            self.flow.paths[path].all = Cases::all(1 + variants.len().max(1));
            if !variants.is_empty() {
                self.track(path);
            }
            self.flow.paths[path].variants = variants;
            let initial = self.flow.value(path, Rule::All);
            self.flow.paths[path].initial = initial;
            self.environment.push(initial);
        }
        self.mutable_paths = (0..self.flow.paths.len())
            .filter(|&path| self.flow.paths[path].tracked && self.mutable(path))
            .collect();
        self.discover_effects(self.check.body.root, &mut Vec::new());
    }
    /// The place whose value each local without a type takes. A chain of names, `const b = a; const c = b`, gives each
    /// of them the first place.
    fn sources(&self) -> FxHashMap<LocalId, PathId> {
        let mut sources = FxHashMap::default();
        for (_, statement) in self.check.body.stmts.iter() {
            if let Stmt::Bind { pat, init, .. } = statement
                && let Pat::Bind(local) = self.check.body.pats[*pat]
                && self.untyped(local)
                && let Some(source) = self.expression_paths[init.index()]
            {
                let place = &self.flow.paths[source];
                let first = match place.root {
                    Root::Local(name) if place.parent.is_none() => sources.get(&name),
                    _ => None,
                };
                sources.insert(local, first.copied().unwrap_or(source));
            }
        }
        sources
    }
    fn untyped(&self, local: LocalId) -> bool {
        matches!(
            self.check.table.values[self.check.out.locals[local]],
            TypeData::Error
        )
    }
    fn variants(&self, path: PathId, sources: &FxHashMap<LocalId, PathId>) -> Vec<Box<str>> {
        let unwrap = |mut ty: Ty| loop {
            match ty {
                Ty::Optional(inner) => ty = *inner,
                _ => break ty,
            }
        };
        let mut fields = Vec::new();
        let mut at = path;
        let mut seen = FxHashSet::default();
        let root = loop {
            while let Some(parent) = self.flow.paths[at].parent {
                fields.push(self.flow.paths[at].field.expect("field"));
                at = parent;
            }
            if !seen.insert(at) {
                return Vec::new();
            }
            match self.flow.paths[at].root {
                Root::Local(local) => {
                    if !self.untyped(local) {
                        break self.check.table.signature(self.check.out.locals[local]);
                    }
                    let Some(&source) = sources.get(&local) else {
                        return Vec::new();
                    };
                    at = source;
                }
                Root::Global(def) => match &self.check.sigs.defs[&def].kind {
                    DefKind::Const(Some(ty)) | DefKind::Let(Some(ty)) => break ty.clone(),
                    _ => return Vec::new(),
                },
            }
        };
        let mut types = vec![root];
        for field in fields.into_iter().rev() {
            let word = self.check.name(field);
            let mut next = Vec::new();
            for ty in types.into_iter().map(&unwrap) {
                match ty {
                    Ty::Named(def, arguments) => {
                        let declarations: Vec<_> = match &self.check.sigs.defs[&def].kind {
                            DefKind::Record { fields, .. } => fields.iter().collect(),
                            DefKind::Enum { variants, .. } => {
                                variants.iter().flat_map(|v| &v.fields).collect()
                            }
                            _ => Vec::new(),
                        };
                        next.extend(
                            declarations
                                .into_iter()
                                .filter(|field| field.name.as_ref() == word)
                                .map(|field| crate::substitute_ty(&field.ty, &arguments)),
                        );
                    }
                    Ty::Shape(fields) => next.extend(
                        fields
                            .into_vec()
                            .into_iter()
                            .filter(|(name, _)| name.as_ref() == word)
                            .map(|(_, ty)| ty),
                    ),
                    _ => {}
                }
            }
            types = Vec::new();
            for ty in next {
                if !types.contains(&ty) {
                    types.push(ty);
                }
            }
        }
        let mut names = Vec::new();
        for ty in types.into_iter().map(unwrap) {
            if let Ty::Named(def, _) = ty
                && let DefKind::Enum { variants, .. } = &self.check.sigs.defs[&def].kind
            {
                for variant in variants {
                    if !names.contains(&variant.name) {
                        names.push(variant.name.clone());
                    }
                }
            }
        }
        names
    }
    fn visible(&self, path: PathId, cutoff: u32) -> bool {
        match self.flow.paths[path].root {
            Root::Global(_) => true,
            Root::Local(local) => self.check.spans.locals[local].start < cutoff,
        }
    }
    fn effects_write(&mut self, path: PathId, loops: &[StmtId]) {
        for i in 0..self.flow.paths[path].descendants.len() {
            let written = self.flow.paths[path].descendants[i];
            for &statement in loops.iter().rev() {
                if !self.visible(written, self.check.spans.stmts[statement].start) {
                    break;
                }
                if !self
                    .effects
                    .entry(statement)
                    .or_default()
                    .writes
                    .insert(written)
                {
                    break;
                }
            }
        }
    }
    /// The receiver of a call of a `&self` method.
    fn changed_receiver(&self, call: ExprId) -> Option<ExprId> {
        let Expr::Call { callee, .. } = self.check.body.exprs[call] else {
            return None;
        };
        let Some(Res::Def(def)) = self.check.out.res[callee] else {
            return None;
        };
        match self.check.body.exprs[callee] {
            Expr::Member { receiver, .. } if changes_receiver(&self.check.sigs.defs[&def].kind) => {
                Some(receiver)
            }
            _ => None,
        }
    }
    /// The receiver of a call that resolves only after narrowing, when a `&self` method has the name of the callee.
    fn open_receiver(&self, call: ExprId) -> Option<ExprId> {
        let Expr::Call { callee, .. } = self.check.body.exprs[call] else {
            return None;
        };
        let Expr::Member { receiver, name, .. } = self.check.body.exprs[callee] else {
            return None;
        };
        let name = self.check.name(name);
        let changes =
            |sig: &crate::DefSig| sig.name.as_ref() == name && changes_receiver(&sig.kind);
        (self.check.out.res[callee].is_none() && self.check.sigs.defs.values().any(changes))
            .then_some(receiver)
    }
    /// The path of the receiver of a call that has no declaration yet, with its callee.
    fn open_write(&self, call: ExprId) -> Option<(PathId, ExprId)> {
        let Expr::Call { callee, .. } = self.check.body.exprs[call] else {
            return None;
        };
        let Expr::Member { receiver, .. } = self.check.body.exprs[callee] else {
            return None;
        };
        let path = self.write_paths[receiver.index()]?;
        self.check.out.res[callee]
            .is_none()
            .then_some((path, callee))
    }
    /// Ends the facts below the receiver when the call turns out to be one of a `&self` method.
    fn write_open(&mut self, path: PathId, callee: ExprId) {
        for index in 0..self.flow.paths[path].descendants.len() {
            let child = self.flow.paths[path].descendants[index];
            let before = self.environment[child];
            if self.live && !self.flow.values[before].rule.is_all() {
                let whole = child == path;
                let rule = Rule::Open(before, Open::Receiver { callee, whole });
                let version = self.flow.value(child, rule);
                self.set(child, version);
            }
        }
    }
    fn call_writes(&self, expression: ExprId) -> Vec<(PathId, bool)> {
        let (callee, args) = match &self.check.body.exprs[expression] {
            Expr::Call { callee, args, .. } => (Some(*callee), args),
            Expr::New { args, .. } => (None, args),
            _ => return Vec::new(),
        };
        let mut paths: Vec<_> = args
            .iter()
            .filter_map(|arg| match arg {
                Arg::Mut(value) => self.write_paths[value.index()].map(|path| (path, true)),
                _ => None,
            })
            .collect();
        if let Some(receiver) = self.changed_receiver(expression)
            && let Some(callee) = callee
            && let Some(Res::Def(def)) = self.check.out.res[callee]
            && let Some(path) = self.write_paths[receiver.index()]
        {
            paths.push((path, replaces(&self.check.sigs.defs[&def].kind)));
        }
        paths
    }
    fn call_effects(&mut self, expression: ExprId) {
        let args = match &self.check.body.exprs[expression] {
            Expr::Call { args, .. } | Expr::New { args, .. } => args,
            _ => return,
        };
        for arg in args {
            if let Arg::Mut(value) = arg {
                self.start_access(*value, None);
                self.mark_write(*value);
            }
        }
        if let Expr::Call { callee, .. } = self.check.body.exprs[expression]
            && let Expr::Member { receiver, .. } = self.check.body.exprs[callee]
        {
            self.start_access(receiver, Some(callee));
        }
        if let Some(place) = self.changed_receiver(expression) {
            self.access(Access::Receiver {
                place,
                call: expression,
            });
        }
        for (path, replaces) in self.call_writes(expression) {
            if replaces {
                match self.check.body.exprs[expression] {
                    Expr::Call { callee, .. } | Expr::New { class: callee, .. } => {
                        self.kill_at(path, Cause::Taken(callee));
                    }
                    _ => unreachable!("a call with `&`"),
                }
            } else if self.live {
                for index in 0..self.flow.paths[path].descendants.len() {
                    let child = self.flow.paths[path].descendants[index];
                    if child != path {
                        self.set(child, self.flow.paths[child].initial);
                    }
                }
            }
        }
        if let Some((path, callee)) = self.open_write(expression) {
            self.write_open(path, callee);
        }
        self.call(None, expression);
    }
    fn discover_effects(&mut self, expression: ExprId, loops: &mut Vec<StmtId>) {
        match &self.check.body.exprs[expression] {
            Expr::Block(statements) => self.effects_block(statements, loops),
            _ => {
                for (path, replaces) in self.call_writes(expression) {
                    if replaces {
                        self.effects_write(path, loops);
                    } else {
                        for child in self.flow.paths[path].descendants.clone() {
                            if child != path {
                                self.effects_write(child, loops);
                            }
                        }
                    }
                }
                if let Some((path, _)) = self.open_write(expression) {
                    self.effects_write(path, loops);
                }
                if self.is_call(expression) {
                    for &id in loops.iter().rev() {
                        let effect = self.effects.entry(id).or_default();
                        if effect.calls {
                            break;
                        }
                        effect.calls = true;
                    }
                }
                for child in expression_children(&self.check.body.exprs[expression]) {
                    self.discover_effects(child, loops);
                }
            }
        }
    }
    fn effects_block(&mut self, statements: &[StmtId], loops: &mut Vec<StmtId>) {
        // Statement blocks have no synthetic expression in the HIR.
        for &statement in statements {
            match &self.check.body.stmts[statement] {
                Stmt::While { cond, body, .. } => {
                    loops.push(statement);
                    self.discover_effects(*cond, loops);
                    self.effects_block(body, loops);
                    loops.pop();
                }
                Stmt::For {
                    over,
                    body,
                    in_place,
                    ..
                } => {
                    if *in_place && let Some(path) = self.write_paths[over.index()] {
                        self.effects_write(path, loops);
                    }
                    self.discover_effects(*over, loops);
                    loops.push(statement);
                    self.effects_block(body, loops);
                    loops.pop();
                }
                Stmt::If {
                    cond,
                    then,
                    otherwise,
                } => {
                    self.discover_effects(*cond, loops);
                    self.effects_block(then, loops);
                    if let Some(block) = otherwise {
                        self.effects_block(block, loops);
                    }
                }
                Stmt::CfgIf {
                    then, otherwise, ..
                } => {
                    self.effects_block(then, loops);
                    self.effects_block(otherwise, loops);
                }
                Stmt::Assign { place, value, .. } => {
                    if let Some(path) = self.write_paths[place.index()] {
                        self.effects_write(path, loops);
                    }
                    self.discover_effects(*place, loops);
                    self.discover_effects(*value, loops);
                }
                Stmt::Step { place, .. } => {
                    if let Some(path) = self.write_paths[place.index()] {
                        self.effects_write(path, loops);
                    }
                }
                Stmt::Bind { init, .. } => self.discover_effects(*init, loops),
                Stmt::Expr(value) | Stmt::Drop(value) => self.discover_effects(*value, loops),
            }
        }
    }
    fn set(&mut self, path: PathId, value: Version) {
        if self.environment[path] == value {
            return;
        }
        self.journal.push((path, self.environment[path]));
        self.environment[path] = value;
        if self.flow.paths[path].shared {
            if self.flow.values[value].rule.is_all() {
                self.refined_shared.remove(&path);
            } else {
                self.refined_shared.insert(path);
            }
        }
    }
    fn rollback(&mut self, checkpoint: usize) {
        while self.journal.len() > checkpoint {
            let (path, value) = self.journal.pop().expect("journal entry");
            self.environment[path] = value;
            if self.flow.paths[path].shared {
                if self.flow.values[value].rule.is_all() {
                    self.refined_shared.remove(&path);
                } else {
                    self.refined_shared.insert(path);
                }
            }
        }
    }
    fn capture(&self, checkpoint: usize, cutoff: u32) -> Exit {
        let mut seen = FxHashSet::default();
        Exit {
            live: self.live,
            block: self.current,
            changes: self.journal[checkpoint..]
                .iter()
                .filter_map(|(path, _)| {
                    (self.visible(*path, cutoff) && seen.insert(*path))
                        .then_some((*path, self.environment[*path]))
                })
                .collect(),
        }
    }
    fn apply(&mut self, exit: &Exit) {
        self.live = exit.live;
        self.current = exit.block;
        for &(path, value) in &exit.changes {
            self.set(path, value);
        }
    }
    fn branch(&mut self, start: &Exit, cutoff: u32, run: impl FnOnce(&mut Self)) -> Exit {
        let checkpoint = self.journal.len();
        let live = self.live;
        let block = self.current;
        self.apply(start);
        run(self);
        let result = self.capture(checkpoint, cutoff);
        self.rollback(checkpoint);
        self.live = live;
        self.current = block;
        result
    }
    fn merge(&mut self, exits: &[Exit]) -> Exit {
        let live: Vec<_> = exits.iter().filter(|exit| exit.live).collect();
        if live.is_empty() {
            return Exit {
                live: false,
                block: self.current,
                changes: Vec::new(),
            };
        }
        let block = self.graph_block();
        for exit in &live {
            self.graph_edge(exit.block, block);
        }
        let mut keys = Vec::new();
        let mut seen = FxHashSet::default();
        let maps: Vec<FxHashMap<_, _>> = live
            .iter()
            .map(|exit| {
                for &(path, _) in &exit.changes {
                    if seen.insert(path) {
                        keys.push(path);
                    }
                }
                exit.changes.iter().copied().collect()
            })
            .collect();
        let changes = keys
            .into_iter()
            .filter_map(|path| {
                let inputs = maps
                    .iter()
                    .map(|map| map.get(&path).copied().unwrap_or(self.environment[path]))
                    .collect();
                let value = self.flow.join(path, inputs);
                (value != self.environment[path]).then_some((path, value))
            })
            .collect();
        Exit {
            live: true,
            block,
            changes,
        }
    }
    fn refine(&mut self, path: PathId, mask: Cases) {
        if self.live && self.flow.paths[path].tracked {
            let version = self
                .flow
                .value(path, Rule::Restrict(self.environment[path], mask));
            self.set(path, version);
        }
    }
    fn kill(&mut self, path: PathId) {
        if !self.live {
            return;
        }
        for i in 0..self.flow.paths[path].descendants.len() {
            let child = self.flow.paths[path].descendants[i];
            self.set(child, self.flow.paths[child].initial);
        }
    }
    fn kill_at(&mut self, path: PathId, cause: Cause) {
        if !self.live {
            return;
        }
        for index in 0..self.flow.paths[path].descendants.len() {
            let child = self.flow.paths[path].descendants[index];
            let before = self.environment[child];
            if !self.flow.values[before].rule.is_all() {
                let version = self.flow.value(child, Rule::Ended(before, cause));
                self.set(child, version);
            }
        }
    }
    fn write(&mut self, path: PathId, value: Option<ExprId>) {
        self.write_at(path, value, None);
    }
    fn write_at(&mut self, path: PathId, value: Option<ExprId>, cause: Option<Cause>) {
        if let Some(cause) = cause {
            self.kill_at(path, cause);
        } else {
            self.kill(path);
        }
        if self.live
            && self.flow.paths[path].tracked
            && let Some(value) = value
        {
            let prior = self.environment[path];
            let version = self.flow.value(path, Rule::Write(value, prior));
            self.set(path, version);
        }
    }
    fn call(&mut self, exempt: Option<Root>, expression: ExprId) {
        if !self.live {
            return;
        }
        let paths: Vec<_> = self
            .refined_shared
            .iter()
            .copied()
            .filter(|path| Some(self.flow.paths[*path].root) != exempt)
            .collect();
        if let Some(&outer) = self.entries.get(&expression)
            && let Expr::Call { callee, .. } = self.check.body.exprs[expression]
        {
            for path in paths {
                let before = self.environment[path];
                let rule = Rule::Open(before, Open::Entry { callee, outer });
                let version = self.flow.value(path, rule);
                self.set(path, version);
            }
            return;
        }
        for path in paths {
            self.kill_at(path, Cause::Call(expression));
        }
    }
    fn refine_test(&mut self, path: PathId, mask: Cases, span: Span) {
        let non_null = !mask.has_null();
        self.refine(path, mask);
        if self.live && non_null && self.flow.paths[path].tracked {
            self.flow.values[self.environment[path]].test = Some(span);
        }
    }
    fn is_call(&self, expression: ExprId) -> bool {
        if self.check.body.made.contains(&expression) {
            return false;
        }
        if matches!(
            self.check.body.exprs[expression],
            Expr::Call { .. } | Expr::New { .. } | Expr::Await(_)
        ) {
            return true;
        }
        if self.check.runs_foreign(expression) {
            return true;
        }
        if self
            .hidden_calls
            .contains(&self.check.spans.exprs[expression])
        {
            return true;
        }
        if let Some(Res::Def(def)) = self.check.out.res[expression]
            && matches!(
                self.check.sigs.defs[&def].kind,
                DefKind::Const(_) | DefKind::Let(_)
            )
        {
            return !def.file.is_declaration()
                && if def.file == self.check.file {
                    !self.check.initializers_no_code.contains(&def)
                } else {
                    !self.check.sigs.initializers_run_no_code.contains(&def)
                };
        }
        false
    }
    fn mark(&mut self, expression: ExprId) {
        if !self.live {
            self.current = self.graph_block();
        }
        self.flow.read_blocks[expression.index()] = Some(self.current);
        self.flow.suppressed[expression.index()] = self.suppressed;
        if matches!(self.check.body.exprs[expression], Expr::Name(_)) {
            self.access(Access::Name(expression));
        }
        if self.live && self.check.place == Some(self.check.spans.exprs[expression]) {
            self.flow.at_place = self.environment.clone();
        }
        if self.live
            && let Some(path) = self.expression_paths[expression.index()]
            && self.flow.paths[path].tracked
        {
            let value = self.environment[path];
            self.flow.reads[expression.index()] = Some(value);
            self.flow.values[value].reads.push(expression);
        }
    }
    fn test(&mut self, expression: ExprId) -> Branches {
        match self.check.body.exprs[expression].clone() {
            Expr::Unary(UnOp::Not, value) => {
                let parts = self.test(value);
                self.mark(expression);
                Branches {
                    yes: parts.no,
                    no: parts.yes,
                }
            }
            Expr::Binary(op @ (BinOp::And | BinOp::Or), a, b) => {
                let a = self.test(a);
                let checkpoint = self.journal.len();
                let live = self.live;
                let block = self.current;
                self.apply(if op == BinOp::And { &a.yes } else { &a.no });
                let b = self.test(b);
                let base = self.journal.len();
                self.apply(&b.yes);
                let yes = self.capture(checkpoint, u32::MAX);
                self.rollback(base);
                self.apply(&b.no);
                let no = self.capture(checkpoint, u32::MAX);
                self.rollback(checkpoint);
                self.live = live;
                self.current = block;
                let result = if op == BinOp::And {
                    Branches {
                        yes,
                        no: self.merge(&[a.no, no]),
                    }
                } else {
                    Branches {
                        yes: self.merge(&[a.yes, yes]),
                        no,
                    }
                };
                self.mark(expression);
                result
            }
            _ => {
                self.expr(expression);
                let checkpoint = self.journal.len();
                let live = self.live;
                let mut refinements = Vec::new();
                match self.check.body.exprs[expression] {
                    Expr::Binary(op @ (BinOp::Eq | BinOp::Ne), a, b) => {
                        let value = if matches!(self.check.body.exprs[a], Expr::Lit(Lit::Null)) {
                            Some(b)
                        } else if matches!(self.check.body.exprs[b], Expr::Lit(Lit::Null)) {
                            Some(a)
                        } else {
                            None
                        };
                        if let Some(value) = value {
                            let chain = self.check.body.optional_chain(value).is_some();
                            for path in self.tested_paths(value) {
                                let all = &self.flow.paths[path].all;
                                let non_null = all.without(0);
                                let null = (!chain).then(|| all.only(0));
                                refinements.push((
                                    path,
                                    if op == BinOp::Ne {
                                        Some(non_null.clone())
                                    } else {
                                        null.clone()
                                    },
                                    if op == BinOp::Ne {
                                        null
                                    } else {
                                        Some(non_null)
                                    },
                                ));
                            }
                        }
                    }
                    // An optional alone as a test is `not-bool`; its use after the test gets no second error.
                    Expr::Name(_) | Expr::Member { .. } => {
                        for path in self.tested_paths(expression) {
                            let non_null = self.flow.paths[path].all.without(0);
                            refinements.push((path, Some(non_null), None));
                        }
                    }
                    Expr::Is { value, variant } => {
                        let paths = self.tested_paths(value);
                        if let Some(&path) = paths.first()
                            && let Some(index) = self.flow.paths[path]
                                .variants
                                .iter()
                                .position(|name| name.as_ref() == self.check.name(variant))
                        {
                            let all = &self.flow.paths[path].all;
                            refinements.push((
                                path,
                                Some(all.only(index + 1)),
                                Some(all.without(index + 1)),
                            ));
                            for &parent in &paths[1..] {
                                refinements.push((
                                    parent,
                                    Some(self.flow.paths[parent].all.without(0)),
                                    None,
                                ));
                            }
                        }
                    }
                    _ => {}
                }
                let (yes_block, no_block) = self.split();
                let block = self.current;
                self.current = yes_block;
                for (path, yes, _) in &refinements {
                    if let Some(yes) = yes {
                        self.refine_test(*path, yes.clone(), self.check.spans.exprs[expression]);
                    }
                }
                let yes = self.capture(checkpoint, u32::MAX);
                self.rollback(checkpoint);
                self.live = live;
                self.current = no_block;
                for (path, _, no) in refinements {
                    if let Some(no) = no {
                        self.refine_test(path, no, self.check.spans.exprs[expression]);
                    }
                }
                let no = self.capture(checkpoint, u32::MAX);
                self.rollback(checkpoint);
                self.live = live;
                self.current = block;
                Branches { yes, no }
            }
        }
    }
    fn coalesce_branches(&mut self, left: ExprId) -> Branches {
        let checkpoint = self.journal.len();
        let live = self.live;
        let block = self.current;
        let (yes_block, no_block) = self.split();
        self.current = yes_block;
        if let Some(path) = self.expression_paths[left.index()] {
            self.refine_test(
                path,
                self.flow.paths[path].all.without(0),
                self.check.spans.exprs[left],
            );
        }
        let yes = self.capture(checkpoint, u32::MAX);
        self.rollback(checkpoint);
        self.live = live;
        self.current = no_block;
        if let Some(path) = self.expression_paths[left.index()] {
            self.refine(path, self.flow.paths[path].all.only(0));
        }
        let no = self.capture(checkpoint, u32::MAX);
        self.rollback(checkpoint);
        self.live = live;
        self.current = block;
        Branches { yes, no }
    }
    fn irrefutable(&self, pattern: PatId) -> bool {
        match &self.check.body.pats[pattern] {
            Pat::Wild | Pat::Bind(_) => true,
            Pat::Tuple(parts) => parts.iter().all(|part| self.irrefutable(*part)),
            Pat::Record(fields) => fields.iter().all(|(_, part)| self.irrefutable(*part)),
            Pat::Or(parts) => parts.iter().any(|part| self.irrefutable(*part)),
            _ => false,
        }
    }
    fn covers_anything(&self, pattern: PatId) -> bool {
        match &self.check.body.pats[pattern] {
            Pat::Wild | Pat::Bind(_) => true,
            Pat::Or(parts) => parts.iter().any(|part| self.covers_anything(*part)),
            _ => false,
        }
    }
    fn pattern(&self, path: PathId, pattern: PatId) -> (Cases, bool) {
        let all = &self.flow.paths[path].all;
        match &self.check.body.pats[pattern] {
            Pat::Wild | Pat::Bind(_) => (all.clone(), true),
            Pat::Lit(Lit::Null) => (all.only(0), true),
            Pat::Variant { name, fields, .. } => {
                let mask = self.flow.paths[path]
                    .variants
                    .iter()
                    .position(|variant| variant.as_ref() == self.check.name(*name))
                    .map_or_else(|| all.clone(), |index| all.only(index + 1));
                (
                    mask,
                    fields
                        .as_ref()
                        .is_none_or(|fields| fields.iter().all(|field| self.irrefutable(*field))),
                )
            }
            Pat::Tuple(_) | Pat::Record(_) => (all.without(0), self.irrefutable(pattern)),
            Pat::Lit(_) => (all.without(0), false),
            Pat::Or(parts) => {
                let mut mask = all.empty();
                let mut total = true;
                for part in parts {
                    let (cases, covers) = self.pattern(path, *part);
                    mask.grow(&cases);
                    total &= covers;
                }
                (mask, total)
            }
            Pat::Missing => (all.clone(), false),
        }
    }
    fn is_snapshot(
        &self,
        version: Version,
        snapshot: Version,
        known: &mut FxHashMap<Version, bool>,
    ) -> bool {
        if version == snapshot {
            return true;
        }
        if let Some(same) = known.get(&version) {
            return *same;
        }
        // Tests restrict a value without replacing it. A guard can replace it;
        // only joins whose every incoming value is still the snapshot qualify.
        let same = match &self.flow.values[version].rule {
            Rule::Restrict(input, _) => self.is_snapshot(*input, snapshot, known),
            Rule::Join(inputs) => inputs
                .iter()
                .all(|input| self.is_snapshot(*input, snapshot, known)),
            _ => false,
        };
        known.insert(version, same);
        same
    }
    fn match_arms(&mut self, subject: ExprId, arms: &[crate::Arm]) {
        self.expr(subject);
        let path = self.expression_paths[subject.index()];
        let snapshot = path.map(|path| self.environment[path]);
        let mut snapshots = FxHashMap::default();
        let mut remaining = Exit {
            live: self.live,
            block: self.current,
            changes: Vec::new(),
        };
        let mut exits = Vec::new();
        for arm in arms {
            let checkpoint = self.journal.len();
            let live = self.live;
            self.apply(&remaining);
            let stable = path.filter(|path| {
                self.is_snapshot(
                    self.environment[*path],
                    snapshot.expect("subject path"),
                    &mut snapshots,
                )
            });
            let (mask, total) =
                path.map_or((Cases::all(2), false), |path| self.pattern(path, arm.pat));
            let base = self.journal.len();
            let (matched_block, failure_block) = self.split();
            self.current = matched_block;
            if let Some(path) = stable {
                self.refine(path, mask.clone());
            }
            let mut guard_failure = None;
            if let Some(guard) = arm.guard {
                let branches = self.test(guard);
                let guard_base = self.journal.len();
                self.apply(&branches.no);
                guard_failure = Some(self.capture(checkpoint, u32::MAX));
                self.rollback(guard_base);
                self.apply(&branches.yes);
            }
            self.expr(arm.body);
            exits.push(self.capture(checkpoint, u32::MAX));
            self.rollback(base);
            self.current = failure_block;
            self.live = remaining.live;
            if self.covers_anything(arm.pat) {
                self.live = false;
            } else if total && let Some(path) = stable {
                let failure = self.flow.paths[path].all.minus(&mask);
                self.refine(path, failure);
            }
            let failure = self.capture(checkpoint, u32::MAX);
            self.rollback(checkpoint);
            self.live = live;
            remaining = if let Some(guard_failure) = guard_failure {
                self.merge(&[failure, guard_failure])
            } else {
                failure
            };
        }
        // There is no normal edge for failure of the last arm, even for a broken match.
        let joined = self.merge(&exits);
        self.apply(&joined);
    }
    fn expr(&mut self, expression: ExprId) {
        if let Some((base, steps)) = self.check.body.optional_chain(expression) {
            self.expr(base);
            self.chain(&steps);
            self.mark(expression);
            return;
        }
        match self.check.body.exprs[expression].clone() {
            Expr::Block(statements) => self.block(&statements),
            Expr::Binary(BinOp::And | BinOp::Or, _, _) => {
                let parts = self.test(expression);
                let joined = self.merge(&[parts.yes, parts.no]);
                self.apply(&joined);
                return;
            }
            Expr::Binary(BinOp::Coalesce, left, right) => {
                self.expr(left);
                let parts = self.coalesce_branches(left);
                let right = self.branch(&parts.no, u32::MAX, |this| this.expr(right));
                let joined = self.merge(&[parts.yes, right]);
                self.apply(&joined);
            }
            Expr::Cond {
                cond,
                then,
                otherwise,
            } => {
                let parts = self.test(cond);
                let yes = self.branch(&parts.yes, u32::MAX, |this| this.expr(then));
                let no = self.branch(&parts.no, u32::MAX, |this| this.expr(otherwise));
                let joined = self.merge(&[yes, no]);
                self.apply(&joined);
            }
            Expr::Match { on, arms } => self.match_arms(on, &arms),
            Expr::Try(operand) => {
                self.expr(operand);
                self.mark(expression);
                let inline_error = matches!(self.check.body.exprs[operand], Expr::Call { callee, .. }
                    if matches!(self.check.body.exprs[callee], Expr::Variant(name) if self.check.name(name) == "Err"));
                if inline_error {
                    self.live = false;
                } else {
                    // Err exits this function. Only Ok reaches the next event;
                    // both branches are fixed before any expression is typed.
                    let (success, _) = self.split();
                    self.current = success;
                }
                return;
            }
            Expr::Return(value) => {
                if let Some(value) = value {
                    self.expr(value);
                }
                self.mark(expression);
                self.live = false;
                return;
            }
            Expr::Break(label) | Expr::Continue(label) => {
                self.mark(expression);
                if self.live
                    && let Some(index) = self
                        .loops
                        .iter()
                        .rposition(|frame| label.is_none() || frame.label == label)
                {
                    if matches!(self.check.body.exprs[expression], Expr::Break(_)) {
                        let exit =
                            self.capture(self.loops[index].checkpoint, self.loops[index].cutoff);
                        self.loops[index].breaks.push(exit);
                    } else {
                        self.backedge(index);
                    }
                }
                self.live = false;
                return;
            }
            Expr::Call { callee, args, .. } => {
                self.expr(callee);
                for arg in &args {
                    self.expr(arg_expr(arg));
                }
                if !self.check.pure_local_lambda(callee)
                    && !self.check.body.made.contains(&expression)
                {
                    self.call_effects(expression);
                }
                self.mark(expression);
                self.end_call(expression, callee);
                return;
            }
            Expr::Lambda { body, .. } => {
                // Lambda graph entry is separate. Mutable captures start at All;
                // read-only captures inherit versions from the lambda node.
                let checkpoint = self.journal.len();
                let live = self.live;
                let block = self.current;
                let entry = self.graph_block();
                if self.live {
                    self.graph_edge(block, entry);
                }
                self.current = entry;
                let loops = std::mem::take(&mut self.loops);
                let cutoff = self.check.spans.exprs[expression].start;
                for index in 0..self.mutable_paths.len() {
                    let path = self.mutable_paths[index];
                    if self.visible(path, cutoff) {
                        self.set(path, self.flow.paths[path].initial);
                    }
                }
                self.expr(body);
                self.rollback(checkpoint);
                self.live = live;
                self.loops = loops;
                self.current = block;
                // Writes in this lambda and nested lambdas end outer facts here.
                let mut written = Vec::new();
                self.lambda_writes(body, cutoff, &mut written);
                for (path, open) in written {
                    match open {
                        Some(callee) => self.write_open(path, callee),
                        None => self.kill(path),
                    }
                }
            }
            _ => {
                if let Expr::Spawn(call) = self.check.body.exprs[expression] {
                    self.spawned.insert(call);
                }
                for child in expression_children(&self.check.body.exprs[expression]) {
                    self.expr(child);
                }
                let class = match self.check.body.exprs[expression] {
                    Expr::New { class, .. } => Some(class),
                    _ => None,
                };
                // Before typing no class is foreign, so the writes cannot depend on it.
                if class.is_some() {
                    self.call_effects(expression);
                }
                if class.is_none_or(|class| self.check.is_foreign(self.check.out.exprs[class]))
                    && self.is_call(expression)
                {
                    let exempt = self.expression_paths[expression.index()]
                        .map(|path| self.flow.paths[path].root);
                    self.call(exempt, expression);
                }
            }
        }
        self.mark(expression);
    }
    fn never_call(&self, callee: ExprId) -> bool {
        matches!(
            self.check.body.exprs[callee],
            Expr::Name(_) | Expr::Member { .. }
        ) && matches!(self.check.out.res[callee], Some(Res::Def(def)) if matches!(self.check.sigs.defs[&def].kind, DefKind::Fn { result: Ty::Never, receiver: None, .. }))
    }
    /// A call of a `never` function ends the path. `spawn stop()` goes on: only the task never returns.
    fn end_call(&mut self, call: ExprId, callee: ExprId) {
        if self.never_call(callee) && !self.spawned.contains(&call) {
            self.live = false;
        }
    }
    fn chain(&mut self, steps: &[ExprId]) {
        let Some((&step, rest)) = steps.split_first() else {
            return;
        };
        let (input, optional) = self.check.body.postfix_input(step).expect("chain step");
        // Only a name has its declaration before typing; the shape of the graph cannot change later.
        let always_called =
            matches!(self.check.body.exprs[input], Expr::Name(_)) && self.never_call(input);
        if optional && !always_called {
            let (present_block, skipped_block) = self.split();
            let initial = Exit {
                live: self.live,
                block: skipped_block,
                changes: Vec::new(),
            };
            let present_start = Exit {
                live: self.live,
                block: present_block,
                changes: Vec::new(),
            };
            let present = self.branch(&present_start, u32::MAX, |this| {
                this.chain_step(step);
                this.chain(rest);
            });
            let joined = self.merge(&[initial, present]);
            self.apply(&joined);
        } else {
            self.chain_step(step);
            self.chain(rest);
        }
    }
    fn chain_step(&mut self, expression: ExprId) {
        match &self.check.body.exprs[expression] {
            Expr::Call { callee, args, .. } => {
                for arg in args {
                    self.expr(arg_expr(arg));
                }
                self.call_effects(expression);
                self.mark(expression);
                self.end_call(expression, *callee);
            }
            Expr::Index { index, .. } => {
                self.expr(*index);
                self.mark(expression);
            }
            _ => self.mark(expression),
        }
    }
    fn mutable(&self, path: PathId) -> bool {
        match self.flow.paths[path].root {
            Root::Global(def) => matches!(self.check.sigs.defs[&def].kind, DefKind::Let(_)),
            Root::Local(local) => matches!(
                self.check.body.locals[local].kind,
                crate::LocalKind::Let
                    | crate::LocalKind::Param(crate::Written::Mut)
                    | crate::LocalKind::LoopVar { in_place: true }
            ),
        }
    }
    fn lambda_writes(
        &self,
        expression: ExprId,
        cutoff: u32,
        writes: &mut Vec<(PathId, Option<ExprId>)>,
    ) {
        if let Expr::Block(statements) = &self.check.body.exprs[expression] {
            self.lambda_block_writes(statements, cutoff, writes);
        } else {
            for (path, _) in self.call_writes(expression) {
                if self.visible(path, cutoff) {
                    writes.push((path, None));
                }
            }
            if let Some((path, callee)) = self.open_write(expression)
                && self.visible(path, cutoff)
            {
                writes.push((path, Some(callee)));
            }
            for child in expression_children(&self.check.body.exprs[expression]) {
                self.lambda_writes(child, cutoff, writes);
            }
        }
    }
    fn lambda_block_writes(
        &self,
        statements: &[StmtId],
        cutoff: u32,
        writes: &mut Vec<(PathId, Option<ExprId>)>,
    ) {
        for &statement in statements {
            match &self.check.body.stmts[statement] {
                Stmt::Assign { place, value, .. } => {
                    if let Some(path) = self.write_paths[place.index()]
                        && self.visible(path, cutoff)
                    {
                        writes.push((path, None));
                    }
                    self.lambda_writes(*place, cutoff, writes);
                    self.lambda_writes(*value, cutoff, writes);
                }
                Stmt::Step { place, .. } => {
                    if let Some(path) = self.write_paths[place.index()]
                        && self.visible(path, cutoff)
                    {
                        writes.push((path, None));
                    }
                }
                Stmt::Expr(value) | Stmt::Drop(value) | Stmt::Bind { init: value, .. } => {
                    self.lambda_writes(*value, cutoff, writes)
                }
                Stmt::If {
                    cond,
                    then,
                    otherwise,
                } => {
                    self.lambda_writes(*cond, cutoff, writes);
                    self.lambda_block_writes(then, cutoff, writes);
                    if let Some(block) = otherwise {
                        self.lambda_block_writes(block, cutoff, writes);
                    }
                }
                Stmt::While { cond, body, .. } => {
                    self.lambda_writes(*cond, cutoff, writes);
                    self.lambda_block_writes(body, cutoff, writes);
                }
                Stmt::For {
                    over,
                    body,
                    in_place,
                    ..
                } => {
                    if *in_place
                        && let Some(path) = self.write_paths[over.index()]
                        && self.visible(path, cutoff)
                    {
                        writes.push((path, None));
                    }
                    self.lambda_writes(*over, cutoff, writes);
                    self.lambda_block_writes(body, cutoff, writes);
                }
                Stmt::CfgIf {
                    then, otherwise, ..
                } => {
                    self.lambda_block_writes(then, cutoff, writes);
                    self.lambda_block_writes(otherwise, cutoff, writes);
                }
            }
        }
    }
    fn backedge(&mut self, index: usize) {
        if self.live {
            self.graph_edge(self.current, self.loops[index].header);
            for i in 0..self.loops[index].phis.len() {
                let (path, phi) = self.loops[index].phis[i];
                self.flow.add_input(phi, self.environment[path]);
            }
        }
    }
    fn loop_body(
        &mut self,
        statement: StmtId,
        label: Option<Symbol>,
        cond: Option<ExprId>,
        body: &[StmtId],
    ) {
        let checkpoint = self.journal.len();
        let cutoff = self.check.spans.stmts[statement].start;
        let header = self.graph_block();
        if self.live {
            self.graph_edge(self.current, header);
        }
        self.current = header;
        let effect = self.effects.remove(&statement).unwrap_or_default();
        let mut changed: Vec<_> = effect.writes.into_iter().collect();
        if effect.calls {
            changed.extend(self.refined_shared.iter().copied());
        }
        changed.sort_unstable();
        changed.dedup();
        let mut phis = Vec::new();
        for path in changed {
            if !self.flow.values[self.environment[path]].rule.is_all() {
                let phi = self
                    .flow
                    .value(path, Rule::LoopPhi(vec![self.environment[path]]));
                self.set(path, phi);
                phis.push((path, phi));
            }
        }
        self.loops.push(Loop {
            label,
            checkpoint,
            cutoff,
            phis,
            breaks: Vec::new(),
            header,
        });
        let before_test = self.current;
        let parts = match cond {
            Some(cond) => self.test(cond),
            None => {
                let (yes, no) = self.split();
                Branches {
                    yes: Exit {
                        live: self.live,
                        block: yes,
                        changes: Vec::new(),
                    },
                    no: Exit {
                        live: self.live,
                        block: no,
                        changes: Vec::new(),
                    },
                }
            }
        };
        let base = self.journal.len();
        let initial_live = self.live;
        self.apply(&parts.no);
        if cond
            .is_some_and(|cond| matches!(self.check.body.exprs[cond], Expr::Lit(Lit::Bool(true))))
        {
            if self.expected.is_none() {
                self.flow.graph.blocks[before_test]
                    .succ
                    .retain(|next| *next != parts.no.block);
            }
            self.live = false;
        }
        let normal_exit = self.capture(checkpoint, cutoff);
        self.rollback(base);
        self.live = initial_live;
        self.apply(&parts.yes);
        self.block(body);
        let index = self.loops.len() - 1;
        self.backedge(index);
        let frame = self.loops.pop().expect("loop frame");
        let mut exits = frame.breaks;
        exits.push(normal_exit);
        self.rollback(checkpoint);
        self.live = initial_live;
        let joined = self.merge(&exits);
        self.apply(&joined);
    }
    fn block(&mut self, statements: &[StmtId]) {
        let mut run: Option<StmtId> = None;
        for &statement in statements {
            let old_suppressed = self.suppressed;
            if !self.live && !self.suppressed {
                if let Some(first) = run {
                    self.flow.unreachable[first.index()]
                        .as_mut()
                        .expect("unreachable run")
                        .end = self.check.spans.stmts[statement].end;
                } else {
                    self.flow.unreachable[statement.index()] =
                        Some(self.check.spans.stmts[statement]);
                    run = Some(statement);
                }
                self.suppressed = true;
            } else if self.live {
                run = None;
            }
            self.flow.suppressed[self.check.body.exprs.len() + statement.index()] = self.suppressed;
            self.stmt(statement);
            self.suppressed = old_suppressed;
        }
    }
    fn stmt(&mut self, statement: StmtId) {
        match self.check.body.stmts[statement].clone() {
            Stmt::Bind { pat, init, .. } => {
                self.expr(init);
                if let crate::Pat::Bind(local) = self.check.body.pats[pat] {
                    self.access(Access::Declare(local));
                }
                self.write_binding(pat, Some(init));
            }
            Stmt::Assign { place, op, value } => {
                self.expr(place);
                if op.is_some() {
                    self.start_access(place, None);
                }
                if op == Some(BinOp::Coalesce) {
                    let parts = self.coalesce_branches(place);
                    let missing = self.branch(&parts.no, u32::MAX, |this| {
                        this.expr(value);
                        this.start_access(place, None);
                        this.mark_store(place);
                        this.mark_write(place);
                        this.access(Access::Assign {
                            place,
                            replaces: false,
                        });
                        if let Some(path) = this.write_paths[place.index()] {
                            this.write_at(
                                path,
                                Some(value),
                                Some(Cause::Write(this.check.spans.stmts[statement])),
                            );
                        }
                    });
                    let joined = self.merge(&[parts.yes, missing]);
                    self.apply(&joined);
                } else if self.check.runs_foreign(place) {
                    self.expr(value);
                    self.mark_write(place);
                    self.call(None, place);
                } else {
                    self.expr(value);
                    self.start_access(place, None);
                    self.mark_store(place);
                    self.mark_write(place);
                    self.access(Access::Assign {
                        place,
                        replaces: op.is_none(),
                    });
                    if let Some(path) = self.write_paths[place.index()] {
                        self.write_at(
                            path,
                            Some(value),
                            Some(Cause::Write(self.check.spans.stmts[statement])),
                        );
                    }
                }
            }
            Stmt::Step { place, .. } => {
                self.expr(place);
                self.start_access(place, None);
                self.mark_store(place);
                self.mark_write(place);
                self.access(Access::Assign {
                    place,
                    replaces: false,
                });
                if let Some(path) = self.write_paths[place.index()] {
                    self.kill(path);
                    self.refine(path, self.flow.paths[path].all.without(0));
                }
            }
            Stmt::Expr(value) | Stmt::Drop(value) => self.expr(value),
            Stmt::If {
                cond,
                then,
                otherwise,
            } => {
                let parts = self.test(cond);
                let cutoff = self.check.spans.stmts[statement].start;
                let yes = self.branch(&parts.yes, cutoff, |this| this.block(&then));
                let no = self.branch(&parts.no, cutoff, |this| {
                    if let Some(block) = otherwise {
                        this.block(&block);
                    }
                });
                let joined = self.merge(&[yes, no]);
                self.apply(&joined);
            }
            Stmt::While { label, cond, body } => {
                self.loop_body(statement, label, Some(cond), &body)
            }
            Stmt::For {
                label,
                over,
                body,
                in_place,
                ..
            } => {
                self.expr(over);
                if in_place {
                    self.start_access(over, None);
                }
                if in_place && let Some(path) = self.write_paths[over.index()] {
                    self.kill(path);
                }
                self.loop_body(statement, label, None, &body);
            }
            Stmt::CfgIf {
                then, otherwise, ..
            } => {
                let (yes_block, no_block) = self.split();
                let start = Exit {
                    live: self.live,
                    block: yes_block,
                    changes: Vec::new(),
                };
                let cutoff = self.check.spans.stmts[statement].start;
                let yes = self.branch(&start, cutoff, |this| this.block(&then));
                let no_start = Exit {
                    block: no_block,
                    ..start
                };
                let no = self.branch(&no_start, cutoff, |this| this.block(&otherwise));
                let joined = self.merge(&[yes, no]);
                self.apply(&joined);
            }
        }
    }
    fn build(mut self) -> Flow {
        self.discover();
        self.expr(self.check.body.root);
        self.flow.completes = self.live;
        if let Some(shape) = self.expected {
            assert_eq!(
                self.next_block,
                self.flow.graph.blocks.len(),
                "typing must not remove control blocks"
            );
            assert_eq!(
                self.next_edge,
                self.flow.edges.len(),
                "typing must not remove source edges"
            );
            assert_eq!(
                self.flow.read_blocks, shape.reads,
                "typing must not move source reads"
            );
            assert_eq!(
                self.flow.write_blocks, shape.writes,
                "typing must not move source writes"
            );
            assert_eq!(
                self.live, shape.completes,
                "typing must not change completion"
            );
        }
        self.flow
    }
}
pub(super) fn expression_children(expression: &Expr) -> Short<ExprId> {
    match expression {
        Expr::Template(parts) => parts
            .iter()
            .filter_map(|part| {
                if let TemplatePart::Value(value) = part {
                    Some(*value)
                } else {
                    None
                }
            })
            .collect(),
        Expr::Member { receiver, .. }
        | Expr::Force(receiver)
        | Expr::Unary(_, receiver)
        | Expr::Await(receiver)
        | Expr::Spawn(receiver)
        | Expr::Try(receiver)
        | Expr::As {
            value: receiver, ..
        }
        | Expr::Is {
            value: receiver, ..
        } => Short::one(*receiver),
        Expr::Index {
            receiver, index, ..
        }
        | Expr::Binary(_, receiver, index)
        | Expr::Range {
            from: receiver,
            to: index,
            ..
        } => Short::two(*receiver, *index),
        Expr::Call { callee, args, .. }
        | Expr::New {
            class: callee,
            args,
            ..
        } => std::iter::once(*callee)
            .chain(args.iter().map(arg_expr))
            .collect(),
        Expr::Cond {
            cond,
            then,
            otherwise,
        } => Short::three(*cond, *then, *otherwise),
        Expr::Record(parts) => parts
            .iter()
            .filter_map(|part| match part {
                crate::RecordPart::Field { value, .. } | crate::RecordPart::Spread(value) => {
                    Some(*value)
                }
                _ => None,
            })
            .collect(),
        Expr::Array(parts) => parts
            .iter()
            .map(|part| match part {
                crate::ArrayPart::Item(value) | crate::ArrayPart::Spread(value) => *value,
            })
            .collect(),
        Expr::Lambda { body, .. } => Short::one(*body),
        Expr::Return(value) => value.iter().copied().collect(),
        Expr::Match { on, arms } => std::iter::once(*on)
            .chain(
                arms.iter()
                    .flat_map(|arm| arm.guard.iter().copied().chain(std::iter::once(arm.body))),
            )
            .collect(),
        _ => Short::default(),
    }
}

impl BodyCheck<'_, '_> {
    pub(super) fn prepare_control(&mut self) {
        assert!(
            self.typing.order.is_empty(),
            "resolve names and build the graph before expression typing"
        );
        self.resolve_body_names();
        let flow = Builder::new(self).build();
        self.control = Some(Control {
            graph: flow.graph,
            edges: flow.edges,
            shape: ControlShape {
                reads: flow.read_blocks,
                writes: flow.write_blocks,
                completes: flow.completes,
            },
        });
    }
    pub(super) fn run_narrow(&mut self) {
        let control = self
            .control
            .take()
            .expect("control graph precedes expression typing");
        let mut flow = Builder::with_control(self, Some(control)).build();
        flow.propagate(&self.out, &self.table.values, self.sigs);
        self.unreachable = flow.unreachable.iter().flatten().copied().collect();
        self.unreachable.sort_by_key(|span| span.start);
        for slot in 0..self.typing.contexts.len() {
            let context = &mut self.typing.contexts[slot];
            let changed = context.suppressed != flow.suppressed[slot];
            context.suppressed = flow.suppressed[slot];
            if slot >= self.body.exprs.len() {
                let span = flow.unreachable[slot - self.body.exprs.len()];
                let changed_run = context.unreachable_statement != span.is_some() || span.is_some();
                context.unreachable_statement = span.is_some();
                if let Some(span) = span {
                    self.typing.unreachable.insert(slot, span);
                }
                if changed || changed_run {
                    self.typing.enqueue(slot);
                }
            } else if changed || flow.reads[slot].is_some() {
                self.typing.enqueue(slot);
                if flow.reads[slot].is_some() {
                    self.typing.changed(slot);
                }
            }
        }
        self.out.shared = std::mem::take(&mut flow.shared_locals);
        self.flow = Some(flow);
        // Initial optimistic typing precedes the first RHS-driven write facts.
        self.settle_nodes();
        self.flow.as_mut().expect("flow graph").start_writes();
        loop {
            let reads = self.flow.as_mut().expect("flow graph").propagate(
                &self.out,
                &self.table.values,
                self.sigs,
            );
            for expression in reads {
                self.typing.enqueue(expression.index());
                self.typing.changed(expression.index());
            }
            if self.typing.pending.is_empty() {
                break;
            }
            self.settle_nodes();
        }
        self.collect_facts();
        let flow = self.flow.as_ref().expect("settled flow graph");
        for (id, _) in self.body.exprs.iter() {
            self.out.store_narrowed[id] = flow.store_reads[id.index()]
                .is_some_and(|value| !flow.values[value].cases.has_null());
            let ty = match self.table.values[self.out.exprs[id]] {
                TypeData::Optional(inner) => inner,
                _ => self.out.exprs[id],
            };
            if let TypeData::Named(def, _) = self.table.values[ty]
                && let DefKind::Enum { variants, .. } = &self.sigs.defs[&def].kind
                && let Some(possible) = flow.possible_variants(id)
                && let [name] = possible.as_slice()
                && let Some(index) = variants
                    .iter()
                    .position(|variant| variant.name.as_ref() == *name)
            {
                self.out.narrowed_variants.insert(id, index as u32);
            }
        }
        self.add_flow_notes();
        self.check_payload_accesses();
        if matches!(self.body.exprs[self.body.root], Expr::Block(_)) {
            let completes = self.flow.as_ref().expect("flow graph").completes;
            let ty = self.table.put(if completes {
                TypeData::Void
            } else {
                TypeData::Never
            });
            self.out.exprs[self.body.root] = ty;
            self.out.uncoerced[self.body.root] = ty;
        }
    }
    fn add_flow_notes(&mut self) {
        let codes = [
            "optional-member",
            "optional-operand",
            "optional-compare",
            "type-mismatch",
            "payload-needs-narrowing",
        ]
        .map(|name| crate::diag::row(name).0);
        if !(self.diagnostics.iter()).any(|diagnostic| codes.contains(&diagnostic.code)) {
            return;
        }
        let flow = self.flow.as_ref().expect("settled flow graph");
        let ended = flow.ended_facts(&self.out, &self.table.values, self.sigs);
        let expressions: FxHashMap<_, _> = self
            .spans
            .exprs
            .iter()
            .map(|(id, span)| (*span, id))
            .collect();
        let mut notes = Vec::new();
        let mut rows = Vec::new();
        for (index, diagnostic) in self.diagnostics.entries.iter().enumerate() {
            let Some(diagnostic) = diagnostic else {
                continue;
            };
            if !codes.contains(&diagnostic.code) {
                continue;
            }
            let Some(&expression) = expressions.get(&diagnostic.span) else {
                continue;
            };
            let operand = match self.body.exprs[expression] {
                Expr::Member { receiver, .. }
                    if diagnostic.code == crate::diag::row("optional-member").0 =>
                {
                    receiver
                }
                Expr::Unary(_, value) => value,
                _ => expression,
            };
            let Some(version) = flow.reads[operand.index()] else {
                continue;
            };
            let Some((test, cause)) = ended[version] else {
                continue;
            };
            let note = match cause {
                Cause::Write(write) => format!(
                    "The test on line {} ends at the assignment on line {}.",
                    self.hir.lines.line(test.start) + 1,
                    self.hir.lines.line(write.start) + 1
                ),
                Cause::Taken(_) => continue,
                Cause::Call(call) => {
                    let root = match flow.paths[flow.values[version].path].root {
                        Root::Local(local) => self.name(self.body.locals[local].name),
                        Root::Global(def) => &self.sigs.defs[&def].name,
                    };
                    match self.body.exprs[call] {
                        // The row `ts-narrow-lost`: the note is the whole message.
                        Expr::Call { callee, .. }
                            if matches!(
                                flow.paths[flow.values[version].path].root,
                                Root::Global(_)
                            ) =>
                        {
                            rows.push((
                                index,
                                format!(
                                    "`{root}` can change in the call to `{}`. Take a `const` first: `const user = {root} ?? return`.",
                                    self.text(callee)
                                ),
                            ));
                            continue;
                        }
                        Expr::Call { callee, .. } => format!(
                            "`{root}` can change in the call to `{}`. Take a `const` first: `const user = {root} ?? return`",
                            self.text(callee)
                        ),
                        _ => {
                            if let Some(Res::Def(def)) = self.out.res[call] {
                                format!(
                                    "When `{}` is first used, its initializer runs and can change `{root}`.",
                                    self.sigs.defs[&def].name
                                )
                            } else if let Some((FnKey::Default(def, field), _)) =
                                self.calls.iter().find(|(key, span)| {
                                    matches!(key, FnKey::Default(..))
                                        && *span == self.spans.exprs[call]
                                })
                                && let DefKind::Record { fields, .. } = &self.sigs.defs[def].kind
                            {
                                format!(
                                    "The default of the field `{}` runs here and can change `{root}`.",
                                    fields[*field as usize].name
                                )
                            } else {
                                continue;
                            }
                        }
                    }
                }
            };
            notes.push((index, note));
        }
        for (index, message) in rows {
            let diagnostic = self.diagnostics.entries[index]
                .as_mut()
                .expect("live diagnostic");
            diagnostic.message = message;
            diagnostic.fixes.clear();
        }
        for (index, note) in notes {
            self.diagnostics.entries[index]
                .as_mut()
                .expect("live diagnostic")
                .notes
                .push(note);
        }
    }
    /// A payload field changes only while its value holds the variant of the test. The value, an index and the
    /// other arguments run before the access and can end that fact (section 7.2, rule 4).
    fn check_payload_accesses(&mut self) {
        let flow = self.flow.as_ref().expect("settled flow graph");
        let accesses = flow.ended_accesses(&self.out, self.sigs);
        if accesses.is_empty() {
            return;
        }
        let ended = flow.ended_facts(&self.out, &self.table.values, self.sigs);
        let accesses: Vec<_> = accesses
            .into_iter()
            .map(|(member, version)| (member, ended[version]))
            .collect();
        for (member, ended) in accesses {
            let Expr::Member { receiver, name, .. } = self.body.exprs[member] else {
                unreachable!("a member of a place")
            };
            let Some(Res::Payload(def, variant, _)) = self.out.res[member] else {
                unreachable!("a payload field")
            };
            let DefKind::Enum { variants, .. } = &self.sigs.defs[&def].kind else {
                unreachable!("an enum")
            };
            let variant = variants[variant as usize].name.clone();
            let place = self.text(receiver).to_string();
            let source = match ended {
                Some((_, Cause::Taken(callee))) => {
                    format!("in the call to `{}`", self.text(callee))
                }
                Some((_, Cause::Call(call))) => match self.body.exprs[call] {
                    Expr::Call { callee, .. } | Expr::New { class: callee, .. } => {
                        format!("in the call to `{}`", self.text(callee))
                    }
                    Expr::Await(_) => "in the `await`".into(),
                    Expr::Record(_) => {
                        "in the default of a field that the literal leaves out".into()
                    }
                    Expr::Name(_) | Expr::Member { .. } => format!("in `{}`", self.text(call)),
                    _ => "in the code".into(),
                },
                _ => "in the code".into(),
            };
            let message = Self::payload_needs_narrowing(self.name(name), &variant, &place);
            let mut error = diag("payload-needs-narrowing", self.spans.exprs[member], message);
            error.notes.push(format!("`{place}` can change {source}, which runs before this access. Put its value in a `const` first, and then test `{place}` again."));
            self.diagnostics.push(error);
        }
    }
    pub(super) fn finish_flow_graph(&mut self) {
        let mut flow = self.flow.take().expect("settled flow graph");
        for (_, old) in self.out.cfg.blocks.iter() {
            for event in &old.events {
                let blocks = if event.kind == EventKind::Write {
                    &flow.write_blocks
                } else {
                    &flow.read_blocks
                };
                if let Some(block) = blocks[event.expr.index()] {
                    flow.graph.blocks[block].events.push(*event);
                }
            }
        }
        self.out.cfg = flow.graph;
    }
    /// The locals that are not `null` at the place that the editor asks for.
    pub(super) fn present(&self) -> Vec<LocalId> {
        let Some(flow) = &self.flow else {
            return Vec::new();
        };
        (flow.paths.iter().zip(&flow.at_place))
            .filter(|(path, value)| path.tracked && !flow.values[**value].cases.has_null())
            .filter_map(|(path, _)| match (path.root, path.parent) {
                (Root::Local(local), None) => Some(local),
                _ => None,
            })
            .collect()
    }
    pub(super) fn narrowed_type(&mut self, expression: ExprId, ty: TypeId) -> TypeId {
        self.out.narrowed[expression] = false;
        if self
            .flow
            .as_ref()
            .is_some_and(|flow| flow.non_null(expression))
            && let TypeData::Optional(inner) = self.table.values[ty]
        {
            self.out.narrowed[expression] = true;
            inner
        } else {
            ty
        }
    }
    pub(super) fn flow_type_changed(&mut self, expression: ExprId) {
        if let Some(flow) = &mut self.flow {
            flow.type_changed(expression);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_and_optional_index_effects_feed_loop_backedges() {
        // Source constructors and indexing have later owners. Exercise their
        // canonical HIR with the same resolved paths and declared argument modes.
        for (constructor, mutating) in [(true, true), (true, false), (false, true), (false, false)]
        {
            let (mut hir, sigs, mut typed) = super::super::tests::checked(
                "fn clear(value: int?): int { return value ?? 0 }; fn ignore(value: int): int { return value }; export fn run(flag: bool) { let value: int? = 1; while (flag) { print(value + 1); _ = ignore?.(clear(value)) } }",
            );
            let (item, source_item) = hir.items.iter().last().unwrap();
            let ItemKind::Fn { body, .. } = source_item.kind else {
                panic!("function")
            };
            let error = typed
                .types
                .iter()
                .find(|(_, ty)| **ty == TypeData::Error)
                .unwrap()
                .0;
            let original = std::mem::replace(
                &mut typed.bodies[body],
                empty_body(&hir.bodies[body], error),
            );
            let source = &mut hir.bodies[body];
            let mut read = None;
            for index in 0..source.exprs.len() {
                let id = ExprId::new(index);
                match source.exprs[id].clone() {
                    Expr::Binary(BinOp::Add, value, _) => read = Some(value),
                    Expr::Call {
                        callee,
                        mut args,
                        type_args,
                        ..
                    } => {
                        let Expr::Name(name) = source.exprs[callee] else {
                            continue;
                        };
                        if hir.names.name(name) == "clear" {
                            if mutating {
                                args[0] = Arg::Mut(arg_expr(&args[0]));
                            }
                            source.exprs[id] = if constructor {
                                Expr::New {
                                    type_args: Vec::new(),
                                    class: callee,
                                    args,
                                }
                            } else {
                                Expr::Call {
                                    callee,
                                    args,
                                    optional: false,
                                    type_args,
                                }
                            };
                        } else if !constructor && hir.names.name(name) == "ignore" {
                            source.exprs[id] = Expr::Index {
                                receiver: callee,
                                index: arg_expr(&args[0]),
                                optional: true,
                            };
                        }
                    }
                    _ => {}
                }
            }
            let mut table = Table::default();
            for (id, ty) in typed.types.iter() {
                assert_eq!(table.put(ty.clone()), id);
            }
            let void = table.put(TypeData::Void);
            let globals = FxHashMap::default();
            let flags = initializer_flags(hir.file, &hir);
            let mut checker = BodyCheck::new(
                hir.file,
                &hir,
                &hir.bodies[body],
                &hir.index.bodies[body],
                &sigs,
                &globals,
                &flags,
                &mut table,
                void,
                false,
                Some(item),
            );
            checker.out = original;
            let mut flow = Builder::new(&checker).build();
            flow.propagate(&checker.out, &checker.table.values, checker.sigs);
            flow.start_writes();
            flow.propagate(&checker.out, &checker.table.values, checker.sigs);
            assert_eq!(
                flow.non_null(read.unwrap()),
                !mutating,
                "only a mutating argument kills the fact on the backedge; constructor={constructor}"
            );
        }
    }

    /// Types 8.3, rule 4: a write says only whether the value can be `null`.
    #[test]
    fn a_write_starts_no_fact_about_the_variant() {
        let source = r#"
            enum Stage { Won(amount: int), Lost(reason: string), Empty }
            export fn run(input: Stage) {
                let known: Stage = .Won(3)
                print(known.amount)
                let maybe: Stage? = input
                if (maybe is .Won) {
                    const saved = maybe
                    maybe = .Lost("changed")
                    print(saved.amount)
                    print(maybe.reason)
                    print(match (maybe) { .Won(_) => 1, .Lost(_) => 2, .Empty => 3 })
                }
            }
        "#;
        let (_, _, typed) = super::super::tests::checked(source);
        let errors: Vec<_> = typed
            .diagnostics
            .iter()
            .filter(|d| d.severity == canoa_base::Severity::Error)
            .map(|d| &source[d.span.start as usize..d.span.end as usize])
            .collect();
        assert_eq!(errors, ["known.amount", "saved.amount", "maybe.reason"]);
    }

    #[test]
    fn nested_payload_domains_retain_their_tags() {
        let source = r#"
            enum A { Yes(number: int), No }
            enum B { Other, Fine(number: int) }
            enum Envelope { First(value: A), Second(value: B), Empty }
            enum Chain { More(value: int, next: Chain?), End }
            type Box = { stage: A }
            export fn recursive(chain: Chain): int {
                if (chain is .More) {
                    const next = chain.next
                    if (next is .More) { return chain.value + next.value }
                }
                return 0
            }
            export fn run(envelope: Envelope, original: Box, replacement: Box) {
                if (envelope is .First && envelope.value is .Yes) {
                    print(envelope.value.number)
                }
                if (envelope is .Second && envelope.value is .Fine) {
                    print(envelope.value.number)
                }
                let box = original
                if (box.stage is .Yes) {
                    print(box.stage.number)
                    box = replacement
                    _ = box
                }
            }
        "#;
        let (_, _, typed) = super::super::tests::checked(source);
        assert!(
            typed
                .diagnostics
                .iter()
                .all(|d| d.severity != canoa_base::Severity::Error),
            "{:?}",
            typed.diagnostics
        );
    }

    #[test]
    fn a_lambda_starts_again_only_the_variables_that_can_change() {
        super::super::tests::with_body_checker(
            "fn one(f: (v: int) => int): int { return f(1) }; \
             export fn run(n: int?) { let t: int? = n; const a = n; const b = n; const f = (x: int) => x + (a ?? 1); \
             if (t != null && b != null) { print(one((x) => f(x) + b)) } }",
            |checker| {
                let mut builder = Builder::new(checker);
                builder.discover();
                let names: Vec<_> = (builder.mutable_paths.iter())
                    .map(|&path| match builder.flow.paths[path].root {
                        Root::Local(local) => checker.name(checker.body.locals[local].name),
                        Root::Global(_) => "",
                    })
                    .collect();
                assert_eq!(names, ["t"]);
            },
        );
    }

    /// The time of a chain of names grows with its length: four times the names take less than eight times as long.
    #[test]
    #[allow(clippy::disallowed_methods, clippy::disallowed_types)] // The test reads the clock.
    fn a_chain_of_names_keeps_its_variants_in_linear_time() {
        let time = |names: usize| {
            let mut source = String::from(
                "enum Stage { Won(amount: int), Lost }\nexport fn run(input: Stage?): int {\n  const a0 = input\n",
            );
            for index in 1..names {
                source += &format!("  const a{index} = a{}\n", index - 1);
            }
            let last = names - 1;
            source +=
                &format!("  if (a{last} is .Won) {{ return a{last}.amount }}\n  return 0\n}}\n");
            let start = std::time::Instant::now();
            let (_, _, typed) = super::super::tests::checked(&source);
            assert!(
                (typed.diagnostics.iter()).all(|d| d.severity != canoa_base::Severity::Error),
                "{:?}",
                typed.diagnostics
            );
            start.elapsed()
        };
        let best = |names| (0..3).map(|_| time(names)).min().expect("three runs");
        let (short, long) = (best(200), best(800));
        assert!(long < short * 8, "{short:?} {long:?}");
    }

    #[test]
    fn variant_sets_cross_word_boundaries_without_losing_null_or_variants() {
        let all = Cases::all(132);
        let non_null = all.without(0);
        let mut joined = all.only(65);
        joined.grow(&all.only(131));
        joined.grow(&all.only(0));
        assert!(joined.has_null());
        assert_eq!(joined.intersect(&non_null), {
            let mut expected = all.only(65);
            expected.grow(&all.only(131));
            expected
        });
        assert_eq!(all.words().last(), Some(15));
    }
}
