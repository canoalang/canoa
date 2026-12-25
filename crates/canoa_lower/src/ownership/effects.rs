//! What a call may change outside the arguments that it gets (`language/values-and-ownership.md`, section 6.2).
use canoa_base::{FxHashMap, FxHashSet, IdVec, Idx};
use canoa_ir::*;

#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct Effects {
    /// It may change every shared variable.
    pub wild: bool,
    pub writes: FxHashSet<ItemRef>,
    /// The top-level bindings that it may read. The nodes of a graph leave them out.
    pub reads: FxHashSet<ItemRef>,
    /// The cells of the function that it may change.
    pub cells: FxHashSet<LocalId>,
}

fn holds_function(ir: &FileIr, ty: TypeId) -> bool {
    match ir.types[ty] {
        Type::Fn { .. } => true,
        Type::Optional(inner) => holds_function(ir, inner),
        _ => false,
    }
}

impl Effects {
    pub fn wild() -> Self {
        Self {
            wild: true,
            ..Self::default()
        }
    }
    pub fn join(&mut self, other: &Effects) {
        self.wild |= other.wild;
        self.writes.extend(&other.writes);
    }
    fn include(&mut self, other: &Effects) {
        self.join(other);
        self.reads.extend(&other.reads);
    }
    pub fn is_none(&self) -> bool {
        !self.wild && self.writes.is_empty() && self.cells.is_empty()
    }
}

/// The effects of the functions of one file and of those that it names.
pub(super) struct Table {
    own: Vec<Effects>,
    others: IdVec<OtherId, Effects>,
    /// For a top-level binding: it is a `let`, and its first use runs its initializer.
    own_states: Vec<(bool, bool)>,
    other_states: IdVec<OtherId, (bool, bool)>,
    /// The items of the file whose code may write output, read input or trap.
    acting: Vec<bool>,
    /// The same for the bindings of other modules. No fact tells it (VAL8), so only a literal form does not act.
    others_acting: IdVec<OtherId, bool>,
    /// The derived items.
    derived: FxHashSet<ItemRef>,
    /// The names of the functions and top-level bindings, for the explanations of copies.
    names: FxHashMap<ItemRef, String>,
    none: Effects,
}

impl Table {
    /// `known` has the functions of the source, from the facts. The functions that lowering made are read here.
    pub fn new(ir: &FileIr, known: &FxHashMap<ItemRef, Effects>) -> Self {
        let mut table = Self {
            own: Vec::new(),
            others: IdVec::new(),
            own_states: Vec::new(),
            other_states: IdVec::new(),
            acting: Vec::new(),
            others_acting: IdVec::new(),
            derived: FxHashSet::default(),
            names: FxHashMap::default(),
            none: Effects::default(),
        };
        for (index, item) in ir.items.iter().enumerate() {
            let name = match &item.kind {
                ItemKind::Fn(func) => Some(&func.name),
                ItemKind::State(state) => Some(&state.name),
                _ => None,
            };
            if let Some(Name::User(name)) = name {
                (table.names).insert(ItemRef::Own(ItemId(index as u32)), name.to_string());
            }
            if matches!(item.kind, ItemKind::Derived(_)) {
                (table.derived).insert(ItemRef::Own(ItemId(index as u32)));
            }
            let known = known.get(&ItemRef::Own(ItemId(index as u32)));
            table.own.push(known.cloned().unwrap_or_default());
            table.own_states.push(match &item.kind {
                ItemKind::State(state) => (state.is_let, matches!(state.init, StateInit::Lazy(_))),
                _ => (false, false),
            });
        }
        for (id, item) in ir.others.iter() {
            let name = match &item.kind {
                OtherKind::Fn(func) => Some(&func.name),
                OtherKind::State { name, .. } => Some(name),
                OtherKind::Derived(_) => None,
            };
            if let Some(Name::User(name)) = item.local_name.as_ref().or(name) {
                table.names.insert(ItemRef::Other(id), name.to_string());
            }
            if matches!(item.kind, OtherKind::Derived(_)) {
                table.derived.insert(ItemRef::Other(id));
            }
            let effects = match (known.get(&ItemRef::Other(id)), &item.kind) {
                (Some(known), _) => known.clone(),
                (None, OtherKind::Derived(derived)) if derived.kind != DerivedKind::Copy => {
                    // It may call a function of the source of its module.
                    Effects::wild()
                }
                (None, OtherKind::Fn(_)) => Effects::wild(),
                (None, _) => Effects::default(),
            };
            table.others.push(effects);
            (table.others_acting)
                .push(!matches!(item.kind, OtherKind::State { literal: true, .. }));
            table.other_states.push(match item.kind {
                OtherKind::State {
                    is_let, constant, ..
                } => (is_let, !constant),
                _ => (false, false),
            });
        }
        let lazy = (table.own_states.iter()).any(|(_, lazy)| *lazy)
            || (table.other_states.iter()).any(|(_, (_, lazy))| *lazy);
        if lazy {
            table.acting = acting(ir, &table.others_acting);
        }
        let made: Vec<_> = (ir.items.iter().enumerate())
            .filter(|(index, _)| !known.contains_key(&ItemRef::Own(ItemId(*index as u32))))
            .filter_map(|(index, item)| match &item.kind {
                ItemKind::Fn(func) | ItemKind::Derived(Derived { func, .. }) => {
                    Some((index, &func.body))
                }
                ItemKind::State(StateCell {
                    init: StateInit::Lazy(body),
                    ..
                }) => Some((index, body)),
                _ => None,
            })
            .collect();
        loop {
            let mut grown = false;
            for (index, body) in &made {
                let mut effects = table.own[*index].clone();
                table.read_block(ir, body, &mut FxHashMap::default(), &mut effects);
                grown |= effects != table.own[*index];
                table.own[*index] = effects;
            }
            if !grown {
                return table;
            }
        }
    }

    pub fn name(&self, item: ItemRef) -> &str {
        self.names.get(&item).map_or("the function", String::as_str)
    }

    pub fn call(&self, item: ItemRef) -> &Effects {
        match item {
            ItemRef::Own(id) => &self.own[id.index()],
            ItemRef::Other(id) => &self.others[id],
        }
    }

    pub fn derived(&self, item: ItemRef) -> bool {
        self.derived.contains(&item)
    }

    fn state(&self, state: ItemRef) -> (bool, bool) {
        match state {
            ItemRef::Own(id) => self.own_states[id.index()],
            ItemRef::Other(id) => self.other_states[id],
        }
    }

    pub fn is_let(&self, state: ItemRef) -> bool {
        self.state(state).0
    }

    /// Whether a use of a top-level binding may run its initializer.
    pub fn lazy(&self, state: ItemRef) -> bool {
        self.state(state).1
    }

    /// The effects of a use of a top-level binding.
    pub fn read(&self, state: ItemRef) -> &Effects {
        if self.lazy(state) {
            self.call(state)
        } else {
            &self.none
        }
    }

    /// Whether a read may run the initializer of a top-level binding.
    pub fn has_lazy(&self) -> bool {
        !self.acting.is_empty()
    }

    /// Whether the first use of a lazy binding may do more than give a value and change variables.
    pub fn acts(&self, state: ItemRef) -> bool {
        match state {
            ItemRef::Own(id) => self.acting[id.index()],
            ItemRef::Other(id) => self.others_acting[id],
        }
    }

    /// Whether the program can see the order of an access and of the first use of `other`: both do more than give a
    /// value, or one initializer changes what the other reads or changes. `state` is the binding that the access
    /// names, and `traps` tells that the access may trap.
    pub fn ordered(&self, state: Option<ItemRef>, traps: bool, other: ItemRef) -> bool {
        if state == Some(other) || !self.lazy(other) {
            return false;
        }
        let meet = |a: &Effects, b: &Effects| {
            a.wild
                || (a.writes.iter())
                    .any(|state| b.writes.contains(state) || b.reads.contains(state))
        };
        let second = self.read(other);
        traps && self.acts(other)
            || state.is_some_and(|state| {
                let first = self.read(state);
                self.acts(state) && self.acts(other) || meet(first, second) || meet(second, first)
            })
    }

    /// Adds the effects of the function that an argument holds, and gives its captures. `functions` has the locals that
    /// hold one: lowering puts a lambda written at a call into a temporary.
    pub fn passed<'a>(
        &self,
        ir: &FileIr,
        value: &'a Expr,
        functions: &FxHashMap<LocalId, &'a Expr>,
        effects: &mut Effects,
    ) -> &'a [Expr] {
        if !holds_function(ir, value.ty) {
            return &[];
        }
        let source =
            (value.whole_local()).map_or(Some(value), |local| functions.get(&local).copied());
        match source.map(|source| &source.kind) {
            Some(ExprKind::FnRef(item, captures)) => {
                effects.join(self.call(*item));
                return captures;
            }
            Some(ExprKind::Lit(Lit::Null)) => {}
            _ => effects.wild = true,
        }
        &[]
    }

    fn read_block<'a>(
        &self,
        ir: &FileIr,
        block: &'a Block,
        functions: &mut FxHashMap<LocalId, &'a Expr>,
        effects: &mut Effects,
    ) {
        for statement in &block.stmts {
            let place = match &statement.kind {
                StmtKind::Assign { place, .. } => Some(place),
                StmtKind::ForEach {
                    kind: LoopKind::Mut(_),
                    over:
                        Expr {
                            kind: ExprKind::Use { place, .. },
                            ..
                        },
                    ..
                } => Some(place),
                _ => None,
            };
            if let Some(Place {
                root: Root::State(state),
                ..
            }) = place
            {
                effects.writes.insert(*state);
            }
            if let StmtKind::Let {
                local,
                init: Some(init),
            } = &statement.kind
                && let ExprKind::FnRef(..) = init.kind
            {
                functions.insert(*local, init);
            }
            for value in crate::never::statement_values(statement) {
                self.read_value(ir, value, functions, effects);
            }
            if let StmtKind::Match { arms, .. } = &statement.kind {
                for guard in arms.iter().filter_map(|arm| arm.guard.as_ref()) {
                    self.read_value(ir, guard, functions, effects);
                }
            }
            for body in crate::never::child_blocks(statement) {
                self.read_block(ir, body, functions, effects);
            }
        }
    }

    fn read_value<'a>(
        &self,
        ir: &FileIr,
        value: &'a Expr,
        functions: &mut FxHashMap<LocalId, &'a Expr>,
        effects: &mut Effects,
    ) {
        match &value.kind {
            ExprKind::Use { place, .. } => {
                if let Root::State(state) = place.root {
                    effects.include(self.read(state));
                    effects.reads.insert(state);
                }
            }
            ExprKind::Call(call) => {
                match call.callee {
                    Callee::Fn(item) => effects.include(self.call(item)),
                    Callee::Local(_) => effects.wild = true,
                    Callee::Intrinsic(_) | Callee::Hidden { .. } => {}
                }
                for arg in &call.args {
                    match arg {
                        Arg::Mut(place, _) => {
                            if let Root::State(state) = place.root {
                                effects.include(self.read(state));
                                effects.writes.insert(state);
                            }
                        }
                        // The effects of the callee do not have what its function argument does.
                        Arg::Value(value) => {
                            self.passed(ir, value, functions, effects);
                        }
                    }
                }
            }
            // A call may run the function: `passed` adds what it changes.
            ExprKind::FnRef(item, _) => effects.reads.extend(&self.call(*item).reads),
            ExprKind::Await(_) | ExprKind::Foreign(_) | ExprKind::ToCanoa(_) => effects.wild = true,
            ExprKind::Match { arms, .. } => {
                for arm in arms {
                    if let ArmValue::Leave(body) = &arm.value {
                        self.read_block(ir, body, functions, effects);
                    }
                }
            }
            _ => {}
        }
        for child in crate::never::children(value, true) {
            self.read_value(ir, child, functions, effects);
        }
    }
}

/// For each item, whether its code may write output, read input or trap, by itself or through a call.
fn acting(ir: &FileIr, others: &IdVec<OtherId, bool>) -> Vec<bool> {
    let mut acting = vec![false; ir.items.len()];
    let mut callers = vec![Vec::new(); ir.items.len()];
    for (index, item) in ir.items.iter().enumerate() {
        let (ItemKind::Fn(Func { body, .. })
        | ItemKind::Derived(Derived {
            func: Func { body, .. },
            ..
        })
        | ItemKind::State(StateCell {
            init: StateInit::Lazy(body),
            ..
        })) = &item.kind
        else {
            continue;
        };
        let mut uses = |item: ItemRef| match item {
            ItemRef::Own(id) => {
                callers[id.index()].push(index);
                false
            }
            ItemRef::Other(id) => others[id],
        };
        let mut acts = assigns(body, &mut uses);
        canoa_ir::walk::each_expr(body, &mut |value| {
            acts |= match &value.kind {
                ExprKind::Use { place, .. } => accesses(place, &mut uses),
                ExprKind::Call(call) => {
                    let mut changed = false;
                    let mut accessed = false;
                    for arg in &call.args {
                        if let Arg::Mut(place, _) = arg {
                            changed = true;
                            accessed |= accesses(place, &mut uses);
                        }
                    }
                    let called = match call.callee {
                        Callee::Fn(item) => uses(item),
                        Callee::Intrinsic(Intrinsic::ArraySwap) => true,
                        Callee::Intrinsic(key) => match info(key).effect {
                            Effect::Pure => false,
                            Effect::MayTrap => true,
                            // A change of a variable is in the writes.
                            Effect::Effect => !changed,
                        },
                        Callee::Hidden { kind, .. } => kind != DerivedKind::Copy,
                        Callee::Local(_) => true,
                    };
                    accessed || called
                }
                ExprKind::FnRef(item, _) => uses(*item),
                ExprKind::Unary { mark, .. } | ExprKind::Binary { mark, .. } => may_trap(*mark),
                ExprKind::Unwrap { proved, .. } => !proved,
                ExprKind::Await(_)
                | ExprKind::Spawn(_)
                | ExprKind::Foreign(_)
                | ExprKind::ToCanoa(_) => true,
                _ => false,
            };
        });
        acting[index] = acts;
    }
    let mut work: Vec<_> = (0..acting.len()).filter(|index| acting[*index]).collect();
    while let Some(index) = work.pop() {
        for caller in std::mem::take(&mut callers[index]) {
            if !std::mem::replace(&mut acting[caller], true) {
                work.push(caller);
            }
        }
    }
    acting
}

fn may_trap(mark: OpMark) -> bool {
    mark.zero_test || mark.proof == Proof::Checked
}

/// Whether an access of the place acts: it may trap, or it is a use of a binding that `uses` counts.
fn accesses(place: &Place, uses: &mut dyn FnMut(ItemRef) -> bool) -> bool {
    matches!(place.root, Root::State(state) if uses(state))
        || (place.steps.iter()).any(|step| {
            matches!(
                step,
                Step::Index { .. } | Step::Entry { .. } | Step::Unwrap { proved: false }
            )
        })
}

/// Whether an assignment of the block does an access that acts, or an operation that may trap.
fn assigns(block: &Block, uses: &mut dyn FnMut(ItemRef) -> bool) -> bool {
    let mut acts = false;
    for statement in &block.stmts {
        if let StmtKind::Assign {
            place, op, mark, ..
        } = &statement.kind
        {
            acts |= accesses(place, uses) || op.is_some() && may_trap(*mark);
        }
        for child in canoa_ir::walk::child_blocks(statement) {
            acts |= assigns(child, uses);
        }
    }
    acts
}
