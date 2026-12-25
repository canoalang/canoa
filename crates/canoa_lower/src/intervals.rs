//! The interval analysis (`language/numbers-and-text.md`, sections 3.3 and 3.4): it finds the operations on
//! `int` whose tests cannot fail, and gives each operation its marks.
//!
//! The plain form copies most operands into temporaries. So the analysis gives an interval to each *value*, and
//! a local names the value that it holds: a comparison of a copy also refines the variable.
mod range;
mod scan;
#[cfg(test)]
mod tests;

use canoa_base::{FxHashMap, FxHashSet, IdVec, Idx};
use canoa_ir::*;

use crate::lower::generics::{walk_block, walk_expr};
use range::*;
use scan::Scan;

/// How many times the statements of a body, on average, may be visited before each loop starts with the widest
/// state. Only a deep nest of loops needs more, and its cost for each level is then at most this one.
const VISITS: usize = 16;

pub(crate) fn run(ir: &mut FileIr) {
    let plan = Plan::new(ir);
    for (index, item) in ir.items.iter_mut().enumerate() {
        let visit = &mut |value: &mut Expr| plan.apply(value);
        let locals = match &mut item.kind {
            ItemKind::Fn(func) | ItemKind::Derived(Derived { func, .. }) => {
                walk_block(&mut func.body, visit);
                &mut func.locals
            }
            ItemKind::State(state) => {
                match &mut state.init {
                    StateInit::Constant(value) => walk_expr(value, visit),
                    StateInit::Lazy(body) => walk_block(body, visit),
                }
                &mut state.locals
            }
            ItemKind::Main(_) | ItemKind::Type(_) => continue,
        };
        for &counter in plan.counters.get(&ItemId::new(index)).into_iter().flatten() {
            locals[counter].counter = Some(CounterMark::Counter32);
        }
    }
}

/// The marks of all bodies, by the place of the plain mark that each one replaces.
#[derive(Default)]
struct Plan {
    marks: FxHashMap<*const OpMark, OpMark>,
    /// The conversions whose value always fits.
    fits: FxHashSet<*const OpMark>,
    /// The counters that a 32-bit integer holds.
    counters: FxHashMap<ItemId, FxHashSet<LocalId>>,
    /// The parameters of each lambda: what its captures and the index of an array method can hold.
    lambdas: FxHashMap<ItemId, Vec<Interval>>,
}

impl Plan {
    fn new(ir: &FileIr) -> Self {
        let scans: Vec<_> = (ir.items.iter())
            .map(|item| Scan::item(&item.kind))
            .collect();
        // A lambda waits for every body that uses it: they say what its parameters hold.
        let mut waiting = vec![0usize; ir.items.len()];
        for lambda in scans.iter().flat_map(|scan| &scan.functions) {
            waiting[lambda.index()] += 1;
        }
        let mut plan = Self::default();
        let mut ready: Vec<ItemId> = (0..ir.items.len())
            .map(ItemId::new)
            .filter(|id| lambda(ir, *id).is_none() || waiting[id.index()] == 0)
            .collect();
        while let Some(id) = ready.pop() {
            let locals = match &ir.items[id.index()].kind {
                ItemKind::Fn(func) | ItemKind::Derived(Derived { func, .. }) => &func.locals,
                ItemKind::State(state) => &state.locals,
                ItemKind::Main(_) | ItemKind::Type(_) => continue,
            };
            let scan = &scans[id.index()];
            Flow::new(ir, id, locals, scan, &mut plan).item();
            for used in &scan.functions {
                waiting[used.index()] -= 1;
                if waiting[used.index()] == 0 && lambda(ir, *used).is_some() {
                    ready.push(*used);
                }
            }
        }
        plan
    }

    fn apply(&self, value: &mut Expr) {
        let mark = match &mut value.kind {
            ExprKind::Unary { mark, .. } | ExprKind::Binary { mark, .. } => mark,
            ExprKind::Call(call) => {
                if self.fits.contains(&std::ptr::from_ref(&call.mark)) {
                    call.fit_test = false;
                }
                &mut call.mark
            }
            _ => return,
        };
        if let Some(found) = self.marks.get(&std::ptr::from_ref(mark)) {
            *mark = *found;
        }
    }
}

/// The function of a lambda.
fn lambda(ir: &FileIr, id: ItemId) -> Option<&Func> {
    match &ir.items[id.index()].kind {
        ItemKind::Fn(func) if matches!(func.name, Name::Made(MadeName::Lambda { .. })) => {
            Some(func)
        }
        _ => None,
    }
}

type ValueId = usize;

/// What an expression gives.
#[derive(Clone, Copy)]
struct Val {
    range: Interval,
    /// The value, when a tracked local holds it.
    id: Option<ValueId>,
    /// The operations of an index whose result this value is (the index rule).
    group: Option<u32>,
    /// A product beyond 32 bits, or a sum with one (section 3.4, the mark of `%`).
    wide: bool,
}

impl From<Interval> for Val {
    fn from(range: Interval) -> Self {
        Self {
            range,
            id: None,
            group: None,
            wide: false,
        }
    }
}

/// The operations in index position that may lose their range test once the bounds check of their access runs.
struct Group {
    /// The time of the last operation.
    time: u32,
    region: u32,
    marks: Vec<*const OpMark>,
    /// The value of a temporary that holds the result.
    value: Option<ValueId>,
}

enum Undo {
    Local(LocalId, ValueId),
    Value(ValueId, Interval),
}

/// A point of a body to which the analysis goes back.
#[derive(Clone, Copy)]
struct Mark {
    journal: usize,
    values: usize,
    time: u32,
    region: u32,
}

/// The state on an edge, as its difference from the state at a mark.
#[derive(Default)]
struct Edge {
    locals: FxHashMap<LocalId, (ValueId, Interval)>,
    values: FxHashMap<ValueId, Interval>,
}

/// A statement that `break` can leave.
struct Frame {
    label: Option<LabelId>,
    from: Mark,
    breaks: Vec<Edge>,
    pass: Option<Pass>,
}

/// One pass over the body of a loop.
#[derive(Default)]
struct Pass {
    continues: Vec<Edge>,
    /// What each variable gains in one pass, or `None` when something else than `+=` and `-=` changes it.
    steps: FxHashMap<LocalId, Option<Interval>>,
}

/// The parts of a loop.
struct Loop<'a> {
    label: Option<LabelId>,
    /// The most passes over the body.
    trips: Option<i128>,
    test: Option<&'a Expr>,
    /// The local of a `for` loop, and what it holds.
    binding: Option<(LocalId, Interval)>,
    /// The comparison of the bounds of a range that is true in the body.
    bounds: Option<(BinOp, Val, Val)>,
    body: &'a Block,
}

struct Flow<'a> {
    ir: &'a FileIr,
    id: ItemId,
    scan: &'a Scan,
    locals: &'a IdVec<LocalId, Local>,
    plan: &'a mut Plan,
    tracked: Vec<bool>,
    /// The value of each tracked local, and the time of its declaration.
    current: Vec<ValueId>,
    declared: Vec<u32>,
    values: Vec<Interval>,
    /// The values with `Val::wide`.
    wide: FxHashSet<ValueId>,
    journal: Vec<Undo>,
    live: bool,
    time: u32,
    /// The part of the body that runs as a whole.
    region: u32,
    groups: Vec<Group>,
    frames: Vec<Frame>,
    visits: usize,
    /// A loop of this pass ended before its fixpoint, so the loop around it runs again.
    unsettled: bool,
    /// The arrays of `entries()`, and the pairs that a loop over one gives.
    entries: FxHashSet<LocalId>,
    pairs: FxHashSet<LocalId>,
    /// The interval of each `const` at its declaration, and the variable that a temporary copies.
    constants: FxHashMap<LocalId, Interval>,
    copies: FxHashMap<LocalId, LocalId>,
}

impl<'a> Flow<'a> {
    fn new(
        ir: &'a FileIr,
        id: ItemId,
        locals: &'a IdVec<LocalId, Local>,
        scan: &'a Scan,
        plan: &'a mut Plan,
    ) -> Self {
        Self {
            ir,
            id,
            scan,
            locals,
            plan,
            tracked: (locals.iter())
                .map(|(id, local)| ir.types[local.ty] == Type::Int && !scan.shared.contains(&id))
                .collect(),
            current: vec![0; locals.len()],
            declared: vec![0; locals.len()],
            values: vec![FULL],
            wide: FxHashSet::default(),
            journal: Vec::new(),
            live: true,
            time: 0,
            region: 0,
            groups: Vec::new(),
            frames: Vec::new(),
            visits: scan.statements * VISITS,
            unsettled: false,
            entries: FxHashSet::default(),
            pairs: FxHashSet::default(),
            constants: FxHashMap::default(),
            copies: FxHashMap::default(),
        }
    }

    fn item(mut self) {
        let ir = self.ir;
        match &ir.items[self.id.index()].kind {
            ItemKind::Fn(func) | ItemKind::Derived(Derived { func, .. }) => {
                let known = self.plan.lambdas.remove(&self.id);
                for (index, param) in func.params.iter().enumerate() {
                    let range = known.as_ref().map_or(FULL, |known| known[index]);
                    self.bind(param.local, range.into());
                }
                self.block(&func.body);
            }
            ItemKind::State(state) => match &state.init {
                StateInit::Constant(value) => {
                    self.value(value);
                }
                StateInit::Lazy(body) => self.block(body),
            },
            ItemKind::Main(_) | ItemKind::Type(_) => {}
        }
    }

    // ----- The state -----

    fn tick(&mut self) -> u32 {
        self.time += 1;
        self.time
    }

    fn range(&self, value: Val) -> Interval {
        value.id.map_or(value.range, |id| self.values[id])
    }

    fn fresh(&mut self, value: Val) -> ValueId {
        value.id.unwrap_or_else(|| {
            let id = self.values.len();
            self.values.push(value.range);
            if value.wide {
                self.wide.insert(id);
            }
            if let Some(group) = self.group(value) {
                group.value = Some(id);
            }
            id
        })
    }

    /// The first value of a local.
    fn bind(&mut self, local: LocalId, value: Val) {
        self.declared[local.index()] = self.tick();
        if self.tracked[local.index()] {
            let id = self.fresh(value);
            self.current[local.index()] = id;
            let Local { kind, changed, .. } = self.locals[local];
            if !changed && !matches!(kind, LocalKind::Let | LocalKind::Temp) {
                self.constants.insert(local, self.values[id]);
            }
        }
    }

    fn set_local(&mut self, local: LocalId, id: ValueId) {
        let old = std::mem::replace(&mut self.current[local.index()], id);
        self.journal.push(Undo::Local(local, old));
    }

    fn set_value(&mut self, id: ValueId, range: Interval) {
        if self.values[id] != range {
            self.journal.push(Undo::Value(id, self.values[id]));
            self.values[id] = range;
        }
    }

    fn refine(&mut self, value: Val, with: Interval) {
        if let Some(id) = value.id {
            match self.values[id].meet(with) {
                Some(range) => self.set_value(id, range),
                None => self.live = false,
            }
        }
    }

    /// The edge on which `a op b` is true.
    fn assume(&mut self, op: BinOp, a: Val, b: Val) {
        self.refine(a, satisfying(op, self.range(b)));
        self.refine(b, satisfying(mirrored(op), self.range(a)));
    }

    fn mark(&mut self) -> Mark {
        Mark {
            journal: self.journal.len(),
            values: self.values.len(),
            time: self.tick(),
            region: self.region,
        }
    }

    /// The state here, when an execution reaches this point.
    fn edge(&self, from: &Mark) -> Option<Edge> {
        self.live.then(|| {
            let mut edge = Edge::default();
            for change in &self.journal[from.journal..] {
                match *change {
                    Undo::Local(local, _) if self.declared[local.index()] < from.time => {
                        let id = self.current[local.index()];
                        edge.locals.insert(local, (id, self.values[id]));
                    }
                    Undo::Value(id, _) if id < from.values => {
                        edge.values.insert(id, self.values[id]);
                    }
                    _ => {}
                }
            }
            edge
        })
    }

    fn back(&mut self, from: &Mark) {
        for change in self.journal.drain(from.journal..).rev() {
            match change {
                Undo::Local(local, id) => self.current[local.index()] = id,
                Undo::Value(id, range) => self.values[id] = range,
            }
        }
    }

    /// Goes on from `exits` in a part of the body that does not always run.
    fn enter(&mut self, from: &Mark, exits: Vec<Edge>) {
        self.back(from);
        self.region = self.tick();
        self.join(exits);
    }

    /// Goes on from `exits` after the statement that began at `from`.
    fn leave(&mut self, from: &Mark, exits: Vec<Edge>) {
        self.back(from);
        self.region = from.region;
        self.join(exits);
    }

    /// The hull of `exits`, from the state at their mark.
    fn join(&mut self, exits: Vec<Edge>) {
        self.live = !exits.is_empty();
        let held = |flow: &Self, exit: &Edge, id: ValueId| match exit.values.get(&id) {
            Some(range) => *range,
            None => flow.values[id],
        };
        let mut locals = Vec::new();
        let mut seen = FxHashSet::default();
        for local in exits.iter().flat_map(|exit| exit.locals.keys().copied()) {
            if !seen.insert(local) {
                continue;
            }
            let found = exits.iter().map(|exit| match exit.locals.get(&local) {
                Some(found) => *found,
                None => {
                    let id = self.current[local.index()];
                    (id, held(self, exit, id))
                }
            });
            let same =
                found.reduce(|a, b| (if a.0 == b.0 { a.0 } else { usize::MAX }, a.1.hull(b.1)));
            locals.extend(same.map(|same| (local, same)));
        }
        let mut values = FxHashMap::default();
        for id in exits.iter().flat_map(|exit| exit.values.keys().copied()) {
            values.entry(id).or_insert_with(|| {
                (exits.iter().map(|exit| held(self, exit, id))).reduce(Interval::hull)
            });
        }
        for (id, range) in values {
            self.set_value(id, range.expect("an exit holds the value"));
        }
        for (local, (id, range)) in locals {
            let id = if id == usize::MAX {
                self.fresh(range.into())
            } else {
                self.set_value(id, range);
                id
            };
            self.set_local(local, id);
        }
    }

    // ----- The index rule (section 3.3.7) -----

    fn group(&mut self, value: Val) -> Option<&mut Group> {
        (self.groups.iter_mut().rev()).find(|group| Some(group.time) == value.group)
    }

    /// Something that may not run between an operation in index position and the bounds check: an operation
    /// that ran after `time` keeps its range test.
    fn block_index(&mut self, time: u32) {
        while self.groups.last().is_some_and(|group| group.time >= time) {
            self.groups.pop();
        }
    }

    fn take_group(&mut self, value: Val) -> Vec<*const OpMark> {
        let at = (self.groups.iter()).rposition(|group| Some(group.time) == value.group);
        match at.map(|at| self.groups.remove(at)) {
            Some(group) if group.region == self.region => group.marks,
            _ => Vec::new(),
        }
    }

    /// The bounds check of an element access.
    fn check_index(&mut self, index: Val) {
        for mark in self.take_group(index) {
            if let Some(mark) = self.plan.marks.get_mut(&mark) {
                mark.proof = Proof::Index;
            }
        }
        self.refine(index, INDEX);
    }

    // ----- Expressions -----

    fn value(&mut self, value: &'a Expr) -> Val {
        let result = self.kind(value);
        if self.ir.types[value.ty] == Type::Never {
            self.live = false;
        }
        result
    }

    fn values(&mut self, values: impl IntoIterator<Item = &'a Expr>) {
        for value in values {
            self.value(value);
        }
    }

    fn is_int(&self, value: &Expr) -> bool {
        self.ir.types[value.ty] == Type::Int
    }

    fn kind(&mut self, value: &'a Expr) -> Val {
        match &value.kind {
            ExprKind::Lit(Lit::Int(literal)) if self.is_int(value) => {
                return Interval::point(*literal).into();
            }
            ExprKind::Lit(_) => {}
            ExprKind::Use { place, .. } => return self.read(place),
            ExprKind::Call(call) => return self.call(call, value),
            ExprKind::FnRef(item, captures) => {
                self.values(captures);
                let own = self.lambda_params(*item).saturating_sub(captures.len());
                self.pass(
                    *item,
                    vec![None; own].into_iter().chain(captures.iter().map(Some)),
                );
            }
            ExprKind::Unary {
                op: UnOp::Neg,
                operand,
                mark,
                ..
            } if self.is_int(operand) => {
                let operand = self.value(operand);
                let range = self.range(operand).negated();
                self.note(mark, Proof::NoCheck, false, false);
                return range.into();
            }
            ExprKind::Unary {
                op: UnOp::Not,
                operand,
                ..
            } => {
                self.value(operand);
            }
            ExprKind::Unary { operand, .. } | ExprKind::Is { operand, .. } => {
                self.value(operand);
            }
            ExprKind::Binary {
                op, lhs, rhs, mark, ..
            } => return self.binary(*op, lhs, rhs, mark).2,
            ExprKind::And(..) | ExprKind::Or(..) => {
                let from = self.mark();
                let [mut exits, other] = self.condition(value, &from);
                exits.extend(other);
                self.leave(&from, exits);
            }
            ExprKind::Coalesce(lhs, rhs) => {
                self.value(lhs);
                let from = self.mark();
                let mut exits: Vec<_> = self.edge(&from).into_iter().collect();
                self.enter(&from, vec![Edge::default()]);
                self.value(rhs);
                exits.extend(self.edge(&from));
                self.leave(&from, exits);
            }
            ExprKind::Cond { cond, then, els } => {
                let from = self.mark();
                let edges = self.condition(cond, &from);
                let mut exits = Vec::new();
                let mut range = None;
                for (edge, part) in edges.into_iter().zip([then, els]) {
                    self.enter(&from, edge);
                    if !self.live {
                        continue;
                    }
                    let found = self.value(part);
                    if let Some(exit) = self.edge(&from) {
                        let found = self.range(found);
                        range = Some(range.map_or(found, |range: Interval| range.hull(found)));
                        exits.push(exit);
                    }
                }
                self.leave(&from, exits);
                return range.unwrap_or(FULL).into();
            }
            ExprKind::Match { subject, arms, .. } => {
                let arms = arms.iter().map(|arm| {
                    let body = match &arm.value {
                        ArmValue::Expr(value) => Err(value),
                        ArmValue::Leave(body) => Ok(body),
                    };
                    (&arm.pattern, arm.guard.as_ref(), body)
                });
                return self.arms(subject, arms).into();
            }
            ExprKind::Variant { payload, .. } => self.values(payload),
            ExprKind::Record { fields, .. } => self.values(fields.iter().map(|f| &f.value)),
            ExprKind::Array(parts) => self.values(parts.iter().map(ArrayPart::value)),
            ExprKind::Tuple(parts) => self.values(parts),
            ExprKind::Template(template) => {
                self.values(template.parts.iter().filter_map(|part| match part {
                    TemplatePart::Hole(value) => Some(value),
                    TemplatePart::Text(_) => None,
                }));
            }
            ExprKind::Unwrap { operand, proved } => {
                self.value(operand);
                if !proved {
                    self.block_index(0);
                }
            }
            ExprKind::Try(operand) | ExprKind::Await(operand) | ExprKind::ToCanoa(operand) => {
                self.value(operand);
                self.block_index(0);
            }
            // Only the task runs the call, so the code after `spawn stop()` runs.
            ExprKind::Spawn(call) => {
                self.kind(call);
                self.block_index(0);
            }
            ExprKind::Foreign(op) => {
                self.values(op.operands());
                self.block_index(0);
            }
            ExprKind::Exit(Exit::Return(result)) => {
                self.values(result.as_deref());
                self.give_up();
            }
            ExprKind::Exit(Exit::Break(label)) => self.jump(*label, false),
            ExprKind::Exit(Exit::Continue(label)) => self.jump(*label, true),
        }
        FULL.into()
    }

    /// Evaluates the values in the steps of a place that changes: `indices` gets those that a length will bound.
    fn place_values(&mut self, place: &'a Place, indices: &mut Vec<Val>) {
        for step in &place.steps {
            match step {
                Step::Index { index, .. } => {
                    let index = self.value(index);
                    indices.push(index);
                }
                Step::Entry { key } => {
                    self.value(key);
                }
                _ => {}
            }
        }
    }

    fn read(&mut self, place: &'a Place) -> Val {
        for step in &place.steps {
            match step {
                Step::Index { index, .. } => {
                    let index = self.value(index);
                    self.check_index(index);
                }
                Step::Entry { key } => {
                    self.value(key);
                    self.block_index(0);
                }
                Step::Unwrap { proved: false } => self.block_index(0),
                _ => {}
            }
        }
        match place.root {
            Root::Local(local) if place.steps.is_empty() && self.tracked[local.index()] => {
                let id = self.current[local.index()];
                return Val {
                    range: self.values[id],
                    id: Some(id),
                    group: (self.groups.iter().rev())
                        .find(|group| group.value == Some(id))
                        .map(|group| group.time),
                    wide: self.wide.contains(&id),
                };
            }
            Root::Local(_) if self.is_index(place) => return INDEX.into(),
            Root::Local(_) => {}
            Root::State(item) => match self.constant(item) {
                Some(Expr {
                    kind: ExprKind::Lit(Lit::Int(literal)),
                    ty,
                    ..
                }) if self.ir.types[*ty] == Type::Int => return Interval::point(*literal).into(),
                Some(_) => {}
                // Its first use may run an initializer.
                None => self.block_index(0),
            },
        }
        FULL.into()
    }

    /// The initializer of a top-level `const` of this file that runs no code.
    fn constant(&self, item: ItemRef) -> Option<&'a Expr> {
        let ItemRef::Own(id) = item else { return None };
        match &self.ir.items[id.index()].kind {
            ItemKind::State(StateCell {
                is_let: false,
                init: StateInit::Constant(value),
                ..
            }) => Some(value),
            _ => None,
        }
    }

    /// The index of a pair of `xs.entries()`.
    fn is_index(&self, place: &Place) -> bool {
        matches!(place.root, Root::Local(local) if self.pairs.contains(&local))
            && matches!(place.steps[..], [Step::Elem(0)])
    }

    fn call(&mut self, call: &'a Call, value: &'a Expr) -> Val {
        let mut args = Vec::with_capacity(call.args.len());
        let mut places = Vec::new();
        let mut quiet = true;
        for arg in &call.args {
            match arg {
                Arg::Value(value) => {
                    quiet &= !matches!(self.ir.types[value.ty], Type::Fn { .. });
                    let found = self.value(value);
                    args.push(found);
                }
                Arg::Mut(place, _) => {
                    quiet = false;
                    self.place_values(place, &mut places);
                }
            }
        }
        // The access of an `&` argument checks its index after the other arguments (VAL12).
        for index in places {
            self.check_index(index);
        }
        let ranges: Vec<_> = args.iter().map(|arg| self.range(*arg)).collect();
        let mark = &call.mark;
        let mut result = FULL;
        match &call.callee {
            Callee::Intrinsic(key) => {
                quiet &= info(*key).effect == Effect::Pure;
                let int = self.is_int(value);
                match key {
                    Intrinsic::IntMIN => result = Interval::point(FULL.lo),
                    Intrinsic::IntMAX => result = Interval::point(FULL.hi),
                    Intrinsic::ArrayLength
                    | Intrinsic::BytesLength
                    | Intrinsic::MapSize
                    | Intrinsic::SetSize => result = LENGTH,
                    Intrinsic::CharCode => result = CODE,
                    Intrinsic::IntDiv => {
                        let [a, b] = [ranges[0], ranges[1]];
                        result = a.quotient(b);
                        let proof = if a.within(INT32) && b.within(INT32) && result.within(INT32) {
                            Proof::In32
                        } else {
                            Proof::NoCheck
                        };
                        self.note(mark, proof, b.holds(0), false);
                    }
                    Intrinsic::IntConstruct | Intrinsic::FixedConstruct => {
                        let whole = |ty| match self.ir.types[ty] {
                            Type::Int => Some(FULL),
                            Type::Fixed(fixed) if fixed.is_whole() => {
                                Some(Interval::from(fixed.range()))
                            }
                            _ => None,
                        };
                        let from = call.args[0].as_value().and_then(|arg| {
                            if self.is_int(arg) {
                                Some(ranges[0])
                            } else {
                                whole(arg.ty)
                            }
                        });
                        if let Some(from) = from {
                            result = from.meet(FULL).expect("each type holds 0");
                            let fits = whole(value.ty).is_some_and(|to| from.within(to));
                            let mark = std::ptr::from_ref(mark);
                            if self.live && fits {
                                self.plan.fits.insert(mark);
                            } else {
                                self.plan.fits.remove(&mark);
                            }
                        }
                    }
                    Intrinsic::MathAbs
                    | Intrinsic::MathSign
                    | Intrinsic::MathMin
                    | Intrinsic::MathMax
                        if int =>
                    {
                        self.note(mark, Proof::NoCheck, false, false);
                        result = match key {
                            Intrinsic::MathAbs => ranges[0].magnitude(),
                            Intrinsic::MathSign => ranges[0].sign(),
                            Intrinsic::MathMin => ranges[0].least(ranges[1]),
                            _ => ranges[0].greatest(ranges[1]),
                        };
                    }
                    _ => {}
                }
            }
            Callee::Fn(item) => {
                quiet &= matches!(item, ItemRef::Own(id)
                    if matches!(self.ir.items[id.index()].kind, ItemKind::Derived(_)));
                self.pass(*item, call.args.iter().map(Arg::as_value));
            }
            Callee::Hidden { .. } => {}
            Callee::Local(_) => quiet = false,
        }
        if !quiet {
            self.block_index(0);
        }
        result.into()
    }

    fn lambda_params(&self, item: ItemRef) -> usize {
        match item {
            ItemRef::Own(id) => lambda(self.ir, id).map_or(0, |func| func.params.len()),
            ItemRef::Other(_) => 0,
        }
    }

    /// Notes what a use of a lambda gives to its parameters. A captured `const` keeps the interval of its
    /// declaration, and the index of an array method is an index; every other parameter can hold any value.
    fn pass(&mut self, item: ItemRef, args: impl Iterator<Item = Option<&'a Expr>>) {
        let ItemRef::Own(id) = item else { return };
        let Some(func) = lambda(self.ir, id) else {
            return;
        };
        if !self.live {
            return;
        }
        let item = self.ir.items[id.index()].origin;
        let mut ranges = vec![FULL; func.params.len()];
        for ((range, param), arg) in ranges.iter_mut().zip(&func.params).zip(args) {
            let Some(ExprKind::Use { place, .. }) = arg.map(|arg| &arg.kind) else {
                continue;
            };
            if self.is_index(place) {
                *range = INDEX;
            } else if let Root::Local(local) = place.root
                && place.steps.is_empty()
                && !inside(func.locals[param.local].origin, item)
            {
                let local = self.copies.get(&local).unwrap_or(&local);
                *range = self.constants.get(local).copied().unwrap_or(FULL);
            }
        }
        match self.plan.lambdas.entry(id) {
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert(ranges);
            }
            std::collections::hash_map::Entry::Occupied(mut entry) => {
                for (known, range) in entry.get_mut().iter_mut().zip(ranges) {
                    *known = known.hull(range);
                }
            }
        }
    }

    fn note(&mut self, mark: &OpMark, proof: Proof, zero_test: bool, non_negative: bool) {
        // An operation that no execution reaches keeps its plain mark.
        if self.live {
            let found = OpMark {
                proof,
                zero_test,
                non_negative,
                ..*mark
            };
            self.plan.marks.insert(std::ptr::from_ref(mark), found);
        }
    }

    /// The operands and the result of an operation.
    fn binary(
        &mut self,
        op: BinOp,
        lhs: &'a Expr,
        rhs: &'a Expr,
        mark: &'a OpMark,
    ) -> (Val, Val, Val) {
        let left = self.value(lhs);
        let right = self.value(rhs);
        let [a, b] = [self.range(left), self.range(right)];
        let mut result = Val::from(FULL);
        if !self.is_int(lhs) {
            if mark.zero_test {
                self.block_index(0);
            }
            return (left, right, result);
        }
        let exact = match op {
            BinOp::Add => a.plus(b),
            BinOp::Sub => a.plus(b.negated()),
            BinOp::Mul => a.times(b),
            BinOp::Rem => {
                let proof = if left.wide && !a.within(INT32) {
                    Proof::In53
                } else {
                    Proof::NoCheck
                };
                self.note(mark, proof, b.holds(0), a.lo >= 0);
                if b.holds(0) {
                    self.block_index(0);
                }
                return (left, right, a.remainder(b).into());
            }
            BinOp::Pow => {
                self.note(mark, Proof::Checked, false, false);
                self.block_index(0);
                return (left, right, result);
            }
            _ => {
                self.note(mark, Proof::NoCheck, false, false);
                return (left, right, result);
            }
        };
        let proof = if exact.within(INT32) {
            Proof::In32
        } else if exact.within(FULL) {
            Proof::In53
        } else {
            Proof::Checked
        };
        let natural = a.lo >= 0 && b.lo >= 0;
        self.note(mark, proof, false, op == BinOp::Mul && natural);
        match exact.meet(FULL) {
            Some(range) => result.range = range,
            // The range test always fails.
            None => self.live = false,
        }
        result.wide = proof != Proof::In32 && (op == BinOp::Mul || left.wide || right.wide);
        if mark.in_index {
            let mut marks = Vec::new();
            for (child, other) in [(left, b), (right, a)] {
                let found = self.take_group(child);
                if natural && (op == BinOp::Add || other.lo >= 1) {
                    marks.extend(found);
                }
            }
            if natural && proof == Proof::Checked {
                marks.push(std::ptr::from_ref(mark));
            }
            if !marks.is_empty() {
                let time = self.tick();
                self.groups.push(Group {
                    time,
                    region: self.region,
                    marks,
                    value: None,
                });
                result.group = Some(time);
            }
        } else if proof == Proof::Checked {
            self.block_index(0);
        }
        (left, right, result)
    }

    /// The states on the edges of a condition that began at `from`: where it is true, and where it is false.
    fn condition(&mut self, value: &'a Expr, from: &Mark) -> [Vec<Edge>; 2] {
        match &value.kind {
            ExprKind::Unary {
                op: UnOp::Not,
                operand,
                ..
            } => {
                let [yes, no] = self.condition(operand, from);
                [no, yes]
            }
            ExprKind::And(lhs, rhs) => {
                let [yes, mut no] = self.condition(lhs, from);
                self.enter(from, yes);
                let [yes, other] = self.condition(rhs, from);
                no.extend(other);
                [yes, no]
            }
            ExprKind::Or(lhs, rhs) => {
                let [mut yes, no] = self.condition(lhs, from);
                self.enter(from, no);
                let [other, no] = self.condition(rhs, from);
                yes.extend(other);
                [yes, no]
            }
            ExprKind::Lit(Lit::Bool(true)) => [self.edge(from).into_iter().collect(), Vec::new()],
            ExprKind::Lit(Lit::Bool(false)) => [Vec::new(), self.edge(from).into_iter().collect()],
            _ => {
                let test = match &value.kind {
                    ExprKind::Binary {
                        op, lhs, rhs, mark, ..
                    } if self.is_int(lhs) => {
                        let (a, b, _) = self.binary(*op, lhs, rhs, mark);
                        Some((*op, a, b))
                    }
                    _ => {
                        self.value(value);
                        None
                    }
                };
                let here = self.mark();
                let live = self.live;
                [true, false].map(|truth| {
                    self.back(&here);
                    self.live = live;
                    if let Some((op, a, b)) = test
                        && live
                    {
                        self.assume(if truth { op } else { negated(op) }, a, b);
                    }
                    self.edge(from).into_iter().collect()
                })
            }
        }
    }

    /// The hull of what the arms give.
    fn arms(
        &mut self,
        subject: &'a Expr,
        arms: impl Iterator<Item = (&'a Pattern, Option<&'a Expr>, Result<&'a Block, &'a Expr>)>,
    ) -> Interval {
        self.value(subject);
        let from = self.mark();
        let mut exits: Vec<Edge> = Vec::new();
        let mut range: Option<Interval> = None;
        let live = self.live;
        for (pattern, guard, body) in arms {
            self.enter(&from, Vec::new());
            self.live = live;
            self.pattern(pattern);
            self.values(guard);
            let found = match body {
                Ok(body) => {
                    self.block(body);
                    None
                }
                Err(value) => Some(self.value(value)),
            };
            if let Some(exit) = self.edge(&from) {
                let found = found.map_or(FULL, |found| self.range(found));
                range = Some(range.map_or(found, |range| range.hull(found)));
                exits.push(exit);
            }
        }
        self.leave(&from, exits);
        range.unwrap_or(FULL)
    }

    fn pattern(&mut self, pattern: &Pattern) {
        match pattern {
            Pattern::Bind { local, .. } => self.bind(*local, FULL.into()),
            Pattern::Variant {
                payload: Some(parts),
                ..
            }
            | Pattern::Tuple(parts)
            | Pattern::Or(parts) => {
                for part in parts {
                    self.pattern(part);
                }
            }
            Pattern::Record(fields) => {
                for (_, part) in fields {
                    self.pattern(part);
                }
            }
            Pattern::Wild | Pattern::Lit(_) | Pattern::Null | Pattern::Variant { .. } => {}
        }
    }

    // ----- Statements -----

    fn block(&mut self, body: &'a Block) {
        for statement in &body.stmts {
            if !self.live {
                return;
            }
            self.visits = self.visits.saturating_sub(1);
            self.statement(statement);
        }
    }

    fn statement(&mut self, statement: &'a Stmt) {
        match &statement.kind {
            StmtKind::Let { local, init } => {
                let value = match init {
                    Some(value) => {
                        self.note_source(*local, value);
                        self.value(value)
                    }
                    None => FULL.into(),
                };
                self.bind(*local, value);
            }
            StmtKind::Assign {
                place, op, value, ..
            } => self.assign(place, op.is_some(), value),
            StmtKind::Expr(value) | StmtKind::Drop(value) => {
                self.value(value);
            }
            StmtKind::Scope(body) => self.block(body),
            StmtKind::Labeled { label, body } => {
                let from = self.mark();
                self.enter(&from, vec![Edge::default()]);
                self.frames.push(Frame {
                    label: Some(*label),
                    from,
                    breaks: Vec::new(),
                    pass: None,
                });
                self.block(body);
                let mut exits = self.frames.pop().expect("the frame above").breaks;
                exits.extend(self.edge(&from));
                self.leave(&from, exits);
            }
            StmtKind::If { cond, then, els } => {
                let from = self.mark();
                let edges = self.condition(cond, &from);
                let mut exits = Vec::new();
                for (edge, part) in edges.into_iter().zip([then, els]) {
                    self.enter(&from, edge);
                    self.block(part);
                    exits.extend(self.edge(&from));
                }
                self.leave(&from, exits);
            }
            StmtKind::NativeIf { then, els, .. } => {
                let from = self.mark();
                let mut exits = Vec::new();
                for part in [then, els] {
                    self.enter(&from, vec![Edge::default()]);
                    self.block(part);
                    exits.extend(self.edge(&from));
                }
                self.leave(&from, exits);
            }
            StmtKind::Match { subject, arms, .. } => {
                self.arms(
                    subject,
                    (arms.iter()).map(|arm| (&arm.pattern, arm.guard.as_ref(), Ok(&arm.body))),
                );
            }
            StmtKind::While { label, cond, body } => self.repeat(Loop {
                label: *label,
                trips: None,
                test: Some(cond),
                binding: None,
                bounds: None,
                body,
            }),
            StmtKind::ForRange {
                label,
                counter,
                range,
                body,
            } => {
                let bounds = (&*range.from, &*range.to, range.closed);
                self.count(*label, *counter, bounds, true, body);
            }
            StmtKind::ForEach {
                label,
                binding: LoopBinding::One(local),
                over,
                kind,
                body,
                ..
            } => self.each(*label, *local, over, *kind, body),
            StmtKind::Return(result) => {
                self.values(result);
                self.give_up();
            }
            StmtKind::Break(label) => self.jump(*label, false),
            StmtKind::Continue(label) => self.jump(*label, true),
            StmtKind::Unreachable => self.live = false,
        }
    }

    /// Ends a path that leaves the body.
    fn give_up(&mut self) {
        self.block_index(0);
        self.live = false;
    }

    fn jump(&mut self, label: Option<LabelId>, next: bool) {
        let at = (self.frames.iter())
            .rposition(|frame| match label {
                Some(_) => frame.label == label,
                None => frame.pass.is_some(),
            })
            .expect("a label around the jump");
        let from = self.frames[at].from;
        let exit = self.edge(&from);
        let frame = &mut self.frames[at];
        match &mut frame.pass {
            Some(pass) if next => pass.continues.extend(exit),
            _ => frame.breaks.extend(exit),
        }
        self.block_index(from.time);
        self.live = false;
    }

    /// Keeps what a local copies: a variable, or the array of `entries()`.
    fn note_source(&mut self, local: LocalId, value: &Expr) {
        if let ExprKind::Use { place, .. } = &value.kind
            && let Root::Local(source) = place.root
            && place.steps.is_empty()
            && self.locals[local].kind == LocalKind::Temp
        {
            let source = self.copies.get(&source).copied().unwrap_or(source);
            self.copies.insert(local, source);
        }
        if self.is_entries(value) && !self.locals[local].changed {
            self.entries.insert(local);
        }
    }

    fn is_entries(&self, value: &Expr) -> bool {
        match &value.kind {
            ExprKind::Use { place, .. } => {
                place.steps.is_empty()
                    && matches!(place.root, Root::Local(local) if self.entries.contains(&local))
            }
            ExprKind::Call(call) => match call.callee {
                Callee::Intrinsic(Intrinsic::ArrayEntries) => true,
                Callee::Intrinsic(Intrinsic::ArrayToReversed) => {
                    (call.args[0].as_value()).is_some_and(|value| self.is_entries(value))
                }
                _ => false,
            },
            _ => false,
        }
    }

    fn assign(&mut self, place: &'a Place, compound: bool, value: &'a Expr) {
        if let Root::Local(local) = place.root
            && place.steps.is_empty()
        {
            let mut step = None;
            let found = match &value.kind {
                ExprKind::Binary {
                    op: op @ (BinOp::Add | BinOp::Sub),
                    lhs,
                    rhs,
                    mark,
                    ..
                } if self.is_int(value) => {
                    let (a, b, found) = self.binary(*op, lhs, rhs, mark);
                    if a.id == Some(self.current[local.index()]) {
                        let b = self.range(b);
                        step = Some(if *op == BinOp::Add { b } else { b.negated() });
                    }
                    found
                }
                _ => self.value(value),
            };
            if self.tracked[local.index()] && self.live {
                self.step(local, step);
                let id = self.fresh(found);
                self.set_local(local, id);
            }
            if compound || self.locals[local].kind == LocalKind::Param {
                self.block_index(0);
            }
            return;
        }
        let mut indices = Vec::new();
        self.place_values(place, &mut indices);
        // A compound store checks the index first, a plain store after the value (VAL12).
        if compound {
            for index in std::mem::take(&mut indices) {
                self.check_index(index);
            }
        }
        if place
            .steps
            .iter()
            .any(|step| matches!(step, Step::Entry { .. } | Step::Unwrap { proved: false }))
        {
            self.block_index(0);
        }
        self.value(value);
        if matches!(place.root, Root::State(item) if self.constant(item).is_none()) {
            self.block_index(0);
        }
        for index in indices {
            self.check_index(index);
        }
        self.block_index(0);
    }

    /// Notes an assignment in the loop around it: `by` is what `+=` adds.
    fn step(&mut self, local: LocalId, by: Option<Interval>) {
        let by = by.map(|by| by.hull(Interval::point(0)));
        if let Some(pass) = (self.frames.iter_mut().rev()).find_map(|frame| frame.pass.as_mut()) {
            pass.steps
                .entry(local)
                .and_modify(|sum| {
                    *sum = sum.zip(by).map(|(sum, by)| sum.plus(by));
                })
                .or_insert(by);
        }
    }

    // ----- Loops (section 3.3.6) -----

    /// A loop over a range with the bounds `from` and `to`. Only the counter of a `ForRange` carries a counter
    /// mark: a range with `.reversed()` or `.step(s)` is a `ForEach`, whose local has none (V3).
    fn count(
        &mut self,
        label: Option<LabelId>,
        counter: LocalId,
        (from, to, closed): (&'a Expr, &'a Expr, bool),
        marked: bool,
        body: &'a Block,
    ) {
        let a = self.value(from);
        let b = self.value(to);
        let [low, high] = [self.range(a), self.range(b)];
        if marked {
            let counters = self.plan.counters.entry(self.id).or_default();
            if low.within(INT32) && high.within(INT32) {
                counters.insert(counter);
            } else {
                counters.remove(&counter);
            }
        }
        let last = high.hi - i128::from(!closed);
        self.repeat(Loop {
            label,
            trips: Some((last - low.lo + 1).max(0)),
            test: None,
            // A range with no element never runs the body.
            binding: Some((counter, Interval::new(low.lo, last.max(low.lo)))),
            bounds: Some((if closed { BinOp::Le } else { BinOp::Lt }, a, b)),
            body,
        });
    }

    fn each(
        &mut self,
        label: Option<LabelId>,
        local: LocalId,
        over: &'a Expr,
        kind: LoopKind,
        body: &'a Block,
    ) {
        if let ExprKind::Call(call) = &over.kind
            && let Callee::Intrinsic(Intrinsic::RangeReversed | Intrinsic::RangeStep) = call.callee
            && let Some(range) = call.args[0].as_value().and_then(Expr::range_parts)
        {
            self.values(call.args[1..].iter().filter_map(Arg::as_value));
            return self.count(label, local, range, false, body);
        }
        self.value(over);
        let pairs = self.is_entries(over) && !matches!(kind, LoopKind::Mut(_));
        if pairs {
            self.pairs.insert(local);
        }
        let sized = matches!(
            self.ir.types[over.ty],
            Type::Array(_) | Type::Bytes | Type::Map(..) | Type::Set(_)
        );
        self.repeat(Loop {
            label,
            trips: sized.then_some(LENGTH.hi),
            test: None,
            binding: Some((local, FULL)),
            bounds: None,
            body,
        });
    }

    fn repeat(&mut self, parts: Loop<'a>) {
        self.block_index(0);
        let none = Vec::new();
        let assigned: Vec<LocalId> = (self.scan.assigned)
            .get(&std::ptr::from_ref(parts.body))
            .unwrap_or(&none)
            .iter()
            .copied()
            .filter(|local| self.tracked[local.index()])
            .collect();
        for local in &assigned {
            self.step(*local, None);
        }
        let from = self.mark();
        let entry: Vec<_> = (assigned.iter())
            .map(|local| self.values[self.current[local.index()]])
            .collect();
        let mut head: Vec<_> = entry.iter().map(|range| (*range, 0)).collect();
        let outer = std::mem::take(&mut self.unsettled);
        loop {
            if self.visits == 0 {
                head.fill((FULL, 0));
            }
            self.unsettled = false;
            self.enter(&from, vec![Edge::default()]);
            for (local, (range, _)) in assigned.iter().zip(&head) {
                let id = self.fresh((*range).into());
                self.set_local(*local, id);
            }
            let mut breaks = Vec::new();
            match parts.test {
                Some(test) => {
                    let [yes, no] = self.condition(test, &from);
                    breaks = no;
                    self.enter(&from, yes);
                }
                None => breaks.extend(self.edge(&from)),
            }
            if let Some((op, a, b)) = parts.bounds {
                let empty = self.range(a).meet(satisfying(op, self.range(b))).is_none();
                self.assume(op, a, b);
                self.live &= !empty;
            }
            if let Some((local, range)) = parts.binding {
                self.bind(local, range.into());
            }
            self.frames.push(Frame {
                label: parts.label,
                from,
                breaks,
                pass: Some(Pass::default()),
            });
            self.block(parts.body);
            let end = self.edge(&from);
            let Some(Frame {
                breaks,
                pass: Some(mut pass),
                ..
            }) = self.frames.pop()
            else {
                unreachable!("the frame above")
            };
            pass.continues.extend(end);
            let mut stable = !self.unsettled;
            for ((local, entry), (held, count)) in assigned.iter().zip(&entry).zip(&mut head) {
                let gained = pass.steps.get(local).copied().flatten().zip(parts.trips);
                let next = match gained {
                    Some((step, trips)) => (step.times(Interval::new(0, trips)).plus(*entry))
                        .meet(FULL)
                        .expect("the entry lies in the range"),
                    None => (pass.continues.iter())
                        .map(|exit| exit.locals.get(local).map_or(FULL, |found| found.1))
                        .fold(*entry, Interval::hull),
                };
                if next.within(*held) {
                    continue;
                }
                stable = false;
                if *count < 2 {
                    *held = held.hull(next);
                    *count += 1;
                } else {
                    *held = held.widened(next);
                }
            }
            if stable {
                self.leave(&from, breaks);
                break;
            }
            // With no visits left, only the outermost loop runs again, with the widest state at every
            // level, and the loops inside it stop here: one more pass at each level of a nest would be
            // quadratic in its depth (architecture 17, rule 3).
            if self.visits == 0 && self.frames.iter().any(|frame| frame.pass.is_some()) {
                self.unsettled = true;
                self.leave(&from, breaks);
                break;
            }
        }
        self.unsettled |= outer;
        self.block_index(0);
    }
}

/// Whether a parameter belongs to the lambda itself, and not to what it captures.
fn inside(param: Origin, lambda: Origin) -> bool {
    match (param, lambda) {
        (Origin::Source(param), Origin::Source(lambda) | Origin::Made(lambda)) => {
            lambda.start <= param.start && param.end <= lambda.end
        }
        _ => true,
    }
}
