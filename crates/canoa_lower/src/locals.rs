//! Step 12's unused-local forms. A discarded initializer still runs when it can act or trap.
use canoa_base::{FxHashSet, IdVec};
use canoa_ir::*;

/// The cells of this file and of the others that hold a constant.
fn constants(ir: &FileIr) -> (Vec<bool>, Vec<bool>) {
    let own = ir
        .items
        .iter()
        .map(|item| {
            matches!(
                &item.kind,
                ItemKind::State(StateCell {
                    init: StateInit::Constant(_),
                    owner: None,
                    ..
                })
            )
        })
        .collect();
    let others = ir
        .others
        .iter()
        .map(|(_, item)| matches!(item.kind, OtherKind::State { constant: true, .. }))
        .collect();
    (own, others)
}

/// A local is unused when a dropped branch held its reads (ir, section 3.2) or when a place took over its name.
pub(crate) fn note_unused(ir: &mut FileIr) {
    for item in &mut ir.items {
        let (body, locals) = match &mut item.kind {
            ItemKind::Fn(func) | ItemKind::Derived(canoa_ir::Derived { func, .. }) => {
                (&func.body, &mut func.locals)
            }
            ItemKind::State(StateCell {
                init: StateInit::Lazy(body),
                locals,
                ..
            }) => (&*body, locals),
            _ => continue,
        };
        let mut read = vec![false; locals.len()];
        read_block(body, &mut |local| read[local.0 as usize] = true);
        for (local, read) in read.into_iter().enumerate() {
            locals[LocalId(local as u32)].unused = !read;
        }
    }
}

/// Row 21: no statement stays after one that does not complete.
pub(crate) fn trim(ir: &mut FileIr) {
    let (own, others) = constants(ir);
    let quiet = Quiet {
        types: &ir.types,
        own,
        others,
    };
    for item in &mut ir.items {
        let body = match &mut item.kind {
            ItemKind::Fn(func) | ItemKind::Derived(canoa_ir::Derived { func, .. }) => {
                &mut func.body
            }
            ItemKind::State(StateCell {
                init: StateInit::Lazy(body),
                ..
            }) => body,
            _ => continue,
        };
        crate::never::block(body, &ir.types, &quiet);
    }
}

pub(crate) fn run(ir: &mut FileIr, trim_never: bool) {
    if trim_never {
        trim(ir);
    }
    let (own, others) = constants(ir);
    let quiet = Quiet {
        types: &ir.types,
        own,
        others,
    };
    let swift_indices = ir.legal_for == Some(canoa_base::Target::Swift);
    for item in &mut ir.items {
        match &mut item.kind {
            ItemKind::Fn(func) | ItemKind::Derived(canoa_ir::Derived { func, .. }) => {
                let protected = func.native_mut().into_iter().collect();
                clean(
                    &mut func.body,
                    &mut func.locals,
                    &quiet,
                    swift_indices,
                    protected,
                );
                renumber_labels(&func.body, &mut func.labels);
            }
            ItemKind::State(state) => {
                if let StateInit::Lazy(body) = &mut state.init {
                    clean(
                        body,
                        &mut state.locals,
                        &quiet,
                        swift_indices,
                        FxHashSet::default(),
                    );
                    renumber_labels(body, &mut state.labels);
                }
            }
            ItemKind::Main(_) | ItemKind::Type(_) => {}
        }
    }
}
pub(crate) struct Quiet<'a> {
    types: &'a IdVec<TypeId, Type>,
    own: Vec<bool>,
    others: Vec<bool>,
}
impl<'a> Quiet<'a> {
    /// Without module-state facts, retain every state read before an exit.
    pub(crate) fn conservative(types: &'a IdVec<TypeId, Type>) -> Self {
        Self {
            types,
            own: Vec::new(),
            others: Vec::new(),
        }
    }
    pub(crate) fn expr(&self, value: &Expr) -> bool {
        match &value.kind {
            ExprKind::Lit(_) | ExprKind::FnRef(..) => true,
            ExprKind::Record { fields, .. } => fields.iter().all(|field| self.expr(&field.value)),
            ExprKind::Variant { payload, .. } => payload.iter().all(|value| self.expr(value)),
            ExprKind::Tuple(parts) => parts.iter().all(|part| self.expr(part)),
            ExprKind::Array(parts) => parts
                .iter()
                .all(|part| matches!(part, ArrayPart::Elem(_)) && self.expr(part.value())),
            ExprKind::Use { place, .. }
                if place.steps.iter().any(|step| {
                    matches!(
                        step,
                        Step::Unwrap { proved: false } | Step::Index { .. } | Step::Entry { .. }
                    )
                }) =>
            {
                false
            }
            ExprKind::Use { place, .. } => match place.root {
                Root::Local(_) => true,
                Root::State(ItemRef::Own(id)) => {
                    self.own.get(id.0 as usize).copied().unwrap_or(false)
                }
                Root::State(ItemRef::Other(id)) => {
                    self.others.get(id.0 as usize).copied().unwrap_or(false)
                }
            },
            ExprKind::Call(call) => {
                matches!(
                    call.callee,
                    Callee::Intrinsic(
                        Intrinsic::ArrayLength
                            | Intrinsic::FloatNaN
                            | Intrinsic::FloatInfinity
                            | Intrinsic::FloatConstruct
                            | Intrinsic::StringCount
                            | Intrinsic::CellNew
                            | Intrinsic::MapConstruct
                            | Intrinsic::SetConstruct
                    )
                ) && call
                    .args
                    .iter()
                    .all(|arg| arg.as_value().is_some_and(|value| self.expr(value)))
            }
            ExprKind::Unary { operand, .. } | ExprKind::Is { operand, .. } => self.expr(operand),
            ExprKind::Unwrap { operand, proved } => *proved && self.expr(operand),
            ExprKind::Binary {
                op, lhs, rhs, mark, ..
            } => {
                !(self.types[value.ty] == Type::String
                    || self.types[lhs.ty] == Type::Int
                        && (matches!(mark.proof, Proof::Checked | Proof::Index)
                            && matches!(
                                op,
                                BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Rem | BinOp::Pow
                            )
                            || mark.zero_test))
                    && self.expr(lhs)
                    && self.expr(rhs)
            }
            ExprKind::And(lhs, rhs) | ExprKind::Or(lhs, rhs) | ExprKind::Coalesce(lhs, rhs) => {
                self.expr(lhs) && self.expr(rhs)
            }
            ExprKind::Cond { cond, then, els } => {
                self.expr(cond) && self.expr(then) && self.expr(els)
            }
            ExprKind::Try(_)
            | ExprKind::Foreign(_)
            | ExprKind::ToCanoa(_)
            | ExprKind::Await(_)
            | ExprKind::Spawn(_)
            | ExprKind::Template(_)
            | ExprKind::Exit(_)
            | ExprKind::Match { .. } => false,
        }
    }
}
fn clean(
    body: &mut Block,
    locals: &mut IdVec<LocalId, Local>,
    quiet: &Quiet<'_>,
    swift_indices: bool,
    // Writing one of these changes a value of the caller or of an array, also when nothing reads it here.
    mut protected: FxHashSet<LocalId>,
) {
    let mut read = vec![0; locals.len()];
    let mut removable = vec![Vec::new(); locals.len()];
    let mut blocks = vec![&*body];
    while let Some(block) = blocks.pop() {
        for statement in &block.stmts {
            for value in crate::never::statement_values(statement) {
                blocks.extend(crate::never::expr_blocks(value));
            }
            match &statement.kind {
                StmtKind::ForEach {
                    binding: LoopBinding::One(local),
                    kind,
                    body,
                    ..
                } => {
                    if matches!(kind, LoopKind::Mut(_)) {
                        protected.insert(*local);
                    }
                    blocks.push(body);
                }
                StmtKind::ForRange { body, .. }
                | StmtKind::While { body, .. }
                | StmtKind::Scope(body)
                | StmtKind::Labeled { body, .. } => blocks.push(body),
                StmtKind::If { then, els, .. } | StmtKind::NativeIf { then, els, .. } => {
                    blocks.extend([then, els])
                }
                StmtKind::Match { arms, .. } => {
                    for arm in arms {
                        blocks.push(&arm.body);
                        if let Some(guard) = &arm.guard {
                            blocks.extend(crate::never::expr_blocks(guard));
                        }
                    }
                }
                _ => {}
            }
        }
    }
    reads(body, quiet, &mut read, &mut removable, &protected);
    let mut work: Vec<_> = locals
        .iter()
        .filter_map(|(id, local)| {
            (local.kind != LocalKind::Scratch && read[id.0 as usize] == 0).then_some(id)
        })
        .collect();
    // Removing a quiet write also removes its reads. Propagate only those changes;
    // an effectful write becomes a Drop and retains every read.
    while let Some(unused) = work.pop() {
        for dependency in std::mem::take(&mut removable[unused.0 as usize]) {
            let count = &mut read[dependency.0 as usize];
            *count -= 1;
            if *count == 0 && locals[dependency].kind != LocalKind::Scratch {
                work.push(dependency);
            }
        }
    }
    for (index, count) in read.into_iter().enumerate() {
        let local = &mut locals[LocalId(index as u32)];
        local.unused = local.kind != LocalKind::Scratch && count == 0;
    }
    prune(body, locals, quiet);
    strip_labels(body, locals);
    for index in 0..locals.len() {
        let local = &mut locals[LocalId(index as u32)];
        if local.kind != LocalKind::Scratch {
            local.changed = false;
        }
    }
    let mut changes = Changes {
        swift_indices,
        initialized: locals
            .iter()
            .map(|(_, local)| local.kind == LocalKind::Param)
            .collect(),
        journal: Vec::new(),
        blocks: Vec::new(),
        reachable: true,
    };
    changes.block(body, locals, quiet.types);
    renumber(body, locals);
}

// Deferred initialization does not require a mutable native binding. Record only
// initialized locals changed by each branch, so joins do not copy the local table.
struct Changes {
    swift_indices: bool,
    initialized: Vec<bool>,
    journal: Vec<LocalId>,
    blocks: Vec<(LabelId, usize, Vec<Vec<LocalId>>)>,
    reachable: bool,
}
impl Changes {
    fn initialize(&mut self, local: LocalId) {
        if !self.initialized[local.0 as usize] {
            self.initialized[local.0 as usize] = true;
            self.journal.push(local);
        }
    }
    fn rollback(&mut self, checkpoint: usize) -> Vec<LocalId> {
        let changes: Vec<_> = self.journal.drain(checkpoint..).collect();
        for local in &changes {
            self.initialized[local.0 as usize] = false;
        }
        changes
    }
    fn block_break(&mut self, label: Option<LabelId>) {
        if self.reachable
            && let Some(label) = label
            && let Some((_, start, exits)) =
                self.blocks.iter_mut().rev().find(|(id, _, _)| *id == label)
        {
            exits.push(self.journal[*start..].to_vec());
        }
    }
    fn pattern(&mut self, pattern: &Pattern) {
        pattern_locals(pattern, &mut |local| self.initialize(local));
    }
    fn join(&mut self, exits: &[Vec<LocalId>]) {
        if let Some(first) = exits.first() {
            for local in first {
                if exits[1..].iter().all(|exit| exit.contains(local)) {
                    self.initialize(*local);
                }
            }
        }
    }
    fn expr(
        &mut self,
        value: &Expr,
        locals: &mut IdVec<LocalId, Local>,
        types: &IdVec<TypeId, Type>,
    ) {
        if let ExprKind::Match { subject, arms, .. } = &value.kind {
            self.expr(subject, locals, types);
            let checkpoint = self.journal.len();
            let mut exits = Vec::new();
            for arm in arms {
                self.pattern(&arm.pattern);
                if let Some(guard) = &arm.guard {
                    self.expr(guard, locals, types);
                }
                match &arm.value {
                    ArmValue::Expr(value) => {
                        self.expr(value, locals, types);
                        let changes = self.rollback(checkpoint);
                        if types[value.ty] != Type::Never {
                            exits.push(changes);
                        }
                    }
                    ArmValue::Leave(body) => {
                        self.block(body, locals, types);
                        self.rollback(checkpoint);
                    }
                }
            }
            self.join(&exits);
            return;
        }
        for child in crate::never::children(value, true) {
            self.expr(child, locals, types);
        }
        if let ExprKind::Exit(Exit::Break(label)) = value.kind {
            self.block_break(label);
        }
        if let ExprKind::Call(call) = &value.kind {
            for arg in &call.args {
                if let Arg::Mut(
                    place @ Place {
                        root: Root::Local(local),
                        ..
                    },
                    _,
                ) = arg
                    && !in_cell(place)
                {
                    locals[*local].changed = true;
                }
            }
        }
    }
    fn block(
        &mut self,
        body: &Block,
        locals: &mut IdVec<LocalId, Local>,
        types: &IdVec<TypeId, Type>,
    ) -> bool {
        let mut completes = true;
        let reachable = self.reachable;
        for statement in &body.stmts {
            self.reachable = reachable && completes;
            for value in crate::never::statement_values(statement) {
                self.expr(value, locals, types);
            }
            match &statement.kind {
                StmtKind::Let {
                    local,
                    init: Some(_),
                } => self.initialize(*local),
                StmtKind::Assign {
                    place:
                        place @ Place {
                            root: Root::Local(local),
                            ..
                        },
                    ..
                } if !in_cell(place) => {
                    if self.initialized[local.0 as usize] {
                        locals[*local].changed = true;
                    }
                    self.initialize(*local);
                }
                StmtKind::If { then, els, .. } | StmtKind::NativeIf { then, els, .. } => {
                    let checkpoint = self.journal.len();
                    let a = self.block(then, locals, types);
                    let then_changes = self.rollback(checkpoint);
                    let z = self.block(els, locals, types);
                    // Keep the else branch when both branches terminate, matching
                    // validation of the remaining unreachable statements on TS/Kotlin.
                    if a {
                        let else_changes = self.rollback(checkpoint);
                        let other: std::collections::HashSet<_> =
                            else_changes.into_iter().collect();
                        for local in then_changes {
                            if !z || other.contains(&local) {
                                self.initialize(local);
                            }
                        }
                    }
                    completes &= a || z;
                }
                StmtKind::Match { arms, .. } => {
                    let checkpoint = self.journal.len();
                    let mut exits = Vec::new();
                    for arm in arms {
                        self.pattern(&arm.pattern);
                        if let Some(guard) = &arm.guard {
                            self.expr(guard, locals, types);
                        }
                        let normal = self.block(&arm.body, locals, types);
                        let changes = self.rollback(checkpoint);
                        if normal {
                            exits.push(changes);
                        }
                    }
                    completes &= !exits.is_empty();
                    self.join(&exits);
                }
                StmtKind::While { body, .. } => {
                    let checkpoint = self.journal.len();
                    self.block(body, locals, types);
                    self.rollback(checkpoint);
                }
                StmtKind::ForRange { counter, body, .. }
                | StmtKind::ForEach {
                    binding: LoopBinding::One(counter),
                    body,
                    ..
                } => {
                    self.initialize(*counter);
                    let checkpoint = self.journal.len();
                    self.block(body, locals, types);
                    self.rollback(checkpoint);
                }
                StmtKind::Labeled { label, body } => {
                    let checkpoint = self.journal.len();
                    self.blocks.push((*label, checkpoint, Vec::new()));
                    let normal = self.block(body, locals, types);
                    let changes = self.rollback(checkpoint);
                    let (_, _, mut exits) = self.blocks.pop().expect("block scope");
                    if normal {
                        exits.push(changes);
                    }
                    completes &= !exits.is_empty();
                    if let Some(first) = exits.first() {
                        let mut guaranteed: FxHashSet<_> = first.iter().copied().collect();
                        for incoming in &exits[1..] {
                            let incoming: FxHashSet<_> = incoming.iter().copied().collect();
                            guaranteed.retain(|local| incoming.contains(local));
                        }
                        for local in guaranteed {
                            self.initialize(local);
                        }
                    }
                }
                StmtKind::Break(label) => {
                    self.block_break(*label);
                    completes = false;
                }
                StmtKind::Scope(body) => completes &= self.block(body, locals, types),
                StmtKind::Expr(value) | StmtKind::Drop(value) if types[value.ty] == Type::Never => {
                    completes = false
                }
                StmtKind::Return(_) | StmtKind::Continue(_) | StmtKind::Unreachable => {
                    completes = false
                }
                _ => {}
            }
            // Swift indices do not borrow mutably; only element writes change its root.
            if let StmtKind::ForEach {
                binding: LoopBinding::One(binding),
                over:
                    Expr {
                        kind: ExprKind::Use { place, .. },
                        ..
                    },
                kind: LoopKind::Mut(_),
                ..
            } = &statement.kind
                && (!self.swift_indices || locals[*binding].changed)
                && let Root::Local(local) = place.root
                && !in_cell(place)
            {
                locals[local].changed = true;
            }
        }
        self.reachable = reachable;
        completes
    }
}
fn expr_jumps_to(value: &Expr, label: LabelId) -> bool {
    if matches!(value.kind, ExprKind::Exit(Exit::Break(Some(target)) | Exit::Continue(Some(target))) if target == label)
    {
        return true;
    }
    if let ExprKind::Match { arms, .. } = &value.kind
        && arms
            .iter()
            .any(|arm| matches!(&arm.value, ArmValue::Leave(body) if jumps_to(body, label)))
    {
        return true;
    }
    crate::never::children(value, true)
        .into_iter()
        .any(|value| expr_jumps_to(value, label))
}
fn jumps_to(body: &Block, label: LabelId) -> bool {
    body.stmts.iter().any(|statement| {
        if matches!(statement.kind, StmtKind::Break(Some(target)) | StmtKind::Continue(Some(target)) if target == label) {
            return true;
        }
        if crate::never::statement_values(statement)
            .into_iter()
            .any(|value| expr_jumps_to(value, label))
        {
            return true;
        }
        match &statement.kind {
            StmtKind::Scope(body)
            | StmtKind::Labeled { body, .. }
            | StmtKind::While { body, .. }
            | StmtKind::ForRange { body, .. }
            | StmtKind::ForEach { body, .. } => jumps_to(body, label),
            StmtKind::If { then, els, .. } | StmtKind::NativeIf { then, els, .. } => {
                jumps_to(then, label) || jumps_to(els, label)
            }
            StmtKind::Match { arms, .. } => arms.iter().any(|arm| {
                arm.guard
                    .as_ref()
                    .is_some_and(|guard| expr_jumps_to(guard, label))
                    || jumps_to(&arm.body, label)
            }),
            _ => false,
        }
    })
}
fn strip_labels(body: &mut Block, locals: &IdVec<LocalId, Local>) {
    let mut kept = Vec::with_capacity(body.stmts.len());
    for mut statement in std::mem::take(&mut body.stmts) {
        for value in crate::never::statement_values_mut(&mut statement) {
            crate::never::expr_blocks_mut(value, &mut |body| strip_labels(body, locals));
        }
        match &mut statement.kind {
            StmtKind::Scope(body)
            | StmtKind::Labeled { body, .. }
            | StmtKind::While { body, .. }
            | StmtKind::ForRange { body, .. }
            | StmtKind::ForEach { body, .. } => strip_labels(body, locals),
            StmtKind::Match { arms, .. } => {
                for arm in arms {
                    if let Some(guard) = &mut arm.guard {
                        crate::never::expr_blocks_mut(guard, &mut |body| {
                            strip_labels(body, locals)
                        });
                    }
                    strip_labels(&mut arm.body, locals);
                }
            }
            StmtKind::If { then, els, .. } | StmtKind::NativeIf { then, els, .. } => {
                strip_labels(then, locals);
                strip_labels(els, locals);
            }
            _ => {}
        }
        if let StmtKind::While { label, body, .. }
        | StmtKind::ForRange { label, body, .. }
        | StmtKind::ForEach { label, body, .. } = &mut statement.kind
            && label.is_some_and(|name| !jumps_to(body, name))
        {
            *label = None;
        }
        if let StmtKind::Labeled { label, body } = &mut statement.kind
            && !jumps_to(body, *label)
        {
            let scoped = body.stmts.iter().any(|statement| matches!(statement.kind, StmtKind::Let { local, .. } if matches!(locals[local].name, Name::User(_))));
            if scoped {
                statement.kind = StmtKind::Scope(std::mem::take(body));
            } else {
                kept.append(&mut body.stmts);
                continue;
            }
        }
        kept.push(statement);
    }
    body.stmts = kept;
}
fn number_expr_labels(value: &Expr, labels: &mut IdVec<LabelId, Name>, next: &mut u32) {
    if let ExprKind::Match { subject, arms, .. } = &value.kind {
        number_expr_labels(subject, labels, next);
        for arm in arms {
            if let Some(guard) = &arm.guard {
                number_expr_labels(guard, labels, next);
            }
            match &arm.value {
                ArmValue::Expr(value) => number_expr_labels(value, labels, next),
                ArmValue::Leave(body) => number_labels(body, labels, next),
            }
        }
    } else {
        for value in crate::never::children(value, true) {
            number_expr_labels(value, labels, next);
        }
    }
}
pub(crate) fn renumber_labels(body: &Block, labels: &mut IdVec<LabelId, Name>) {
    number_labels(body, labels, &mut 0);
}
fn number_labels(body: &Block, labels: &mut IdVec<LabelId, Name>, next: &mut u32) {
    for statement in &body.stmts {
        for value in crate::never::statement_values(statement) {
            number_expr_labels(value, labels, next);
        }
        match &statement.kind {
            StmtKind::Labeled { label, body } => {
                if let Name::Label(number) = &mut labels[*label] {
                    *next += 1;
                    *number = *next;
                }
                number_labels(body, labels, next);
            }
            StmtKind::While { label, body, .. }
            | StmtKind::ForRange { label, body, .. }
            | StmtKind::ForEach { label, body, .. } => {
                if let Some(label) = label
                    && let Name::Label(number) = &mut labels[*label]
                {
                    *next += 1;
                    *number = *next;
                }
                number_labels(body, labels, next);
            }
            StmtKind::Scope(body) => number_labels(body, labels, next),
            StmtKind::If { then, els, .. } | StmtKind::NativeIf { then, els, .. } => {
                number_labels(then, labels, next);
                number_labels(els, labels, next);
            }
            StmtKind::Match { arms, .. } => {
                for arm in arms {
                    if let Some(guard) = &arm.guard {
                        number_expr_labels(guard, labels, next);
                    }
                    number_labels(&arm.body, labels, next);
                }
            }
            _ => {}
        }
    }
}

pub(crate) fn renumber(body: &Block, locals: &mut IdVec<LocalId, Local>) {
    let mut next = 0;
    // The parameter of a lambda with a pattern has no name in the source.
    for index in 0..locals.len() {
        let local = &mut locals[LocalId(index as u32)];
        if local.kind == LocalKind::Param
            && let Name::Temp { n, .. } = &mut local.name
        {
            next += 1;
            *n = next;
        }
    }
    numbers(body, locals, &mut next);
}
pub(crate) fn pattern_locals(pattern: &Pattern, visit: &mut impl FnMut(LocalId)) {
    match pattern {
        Pattern::Bind { local, .. } => visit(*local),
        Pattern::Tuple(parts) => {
            for part in parts {
                pattern_locals(part, visit);
            }
        }
        Pattern::Record(fields) => {
            for (_, part) in fields {
                pattern_locals(part, visit);
            }
        }
        Pattern::Variant {
            payload: Some(parts),
            ..
        } => {
            for part in parts {
                pattern_locals(part, visit);
            }
        }
        Pattern::Or(parts) => {
            if let Some(first) = parts.first() {
                pattern_locals(first, visit);
            }
        }
        _ => {}
    }
}
fn number_pattern(pattern: &Pattern, locals: &mut IdVec<LocalId, Local>, next: &mut u32) {
    let mut bindings = Vec::new();
    pattern_locals(pattern, &mut |local| bindings.push(local));
    bindings.sort_unstable_by_key(|local| local.0);
    bindings.dedup();
    for local in bindings {
        if let Name::Temp { n, .. } = &mut locals[local].name {
            *next += 1;
            *n = *next;
        }
    }
}
fn number_expr(value: &Expr, locals: &mut IdVec<LocalId, Local>, next: &mut u32) {
    if let ExprKind::Match { subject, arms, .. } = &value.kind {
        number_expr(subject, locals, next);
        for arm in arms {
            number_pattern(&arm.pattern, locals, next);
            if let Some(guard) = &arm.guard {
                number_expr(guard, locals, next);
            }
            match &arm.value {
                ArmValue::Expr(value) => number_expr(value, locals, next),
                ArmValue::Leave(body) => numbers(body, locals, next),
            }
        }
    } else {
        for child in crate::never::children(value, true) {
            number_expr(child, locals, next);
        }
    }
}
fn numbers(body: &Block, locals: &mut IdVec<LocalId, Local>, next: &mut u32) {
    for statement in &body.stmts {
        for value in crate::never::statement_values(statement) {
            number_expr(value, locals, next);
        }
        match &statement.kind {
            StmtKind::Let { local, .. } => {
                if let Name::Temp { n, .. } = &mut locals[*local].name {
                    *next += 1;
                    *n = *next;
                }
            }
            StmtKind::Match { arms, .. } => {
                for arm in arms {
                    number_pattern(&arm.pattern, locals, next);
                    if let Some(guard) = &arm.guard {
                        number_expr(guard, locals, next);
                    }
                    numbers(&arm.body, locals, next);
                }
            }
            StmtKind::If { then, els, .. } | StmtKind::NativeIf { then, els, .. } => {
                numbers(then, locals, next);
                numbers(els, locals, next);
            }
            StmtKind::ForRange { counter, body, .. } => {
                if let Name::Temp { n, .. } = &mut locals[*counter].name {
                    *next += 1;
                    *n = *next;
                }
                numbers(body, locals, next);
            }
            StmtKind::ForEach {
                binding: LoopBinding::One(local),
                scratch,
                body,
                ..
            } => {
                for id in scratch.i.get().into_iter().chain([*local]) {
                    if let Name::Temp { n, .. } = &mut locals[id].name {
                        *next += 1;
                        *n = *next;
                    }
                }
                numbers(body, locals, next);
            }
            StmtKind::While { body, .. }
            | StmtKind::Scope(body)
            | StmtKind::Labeled { body, .. } => numbers(body, locals, next),
            _ => {}
        }
    }
}
fn read_place(place: &Place, read: &mut impl FnMut(LocalId)) {
    for index in place.indices() {
        read_expr(index, read);
    }
    if let Root::Local(local) = place.root {
        read(local);
    }
}
fn read_expr(value: &Expr, read: &mut impl FnMut(LocalId)) {
    match &value.kind {
        ExprKind::Exit(Exit::Return(Some(value))) => read_expr(value, read),
        ExprKind::Exit(_) => {}
        ExprKind::FnRef(_, captures) => {
            for capture in captures {
                read_expr(capture, read);
            }
        }
        ExprKind::Array(parts) => {
            for part in parts {
                read_expr(part.value(), read);
            }
        }
        ExprKind::Tuple(parts) | ExprKind::Variant { payload: parts, .. } => {
            for part in parts {
                read_expr(part, read);
            }
        }
        ExprKind::Record { fields, .. } => {
            for field in fields {
                read_expr(&field.value, read);
            }
        }
        ExprKind::Use { place, .. } => read_place(place, read),
        ExprKind::Call(call) => {
            if let Callee::Local(local) = call.callee {
                read(local);
            }
            for arg in &call.args {
                match arg {
                    Arg::Value(value) => read_expr(value, read),
                    Arg::Mut(place, _) => read_place(place, read),
                }
            }
        }
        ExprKind::Foreign(op) => {
            for operand in op.operands() {
                read_expr(operand, read);
            }
        }
        ExprKind::Try(operand)
        | ExprKind::ToCanoa(operand)
        | ExprKind::Await(operand)
        | ExprKind::Spawn(operand)
        | ExprKind::Unary { operand, .. }
        | ExprKind::Unwrap { operand, .. }
        | ExprKind::Is { operand, .. } => read_expr(operand, read),
        ExprKind::Binary { lhs, rhs, .. }
        | ExprKind::And(lhs, rhs)
        | ExprKind::Or(lhs, rhs)
        | ExprKind::Coalesce(lhs, rhs) => {
            read_expr(lhs, read);
            read_expr(rhs, read);
        }
        ExprKind::Match { subject, arms, .. } => {
            read_expr(subject, read);
            for arm in arms {
                if let Some(guard) = &arm.guard {
                    read_expr(guard, read);
                }
                match &arm.value {
                    ArmValue::Expr(value) => read_expr(value, read),
                    ArmValue::Leave(body) => read_block(body, read),
                }
            }
        }
        ExprKind::Cond { cond, then, els } => {
            read_expr(cond, read);
            read_expr(then, read);
            read_expr(els, read);
        }
        ExprKind::Template(template) => {
            for part in &template.parts {
                if let TemplatePart::Hole(value) = part {
                    read_expr(value, read);
                }
            }
        }
        ExprKind::Lit(_) => {}
    }
}
fn read_block(body: &Block, read: &mut impl FnMut(LocalId)) {
    for statement in &body.stmts {
        read_statement(statement, read);
    }
}
pub(crate) fn read_statement(statement: &Stmt, read: &mut impl FnMut(LocalId)) {
    match &statement.kind {
        StmtKind::Let {
            init: Some(value), ..
        }
        | StmtKind::Return(Some(value))
        | StmtKind::Expr(value)
        | StmtKind::Drop(value) => read_expr(value, read),
        StmtKind::Assign { place, value, .. } => {
            for index in place.indices() {
                read_expr(index, read);
            }
            read_expr(value, read);
        }
        StmtKind::If { cond, then, els } => {
            read_expr(cond, read);
            read_block(then, read);
            read_block(els, read);
        }
        StmtKind::NativeIf { then, els, .. } => {
            read_block(then, read);
            read_block(els, read);
        }
        StmtKind::Match { subject, arms, .. } => {
            read_expr(subject, read);
            for arm in arms {
                if let Some(guard) = &arm.guard {
                    read_expr(guard, read);
                }
                read_block(&arm.body, read);
            }
        }
        StmtKind::While { cond, body, .. } => {
            read_expr(cond, read);
            read_block(body, read);
        }
        StmtKind::ForRange { range, body, .. } => {
            read_expr(&range.from, read);
            read_expr(&range.to, read);
            read_block(body, read);
        }
        StmtKind::ForEach { over, body, .. } => {
            read_expr(over, read);
            read_block(body, read);
        }
        StmtKind::Scope(body) | StmtKind::Labeled { body, .. } => read_block(body, read),
        _ => {}
    }
}
/// The writes the pass may remove if the destination is never read.
fn local_write(kind: &StmtKind) -> Option<(LocalId, Option<&Expr>)> {
    match kind {
        StmtKind::Let { local, init } => Some((*local, init.as_ref())),
        StmtKind::Assign {
            place:
                Place {
                    root: Root::Local(local),
                    steps,
                },
            value,
            op: None,
            ..
        } if steps.is_empty() => Some((*local, Some(value))),
        _ => None,
    }
}
fn reads_value(
    value: &Expr,
    quiet: &Quiet<'_>,
    counts: &mut [usize],
    removable: &mut [Vec<LocalId>],
    protected: &FxHashSet<LocalId>,
) {
    if let ExprKind::Match { subject, arms, .. } = &value.kind {
        reads_value(subject, quiet, counts, removable, protected);
        for arm in arms {
            if let Some(guard) = &arm.guard {
                reads_value(guard, quiet, counts, removable, protected);
            }
            match &arm.value {
                ArmValue::Expr(value) => reads_value(value, quiet, counts, removable, protected),
                ArmValue::Leave(body) => reads(body, quiet, counts, removable, protected),
            }
        }
        return;
    }
    if let ExprKind::Use {
        place: Place {
            root: Root::Local(local),
            ..
        },
        ..
    } = value.kind
    {
        counts[local.0 as usize] += 1;
    }
    if let ExprKind::Call(call) = &value.kind {
        if let Callee::Local(local) = call.callee {
            counts[local.0 as usize] += 1;
        }
        for arg in &call.args {
            if let Arg::Mut(
                Place {
                    root: Root::Local(local),
                    ..
                },
                _,
            ) = arg
            {
                counts[local.0 as usize] += 1;
            }
        }
    }
    for child in crate::never::children(value, true) {
        reads_value(child, quiet, counts, removable, protected);
    }
}
fn reads(
    body: &Block,
    quiet: &Quiet<'_>,
    counts: &mut [usize],
    removable: &mut [Vec<LocalId>],
    protected: &FxHashSet<LocalId>,
) {
    for statement in &body.stmts {
        if let Some((local, Some(value))) = local_write(&statement.kind)
            && !protected.contains(&local)
            && quiet.expr(value)
        {
            read_expr(value, &mut |id| {
                counts[id.0 as usize] += 1;
                removable[local.0 as usize].push(id);
            });
            continue;
        }
        match &statement.kind {
            StmtKind::Let {
                init: Some(value), ..
            }
            | StmtKind::Return(Some(value))
            | StmtKind::Expr(value)
            | StmtKind::Drop(value) => reads_value(value, quiet, counts, removable, protected),
            StmtKind::Assign {
                place, value, op, ..
            } => {
                if op.is_some()
                    || !place.steps.is_empty()
                    || matches!(place.root, Root::Local(local) if protected.contains(&local))
                {
                    for index in place.indices() {
                        reads_value(index, quiet, counts, removable, protected);
                    }
                    if let Root::Local(local) = place.root {
                        counts[local.0 as usize] += 1;
                    }
                }
                reads_value(value, quiet, counts, removable, protected);
            }
            StmtKind::If { cond, then, els } => {
                reads_value(cond, quiet, counts, removable, protected);
                reads(then, quiet, counts, removable, protected);
                reads(els, quiet, counts, removable, protected);
            }
            StmtKind::NativeIf { then, els, .. } => {
                reads(then, quiet, counts, removable, protected);
                reads(els, quiet, counts, removable, protected);
            }
            StmtKind::Match { subject, arms, .. } => {
                reads_value(subject, quiet, counts, removable, protected);
                for arm in arms {
                    if let Some(guard) = &arm.guard {
                        reads_value(guard, quiet, counts, removable, protected);
                    }
                    reads(&arm.body, quiet, counts, removable, protected);
                }
            }
            StmtKind::While { cond, body, .. } => {
                reads_value(cond, quiet, counts, removable, protected);
                reads(body, quiet, counts, removable, protected);
            }
            StmtKind::ForRange { range, body, .. } => {
                reads_value(&range.from, quiet, counts, removable, protected);
                reads_value(&range.to, quiet, counts, removable, protected);
                reads(body, quiet, counts, removable, protected);
            }
            StmtKind::ForEach { over, body, .. } => {
                reads_value(over, quiet, counts, removable, protected);
                reads(body, quiet, counts, removable, protected);
            }
            StmtKind::Scope(body) | StmtKind::Labeled { body, .. } => {
                reads(body, quiet, counts, removable, protected)
            }
            _ => {}
        }
    }
}
fn prune(body: &mut Block, locals: &IdVec<LocalId, Local>, quiet: &Quiet<'_>) {
    body.stmts = std::mem::take(&mut body.stmts)
        .into_iter()
        .filter_map(|mut statement| {
            for value in crate::never::statement_values_mut(&mut statement) {
                crate::never::expr_blocks_mut(value, &mut |body| prune(body, locals, quiet));
            }
            if let Some((local, _)) = local_write(&statement.kind)
                && locals[local].unused
            {
                let value = match statement.kind {
                    StmtKind::Let { init, .. } => init,
                    StmtKind::Assign { value, .. } => Some(value),
                    _ => unreachable!("unused local write"),
                };
                return value.filter(|value| !quiet.expr(value)).map(|value| Stmt {
                    kind: StmtKind::Drop(value),
                    ..statement
                });
            }
            match &mut statement.kind {
                StmtKind::Match { arms, .. } => {
                    for arm in arms {
                        if let Some(guard) = &mut arm.guard {
                            crate::never::expr_blocks_mut(guard, &mut |body| {
                                prune(body, locals, quiet)
                            });
                        }
                        prune(&mut arm.body, locals, quiet);
                    }
                }
                StmtKind::If { then, els, .. } | StmtKind::NativeIf { then, els, .. } => {
                    prune(then, locals, quiet);
                    prune(els, locals, quiet);
                }
                StmtKind::While { body, .. }
                | StmtKind::ForRange { body, .. }
                | StmtKind::ForEach { body, .. }
                | StmtKind::Scope(body)
                | StmtKind::Labeled { body, .. } => prune(body, locals, quiet),
                _ => {}
            }
            Some(statement)
        })
        .collect();
}
/// A change through a cell leaves the local, which holds the cell, as it is.
fn in_cell(place: &Place) -> bool {
    matches!(place.steps.first(), Some(Step::Cell))
}
