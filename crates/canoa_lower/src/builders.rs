//! `s += e` on a string, without a copy of `s` (`language/numbers-and-text.md`, section 11.2).
//!
//! On Swift and Kotlin a local that is only appended to until its first read is a `TextWriter`. On
//! Rust a `String` grows in place, so every `s += e` of a stable place is a write into it, and so is
//! the append of a Swift string that is no writer. TypeScript has a native `+=`.
//!
//! A string of module state grows in its cell on the three targets: a top-level `let`, or a field of one. On
//! Kotlin the text that waits stands in a buffer of the cell until the next read.
use canoa_base::{FxHashMap, FxHashSet, IdVec, Target};
use canoa_ir::walk::{child_blocks, children, expr_blocks, statement_values};
use canoa_ir::*;

use crate::legalize::{plain, span, statement};
use crate::never::{children_mut, expr_blocks_mut, statement_values_mut};

/// Rewrites the appends of the functions of `ir`.
pub(crate) fn run(ir: &mut FileIr, target: Target) {
    if target == Target::Ts || !ir.options.builders {
        return;
    }
    let Some(text) = find(&ir.types, &Type::String) else {
        return;
    };
    let states = states(ir);
    let mut grown = FxHashSet::default();
    let mut items = std::mem::take(&mut ir.items);
    for item in items.iter_mut() {
        let (ItemKind::Fn(func) | ItemKind::Derived(Derived { func, .. })) = &mut item.kind else {
            continue;
        };
        let builders = if target == Target::Rust {
            join_replacements(&mut func.body);
            FxHashSet::default()
        } else {
            builders(&func.body, &func.locals, text)
        };
        if !builders.is_empty() {
            let writer = type_id(&mut ir.types, Type::TextWriter);
            for local in &builders {
                func.locals[*local].ty = writer;
            }
        }
        let next = func
            .locals
            .iter()
            .filter_map(|(_, local)| match local.name {
                Name::Temp { n, .. } => Some(n),
                _ => None,
            })
            .max()
            .unwrap_or(0);
        let mut pass = Pass {
            target,
            types: &mut ir.types,
            locals: &mut func.locals,
            builders,
            text,
            next,
            states: &states,
            grown: &mut grown,
        };
        pass.block(&mut func.body);
    }
    // The buffer of Kotlin belongs to the cell of the runtime.
    for item in grown.into_iter().filter(|_| target == Target::Kotlin) {
        if let ItemRef::Own(id) = item
            && let ItemKind::State(StateCell { init, .. }) = &mut items[id.0 as usize].kind
            && let StateInit::Constant(value) = init
        {
            let origin = value.origin;
            let stmts = vec![statement(StmtKind::Return(Some(value.clone())), origin)];
            *init = StateInit::Lazy(Block { stmts });
        }
    }
    ir.items = items;
    if ir.types.len() != ir.classes.len() {
        ir.classes = ir.type_classes();
    }
}

fn find(types: &IdVec<TypeId, Type>, wanted: &Type) -> Option<TypeId> {
    types
        .iter()
        .find_map(|(id, ty)| (ty == wanted).then_some(id))
}

/// The top-level `let`s that the file names, their types, and whether a use of each may run its initializer.
fn states(ir: &FileIr) -> FxHashMap<ItemRef, (TypeId, bool)> {
    let own = ir.items.iter().enumerate().filter_map(|(index, item)| {
        let ItemKind::State(cell) = &item.kind else {
            return None;
        };
        let lazy = matches!(cell.init, StateInit::Lazy(_));
        (cell.is_let).then_some((ItemRef::Own(ItemId(index as u32)), (cell.ty, lazy)))
    });
    let others = ir.others.iter().filter_map(|(id, item)| match item.kind {
        OtherKind::State {
            is_let: true,
            constant,
            ty,
            ..
        } => Some((ItemRef::Other(id), (ty, !constant))),
        _ => None,
    });
    own.chain(others).collect()
}

fn type_id(types: &mut IdVec<TypeId, Type>, wanted: Type) -> TypeId {
    find(types, &wanted).unwrap_or_else(|| types.push(wanted))
}

/// The local, when the value is a whole one.
fn whole(value: &Expr) -> Option<LocalId> {
    match &value.kind {
        ExprKind::Use {
            place:
                Place {
                    root: Root::Local(local),
                    steps,
                },
            ..
        } if steps.is_empty() => Some(*local),
        _ => None,
    }
}

fn same_place(a: &Place, b: &Place) -> bool {
    a.root == b.root
        && a.steps.len() == b.steps.len()
        && a.steps.iter().zip(&b.steps).all(|pair| match pair {
            (Step::Field(a), Step::Field(b)) => a == b,
            _ => false,
        })
}

/// What `value` adds to the text of `place`: the text `place + rest`, without its first part.
fn appended(place: &Place, value: &Expr) -> Option<Expr> {
    let same = |value: &Expr| matches!(&value.kind, ExprKind::Use { place: read, .. } if same_place(place, read));
    let mut rest = value.clone();
    match &mut rest.kind {
        ExprKind::Binary {
            op: BinOp::Add,
            lhs,
            rhs,
            ..
        } => {
            if same(lhs) {
                return Some((**rhs).clone());
            }
            **lhs = appended(place, lhs)?;
            Some(rest)
        }
        ExprKind::Template(template) => {
            let Some(TemplatePart::Hole(first)) = template.parts.first() else {
                return None;
            };
            if same(first) {
                template.parts.remove(0);
            } else {
                let first = appended(place, first)?;
                template.parts[0] = TemplatePart::Hole(first);
            }
            Some(rest)
        }
        _ => None,
    }
}

fn root_local(place: &Place) -> Option<LocalId> {
    match place.root {
        Root::Local(local) => Some(local),
        Root::State(_) => None,
    }
}

/// Whether an expression names `local`, also in the blocks inside it.
fn names(value: &Expr, local: LocalId) -> bool {
    names_place(value, local, &|place| place.root == Root::Local(local))
}
/// Whether an expression names the place or a part of the local that can hold it. Rust borrows two fields apart.
fn touches(value: &Expr, place: &Place) -> bool {
    root_local(place).is_some_and(|local| {
        names_place(value, local, &|other| {
            other.root == place.root
                && !matches!((other.steps.first(), place.steps.first()),
                    (Some(Step::Field(a)), Some(Step::Field(b))) if a != b)
        })
    })
}
fn names_place(value: &Expr, local: LocalId, found: &dyn Fn(&Place) -> bool) -> bool {
    (match &value.kind {
        ExprKind::Use { place, .. } => found(place),
        ExprKind::Call(call) => call
            .args
            .iter()
            .any(|arg| matches!(arg, Arg::Mut(place, _) if found(place))),
        _ => false,
    }) || children(value, true)
        .into_iter()
        .any(|child| names_place(child, local, found))
        || matches!(value.kind, ExprKind::Match { .. })
            && expr_blocks(value)
                .into_iter()
                .any(|block| mentions(&block.stmts, local))
}

/// Whether the value can be written part by part into a cell of module state: no part runs code, reads module
/// state or traps.
fn quiet(value: &Expr, types: &IdVec<TypeId, Type>) -> bool {
    match &value.kind {
        ExprKind::Lit(_) => true,
        ExprKind::Use { place, .. } => {
            root_local(place).is_some()
                && place.steps.iter().all(|step| {
                    !matches!(
                        step,
                        Step::Index { .. } | Step::Entry { .. } | Step::Unwrap { proved: false }
                    )
                })
        }
        ExprKind::Binary {
            op: BinOp::Add,
            lhs,
            rhs,
            ..
        } => types[value.ty] == Type::String && quiet(lhs, types) && quiet(rhs, types),
        ExprKind::Template(template) => template.parts.iter().all(|part| match part {
            TemplatePart::Hole(hole) => {
                matches!(
                    types[hole.ty],
                    Type::String
                        | Type::Int
                        | Type::Float
                        | Type::Fixed(_)
                        | Type::Bool
                        | Type::Char
                ) && quiet(hole, types)
            }
            _ => true,
        }),
        _ => false,
    }
}

/// Whether a part of the value can leave the statement or wait after an earlier part was written.
fn leaves(value: &Expr) -> bool {
    match &value.kind {
        ExprKind::Exit(_) | ExprKind::Try(_) | ExprKind::Await(_) => true,
        ExprKind::Match { arms, .. }
            if arms
                .iter()
                .any(|arm| matches!(arm.value, ArmValue::Leave(_))) =>
        {
            true
        }
        _ => children(value, true).into_iter().any(leaves),
    }
}

/// The uses of one string local, by the number of their statement.
struct Uses {
    /// The loops around the declaration.
    loops: usize,
    /// The first read that execution can go on from, and the last append.
    read: Option<u32>,
    append: Option<u32>,
    other: bool,
}

struct Scan {
    uses: FxHashMap<LocalId, Uses>,
    loops: usize,
    count: u32,
}

/// The locals with the conditions of a builder.
fn builders(body: &Block, locals: &IdVec<LocalId, Local>, text: TypeId) -> FxHashSet<LocalId> {
    let mut scan = Scan {
        uses: FxHashMap::default(),
        loops: 0,
        count: 0,
    };
    scan.block(body, locals, text);
    scan.uses
        .into_iter()
        .filter_map(|(local, uses)| {
            let append = uses.append?;
            (!uses.other && uses.read.is_none_or(|read| read > append)).then_some(local)
        })
        .collect()
}

impl Scan {
    fn block(&mut self, block: &Block, locals: &IdVec<LocalId, Local>, text: TypeId) {
        for stmt in &block.stmts {
            self.count += 1;
            let mut inside = 0;
            match &stmt.kind {
                StmtKind::Let { local, init } => {
                    if let Some(init) = init {
                        self.reads(init, false);
                        if locals[*local].kind == LocalKind::Let
                            && locals[*local].repr == LocalRepr::Plain
                            && locals[*local].ty == text
                        {
                            self.uses.insert(
                                *local,
                                Uses {
                                    loops: self.loops,
                                    read: None,
                                    append: None,
                                    other: false,
                                },
                            );
                        }
                    }
                }
                StmtKind::Assign {
                    place, op, value, ..
                } => {
                    for index in place.indices() {
                        self.reads(index, false);
                    }
                    let local = root_local(place).filter(|local| self.uses.contains_key(local));
                    let rest = match op {
                        None => local.and_then(|_| appended(place, value)),
                        Some(AssignOp::Add) => Some(value.clone()),
                        Some(_) => None,
                    };
                    if let Some(local) = local {
                        let append = place.steps.is_empty()
                            && rest.as_ref().is_some_and(|rest| !names(rest, local));
                        let uses = self.uses.get_mut(&local).expect("a scanned local");
                        if append {
                            uses.append = Some(self.count);
                        } else {
                            uses.other = true;
                        }
                    }
                    self.reads(rest.as_ref().unwrap_or(value), false);
                }
                // The function ends here, so no append follows this read.
                StmtKind::Return(Some(value)) => {
                    self.reads(value, expr_blocks(value).is_empty());
                }
                StmtKind::ForEach { over, .. } => {
                    self.reads(over, false);
                    self.direct(over);
                    inside = 1;
                }
                StmtKind::Match { subject, .. } => {
                    self.reads(subject, false);
                    self.direct(subject);
                }
                StmtKind::While { cond, .. } => {
                    inside = 1;
                    self.loops += 1;
                    self.reads(cond, false);
                    self.loops -= 1;
                }
                _ => {
                    for value in statement_values(stmt) {
                        self.reads(value, false);
                    }
                    inside = usize::from(matches!(stmt.kind, StmtKind::ForRange { .. }));
                }
            }
            if let StmtKind::Match { arms, .. } = &stmt.kind {
                for guard in arms.iter().filter_map(|arm| arm.guard.as_ref()) {
                    self.reads(guard, false);
                }
            }
            self.loops += inside;
            for value in statement_values(stmt) {
                for block in expr_blocks(value) {
                    self.block(block, locals, text);
                }
            }
            for block in child_blocks(stmt) {
                self.block(block, locals, text);
            }
            self.loops -= inside;
        }
    }

    /// A loop and a `match` take their subject apart, so it stays a string.
    fn direct(&mut self, value: &Expr) {
        if let Some(uses) = whole(value).and_then(|local| self.uses.get_mut(&local)) {
            uses.other = true;
        }
    }

    fn reads(&mut self, value: &Expr, leaving: bool) {
        match &value.kind {
            ExprKind::Exit(Exit::Return(Some(value))) => return self.reads(value, true),
            ExprKind::Use { place, .. } => {
                let count = self.count;
                let loops = self.loops;
                if let Some(uses) = root_local(place).and_then(|local| self.uses.get_mut(&local)) {
                    uses.other |= !place.steps.is_empty() || !leaving && loops > uses.loops;
                    if !leaving {
                        uses.read.get_or_insert(count);
                    }
                }
            }
            ExprKind::Call(call) => {
                for arg in &call.args {
                    if let Arg::Mut(place, _) = arg
                        && let Some(uses) =
                            root_local(place).and_then(|local| self.uses.get_mut(&local))
                    {
                        uses.other = true;
                    }
                }
            }
            _ => {}
        }
        for child in children(value, true) {
            self.reads(child, leaving);
        }
    }
}

struct Pass<'a> {
    target: Target,
    types: &'a mut IdVec<TypeId, Type>,
    locals: &'a mut IdVec<LocalId, Local>,
    builders: FxHashSet<LocalId>,
    text: TypeId,
    next: u32,
    states: &'a FxHashMap<ItemRef, (TypeId, bool)>,
    /// The module state with an append.
    grown: &'a mut FxHashSet<ItemRef>,
}

impl Pass<'_> {
    fn block(&mut self, block: &mut Block) {
        // The cells with a first use in the block.
        let mut used = FxHashSet::default();
        let stmts = Vec::with_capacity(block.stmts.len());
        for mut stmt in std::mem::replace(&mut block.stmts, stmts) {
            let origin = stmt.origin;
            for value in statement_values_mut(&mut stmt) {
                expr_blocks_mut(value, &mut |block| self.block(block));
            }
            match &mut stmt.kind {
                StmtKind::Scope(body)
                | StmtKind::Labeled { body, .. }
                | StmtKind::While { body, .. }
                | StmtKind::ForRange { body, .. }
                | StmtKind::ForEach { body, .. } => self.block(body),
                StmtKind::If { then, els, .. } | StmtKind::NativeIf { then, els, .. } => {
                    self.block(then);
                    self.block(els);
                }
                StmtKind::Match { arms, .. } => {
                    for arm in arms {
                        if let Some(guard) = &mut arm.guard {
                            self.reads(guard);
                        }
                        self.block(&mut arm.body);
                    }
                }
                StmtKind::Expr(Expr {
                    kind: ExprKind::Use { place, .. },
                    ..
                }) => {
                    if let Root::State(item) = place.root {
                        used.insert(item);
                    }
                }
                _ => {}
            }
            match &mut stmt.kind {
                StmtKind::Let {
                    local,
                    init: Some(init),
                } if self.builders.contains(local) => {
                    self.reads(init);
                    let first = std::mem::replace(
                        init,
                        Expr {
                            kind: ExprKind::call(call(Intrinsic::TextwriterConstruct, Vec::new())),
                            ty: type_id(self.types, Type::TextWriter),
                            origin,
                        },
                    );
                    let place = Place {
                        root: Root::Local(*local),
                        steps: Vec::new(),
                    };
                    block.stmts.push(stmt);
                    if !matches!(&first.kind, ExprKind::Lit(Lit::Str(text)) if text.is_empty()) {
                        self.write(place, first, true, origin, &mut block.stmts);
                    }
                    continue;
                }
                StmtKind::Assign {
                    place, op, value, ..
                } if self.types[value.ty] == Type::String => {
                    let rest = match op {
                        None => appended(place, value),
                        Some(AssignOp::Add) => Some(value.clone()),
                        Some(_) => None,
                    };
                    if let Some(mut rest) = rest.clone()
                        && let Root::State(item) = place.root
                        && op.is_none()
                        && self.grows_in_cell(item, place)
                    {
                        let quiet = quiet(&rest, self.types);
                        // The first use of the cell comes before the code of `rest`, as in `p = p + rest`.
                        if let (ty, true) = self.states[&item]
                            && !quiet
                            && !used.contains(&item)
                        {
                            used.insert(item);
                            block.stmts.push(first_use(item, ty, origin));
                        }
                        if self.target != Target::Swift {
                            self.grown.insert(item);
                            self.reads(&mut rest);
                            let place = place.clone();
                            self.write(place, rest, quiet, origin, &mut block.stmts);
                            continue;
                        }
                        // Swift takes the string after it has the text of `rest`.
                        *op = Some(AssignOp::Add);
                        *value = rest;
                    } else if let Some(mut rest) = rest
                        && let Some(local) = root_local(place)
                    {
                        if self.builders.contains(&local) {
                            self.reads(&mut rest);
                            self.write(place.clone(), rest, true, origin, &mut block.stmts);
                            continue;
                        }
                        if op.is_none() && self.grows(place, &rest) {
                            if self.target == Target::Rust {
                                self.write(place.clone(), rest, true, origin, &mut block.stmts);
                                continue;
                            }
                            *op = Some(AssignOp::Add);
                            *value = rest;
                        }
                    }
                }
                _ => {}
            }
            for value in statement_values_mut(&mut stmt) {
                self.reads(value);
            }
            block.stmts.push(stmt);
        }
    }

    /// Whether the place can grow where it stands: a local or its field, which the rest does not name. On Rust the rest may
    /// name another field.
    fn grows(&self, place: &Place, rest: &Expr) -> bool {
        self.target != Target::Kotlin
            && place
                .steps
                .iter()
                .all(|step| matches!(step, Step::Field(_)))
            && root_local(place).is_some_and(|local| {
                !matches!(self.types[self.locals[local].ty], Type::Cell(_))
                    && match self.target {
                        Target::Rust => !touches(rest, place),
                        _ => !names(rest, local),
                    }
            })
    }

    /// Whether the string can grow in the cell of module state `item`. `p = p + rest` still reads `p` there only
    /// when nothing in `rest` can change it: else the ownership pass kept a copy of `p`.
    fn grows_in_cell(&self, item: ItemRef, place: &Place) -> bool {
        self.states.contains_key(&item)
            && (place.steps.iter()).all(|step| matches!(step, Step::Field(_)))
            // The cell of Kotlin has a buffer for its own text and for each field of its record.
            && (self.target != Target::Kotlin || place.steps.len() <= 1)
    }

    /// `place.write(value)`. A value that is not `parted`, or with a part that can leave, is complete before the
    /// write starts.
    fn write(
        &mut self,
        place: Place,
        mut value: Expr,
        parted: bool,
        origin: Origin,
        out: &mut Vec<Stmt>,
    ) {
        if !parted || leaves(&value) {
            self.next += 1;
            let origin = Origin::Made(span(value.origin));
            let ty = value.ty;
            let local = self.locals.push(Local {
                name: Name::Temp {
                    prefix: TempPrefix::T,
                    n: self.next,
                },
                ty,
                kind: LocalKind::Temp,
                repr: LocalRepr::Plain,
                changed: false,
                unused: false,
                counter: None,
                origin,
            });
            let init = Some(value);
            out.push(statement(StmtKind::Let { local, init }, origin));
            value = Expr {
                kind: ExprKind::Use {
                    place: Place {
                        root: Root::Local(local),
                        steps: Vec::new(),
                    },
                    how: Use::Read,
                },
                ty,
                origin,
            };
        }
        out.push(statement(
            StmtKind::Expr(Expr {
                kind: ExprKind::call(call(
                    Intrinsic::TextwriterWrite,
                    vec![Arg::Mut(place, MutPass::InPlace), Arg::Value(value)],
                )),
                ty: type_id(self.types, Type::Void),
                origin,
            }),
            origin,
        ));
    }

    /// A read of a builder is its text.
    fn reads(&mut self, value: &mut Expr) {
        if whole(value).is_some_and(|local| self.builders.contains(&local)) {
            let mut writer = value.clone();
            writer.ty = type_id(self.types, Type::TextWriter);
            if let ExprKind::Use { how, .. } = &mut writer.kind {
                *how = Use::Read;
            }
            value.kind = ExprKind::call(call(
                Intrinsic::TextwriterToString,
                vec![Arg::Value(writer)],
            ));
            value.ty = self.text;
            return;
        }
        for child in children_mut(value) {
            self.reads(child);
        }
    }
}

/// A use of module state for its initializer.
fn first_use(item: ItemRef, ty: TypeId, origin: Origin) -> Stmt {
    let place = Place {
        root: Root::State(item),
        steps: Vec::new(),
    };
    let how = Use::Read;
    let kind = ExprKind::Use { place, how };
    statement(StmtKind::Expr(Expr { kind, ty, origin }), origin)
}

fn call(key: Intrinsic, args: Vec<Arg>) -> Call {
    Call {
        callee: Callee::Intrinsic(key),
        type_args: Vec::new(),
        hidden: Vec::new(),
        args,
        mark: plain(),
        fit_test: false,
        scratch: Scratch::default(),
    }
}

/// The calls of one chain that `join_replacements` makes.
const JOINED_CALLS: usize = 32;

/// `const a = text.replaceAll(x, y)` and an `a.replaceAll(u, v)` in the next statement are one chain, which the printer of
/// Rust writes as one pass over the text. A chain in one expression has a limit (CN1140), so a joined one has one too.
fn join_replacements(body: &mut Block) {
    fn chained(value: &Expr) -> Option<&Expr> {
        match &value.kind {
            ExprKind::Call(call)
                if matches!(call.callee, Callee::Intrinsic(Intrinsic::StringReplaceAll)) =>
            {
                call.args[0].as_value()
            }
            _ => None,
        }
    }
    /// A chain that can take one more call.
    fn short(first: &Expr) -> bool {
        let calls = std::iter::successors(chained(first), |text| chained(text));
        (1..JOINED_CALLS).contains(&calls.take(JOINED_CALLS).count())
    }
    /// The text that `out = out + text` adds.
    fn added(value: &mut Expr) -> &mut Expr {
        let adds = matches!(&value.kind, ExprKind::Binary { op: BinOp::Add, lhs, .. }
            if matches!(lhs.kind, ExprKind::Use { .. }));
        if !adds {
            return value;
        }
        let ExprKind::Binary { rhs, .. } = &mut value.kind else {
            unreachable!("a sum")
        };
        rhs
    }
    let mut uses = FxHashMap::<LocalId, u32>::default();
    let mut found = false;
    walk::each_expr(body, &mut |value| {
        found |= chained(value).is_some_and(|text| text.whole_local().is_some());
    });
    if !found {
        return;
    }
    let mut count = |place: &Place| {
        if let Root::Local(local) = place.root {
            *uses.entry(local).or_default() += 1;
        }
    };
    walk::each_expr(body, &mut |value| match &value.kind {
        ExprKind::Use { place, .. } => count(place),
        ExprKind::Call(call) => {
            for arg in &call.args {
                if let Arg::Mut(place, _) = arg {
                    count(place);
                }
            }
        }
        _ => {}
    });
    crate::store_back::blocks(body, &mut |block| {
        for statement in &block.stmts {
            if let StmtKind::Assign { place, .. } = &statement.kind {
                count(place);
            }
        }
    });
    crate::store_back::blocks(body, &mut |block| {
        let mut index = 1;
        while index < block.stmts.len() {
            let (before, after) = block.stmts.split_at_mut(index);
            // A text that is read from the place itself needs its own text before the append.
            let own = matches!(&after[0].kind, StmtKind::Assign { place, .. }
                if matches!(&before[index - 1].kind, StmtKind::Let { init: Some(first), .. } if touches(first, place)));
            if let StmtKind::Let {
                local,
                init: Some(first),
            } = &before[index - 1].kind
                && short(first)
                && uses.get(local) == Some(&1)
                && !own
                && let StmtKind::Let {
                    init: Some(value), ..
                }
                | StmtKind::Assign { value, .. }
                | StmtKind::Return(Some(value)) = &mut after[0].kind
                && let value = added(value)
                && chained(value).and_then(Expr::whole_local) == Some(*local)
                && let ExprKind::Call(call) = &mut value.kind
                && call.args[1..]
                    .iter()
                    .all(|arg| matches!(arg.as_value(), Some(arg) if matches!(arg.kind, ExprKind::Lit(_))))
            {
                call.args[0] = Arg::Value(first.clone());
                block.stmts.remove(index - 1);
            } else {
                index += 1;
            }
        }
    });
}
