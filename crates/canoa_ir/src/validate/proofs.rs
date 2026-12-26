//! V5 for the implemented IR forms. TYP9(1) also establishes presence at a
//! nonoptional assignment/declaration; decisions take precedence over the
//! shorter list of examples in the V5 row.
use super::require;
use crate::*;
use canoa_base::{FxHashMap, FxHashSet, IdVec, Idx};

type Path = usize;
type Version = usize;
const UNKNOWN: Version = 0;
const PRESENT: Version = 1;
struct Value {
    nullable: bool,
    threshold: usize,
    bad_inputs: usize,
    users: Vec<Version>,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Part {
    Field(u32),
    Variant(u32),
    NotVariant(u32),
    Payload(u32, u32),
    Equivalent(Path),
}
#[derive(Default)]
struct Effect {
    writes: FxHashMap<Path, bool>,
    // None: no call; Some(Some(root)): only that root's initializer; Some(None): any call.
    calls: Option<Option<Root>>,
    order: usize,
}
struct Node {
    root: Root,
    parent: Option<Path>,
    field: Option<Part>,
    children: Vec<Path>,
    shared: bool,
}
#[derive(Clone)]
struct Exit {
    live: bool,
    changes: Vec<(Path, Version)>,
}
struct Branches {
    yes: Exit,
    no: Exit,
}
struct Loop {
    is_loop: bool,
    label: Option<LabelId>,
    checkpoint: usize,
    depth: usize,
    breaks: Vec<Exit>,
    phis: Vec<(Path, Version)>,
}
fn ends_proofs(ir: &FileIr, call: &Call) -> bool {
    ir.ends_proofs(call, |item| match item {
        ItemRef::Own(id) => matches!(ir.items[id.index()].kind, ItemKind::Derived(_)),
        ItemRef::Other(id) => matches!(ir.others[id].kind, OtherKind::Derived(_)),
    })
}
/// Whether the item is a binding whose initializer can run code of the program (TYP9, point 4).
fn active(ir: &FileIr, item: &Item) -> bool {
    let ItemKind::State(StateCell {
        init: StateInit::Lazy(body),
        ..
    }) = &item.kind
    else {
        return false;
    };
    let mut found = false;
    walk::each_expr(body, &mut |value| {
        found |= match &value.kind {
            ExprKind::Call(call) => ends_proofs(ir, call),
            ExprKind::Use { place, .. } => matches!(place.root, Root::State(_)),
            ExprKind::Await(_) | ExprKind::Foreign(_) | ExprKind::ToCanoa(_) => true,
            _ => false,
        }
    });
    found
}
struct Proofs<'a> {
    ir: &'a FileIr,
    /// For each item: it is a binding whose first use can run code of the program.
    active: &'a [bool],
    locals: &'a IdVec<LocalId, Local>,
    roots: FxHashMap<Root, Path>,
    fields: FxHashMap<(Path, Part), Path>,
    /// The equal pairs of paths with their token, by the root of each end.
    equivalents: FxHashMap<Root, Vec<(Path, Path, Path)>>,
    nodes: Vec<Node>,
    present: Vec<Version>,
    values: Vec<Value>,
    requirements: Vec<(Version, Origin)>,
    journal: Vec<(Path, Version)>,
    shared: FxHashSet<Path>,
    live: bool,
    depth: usize,
    local_depth: Vec<usize>,
    local_order: Vec<usize>,
    order: usize,
    effects: FxHashMap<usize, Effect>,
    discovering: Vec<usize>,
    loops: Vec<Loop>,
}
impl<'a> Proofs<'a> {
    fn new(ir: &'a FileIr, locals: &'a IdVec<LocalId, Local>) -> Self {
        Self {
            ir,
            active: &[],
            locals,
            roots: FxHashMap::default(),
            fields: FxHashMap::default(),
            equivalents: FxHashMap::default(),
            nodes: Vec::new(),
            present: Vec::new(),
            values: vec![
                Value {
                    nullable: true,
                    threshold: 1,
                    bad_inputs: 0,
                    users: Vec::new(),
                },
                Value {
                    nullable: false,
                    threshold: 1,
                    bad_inputs: 0,
                    users: Vec::new(),
                },
            ],
            requirements: Vec::new(),
            journal: Vec::new(),
            shared: FxHashSet::default(),
            live: true,
            depth: 0,
            local_depth: vec![0; locals.len()],
            local_order: vec![0; locals.len()],
            order: 0,
            effects: FxHashMap::default(),
            discovering: Vec::new(),
            loops: Vec::new(),
        }
    }
    fn is_let(&self, reference: ItemRef) -> bool {
        match reference {
            ItemRef::Own(id) => match &self.ir.items[id.index()].kind {
                ItemKind::State(cell) => cell.is_let,
                _ => unreachable!("V3 checked the state reference"),
            },
            ItemRef::Other(id) => match self.ir.others[id].kind {
                OtherKind::State { is_let, .. } => is_let,
                _ => unreachable!("V3 checked the state reference"),
            },
        }
    }
    /// Whether the first use of the binding can run code of the program (TYP9, point 4).
    fn runs_code(&self, reference: ItemRef) -> bool {
        match reference {
            ItemRef::Own(id) => self.active.get(id.index()).copied().unwrap_or(true),
            ItemRef::Other(id) => match self.ir.others[id].kind {
                OtherKind::State {
                    constant, literal, ..
                } => !constant && !literal,
                _ => unreachable!("V3 checked the state reference"),
            },
        }
    }
    fn root(&mut self, root: Root) -> Path {
        if let Some(&path) = self.roots.get(&root) {
            return path;
        }
        let shared = match root {
            Root::State(reference) => self.is_let(reference),
            Root::Local(_) => matches!(self.ir.types[self.root_type(root)], Type::Cell(_)),
        };
        let path = self.nodes.len();
        self.nodes.push(Node {
            root,
            parent: None,
            field: None,
            children: Vec::new(),
            shared,
        });
        self.present.push(UNKNOWN);
        self.roots.insert(root, path);
        path
    }
    fn copied_path(&mut self, value: &Expr) -> Option<Path> {
        let value = in_cell(value);
        let ExprKind::Use { place, .. } = &value.kind else {
            return None;
        };
        place
            .steps
            .iter()
            .all(|step| {
                !matches!(
                    step,
                    Step::Unwrap { proved: false } | Step::Index { .. } | Step::Entry { .. }
                )
            })
            .then(|| self.path(place))
    }
    // Equality of snapshots is a journaled fact, so a later test can refine
    // either path only while neither value has changed.
    fn discover_copy(&mut self, dest: Path, value: &Expr) {
        // State destination evaluation can initialize another cell after the
        // value read. Local snapshots have no such intervening effects.
        if !matches!(self.nodes[dest].root, Root::Local(_)) {
            return;
        }
        let Some(source) = self.copied_path(value) else {
            return;
        };
        self.equivalence(dest, source);
    }
    /// A view binding of a pattern names a part of the subject (values-and-ownership, section 4.1), so a fact
    /// of either holds for the other while neither changes.
    fn discover_views(&mut self, pattern: &Pattern, path: Path) {
        match pattern {
            Pattern::Bind {
                local,
                mark: BindMark::View,
            } => {
                let dest = self.root(Root::Local(*local));
                self.equivalence(dest, path);
            }
            Pattern::Variant {
                variant,
                payload: Some(parts),
            } => {
                for (index, part) in parts.iter().enumerate() {
                    let child = self.member(path, Part::Payload(*variant, index as u32));
                    self.discover_views(part, child);
                }
            }
            Pattern::Tuple(parts) => {
                for (index, part) in parts.iter().enumerate() {
                    let child = self.field(path, index as u32);
                    self.discover_views(part, child);
                }
            }
            Pattern::Record(fields) => {
                for (index, part) in fields {
                    let child = self.field(path, *index);
                    self.discover_views(part, child);
                }
            }
            _ => {}
        }
    }
    fn equivalence(&mut self, dest: Path, source: Path) {
        if self.within(source, dest)
            || self.within(dest, source)
            || (self.fields).contains_key(&(dest, Part::Equivalent(source)))
        {
            return;
        }
        self.pair(dest, source);
    }
    fn pair(&mut self, dest: Path, source: Path) -> Path {
        let token = self.member(dest, Part::Equivalent(source));
        self.nodes[token].shared = [dest, source]
            .into_iter()
            .any(|path| self.nodes[path].shared);
        let (a, b) = (self.nodes[dest].root, self.nodes[source].root);
        for root in std::iter::once(a).chain((b != a).then_some(b)) {
            let pairs = self.equivalents.entry(root).or_default();
            pairs.push((dest, source, token));
        }
        token
    }
    /// The equal pairs with an end under the root of `path`.
    fn pairs(&self, path: Path) -> &[(Path, Path, Path)] {
        let pairs = self.equivalents.get(&self.nodes[path].root);
        pairs.map_or(&[], Vec::as_slice)
    }
    fn within(&self, path: Path, ancestor: Path) -> bool {
        // A part has a higher number than the path that it is a part of.
        let mut at = Some(path);
        while let Some(path) = at.filter(|&path| path > ancestor) {
            at = self.nodes[path].parent;
        }
        at == Some(ancestor)
    }
    fn suffix(&self, mut path: Path, ancestor: Path) -> Option<Vec<Part>> {
        let mut suffix = Vec::new();
        while path != ancestor {
            suffix.push(self.nodes[path].field?);
            path = self.nodes[path].parent?;
        }
        suffix.reverse();
        Some(suffix)
    }
    fn affected(&self, path: Path, keep_root: bool) -> Vec<Path> {
        let mut paths = self.descendants(path);
        if keep_root {
            paths.retain(|child| *child != path);
        }
        paths.extend(self.pairs(path).iter().filter_map(|&(a, b, token)| {
            [a, b]
                .into_iter()
                .any(|endpoint| {
                    (self.within(endpoint, path) && (endpoint != path || !keep_root))
                        || self.within(path, endpoint)
                })
                .then_some(token)
        }));
        paths
    }
    fn equivalent_paths(&mut self, path: Path) -> Vec<(Path, Version)> {
        let mut paths = vec![(path, PRESENT)];
        let mut seen = FxHashSet::from_iter([path]);
        let mut at = 0;
        while at < paths.len() {
            let (path, proof) = paths[at];
            for pair in 0..self.pairs(path).len() {
                let (a, b, token) = self.pairs(path)[pair];
                if self.present[token] == UNKNOWN {
                    continue;
                }
                for (source, dest) in [(a, b), (b, a)] {
                    let Some(suffix) = self.suffix(path, source) else {
                        continue;
                    };
                    let other = suffix
                        .into_iter()
                        .try_fold(dest, |at, part| self.fields.get(&(at, part)).copied());
                    let Some(other) = other else { continue };
                    if seen.insert(other) {
                        let valid = self.value(&[proof, self.present[token]]);
                        paths.push((other, valid));
                    }
                }
            }
            at += 1;
        }
        paths
    }
    /// Adds what a test or a pattern proves in a branch. The facts that stood before stay: where they contradict the
    /// new one, the branch never runs.
    fn establish(&mut self, path: Path, part: Option<Part>) {
        for (other, equivalent) in self.equivalent_paths(path) {
            let target = part.map_or(other, |part| self.member(other, part));
            if self.present[target] != PRESENT {
                self.set(target, equivalent);
            }
        }
    }
    fn field(&mut self, parent: Path, field: u32) -> Path {
        self.member(parent, Part::Field(field))
    }
    fn member(&mut self, parent: Path, field: Part) -> Path {
        if let Some(&path) = self.fields.get(&(parent, field)) {
            return path;
        }
        let path = self.nodes.len();
        self.nodes.push(Node {
            root: self.nodes[parent].root,
            parent: Some(parent),
            field: Some(field),
            children: Vec::new(),
            shared: self.nodes[parent].shared,
        });
        self.present.push(UNKNOWN);
        self.fields.insert((parent, field), path);
        self.nodes[parent].children.push(path);
        path
    }
    fn root_type(&self, root: Root) -> TypeId {
        match root {
            Root::Local(local) => self.locals[local].ty,
            Root::State(reference) => match reference {
                ItemRef::Own(item) => {
                    let ItemKind::State(cell) = &self.ir.items[item.index()].kind else {
                        unreachable!()
                    };
                    cell.ty
                }
                ItemRef::Other(item) => {
                    let OtherKind::State { ty, .. } = self.ir.others[item].kind else {
                        unreachable!()
                    };
                    ty
                }
            },
        }
    }
    // Register every token during discovery so snapshots and loop phis see
    // negative proofs as well as explicit positive tests.
    fn variant_paths(&mut self, path: Path, ty: TypeId) {
        for variant in 0..self.ir.enum_variants(ty).expect("enum").len() as u32 {
            self.member(path, Part::Variant(variant));
            self.member(path, Part::NotVariant(variant));
        }
    }
    fn path(&mut self, place: &Place) -> Path {
        let mut path = self.root(place.root);
        let mut ty = self.root_type(place.root);
        for step in &place.steps {
            if matches!(step, Step::Index { .. } | Step::Entry { .. }) {
                break;
            }
            match step {
                Step::Field(field) | Step::Elem(field) => path = self.field(path, *field),
                Step::Payload { variant, field } => {
                    self.variant_paths(path, ty);
                    path = self.member(path, Part::Payload(*variant, *field));
                }
                _ => {}
            }
            ty = self.ir.projected_type(ty, std::slice::from_ref(step));
        }
        path
    }
    fn stable(&mut self, expr: &Expr) -> Option<Path> {
        match &expr.kind {
            ExprKind::Use {
                place,
                how: Use::Read,
            } if place.steps.iter().all(|step| {
                !matches!(
                    step,
                    Step::Unwrap { proved: false } | Step::Index { .. } | Step::Entry { .. }
                )
            }) =>
            {
                Some(self.path(place))
            }
            _ => None,
        }
    }
    fn visible(&self, path: Path, depth: usize) -> bool {
        match self.nodes[path].root {
            Root::Local(local) => self.local_depth[local.index()] <= depth,
            _ => true,
        }
    }
    fn set(&mut self, path: Path, present: Version) {
        if self.present[path] != present {
            self.journal.push((path, self.present[path]));
            self.present[path] = present;
            if self.nodes[path].shared {
                if present != UNKNOWN {
                    self.shared.insert(path);
                } else {
                    self.shared.remove(&path);
                }
            }
        }
    }
    fn rollback(&mut self, checkpoint: usize) {
        while self.journal.len() > checkpoint {
            let (path, present) = self.journal.pop().expect("proof journal");
            self.present[path] = present;
            if self.nodes[path].shared {
                if present != UNKNOWN {
                    self.shared.insert(path);
                } else {
                    self.shared.remove(&path);
                }
            }
        }
    }
    fn capture(&self, checkpoint: usize, depth: usize) -> Exit {
        let mut seen = FxHashSet::default();
        Exit {
            live: self.live,
            changes: self.journal[checkpoint..]
                .iter()
                .filter_map(|&(path, before)| {
                    (seen.insert(path) && self.visible(path, depth) && before != self.present[path])
                        .then_some((path, self.present[path]))
                })
                .collect(),
        }
    }
    fn apply(&mut self, exit: &Exit) {
        self.live = exit.live;
        for &(path, present) in &exit.changes {
            self.set(path, present);
        }
    }
    fn branch(&mut self, start: &Exit, run: impl FnOnce(&mut Self)) -> Exit {
        let checkpoint = self.journal.len();
        let live = self.live;
        let depth = self.depth;
        self.apply(start);
        run(self);
        let exit = self.capture(checkpoint, depth);
        self.rollback(checkpoint);
        self.live = live;
        exit
    }
    fn merge(&mut self, exits: &[Exit]) {
        let exits: Vec<_> = exits.iter().filter(|exit| exit.live).collect();
        self.live = !exits.is_empty();
        let mut paths = FxHashSet::default();
        let maps: Vec<FxHashMap<_, _>> = exits
            .iter()
            .map(|exit| {
                paths.extend(exit.changes.iter().map(|(path, _)| *path));
                exit.changes.iter().copied().collect()
            })
            .collect();
        for path in paths {
            let mut seen = FxHashSet::default();
            let inputs: Vec<_> = maps
                .iter()
                .map(|map| map.get(&path).copied().unwrap_or(self.present[path]))
                .filter(|value| seen.insert(*value))
                .collect();
            let present = if inputs.contains(&UNKNOWN) {
                UNKNOWN
            } else if inputs.len() == 1 {
                inputs[0]
            } else {
                self.value(&inputs)
            };
            self.set(path, present);
        }
    }
    fn value(&mut self, inputs: &[Version]) -> Version {
        let id = self.values.len();
        self.values.push(Value {
            nullable: false,
            threshold: 1,
            bad_inputs: 0,
            users: Vec::new(),
        });
        for &input in inputs {
            self.values[input].users.push(id);
        }
        id
    }
    fn require_variant(&mut self, path: Option<Path>, ty: TypeId, variant: u32, origin: Origin) {
        require(path.is_some(), "V5", origin);
        if !self.live {
            return;
        }
        let path = path.expect("stable variant path");
        let tag = self.member(path, Part::Variant(variant));
        let variants = self.ir.enum_variants(ty).expect("validated enum").len();
        let exclusions: Vec<_> = (0..variants as u32)
            .filter(|other| *other != variant)
            .map(|other| {
                let excluded = self.member(path, Part::NotVariant(other));
                self.present[excluded]
            })
            .collect();
        // A positive test or exclusion of every other case suffices. A proof
        // is invalid only when both alternatives receive an unknown input.
        let remaining = self.value(&exclusions);
        let either = self.value(&[self.present[tag], remaining]);
        self.values[either].threshold = 2;
        self.requirements.push((either, origin));
    }
    fn variant_facts(&mut self, path: Path, ty: TypeId, variant: u32) {
        for other in 0..self.ir.enum_variants(ty).expect("enum").len() as u32 {
            let part = if other == variant {
                Part::Variant(other)
            } else {
                Part::NotVariant(other)
            };
            self.establish(path, Some(part));
        }
    }
    fn require_present(&mut self, path: Option<Path>, origin: Origin) {
        require(path.is_some(), "V5", origin);
        // Code after a call that never returns proves nothing: it does not run.
        if self.live {
            self.requirements
                .push((self.present[path.expect("stable proof path")], origin));
        }
    }
    fn finish(self) {
        let mut values = self.values;
        let mut pending = std::collections::VecDeque::from([UNKNOWN]);
        while let Some(value) = pending.pop_front() {
            for i in 0..values[value].users.len() {
                let user = values[value].users[i];
                if !values[user].nullable {
                    values[user].bad_inputs += 1;
                    if values[user].bad_inputs >= values[user].threshold {
                        values[user].nullable = true;
                        pending.push_back(user);
                    }
                }
            }
        }
        for (value, origin) in self.requirements {
            require(!values[value].nullable, "V5", origin);
        }
    }
    fn backedge(&mut self, index: usize) {
        if self.live {
            for &(path, phi) in &self.loops[index].phis {
                let value = self.present[path];
                if value != phi {
                    self.values[value].users.push(phi);
                }
            }
        }
    }
    fn descendants(&self, path: Path) -> Vec<Path> {
        let mut paths = vec![path];
        let mut index = 0;
        while index < paths.len() {
            paths.extend(&self.nodes[paths[index]].children);
            index += 1;
        }
        paths
    }
    fn kill(&mut self, path: Path, keep_root: bool) {
        for child in self.affected(path, keep_root) {
            self.set(child, UNKNOWN);
        }
    }
    fn copied_facts(&self, dest: Path, source: Path, facts: &mut Vec<(Path, Version)>) {
        facts.push((dest, self.present[source]));
        for &child in &self.nodes[dest].children {
            let field = self.nodes[child].field.expect("child field");
            if matches!(field, Part::Equivalent(_)) {
                continue;
            }
            if let Some(&source) = self.fields.get(&(source, field)) {
                self.copied_facts(child, source, facts);
            }
        }
    }
    fn stored_facts(&mut self, dest: Path, value: &Expr, facts: &mut Vec<(Path, Version)>) {
        let value = in_cell(value);
        if let ExprKind::Use { place, .. } = &value.kind
            && !place
                .steps
                .iter()
                .any(|step| matches!(step, Step::Index { .. } | Step::Entry { .. }))
        {
            let source = self.path(place);
            self.copied_facts(dest, source, facts);
        }
        if !matches!(self.ir.types[value.ty], Type::Optional(_)) {
            facts.push((dest, PRESENT));
        }
        if let ExprKind::Variant {
            ty,
            variant,
            payload,
        } = &value.kind
        {
            for other in 0..self.ir.enum_variants(*ty).expect("enum").len() as u32 {
                let tag = self.member(dest, Part::Variant(other));
                let excluded = self.member(dest, Part::NotVariant(other));
                facts.push((tag, if other == *variant { PRESENT } else { UNKNOWN }));
                facts.push((excluded, if other == *variant { UNKNOWN } else { PRESENT }));
            }
            for (index, value) in payload.iter().enumerate() {
                let child = self.member(dest, Part::Payload(*variant, index as u32));
                self.stored_facts(child, value, facts);
            }
        }
        if let ExprKind::Tuple(parts) = &value.kind {
            for (index, part) in parts.iter().enumerate() {
                let child = self.field(dest, index as u32);
                self.stored_facts(child, part, facts);
            }
        }
    }
    fn store(&mut self, path: Path, value: Option<&Expr>) {
        // Snapshot the value before invalidating the destination: a store may
        // read the same place, and copied values keep their own presence facts.
        let mut facts = Vec::new();
        if self.live
            && let Some(value) = value
        {
            self.stored_facts(path, value, &mut facts);
        }
        self.kill(path, false);
        for (path, version) in facts {
            self.set(path, version);
        }
        if let Some(source) = value.and_then(|value| self.copied_path(value)) {
            self.connect(path, source);
        }
    }
    /// The equivalence of `dest` and `source` holds from here on.
    fn connect(&mut self, dest: Path, source: Path) {
        if let Some(&token) = self.fields.get(&(dest, Part::Equivalent(source))) {
            self.set(token, PRESENT);
        }
    }
    fn call_paths(&self, exempt: Option<Root>) -> Vec<Path> {
        self.shared
            .iter()
            .copied()
            .filter(|path| {
                Some(self.nodes[*path].root) != exempt
                    // The token of a pair stands under its first end.
                    || matches!(self.nodes[*path].field, Some(Part::Equivalent(source))
                        if Some(self.nodes[source].root) != exempt)
            })
            .collect()
    }
    fn call(&mut self, exempt: Option<Root>) {
        for path in self.call_paths(exempt) {
            self.set(path, UNKNOWN);
        }
    }
    fn effect_write(&mut self, path: Path, kill_root: bool) {
        for &key in self.discovering.iter().rev() {
            let effect = self.effects.get_mut(&key).expect("loop effect");
            if let Root::Local(local) = self.nodes[path].root
                && self.local_order[local.index()] > effect.order
            {
                break;
            }
            let prior = effect.writes.insert(path, kill_root);
            if prior == Some(true) || prior == Some(kill_root) {
                if prior == Some(true) {
                    effect.writes.insert(path, true);
                }
                break;
            }
        }
    }
    fn effect_call(&mut self, exempt: Option<Root>) {
        for &key in self.discovering.iter().rev() {
            let effect = self.effects.get_mut(&key).expect("loop effect");
            let next = match effect.calls {
                None => Some(exempt),
                Some(previous) => Some(if previous == exempt { exempt } else { None }),
            };
            if effect.calls == next {
                break;
            }
            effect.calls = next;
        }
    }
    fn discover_pattern(&mut self, pattern: &Pattern) {
        match pattern {
            Pattern::Bind { local, .. } => {
                self.local_depth[local.index()] = self.depth + 1;
                self.local_order[local.index()] = self.order;
                self.root(Root::Local(*local));
            }
            Pattern::Tuple(parts)
            | Pattern::Or(parts)
            | Pattern::Variant {
                payload: Some(parts),
                ..
            } => {
                for part in parts {
                    self.discover_pattern(part);
                }
            }
            Pattern::Record(fields) => {
                for (_, part) in fields {
                    self.discover_pattern(part);
                }
            }
            _ => {}
        }
    }
    fn discover_expr(&mut self, expr: &Expr) {
        if let ExprKind::Match { subject, arms, .. } = &expr.kind {
            self.discover_expr(subject);
            let subject = self.copied_path(subject);
            for arm in arms {
                self.discover_pattern(&arm.pattern);
                if let Some(path) = subject {
                    self.discover_views(&arm.pattern, path);
                }
                self.depth += 1;
                if let Some(guard) = &arm.guard {
                    self.discover_expr(guard);
                }
                match &arm.value {
                    ArmValue::Expr(value) => self.discover_expr(value),
                    ArmValue::Leave(body) => self.discover(body),
                }
                self.depth -= 1;
            }
            return;
        }

        if let ExprKind::Is { operand, .. } = &expr.kind
            && let Some(path) = self.stable(operand)
        {
            self.variant_paths(path, operand.ty);
        }
        if let ExprKind::Use { place, .. } = &expr.kind {
            self.path(place);
            if let Root::State(reference) = place.root
                && self.runs_code(reference)
            {
                self.effect_call(Some(place.root));
            }
        }
        if let ExprKind::Call(call) = &expr.kind {
            for arg in &call.args {
                if let Arg::Mut(place, _) = arg {
                    let path = self.path(place);
                    self.effect_write(path, false);
                }
            }
            if ends_proofs(self.ir, call) {
                self.effect_call(None);
            }
        }
        for child in children(expr) {
            self.discover_expr(child);
        }
    }
    fn discover(&mut self, block: &Block) {
        self.depth += 1;
        for statement in &block.stmts {
            self.order += 1;
            match &statement.kind {
                StmtKind::Let { local, init } => {
                    if let Some(init) = init {
                        self.discover_expr(init);
                    }
                    self.local_depth[local.index()] = self.depth;
                    self.local_order[local.index()] = self.order;
                    let dest = self.root(Root::Local(*local));
                    if let Some(init) = init {
                        self.discover_copy(dest, init);
                    }
                }
                StmtKind::Assign { place, value, .. } => {
                    for index in place.indices() {
                        self.discover_expr(index);
                    }
                    self.discover_expr(value);
                    let path = self.path(place);
                    self.discover_copy(path, value);
                    self.effect_write(
                        path,
                        place.indices().next().is_none()
                            && matches!(self.ir.types[value.ty], Type::Optional(_)),
                    );
                }
                StmtKind::Expr(expr) | StmtKind::Drop(expr) | StmtKind::Return(Some(expr)) => {
                    self.discover_expr(expr)
                }
                StmtKind::Match { subject, arms, .. } => {
                    self.discover_expr(subject);
                    let subject = self.copied_path(subject);
                    for arm in arms {
                        self.discover_pattern(&arm.pattern);
                        if let Some(path) = subject {
                            self.discover_views(&arm.pattern, path);
                        }
                        self.depth += 1;
                        if let Some(guard) = &arm.guard {
                            self.discover_expr(guard);
                        }
                        self.discover(&arm.body);
                        self.depth -= 1;
                    }
                }
                StmtKind::Scope(block) | StmtKind::Labeled { body: block, .. } => {
                    self.discover(block)
                }
                StmtKind::If { cond, then, els } => {
                    self.discover_expr(cond);
                    self.discover(then);
                    self.discover(els);
                }
                StmtKind::NativeIf { then, els, .. } => {
                    self.discover(then);
                    self.discover(els);
                }
                StmtKind::While { cond, body, .. } => {
                    let key = body as *const Block as usize;
                    self.effects.insert(
                        key,
                        Effect {
                            order: self.order,
                            ..Effect::default()
                        },
                    );
                    self.discovering.push(key);
                    self.discover_expr(cond);
                    self.discover(body);
                    self.discovering.pop();
                }
                StmtKind::ForRange { range, body, .. } => {
                    self.discover_expr(&range.from);
                    self.discover_expr(&range.to);
                    let key = body as *const Block as usize;
                    self.effects.insert(
                        key,
                        Effect {
                            order: self.order,
                            ..Effect::default()
                        },
                    );
                    self.discovering.push(key);
                    self.discover(body);
                    self.discovering.pop();
                }
                StmtKind::ForEach {
                    over,
                    binding: LoopBinding::One(local),
                    body,
                    ..
                } => {
                    self.discover_expr(over);
                    self.local_depth[local.index()] = self.depth + 1;
                    self.local_order[local.index()] = self.order;
                    let binding = self.root(Root::Local(*local));
                    let key = body as *const Block as usize;
                    self.effects.insert(
                        key,
                        Effect {
                            order: self.order,
                            ..Effect::default()
                        },
                    );
                    self.discovering.push(key);
                    self.effect_write(binding, true);
                    self.discover(body);
                    self.discovering.pop();
                }
                _ => {}
            }
        }
        self.depth -= 1;
    }
    /// Whether the use stands for a tested name of a shared variable that keeps its value by the facts.
    fn by_facts(&self, path: Path, origin: Origin) -> bool {
        let (Origin::Source(span) | Origin::Made(span) | Origin::Raw(span) | Origin::Host(span)) =
            origin;
        self.nodes[path].shared && self.ir.proved_by_facts.contains(&span)
    }
    fn place(&mut self, place: &Place, origin: Origin, indices: bool) -> Path {
        if let Root::State(reference) = place.root
            && self.runs_code(reference)
        {
            self.call(Some(place.root));
        }
        let mut path = self.root(place.root);
        let mut tracked = true;
        let mut ty = self.root_type(place.root);
        let by_facts = self.by_facts(path, origin);
        for step in &place.steps {
            match step {
                Step::Field(field) | Step::Elem(field) => {
                    if tracked {
                        path = self.field(path, *field);
                    }
                }
                Step::Payload { variant, field } => {
                    if !by_facts {
                        self.require_variant(tracked.then_some(path), ty, *variant, origin);
                    }
                    path = self.member(path, Part::Payload(*variant, *field));
                }
                Step::Index { index, .. } | Step::Entry { key: index } => {
                    if indices {
                        self.expr(index);
                    }
                    tracked = false;
                }
                Step::Unwrap { proved: true } if !by_facts => {
                    self.require_present(tracked.then_some(path), origin)
                }
                Step::Unwrap { .. } | Step::Cell => {}
            }
            ty = self.ir.projected_type(ty, std::slice::from_ref(step));
        }
        path
    }
    fn test(&mut self, expr: &Expr) -> Branches {
        match &expr.kind {
            ExprKind::Unary {
                op: UnOp::Not,
                operand,
                ..
            } => {
                let branches = self.test(operand);
                Branches {
                    yes: branches.no,
                    no: branches.yes,
                }
            }
            ExprKind::And(a, b) | ExprKind::Or(a, b) => {
                let and = matches!(expr.kind, ExprKind::And(..));
                let a = self.test(a);
                let checkpoint = self.journal.len();
                let live = self.live;
                self.apply(if and { &a.yes } else { &a.no });
                let b = self.test(b);
                let base = self.journal.len();
                self.apply(&b.yes);
                let yes = self.capture(checkpoint, self.depth);
                self.rollback(base);
                self.apply(&b.no);
                let no = self.capture(checkpoint, self.depth);
                self.rollback(checkpoint);
                self.live = live;
                if and {
                    let no = self.branch(
                        &Exit {
                            live,
                            changes: Vec::new(),
                        },
                        |this| this.merge(&[a.no, no]),
                    );
                    Branches { yes, no }
                } else {
                    let yes = self.branch(
                        &Exit {
                            live,
                            changes: Vec::new(),
                        },
                        |this| this.merge(&[a.yes, yes]),
                    );
                    Branches { yes, no }
                }
            }
            ExprKind::Is { operand, variant } => {
                self.expr(operand);
                let path = self.stable(operand);
                let start = Exit {
                    live: self.live,
                    changes: Vec::new(),
                };
                let yes = self.branch(&start, |this| {
                    if let Some(path) = path {
                        this.variant_facts(path, operand.ty, *variant);
                    }
                });
                let no = self.branch(&start, |this| {
                    if let Some(path) = path {
                        this.establish(path, Some(Part::NotVariant(*variant)));
                    }
                });
                Branches { yes, no }
            }
            _ => {
                self.expr(expr);
                let path = if let ExprKind::Binary {
                    op: BinOp::Eq | BinOp::Ne,
                    lhs,
                    rhs,
                    ..
                } = &expr.kind
                {
                    if matches!(lhs.kind, ExprKind::Lit(Lit::Null)) {
                        self.stable(rhs)
                    } else if matches!(rhs.kind, ExprKind::Lit(Lit::Null)) {
                        self.stable(lhs)
                    } else {
                        None
                    }
                } else {
                    None
                };
                let ne = matches!(expr.kind, ExprKind::Binary { op: BinOp::Ne, .. });
                self.null_branches(path, ne)
            }
        }
    }
    fn null_branches(&mut self, path: Option<Path>, non_null: bool) -> Branches {
        let start = Exit {
            live: self.live,
            changes: Vec::new(),
        };
        // The branch for null never runs where the place is present.
        let present = path.is_some_and(|path| self.present[path] == PRESENT);
        let yes = self.branch(&start, |this| {
            if let Some(path) = path
                && non_null
            {
                this.establish(path, None);
            }
            this.live &= non_null || !present;
        });
        let no = self.branch(&start, |this| {
            if let Some(path) = path
                && !non_null
            {
                this.establish(path, None);
            }
            this.live &= !non_null || !present;
        });
        Branches { yes, no }
    }
    fn pattern_facts(&mut self, pattern: &Pattern, ty: TypeId, path: Option<Path>) {
        let base = match self.ir.types[ty] {
            Type::Optional(inner) => inner,
            _ => ty,
        };
        if !matches!(
            pattern,
            Pattern::Wild | Pattern::Bind { .. } | Pattern::Null | Pattern::Or(_)
        ) && let Some(path) = path
        {
            self.establish(path, None);
        }
        match pattern {
            Pattern::Bind { local, .. } => {
                let dest = self.root(Root::Local(*local));
                let mut facts = Vec::new();
                if let Some(path) = path {
                    self.copied_facts(dest, path, &mut facts);
                }
                self.kill(dest, false);
                for (path, version) in facts {
                    self.set(path, version);
                }
                if !matches!(self.ir.types[ty], Type::Optional(_)) {
                    self.set(dest, PRESENT);
                }
                if let Some(path) = path {
                    self.connect(dest, path);
                }
            }
            Pattern::Null => {
                if let Some(path) = path {
                    self.set(path, UNKNOWN);
                }
            }
            Pattern::Tuple(parts) => {
                let Type::Tuple(types) = self.ir.types[base].clone() else {
                    unreachable!("validated tuple pattern")
                };
                for (index, (part, ty)) in parts.iter().zip(types).enumerate() {
                    let child = path.map(|path| self.field(path, index as u32));
                    self.pattern_facts(part, ty, child);
                }
            }
            Pattern::Record(fields) => {
                for (index, part) in fields {
                    let ty = self
                        .ir
                        .record_field(base, *index as usize)
                        .expect("validated record pattern")
                        .ty;
                    let child = path.map(|path| self.field(path, *index));
                    self.pattern_facts(part, ty, child);
                }
            }
            Pattern::Variant { variant, payload } => {
                if let Some(path) = path {
                    self.variant_facts(path, base, *variant);
                }
                if let Some(parts) = payload {
                    for (index, part) in parts.iter().enumerate() {
                        let ty = self
                            .ir
                            .enum_variant_field(base, *variant as usize, index)
                            .expect("validated variant pattern");
                        let child = path
                            .map(|path| self.member(path, Part::Payload(*variant, index as u32)));
                        self.pattern_facts(part, ty, child);
                    }
                }
            }
            Pattern::Or(parts) => {
                let start = Exit {
                    live: self.live,
                    changes: Vec::new(),
                };
                let exits: Vec<_> = parts
                    .iter()
                    .map(|part| self.branch(&start, |this| this.pattern_facts(part, ty, path)))
                    .collect();
                self.merge(&exits);
            }
            _ => {}
        }
    }
    fn guard_changes(&self, guard: &Expr, root: Root) -> bool {
        if let ExprKind::Match { .. } = guard.kind {
            return true;
        }
        if let ExprKind::Call(call) = &guard.kind
            && (matches!(root, Root::State(reference) if self.is_let(reference))
                || call
                    .args
                    .iter()
                    .any(|arg| matches!(arg, Arg::Mut(place, _) if place.root == root)))
        {
            return true;
        }
        if let ExprKind::Use {
            place:
                Place {
                    root: Root::State(reference),
                    ..
                },
            ..
        } = guard.kind
            && self.runs_code(reference)
            && matches!(root, Root::State(_))
        {
            return true;
        }
        children(guard)
            .iter()
            .any(|child| self.guard_changes(child, root))
    }
    fn matches_null(pattern: &Pattern) -> bool {
        match pattern {
            Pattern::Null | Pattern::Wild | Pattern::Bind { .. } => true,
            Pattern::Or(parts) => parts.iter().any(Self::matches_null),
            _ => false,
        }
    }
    fn matches_anything(pattern: &Pattern) -> bool {
        match pattern {
            Pattern::Wild | Pattern::Bind { .. } => true,
            Pattern::Or(parts) => parts.iter().any(Self::matches_anything),
            _ => false,
        }
    }
    fn match_flow<'b>(
        &mut self,
        subject: &Expr,
        arms: impl Iterator<
            Item = (
                &'b Pattern,
                Option<&'b Expr>,
                Option<&'b Expr>,
                Option<&'b Block>,
            ),
        >,
    ) {
        self.expr(subject);
        let path = self.stable(subject);
        let checkpoint = self.journal.len();
        let live = self.live;
        let depth = self.depth;
        let mut remaining = Exit {
            live,
            changes: Vec::new(),
        };
        let mut exits = Vec::new();
        let mut changed = false;
        for (pattern, guard, value, body) in arms {
            self.apply(&remaining);
            let stable = path.filter(|_| !changed);
            // The failure of a `null` arm proves the subject and the places it holds a snapshot of.
            if Self::matches_null(pattern)
                && let Some(path) = stable
            {
                self.establish(path, None);
            }
            if Self::matches_anything(pattern) {
                self.live = false;
            }
            let failure = self.capture(checkpoint, depth);
            self.rollback(checkpoint);
            self.live = live;
            self.apply(&remaining);
            self.depth += 1;
            self.pattern_facts(pattern, subject.ty, stable);
            let mut guard_failure = None;
            if let Some(guard) = guard {
                let branches = self.test(guard);
                let guard_checkpoint = self.journal.len();
                self.apply(&branches.no);
                guard_failure = Some(self.capture(checkpoint, depth));
                self.rollback(guard_checkpoint);
                self.apply(&branches.yes);
                if let Some(path) = path {
                    changed |= self.guard_changes(guard, self.nodes[path].root);
                }
            }
            if let Some(value) = value {
                self.expr(value);
            }
            if let Some(body) = body {
                self.block(body);
            }
            self.depth = depth;
            exits.push(self.capture(checkpoint, depth));
            self.rollback(checkpoint);
            self.live = live;
            if let Some(failed_guard) = guard_failure {
                self.merge(&[failure, failed_guard]);
                remaining = self.capture(checkpoint, depth);
                self.rollback(checkpoint);
            } else {
                remaining = failure;
            }
        }
        self.rollback(checkpoint);
        self.live = live;
        self.merge(&exits);
    }
    fn expr(&mut self, expr: &Expr) {
        match &expr.kind {
            ExprKind::Match { subject, arms, .. } => self.match_flow(
                subject,
                arms.iter().map(|arm| {
                    let (value, body) = match &arm.value {
                        ArmValue::Expr(value) => (Some(value), None),
                        ArmValue::Leave(body) => (None, Some(body)),
                    };
                    (&arm.pattern, arm.guard.as_ref(), value, body)
                }),
            ),
            ExprKind::Use { place, .. } => {
                self.place(place, expr.origin, true);
            }
            ExprKind::Unwrap { operand, proved } => {
                self.expr(operand);
                let by_facts = match &operand.kind {
                    ExprKind::Use { place, .. } => {
                        let root = self.root(place.root);
                        self.by_facts(root, operand.origin)
                    }
                    _ => false,
                };
                if *proved && !by_facts {
                    let path = self.stable(operand);
                    self.require_present(path, expr.origin);
                }
            }
            ExprKind::Cond { cond, then, els } => {
                let parts = self.test(cond);
                let yes = self.branch(&parts.yes, |this| this.expr(then));
                let no = self.branch(&parts.no, |this| this.expr(els));
                self.merge(&[yes, no]);
            }
            ExprKind::And(..) | ExprKind::Or(..) => {
                let parts = self.test(expr);
                self.merge(&[parts.yes, parts.no]);
            }
            ExprKind::Coalesce(left, right) => {
                self.expr(left);
                // A coalescing store preserves the null presence of the read
                // place; its copy runs before either branch and cannot change it.
                let path = match &left.kind {
                    ExprKind::Use { place, .. }
                        if place.steps.iter().all(|step| {
                            !matches!(
                                step,
                                Step::Unwrap { proved: false }
                                    | Step::Index { .. }
                                    | Step::Entry { .. }
                            )
                        }) =>
                    {
                        Some(self.path(place))
                    }
                    _ => None,
                };
                let parts = self.null_branches(path, true);
                let no = self.branch(&parts.no, |this| this.expr(right));
                self.merge(&[parts.yes, no]);
            }
            ExprKind::Call(call) => {
                for child in children(expr) {
                    self.expr(child);
                }
                for arg in &call.args {
                    if let Arg::Mut(place, _) = arg {
                        let path = self.place(place, expr.origin, false);
                        self.kill(path, true);
                    }
                }
                if ends_proofs(self.ir, call) {
                    self.call(None);
                }
            }
            ExprKind::Exit(exit) => {
                if let crate::Exit::Return(Some(value)) = exit {
                    self.expr(value);
                }
                self.leave(exit);
            }
            _ => {
                let live = self.live;
                for child in children(expr) {
                    self.expr(child);
                }
                // Only the task runs the call, whose arguments are locals and literals.
                if matches!(expr.kind, ExprKind::Spawn(_)) {
                    self.live = live;
                }
            }
        }
        if self.ir.types[expr.ty] == Type::Never {
            self.live = false;
        }
    }
    fn leave(&mut self, exit: &crate::Exit) {
        if let crate::Exit::Break(label) = exit
            && self.live
            && let Some(index) = self
                .loops
                .iter()
                .rposition(|frame| label.map_or(frame.is_loop, |label| frame.label == Some(label)))
        {
            let frame = &self.loops[index];
            let exit = self.capture(frame.checkpoint, frame.depth);
            self.loops[index].breaks.push(exit);
        }
        if let crate::Exit::Continue(label) = exit
            && self.live
            && let Some(index) = self.loops.iter().rposition(|frame| {
                frame.is_loop && label.is_none_or(|label| frame.label == Some(label))
            })
        {
            self.backedge(index);
        }
        self.live = false;
    }
    fn loop_body(&mut self, label: Option<LabelId>, cond: Option<&Expr>, body: &Block) {
        let effect = self
            .effects
            .remove(&(body as *const Block as usize))
            .expect("loop effect");
        let checkpoint = self.journal.len();
        let mut changed = FxHashSet::default();
        for (path, kill_root) in effect.writes {
            changed.extend(self.affected(path, !kill_root));
        }
        if let Some(exempt) = effect.calls {
            changed.extend(self.call_paths(exempt));
        }
        let mut phis = Vec::new();
        for path in changed {
            if self.present[path] != UNKNOWN {
                let phi = self.value(&[self.present[path]]);
                self.set(path, phi);
                phis.push((path, phi));
            }
        }
        let start = Exit {
            live: self.live,
            changes: Vec::new(),
        };
        self.loops.push(Loop {
            is_loop: true,
            label,
            checkpoint,
            depth: self.depth,
            breaks: Vec::new(),
            phis,
        });
        let mut parts = cond.map_or(
            Branches {
                yes: start.clone(),
                no: start,
            },
            |cond| self.test(cond),
        );
        if cond.is_some_and(|cond| matches!(cond.kind, ExprKind::Lit(Lit::Bool(true)))) {
            parts.no.live = false;
        }
        // Condition effects run before either exit; retain their changes in both paths.
        let base = self.journal.len();
        self.apply(&parts.no);
        let normal = self.capture(checkpoint, self.depth);
        self.rollback(base);
        self.apply(&parts.yes);
        self.block(body);
        self.backedge(self.loops.len() - 1);
        let mut exits = self.loops.pop().expect("loop").breaks;
        exits.push(normal);
        self.rollback(checkpoint);
        self.merge(&exits);
    }
    fn block(&mut self, block: &Block) {
        self.depth += 1;
        let mut declared = Vec::new();
        for statement in &block.stmts {
            match &statement.kind {
                StmtKind::Let { local, init } => {
                    if let Some(init) = init {
                        self.expr(init);
                    }
                    let path = self.root(Root::Local(*local));
                    declared.push(path);
                    self.store(path, init.as_ref());
                }
                StmtKind::Assign { place, value, .. } => {
                    for index in place.indices() {
                        self.expr(index);
                    }
                    self.expr(value);
                    let path = self.place(place, statement.origin, false);
                    if place.indices().next().is_some() {
                        self.kill(path, true);
                    } else {
                        self.store(path, Some(value));
                    }
                }
                StmtKind::Expr(expr) | StmtKind::Drop(expr) => self.expr(expr),
                StmtKind::Match { subject, arms, .. } => self.match_flow(
                    subject,
                    arms.iter()
                        .map(|arm| (&arm.pattern, arm.guard.as_ref(), None, Some(&arm.body))),
                ),
                StmtKind::Labeled { label, body } => {
                    let checkpoint = self.journal.len();
                    self.loops.push(Loop {
                        is_loop: false,
                        label: Some(*label),
                        checkpoint,
                        depth: self.depth,
                        breaks: Vec::new(),
                        phis: Vec::new(),
                    });
                    self.block(body);
                    let mut exits = self.loops.pop().expect("labeled block").breaks;
                    exits.push(self.capture(checkpoint, self.depth));
                    self.rollback(checkpoint);
                    self.merge(&exits);
                }
                StmtKind::Scope(block) => self.block(block),
                StmtKind::If { cond, then, els } => {
                    let parts = self.test(cond);
                    let yes = self.branch(&parts.yes, |this| this.block(then));
                    let no = self.branch(&parts.no, |this| this.block(els));
                    self.merge(&[yes, no]);
                }
                StmtKind::NativeIf { then, els, .. } => {
                    let start = Exit {
                        live: self.live,
                        changes: Vec::new(),
                    };
                    let yes = self.branch(&start, |this| this.block(then));
                    let no = self.branch(&start, |this| this.block(els));
                    self.merge(&[yes, no]);
                }
                StmtKind::While { label, cond, body } => self.loop_body(*label, Some(cond), body),
                StmtKind::ForRange {
                    label, range, body, ..
                } => {
                    self.expr(&range.from);
                    self.expr(&range.to);
                    self.loop_body(*label, None, body);
                }
                StmtKind::ForEach {
                    label,
                    over,
                    binding: LoopBinding::One(local),
                    body,
                    ..
                } => {
                    self.expr(over);
                    let path = self.root(Root::Local(*local));
                    self.store(path, None);
                    self.loop_body(*label, None, body);
                    self.kill(path, false);
                }
                StmtKind::Return(value) => {
                    if let Some(value) = value {
                        self.expr(value);
                    }
                    self.live = false;
                }
                StmtKind::Break(label) => self.leave(&crate::Exit::Break(*label)),
                StmtKind::Continue(label) => self.leave(&crate::Exit::Continue(*label)),
                StmtKind::Unreachable => self.live = false,
            }
        }
        for path in declared {
            self.kill(path, false);
        }
        self.depth -= 1;
    }
}
fn children(expr: &Expr) -> Vec<&Expr> {
    match &expr.kind {
        ExprKind::Call(call) => call.args.iter().flat_map(Arg::children).collect(),
        ExprKind::Use { place, .. } => place.indices().collect(),
        ExprKind::Array(parts) => parts.iter().map(ArrayPart::value).collect(),
        ExprKind::Record { fields, .. } => fields.iter().map(|field| &field.value).collect(),
        ExprKind::Tuple(parts) | ExprKind::Variant { payload: parts, .. } => parts.iter().collect(),
        ExprKind::Foreign(op) => op.operands(),
        ExprKind::Try(operand)
        | ExprKind::ToCanoa(operand)
        | ExprKind::Await(operand)
        | ExprKind::Unary { operand, .. }
        | ExprKind::Unwrap { operand, .. }
        | ExprKind::Is { operand, .. } => vec![operand],
        ExprKind::Binary { lhs, rhs, .. }
        | ExprKind::And(lhs, rhs)
        | ExprKind::Or(lhs, rhs)
        | ExprKind::Coalesce(lhs, rhs) => vec![lhs, rhs],
        ExprKind::Cond { cond, then, els } => vec![cond, then, els],
        ExprKind::Template(template) => template
            .parts
            .iter()
            .filter_map(|part| {
                if let TemplatePart::Hole(value) = part {
                    Some(value)
                } else {
                    None
                }
            })
            .collect(),
        ExprKind::Exit(crate::Exit::Return(Some(value))) => vec![value],
        _ => Vec::new(),
    }
}
pub(super) fn validate(ir: &FileIr) {
    let active: Vec<_> = ir.items.iter().map(|item| active(ir, item)).collect();
    for item in &ir.items {
        match &item.kind {
            ItemKind::Fn(func) | ItemKind::Derived(Derived { func, .. }) => {
                let mut proofs = Proofs::new(ir, &func.locals);
                proofs.active = &active;
                proofs.discover(&func.body);
                proofs.block(&func.body);
                proofs.finish();
            }
            ItemKind::State(cell) => {
                let mut proofs = Proofs::new(ir, &cell.locals);
                proofs.active = &active;
                match &cell.init {
                    StateInit::Constant(value) => {
                        proofs.discover_expr(value);
                        proofs.expr(value);
                    }
                    StateInit::Lazy(block) => {
                        proofs.discover(block);
                        proofs.block(block);
                    }
                }
                proofs.finish();
            }
            _ => {}
        }
    }
}

/// The value that a new cell holds: a place in the cell has the facts of the value.
fn in_cell(value: &Expr) -> &Expr {
    match &value.kind {
        ExprKind::Call(call) if matches!(call.callee, Callee::Intrinsic(Intrinsic::CellNew)) => {
            call.args[0].as_value().expect("the value of a cell")
        }
        _ => value,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn snapshot_case(run: impl FnOnce(&mut Proofs<'_>, Path, Path, &Expr)) {
        let (ir, ty) = crate::tests::optional_proof_ir();
        let ItemKind::Fn(func) = &ir.items[0].kind else {
            unreachable!()
        };
        let mut locals = func.locals.clone();
        let copy = locals.push(locals[LocalId(0)].clone());
        let mut proofs = Proofs::new(&ir, &locals);
        let source = proofs.root(Root::Local(LocalId(0)));
        let dest = proofs.root(Root::Local(copy));
        let value = Expr {
            kind: ExprKind::Use {
                place: Place {
                    root: Root::Local(LocalId(0)),
                    steps: Vec::new(),
                },
                how: Use::Store(StoreMark::Copy(CopyReason::Unproved)),
            },
            ty,
            origin: func.body.stmts[0].origin,
        };
        proofs.discover_copy(dest, &value);
        proofs.store(dest, Some(&value));
        run(&mut proofs, source, dest, &value);
    }
    #[test]
    fn snapshot_test_refines_unchanged_original() {
        snapshot_case(|proofs, source, dest, value| {
            proofs.establish(dest, Some(Part::Variant(0)));
            finish_checked(proofs, source, value.origin);
        });
    }
    #[test]
    fn writes_on_either_side_break_snapshot_equivalence() {
        for original in [false, true] {
            snapshot_case(|proofs, source, dest, _| {
                proofs.kill(if original { source } else { dest }, false);
                proofs.establish(dest, Some(Part::Variant(0)));
                let tag = proofs.member(source, Part::Variant(0));
                assert_eq!(proofs.present[tag], UNKNOWN);
            });
        }
    }
    fn finish_checked(proofs: &mut Proofs<'_>, source: Path, origin: Origin) {
        let tag = proofs.member(source, Part::Variant(0));
        proofs.requirements.push((proofs.present[tag], origin));
        let mut done = Proofs::new(proofs.ir, proofs.locals);
        std::mem::swap(&mut done, proofs);
        done.finish();
    }
    #[test]
    fn a_second_test_keeps_the_proof_of_the_first_one() {
        snapshot_case(|proofs, source, _, value| {
            // The proof rests on another one, as after a test of an equal name.
            let first = proofs.value(&[PRESENT]);
            proofs.set(source, first);
            let parts = proofs.null_branches(Some(source), true);
            proofs.merge(&[parts.yes, parts.no]);
            proofs.require_present(Some(source), value.origin);
            proofs.establish(source, Some(Part::Variant(0)));
            finish_checked(proofs, source, value.origin);
        });
    }
    #[test]
    fn a_null_test_of_a_present_place_has_a_dead_null_branch() {
        snapshot_case(|proofs, source, _, value| {
            proofs.establish(source, None);
            // `x != null && …` after `x` is known present: the `no` side of `x != null` never runs.
            let parts = proofs.null_branches(Some(source), true);
            assert!(parts.yes.live && !parts.no.live);
            proofs.merge(&[parts.yes, parts.no]);
            proofs.require_present(Some(source), value.origin);
            let mut done = Proofs::new(proofs.ir, proofs.locals);
            std::mem::swap(&mut done, proofs);
            done.finish();
        });
    }
    #[test]
    #[should_panic(expected = "V5")]
    fn branch_write_prevents_snapshot_refining_original_after_join() {
        snapshot_case(|proofs, source, dest, value| {
            let start = Exit {
                live: true,
                changes: Vec::new(),
            };
            let unchanged = proofs.branch(&start, |_| {});
            let changed = proofs.branch(&start, |this| this.kill(source, false));
            proofs.merge(&[unchanged, changed]);
            proofs.establish(dest, Some(Part::Variant(0)));
            finish_checked(proofs, source, value.origin);
        });
    }
    #[test]
    #[should_panic(expected = "V5")]
    fn loop_backedge_invalidates_deferred_snapshot_equivalence() {
        snapshot_case(|proofs, source, dest, value| {
            let token = proofs.pairs(source)[0].2;
            let phi = proofs.value(&[PRESENT]);
            proofs.set(token, phi);
            proofs.establish(dest, Some(Part::Variant(0)));
            // The backedge may replace either endpoint after the first test.
            proofs.values[UNKNOWN].users.push(phi);
            finish_checked(proofs, source, value.origin);
        });
    }
    #[test]
    fn calls_break_shared_snapshot_equivalence() {
        snapshot_case(|proofs, source, dest, _| {
            let token = proofs.pairs(source)[0].2;
            proofs.set(token, UNKNOWN);
            proofs.nodes[token].shared = true;
            proofs.set(token, PRESENT);
            proofs.call(None);
            proofs.establish(dest, Some(Part::Variant(0)));
            let tag = proofs.member(source, Part::Variant(0));
            assert_eq!(proofs.present[tag], UNKNOWN);
        });
    }
    #[test]
    fn conditional_recursive_snapshot_relations_remain_finite() {
        snapshot_case(|proofs, source, dest, _| {
            let source_child = proofs.field(source, 0);
            let dest_child = proofs.field(dest, 0);
            let token = proofs.pair(source, dest_child);
            proofs.set(token, PRESENT);
            let token = proofs.pair(dest, source_child);
            proofs.set(token, PRESENT);
            let before = proofs.nodes.len();
            let paths = proofs.equivalent_paths(source);
            assert!(paths.len() <= before);
            assert_eq!(proofs.nodes.len(), before);
        });
    }
    #[test]
    fn path_index_stores_one_edge_per_field() {
        let (ir, _) = crate::tests::optional_proof_ir();
        let ItemKind::Fn(func) = &ir.items[0].kind else {
            unreachable!()
        };
        for size in [1_000, 16_000] {
            let mut proofs = Proofs::new(&ir, &func.locals);
            let root = proofs.root(Root::Local(LocalId(0)));
            let mut path = root;
            for field in 0..size {
                path = proofs.field(path, field);
            }
            assert_eq!(proofs.nodes.len(), size as usize + 1);
            assert_eq!(
                proofs
                    .nodes
                    .iter()
                    .map(|node| node.children.len())
                    .sum::<usize>(),
                size as usize
            );
            assert_eq!(proofs.descendants(root).len(), size as usize + 1);
        }
    }
}
