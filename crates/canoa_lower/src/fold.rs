//! The end of `legalize`: a temporary with one use goes back into the expression that reads it (`toolchain/ir.md`,
//! section 11.3, step 17). Lowering names almost every operand, because it does not know yet what runs beside it.
//! Here the statements are final, so the pass can see that a value may stand at its use:
//!
//! - a value that reads only literals and locals that never change gives the same result at each later point;
//! - any other value goes only into the statement after it, and only when no part that runs before the use conflicts
//!   with it (section 9.1).
//!
//! Every target takes numbers, `bool` and new values of these. Swift and Kotlin also take the calls whose result is of
//! a shared type, and TypeScript takes each value. On Rust a call in an argument can meet a borrow.
mod indices;

use crate::legalize::{Seen, blocks_mut, walk_names};
use canoa_base::{FxHashMap, IdVec, Target};
use canoa_ir::walk::{children, children_mut, each_part, statement_values, statement_values_mut};
use canoa_ir::*;

/// A deep tree costs stack in each printer and in the compilers of the targets. Swift also needs much time for the
/// types of a long expression.
const DEPTH: usize = 16;
const SWIFT_DEPTH: usize = 6;

/// What a value does, from the least to the most.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Level {
    /// It gives the same result at each point of the block.
    Fixed,
    /// It reads something that other code can change.
    Reads,
    /// It can also trap.
    Traps,
    /// It can also change something.
    Acts,
}

impl Level {
    /// Whether a value can move behind parts that do `seen`.
    fn passes(self, seen: Level) -> bool {
        match self {
            Level::Fixed => true,
            Level::Reads => seen <= Level::Traps,
            Level::Traps => seen <= Level::Reads,
            Level::Acts => seen == Level::Fixed,
        }
    }
}

/// What the printed form around a use takes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Slot {
    /// Only the temporary.
    Nothing,
    /// A read, not a literal and no operator.
    Read,
    /// A literal or a whole local: the form can read it two times.
    Simple,
    /// Each value but a literal.
    Computed,
    /// Each value: the form reads it one time.
    Any,
}

struct Leaf {
    local: LocalId,
    how: Use,
    slot: Slot,
    /// The part runs only on some paths.
    lazy: bool,
    /// The use stands between commas. TypeScript and Kotlin read `f(a < b, c > (d))` as a call with type arguments.
    listed: bool,
    /// What the parts of the statement before the use do.
    seen: Level,
}

pub(crate) fn run(ir: &mut FileIr, target: Target) {
    let native = |func: &Func| func.native.is_some();
    let own: Vec<bool> = (ir.items.iter())
        .map(|item| matches!(&item.kind, ItemKind::Fn(func) if native(func)))
        .collect();
    let others: Vec<bool> = (ir.others.iter())
        .map(|(_, item)| matches!(&item.kind, OtherKind::Fn(func) if native(func)))
        .collect();
    for item in &mut ir.items {
        let (body, locals) = match &mut item.kind {
            ItemKind::Fn(Func { body, locals, .. })
            | ItemKind::Derived(Derived {
                func: Func { body, locals, .. },
                ..
            })
            | ItemKind::State(StateCell {
                init: StateInit::Lazy(body),
                locals,
                ..
            }) => (body, locals),
            _ => continue,
        };
        let mut fold = Fold {
            target,
            types: &ir.types,
            classes: &ir.classes,
            locals: &*locals,
            own: &own,
            others: &others,
            uses: vec![0; locals.len()],
            changed: vec![false; locals.len()],
        };
        body.stmts.iter().for_each(|stmt| fold.count(stmt));
        fold.block(body);
        let names = crate::exits::Names {
            target,
            types: &ir.types,
            decls: &ir.decls,
            classes: &ir.classes,
            locals,
            changed: &fold.changed,
        };
        crate::exits::run(body, &names);
        if matches!(target, Target::Ts | Target::Kotlin) {
            let mut indices = indices::Indices {
                fold: &fold,
                new: Vec::new(),
                last: (locals.iter())
                    .filter_map(|(_, local)| match local.name {
                        Name::Temp { n, .. } => Some(n),
                        _ => None,
                    })
                    .max()
                    .unwrap_or(0),
            };
            let mut scope: Vec<LocalId> = (locals.iter())
                .filter(|(_, local)| local.kind == LocalKind::Param)
                .map(|(id, _)| id)
                .collect();
            // The checks read the locals of the function, so they come before the new ones of the products.
            indices.checks(body);
            indices.products(body, &mut scope);
            for local in indices.new {
                locals.push(local);
            }
        }
    }
}

struct Fold<'a> {
    target: Target,
    types: &'a IdVec<TypeId, Type>,
    classes: &'a IdVec<TypeId, TypeClass>,
    locals: &'a IdVec<LocalId, Local>,
    /// The functions with a native side: their text can hold an argument at any place.
    own: &'a [bool],
    others: &'a [bool],
    uses: Vec<u32>,
    changed: Vec<bool>,
}

impl Fold<'_> {
    fn count(&mut self, stmt: &Stmt) {
        walk_names(stmt, &mut |seen| match seen {
            Seen::Name(local) => self.uses[local.0 as usize] += 1,
            Seen::Start(stmt) => {
                let written = match &stmt.kind {
                    StmtKind::Let { local, init: None } => Some(*local),
                    StmtKind::Assign { place, .. } => local_of(place),
                    StmtKind::ForEach {
                        binding: LoopBinding::One(local),
                        kind: LoopKind::Mut(_),
                        ..
                    } => Some(*local),
                    _ => None,
                };
                if let Some(local) = written {
                    self.changed[local.0 as usize] = true;
                }
                for value in statement_values(stmt) {
                    each_part(value, &mut |part| {
                        if let ExprKind::Call(call) = &part.kind {
                            for arg in &call.args {
                                if let Arg::Mut(place, _) = arg
                                    && let Some(local) = local_of(place)
                                {
                                    self.changed[local.0 as usize] = true;
                                }
                            }
                        }
                    });
                }
            }
            Seen::End => {}
        });
    }

    fn block(&self, block: &mut Block) {
        let mut out: Vec<Option<Stmt>> = Vec::with_capacity(block.stmts.len());
        // The temporaries of this block that can still move, each with its place in `out`.
        let mut held: FxHashMap<LocalId, usize> = FxHashMap::default();
        for mut stmt in std::mem::take(&mut block.stmts) {
            for body in blocks_mut(&mut stmt) {
                self.block(body);
            }
            for value in statement_values_mut(&mut stmt) {
                self.arms(value);
            }
            self.fold(&mut stmt, &mut out, &mut held);
            if let StmtKind::Let {
                local,
                init: Some(init),
            } = &stmt.kind
                && self.movable(*local, init)
            {
                held.insert(*local, out.len());
            }
            out.push(Some(stmt));
        }
        block.stmts = out.into_iter().flatten().collect();
    }

    fn arms(&self, value: &mut Expr) {
        if let ExprKind::Match { arms, .. } = &mut value.kind {
            for arm in arms {
                if let ArmValue::Leave(body) = &mut arm.value {
                    self.block(body);
                }
            }
        }
        children_mut(value)
            .into_iter()
            .for_each(|part| self.arms(part));
    }

    /// Moves what it can into `stmt`, from the last use to the first, so the values keep their order.
    fn fold(
        &self,
        stmt: &mut Stmt,
        out: &mut Vec<Option<Stmt>>,
        held: &mut FxHashMap<LocalId, usize>,
    ) {
        if held.is_empty() || stmt.split {
            return;
        }
        let (value, slot) = match &stmt.kind {
            StmtKind::Let {
                init: Some(value), ..
            }
            | StmtKind::Return(Some(value))
            | StmtKind::Expr(value) => (value, Slot::Any),
            StmtKind::Assign {
                place,
                op: None,
                value,
                ..
            } if place.steps.is_empty() && local_of(place).is_some() => (value, Slot::Any),
            StmtKind::If { cond, .. } => (cond, Slot::Computed),
            _ => return,
        };
        let mut scan = Scan {
            fold: self,
            held,
            leaves: Vec::new(),
            seen: Level::Fixed,
        };
        scan.value(value, slot, false, false);
        let mut moved: FxHashMap<LocalId, Expr> = FxHashMap::default();
        for leaf in scan.leaves.into_iter().rev() {
            while matches!(out.last(), Some(None)) {
                out.pop();
            }
            let at = held[&leaf.local];
            let Some(Stmt {
                kind: StmtKind::Let {
                    init: Some(init), ..
                },
                ..
            }) = &out[at]
            else {
                unreachable!("a held temporary has a value")
            };
            let level = self.level(init);
            let whole = matches!(&init.kind, ExprKind::Use { place, .. } if place.steps.is_empty());
            let literal = matches!(init.kind, ExprKind::Lit(_));
            let fits = match leaf.slot {
                Slot::Nothing => false,
                Slot::Read => matches!(init.kind, ExprKind::Use { .. }),
                Slot::Simple => whole || literal,
                Slot::Computed => !literal,
                Slot::Any => true,
            };
            let kept = match leaf.how {
                Use::Read => self.target == Target::Ts || self.light(init.ty),
                Use::Store(StoreMark::Plain | StoreMark::Move) => true,
                Use::Store(_) => false,
            };
            let ordered = level == Level::Fixed
                || !leaf.lazy && at + 1 == out.len() && level.passes(leaf.seen);
            let clear = !leaf.listed || !compares(init);
            if !(fits && kept && ordered && clear) {
                continue;
            }
            held.remove(&leaf.local);
            let Some(Stmt {
                kind:
                    StmtKind::Let {
                        init: Some(mut init),
                        ..
                    },
                ..
            }) = out[at].take()
            else {
                unreachable!()
            };
            // A view that the use stores needs the mark of the use. A copy is a new value already.
            if let ExprKind::Use { how, .. } = &mut init.kind
                && (self.scalar(init.ty)
                    || leaf.how != Use::Read
                        && matches!(how, Use::Read | Use::Store(StoreMark::Alias)))
            {
                *how = leaf.how;
            }
            moved.insert(leaf.local, init);
        }
        if !moved.is_empty() {
            for value in statement_values_mut(stmt) {
                replace(value, &mut moved);
            }
        }
    }

    fn scalar(&self, ty: TypeId) -> bool {
        matches!(
            self.types[ty],
            Type::Int | Type::Float | Type::Bool | Type::Fixed(_)
        )
    }

    /// Whether a temporary of the type is only a name for the target.
    fn light(&self, ty: TypeId) -> bool {
        self.scalar(ty) || self.target != Target::Rust && self.classes[ty] != TypeClass::Owned
    }

    fn movable(&self, local: LocalId, init: &Expr) -> bool {
        let held = &self.locals[local];
        let limit = match self.target {
            Target::Swift => SWIFT_DEPTH,
            _ => DEPTH,
        };
        held.kind == LocalKind::Temp
            && matches!(
                held.name,
                Name::Temp {
                    prefix: TempPrefix::T,
                    ..
                }
            )
            && held.repr == LocalRepr::Plain
            && held.ty == init.ty
            && !matches!(self.types[init.ty], Type::Never | Type::Void)
            && self.uses[local.0 as usize] == 1
            && !self.changed[local.0 as usize]
            && self.known(init)
            && (self.target == Target::Ts
                || self.light(init.ty)
                || matches!(
                    init.kind,
                    ExprKind::Variant { .. } | ExprKind::Record { .. } | ExprKind::Tuple(_)
                ) && self.level(init) == Level::Fixed)
            && shallow(init, limit)
    }

    /// Whether the pass knows all that the value does.
    fn known(&self, value: &Expr) -> bool {
        let kind = match &value.kind {
            ExprKind::Lit(lit) => !matches!(lit, Lit::Null),
            ExprKind::Use { place, .. } => {
                local_of(place).is_some()
                    && place.steps.iter().all(|step| match step {
                        Step::Field(_)
                        | Step::Elem(_)
                        | Step::Payload { .. }
                        | Step::Unwrap { proved: true } => true,
                        // Rust opens a guard.
                        Step::Cell => self.target != Target::Rust,
                        _ => false,
                    })
            }
            ExprKind::Unary { operand, .. } => {
                matches!(self.types[operand.ty], Type::Float | Type::Bool)
            }
            ExprKind::Binary { lhs, rhs, .. } => {
                let plain = |ty| matches!(self.types[ty], Type::Int | Type::Float | Type::Bool);
                plain(lhs.ty) && plain(rhs.ty)
            }
            ExprKind::And(..)
            | ExprKind::Or(..)
            | ExprKind::Variant { .. }
            | ExprKind::Record { .. }
            | ExprKind::Tuple(_) => true,
            ExprKind::Template(_) => self.target == Target::Ts,
            ExprKind::Array(parts) => {
                self.target == Target::Ts
                    && parts.iter().all(|part| matches!(part, ArrayPart::Elem(_)))
            }
            ExprKind::Call(call) => match call.callee {
                Callee::Intrinsic(Intrinsic::MathSqrt) => true,
                Callee::Intrinsic(Intrinsic::FloatToFixed) => self.target != Target::Rust,
                Callee::Fn(callee) => self.target != Target::Rust && self.plain_call(call, callee),
                _ => false,
            },
            _ => false,
        };
        kind && children(value, true)
            .into_iter()
            .all(|part| self.known(part))
    }

    fn plain_call(&self, call: &Call, callee: ItemRef) -> bool {
        let native = match callee {
            ItemRef::Own(id) => self.own[id.0 as usize],
            ItemRef::Other(id) => self.others[id.0 as usize],
        };
        !native && call.args.iter().all(|arg| arg.as_value().is_some())
    }

    fn level(&self, value: &Expr) -> Level {
        children(value, true)
            .into_iter()
            .map(|part| self.level(part))
            .fold(self.own_level(value), Level::max)
    }

    /// What the node does by itself, without its parts.
    fn own_level(&self, value: &Expr) -> Level {
        match &value.kind {
            ExprKind::Lit(_)
            | ExprKind::And(..)
            | ExprKind::Or(..)
            | ExprKind::Cond { .. }
            | ExprKind::Variant { .. }
            | ExprKind::Record { .. }
            | ExprKind::Tuple(_)
            | ExprKind::Array(_)
            | ExprKind::Template(_) => Level::Fixed,
            ExprKind::Use { place, how } => {
                let Some(local) = local_of(place) else {
                    // The first use of module state can run its initializer.
                    return Level::Acts;
                };
                if *how == Use::Store(StoreMark::Move) && self.target != Target::Ts {
                    return Level::Acts;
                }
                let traps = place.steps.iter().any(|step| {
                    matches!(
                        step,
                        Step::Index { .. } | Step::Entry { .. } | Step::Unwrap { proved: false }
                    )
                });
                if traps {
                    Level::Traps
                } else if !self.changed[local.0 as usize]
                    && match self.classes[self.locals[local].ty] {
                        TypeClass::Owned => false,
                        // Rust and Swift can move the value out of its local.
                        TypeClass::Handle | TypeClass::SharedHeap
                            if matches!(self.target, Target::Rust | Target::Swift) =>
                        {
                            false
                        }
                        // A foreign object can change behind its handle.
                        TypeClass::Handle => place.steps.is_empty(),
                        TypeClass::Plain | TypeClass::SharedHeap => {
                            !place.steps.iter().any(|step| matches!(step, Step::Cell))
                        }
                    }
                {
                    // No part of a shared type can change.
                    Level::Fixed
                } else {
                    Level::Reads
                }
            }
            ExprKind::Unary { operand, .. }
                if matches!(self.types[operand.ty], Type::Float | Type::Bool) =>
            {
                Level::Fixed
            }
            ExprKind::Binary { op, lhs, mark, .. } => {
                let arithmetic = matches!(
                    op,
                    BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Rem | BinOp::Pow
                );
                match self.types[lhs.ty] {
                    Type::Float | Type::Bool => Level::Fixed,
                    Type::Int
                        if *op != BinOp::Pow
                            && !mark.zero_test
                            && !(arithmetic
                                && matches!(mark.proof, Proof::Checked | Proof::Index)) =>
                    {
                        Level::Fixed
                    }
                    Type::Int => Level::Traps,
                    _ => Level::Acts,
                }
            }
            ExprKind::Call(call) => match call.callee {
                Callee::Intrinsic(Intrinsic::MathSqrt) => Level::Fixed,
                Callee::Intrinsic(Intrinsic::FloatToFixed) => Level::Traps,
                _ => Level::Acts,
            },
            _ => Level::Acts,
        }
    }
}

/// Finds the uses of the held temporaries in a statement, in the order of evaluation.
struct Scan<'a, 'b> {
    fold: &'b Fold<'a>,
    held: &'b FxHashMap<LocalId, usize>,
    leaves: Vec<Leaf>,
    seen: Level,
}

impl Scan<'_, '_> {
    fn value(&mut self, value: &Expr, slot: Slot, lazy: bool, listed: bool) {
        if let ExprKind::Use { how, .. } = value.kind
            && let Some(local) = value.whole_local()
            && self.held.contains_key(&local)
        {
            self.leaves.push(Leaf {
                local,
                how,
                slot,
                lazy,
                listed,
                seen: self.seen,
            });
        }
        // The first part of these always runs, and the others do not.
        let branches = matches!(
            value.kind,
            ExprKind::And(..)
                | ExprKind::Or(..)
                | ExprKind::Coalesce(..)
                | ExprKind::Cond { .. }
                | ExprKind::Match { .. }
        );
        let slot = match slot {
            Slot::Nothing => Slot::Nothing,
            _ => self.inner(value),
        };
        let listed = listed
            || matches!(
                value.kind,
                ExprKind::Call(_)
                    | ExprKind::Variant { .. }
                    | ExprKind::Record { .. }
                    | ExprKind::Tuple(_)
                    | ExprKind::Array(_)
            );
        for (index, part) in children(value, true).into_iter().enumerate() {
            self.value(part, slot, lazy || branches && index > 0, listed);
        }
        self.seen = self.seen.max(self.fold.own_level(value));
    }

    /// What the printed form of a node takes for its parts.
    fn inner(&self, value: &Expr) -> Slot {
        let target = self.fold.target;
        match &value.kind {
            ExprKind::And(..) | ExprKind::Or(..) => Slot::Computed,
            ExprKind::Unary {
                op: UnOp::Not,
                operand,
                ..
            } if self.fold.types[operand.ty] == Type::Bool => Slot::Computed,
            ExprKind::Variant { .. } | ExprKind::Record { .. } | ExprKind::Tuple(_) => Slot::Any,
            ExprKind::Array(parts)
                if parts.iter().all(|part| matches!(part, ArrayPart::Elem(_))) =>
            {
                Slot::Any
            }
            ExprKind::Template(_) if target == Target::Ts => Slot::Computed,
            ExprKind::Template(_) => Slot::Read,
            ExprKind::Binary {
                op, lhs, rhs, mark, ..
            } => {
                let order = matches!(op, BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge);
                match (&self.fold.types[lhs.ty], &self.fold.types[rhs.ty]) {
                    (Type::Float, Type::Float)
                        if order
                            || matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div) =>
                    {
                        Slot::Any
                    }
                    (Type::Int, Type::Int)
                        if order
                            || matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul)
                                && (target != Target::Ts
                                    || !matches!(mark.proof, Proof::Checked | Proof::Index)) =>
                    {
                        Slot::Any
                    }
                    (Type::Int | Type::Float, Type::Int | Type::Float) => Slot::Simple,
                    _ => Slot::Nothing,
                }
            }
            ExprKind::Call(call) => match call.callee {
                // Rust borrows the argument of a type parameter, and `&a / b` is not `&(a / b)`.
                Callee::Fn(callee)
                    if self.fold.plain_call(call, callee)
                        && (target == Target::Ts || call.type_args.is_empty()) =>
                {
                    Slot::Any
                }
                Callee::Intrinsic(Intrinsic::MathSqrt | Intrinsic::FloatToFixed) => Slot::Any,
                Callee::Intrinsic(Intrinsic::CorePrint) if target == Target::Ts => Slot::Computed,
                _ => Slot::Nothing,
            },
            _ => Slot::Nothing,
        }
    }
}

fn local_of(place: &Place) -> Option<LocalId> {
    match place.root {
        Root::Local(local) => Some(local),
        Root::State(_) => None,
    }
}

fn shallow(value: &Expr, limit: usize) -> bool {
    limit > 0
        && children(value, true)
            .into_iter()
            .all(|part| shallow(part, limit - 1))
}

/// Whether the value holds a `<` or a `>`.
fn compares(value: &Expr) -> bool {
    matches!(
        value.kind,
        ExprKind::Binary {
            op: BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge,
            ..
        }
    ) || children(value, true).into_iter().any(compares)
}

fn replace(value: &mut Expr, moved: &mut FxHashMap<LocalId, Expr>) {
    if let Some(local) = value.whole_local()
        && let Some(init) = moved.remove(&local)
    {
        *value = init;
        // The parts of a value can hold other temporaries only from the time before it was held.
        return;
    }
    children_mut(value)
        .into_iter()
        .for_each(|part| replace(part, moved));
}
