//! Swift: a `match` that takes its subject over prints `switch consume s` (values-and-ownership.md, section 9.9;
//! TGT4). Each arm binds the parts of the payload that it reads, and a use of the whole subject becomes the variant
//! built again from them, so no part of the subject ever has a second reference.
use std::ops::Range;

use canoa_base::{FxHashMap, FxHashSet, IdVec, Idx as _, Short};
use canoa_ir::*;

use crate::matching::PatternTypes;
use crate::never::{
    child_blocks, children, children_mut, expr_blocks_mut, statement_values, statement_values_mut,
};

/// The read-only parameters that own their argument when they are `consuming`: the function has one call in the
/// file, and the argument is a new value or a temporary with no other use. The key is the index of the item.
pub(super) fn taken_params(ir: &FileIr) -> FxHashMap<usize, Vec<LocalId>> {
    // How often each caller names each of its locals, counted once: `main` can hold many of the calls.
    let mut counts = FxHashMap::<*const Func, FxHashMap<LocalId, usize>>::default();
    let mut fresh = |caller: &Func, arg: &Expr| match &arg.kind {
        ExprKind::Use { .. } => arg.whole_local().is_some_and(|temp| {
            let uses = counts.entry(caller).or_insert_with(|| {
                let mut uses = FxHashMap::default();
                walk::each_expr(&caller.body, &mut |expr| {
                    if let ExprKind::Use { place, .. } = &expr.kind
                        && let Root::Local(local) = place.root
                    {
                        *uses.entry(local).or_default() += 1;
                    }
                });
                uses
            });
            uses.get(&temp) == Some(&1) && caller.locals[temp].kind == LocalKind::Temp
        }),
        _ => true,
    };
    walk::lone_calls(ir)
        .into_iter()
        .filter_map(|(name, (caller, call))| {
            let ItemKind::Fn(func) = &ir.items[name.index()].kind else {
                return None;
            };
            let params: Vec<_> = (func.params.iter().zip(&call.args))
                .filter(|(param, arg)| {
                    param.mode == ParamMode::Read
                        && ir.classes[func.locals[param.local].ty] != TypeClass::Plain
                        && arg.as_value().is_some_and(|arg| fresh(caller, arg))
                })
                .map(|(param, _)| param.local)
                .collect();
            (!params.is_empty()).then_some((name.index(), params))
        })
        .collect()
}

/// Sets `consumed` on each `match` statement that takes this form, and clears it on every other one. A parameter of
/// `taken` becomes owned when a `match` takes it over.
pub(super) fn run(
    func: &mut Func,
    schema: PatternTypes<'_>,
    classes: &IdVec<TypeId, TypeClass>,
    taken: &[LocalId],
) {
    let ends = func
        .params
        .iter()
        .filter(|param| param.mode == ParamMode::Owned && func.vis != Vis::Public)
        .map(|param| param.local)
        .chain(taken.iter().copied())
        .map(|local| (local, 0))
        .collect();
    let mut pass = Pass {
        schema,
        classes,
        locals: &mut func.locals,
        taken,
        subjects: FxHashSet::default(),
        uses: Uses::of(&func.body),
        next: 0,
        around: Vec::new(),
        ends,
        once: 0,
    };
    pass.block(&mut func.body);
    let subjects = pass.subjects;
    for param in &mut func.params {
        if taken.contains(&param.local) && subjects.contains(&param.local) {
            param.mode = ParamMode::Owned;
        }
    }
}

struct Pass<'a> {
    schema: PatternTypes<'a>,
    classes: &'a IdVec<TypeId, TypeClass>,
    locals: &'a mut IdVec<LocalId, Local>,
    /// The parameters of [`taken_params`].
    taken: &'a [LocalId],
    /// The subjects that a `match` takes over.
    subjects: FxHashSet<LocalId>,
    uses: Uses,
    /// The number of the next statement, in the order of [`Uses`].
    next: usize,
    /// For each block around the current statement: the numbers of its statements after the one that is open.
    around: Vec<Range<usize>>,
    /// The locals that this function owns, each with the index in `around` of the block that declares it.
    ends: FxHashMap<LocalId, usize>,
    /// The index in `around` of the innermost block that a loop or an expression runs: a local from outside it does not
    /// end in it.
    once: usize,
}

/// The statements of a function, numbered in the order in which they start, and where they name the subjects of its
/// `match` statements. One walk gives both: a walk for each block makes deep nesting slow.
#[derive(Default)]
struct Uses {
    /// For each statement, the number of the first statement that starts after its end.
    after: Vec<usize>,
    /// Each name of a subject with the last statement that started before it, sorted.
    named: Vec<(LocalId, usize)>,
}

impl Uses {
    fn of(body: &Block) -> Self {
        let mut uses = Self::default();
        let mut open = Vec::new();
        let mut subjects = FxHashSet::default();
        for stmt in &body.stmts {
            walk_names(stmt, &mut |seen| match seen {
                Seen::Start(stmt) => {
                    open.push(uses.after.len());
                    uses.after.push(0);
                    if let StmtKind::Match { subject, .. } = &stmt.kind {
                        subjects.extend(subject.whole_local());
                    }
                }
                Seen::Name(local) => uses.named.push((local, uses.after.len() - 1)),
                Seen::End => {
                    let started = open.pop().expect("a statement that started");
                    uses.after[started] = uses.after.len();
                }
            });
        }
        uses.named.retain(|(local, _)| subjects.contains(local));
        uses.named.sort_unstable();
        uses
    }

    /// Whether a statement of `range` names `local`.
    fn names(&self, local: LocalId, range: &Range<usize>) -> bool {
        let first = (self.named).partition_point(|name| *name < (local, range.start));
        (self.named.get(first)).is_some_and(|(named, at)| *named == local && *at < range.end)
    }
}

/// The payload of the variant of an arm: the local of each field, once the arm names it.
struct Payload {
    subject: LocalId,
    ty: TypeId,
    variant: u32,
    fields: Vec<(TypeId, Option<LocalId>)>,
    /// The subject is a parameter of [`taken_params`]: a stored copy of a part is a move, because the subject ends.
    ends: bool,
    /// A part that is not plain leaves the subject.
    moves: bool,
}

impl Pass<'_> {
    fn block(&mut self, body: &mut Block) {
        let end = (body.stmts.iter()).fold(self.next, |at, _| self.uses.after[at]);
        self.around.push(self.next..end);
        let depth = self.around.len() - 1;
        for stmt in &mut body.stmts {
            self.around[depth].start = self.uses.after[self.next];
            self.next += 1;
            if let StmtKind::Let { local, .. } = stmt.kind {
                self.ends.insert(local, depth);
            }
            if let StmtKind::Match {
                subject,
                arms,
                consumed,
            } = &mut stmt.kind
            {
                let taken = subject
                    .whole_local()
                    .filter(|local| self.ended(*local) && !self.locals[*local].changed)
                    .and_then(|local| self.arms(arms, local, subject));
                *consumed = taken.is_some();
                if let Some(taken) = taken {
                    self.subjects.extend(subject.whole_local());
                    *arms = taken;
                }
            }
            for value in values_mut(stmt) {
                clear(value);
                expr_blocks_mut(value, &mut |block| self.apart(block));
            }
            // A branch runs one time, so a local that the statements after it do not name can end in it.
            let repeats = matches!(
                stmt.kind,
                StmtKind::ForEach { .. } | StmtKind::ForRange { .. } | StmtKind::While { .. }
            );
            for block in blocks_mut(stmt) {
                if repeats {
                    self.apart(block);
                } else {
                    self.block(block);
                }
            }
        }
        self.around.pop();
    }

    /// A block in which no local from outside it ends.
    fn apart(&mut self, body: &mut Block) {
        let once = std::mem::replace(&mut self.once, self.around.len());
        self.block(body);
        self.once = once;
    }

    /// Whether the open statement holds the last use of `local`, which the function owns.
    fn ended(&self, local: LocalId) -> bool {
        (self.ends.get(&local)).is_some_and(|&from| {
            from >= self.once
                && (self.around.get(from..))
                    .is_some_and(|blocks| !blocks.iter().any(|rest| self.uses.names(local, rest)))
        })
    }

    fn arms(&mut self, arms: &[Arm], subject: LocalId, read: &Expr) -> Option<Vec<Arm>> {
        let ty = read.ty;
        let Type::Named { decl, .. } = self.schema.types[ty] else {
            return None;
        };
        let DeclKind::Enum { variants, .. } = &self.schema.decls[decl].kind else {
            return None;
        };
        if self.schema.decls[decl].name == Name::Made(MadeName::Result) {
            return None;
        }
        // The match pass can write a `match` with one arm inside the test of its variant.
        let covers = |variant| {
            arms.iter().any(|arm| match &arm.pattern {
                Pattern::Wild => true,
                Pattern::Variant { variant: named, .. } => *named as usize == variant,
                _ => false,
            })
        };
        if !(0..variants.len()).all(covers) {
            return None;
        }
        let mut moves = false;
        let mut taken = arms.to_vec();
        for arm in &mut taken {
            if arm.guard.is_some() {
                return None;
            }
            let (variant, parts) = match &mut arm.pattern {
                Pattern::Wild => {
                    if arm.body.stmts.iter().any(|stmt| names(stmt, subject)) {
                        return None;
                    }
                    continue;
                }
                Pattern::Variant { variant, payload } => (*variant, payload),
                _ => return None,
            };
            let count = variants[variant as usize].fields.len();
            let mut payload = Payload {
                subject,
                ty,
                variant,
                fields: (0..count)
                    .map(|field| {
                        let step = Step::Payload {
                            variant,
                            field: field as u32,
                        };
                        (self.schema.project(read, step).ty, None)
                    })
                    .collect(),
                ends: self.taken.contains(&subject),
                moves: false,
            };
            // A copied name can outlive a move of the subject, so its local keeps the value.
            let mut copied = Vec::new();
            for (field, part) in parts.iter().flatten().enumerate() {
                match part {
                    Pattern::Wild => {}
                    Pattern::Bind { local, mark } if !self.locals[*local].changed => {
                        payload.fields[field].1 = Some(*local);
                        if let BindMark::Copied(_) = mark {
                            copied.push((*local, *mark));
                        }
                    }
                    _ => return None,
                }
            }
            for stmt in &mut arm.body.stmts {
                self.stmt(stmt, &mut payload)?;
            }
            moves |= payload.moves;
            let mut bound = payload.fields.into_iter().map(|(_, local)| {
                local
                    .filter(|local| arm.body.stmts.iter().any(|stmt| names(stmt, *local)))
                    .map_or(Pattern::Wild, |local| Pattern::Bind {
                        local,
                        mark: (copied.iter().find(|(copied, _)| *copied == local))
                            .map_or(BindMark::Moved, |(_, mark)| *mark),
                    })
            });
            *parts = (count > 0).then(|| bound.by_ref().collect());
        }
        moves.then_some(taken)
    }

    fn stmt(&mut self, stmt: &mut Stmt, payload: &mut Payload) -> Option<()> {
        if let StmtKind::Assign { place, .. } = &mut stmt.kind
            && place.root == Root::Local(payload.subject)
        {
            return None;
        }
        for value in values_mut(stmt) {
            self.value(value, payload)?;
        }
        for block in blocks_mut(stmt) {
            for stmt in &mut block.stmts {
                self.stmt(stmt, payload)?;
            }
        }
        Some(())
    }

    fn value(&mut self, value: &mut Expr, payload: &mut Payload) -> Option<()> {
        let mut done = Some(());
        expr_blocks_mut(value, &mut |block| {
            for stmt in &mut block.stmts {
                done = done.and_then(|()| self.stmt(stmt, payload));
            }
        });
        done?;
        self.part(value, payload)
    }

    fn part(&mut self, value: &mut Expr, payload: &mut Payload) -> Option<()> {
        for child in children_mut(value) {
            self.part(child, payload)?;
        }
        let (class, origin) = (self.classes[value.ty], value.origin);
        match &mut value.kind {
            ExprKind::Call(call) => {
                let subject = Root::Local(payload.subject);
                let changed = call
                    .args
                    .iter()
                    .any(|arg| matches!(arg, Arg::Mut(place, _) if place.root == subject));
                (!changed).then_some(())
            }
            ExprKind::Use {
                place:
                    Place {
                        root: Root::Local(local),
                        ..
                    },
                how: Use::Store(_),
            } if payload.ends
                && (payload.fields.iter()).any(|(_, bound)| *bound == Some(*local)) =>
            {
                payload.moves |= class != TypeClass::Plain;
                Some(())
            }
            ExprKind::Use { place, how } if place.root == Root::Local(payload.subject) => {
                match place.steps.first() {
                    Some(&Step::Payload { variant, field }) if variant == payload.variant => {
                        place.root = Root::Local(self.field(payload, field as usize, origin));
                        place.steps.remove(0);
                        payload.moves |= class != TypeClass::Plain
                            && match how {
                                Use::Store(StoreMark::Move) => true,
                                Use::Store(_) => payload.ends,
                                Use::Read => false,
                            };
                        Some(())
                    }
                    None if *how == Use::Store(StoreMark::Move) => {
                        payload.moves = true;
                        let parts = (0..payload.fields.len())
                            .map(|field| {
                                let ty = payload.fields[field].0;
                                let plain = self.classes[ty] == TypeClass::Plain;
                                Expr {
                                    kind: ExprKind::Use {
                                        place: Place {
                                            root: Root::Local(self.field(payload, field, origin)),
                                            steps: Vec::new(),
                                        },
                                        how: Use::Store(if plain {
                                            StoreMark::Plain
                                        } else {
                                            StoreMark::Move
                                        }),
                                    },
                                    ty,
                                    origin,
                                }
                            })
                            .collect();
                        value.kind = ExprKind::Variant {
                            ty: payload.ty,
                            variant: payload.variant,
                            payload: parts,
                        };
                        Some(())
                    }
                    _ => None,
                }
            }
            _ => Some(()),
        }
    }

    fn field(&mut self, payload: &mut Payload, field: usize, origin: Origin) -> LocalId {
        let (ty, local) = &mut payload.fields[field];
        *local.get_or_insert_with(|| {
            let n = self
                .locals
                .iter()
                .filter_map(|(_, local)| match local.name {
                    Name::Temp { n, .. } => Some(n),
                    _ => None,
                })
                .max()
                .unwrap_or(0);
            self.locals.push(Local {
                name: Name::Temp {
                    prefix: TempPrefix::T,
                    n: n + 1,
                },
                ty: *ty,
                kind: LocalKind::PatternBind,
                repr: LocalRepr::Plain,
                changed: false,
                unused: false,
                counter: None,
                origin,
            })
        })
    }
}

/// A `match` that gives a value keeps its tests.
fn clear(value: &mut Expr) {
    if let ExprKind::Match { consumed, .. } = &mut value.kind {
        *consumed = false;
    }
    for child in children_mut(value) {
        clear(child);
    }
}

/// The expressions of a statement, with the guards of its arms.
fn values_mut(stmt: &mut Stmt) -> Short<&mut Expr> {
    if !matches!(stmt.kind, StmtKind::Match { .. }) {
        return statement_values_mut(stmt);
    }
    let StmtKind::Match { subject, arms, .. } = &mut stmt.kind else {
        unreachable!("tested above")
    };
    let guards = arms.iter_mut().filter_map(|arm| arm.guard.as_mut());
    std::iter::once(subject).chain(guards).collect()
}

pub(crate) fn blocks_mut(stmt: &mut Stmt) -> Short<&mut Block> {
    match &mut stmt.kind {
        StmtKind::ForEach { body, .. }
        | StmtKind::ForRange { body, .. }
        | StmtKind::While { body, .. }
        | StmtKind::Scope(body)
        | StmtKind::Labeled { body, .. } => Short::one(body),
        StmtKind::If { then, els, .. } | StmtKind::NativeIf { then, els, .. } => {
            Short::two(then, els)
        }
        StmtKind::Match { arms, .. } => arms.iter_mut().map(|arm| &mut arm.body).collect(),
        _ => Short::default(),
    }
}

fn names(stmt: &Stmt, local: LocalId) -> bool {
    let mut found = false;
    walk_names(stmt, &mut |seen| {
        found |= matches!(seen, Seen::Name(named) if named == local);
    });
    found
}

/// What [`walk_names`] meets.
pub(crate) enum Seen<'a> {
    Start(&'a Stmt),
    Name(LocalId),
    End,
}

/// The names of locals in `stmt` and the statements inside it, reads and writes, in the order in which
/// [`Pass::block`] visits them.
pub(crate) fn walk_names(stmt: &Stmt, f: &mut dyn FnMut(Seen<'_>)) {
    fn root(place: &Place, f: &mut dyn FnMut(Seen<'_>)) {
        if let Root::Local(local) = place.root {
            f(Seen::Name(local));
        }
    }
    fn value(expr: &Expr, f: &mut dyn FnMut(Seen<'_>)) {
        match &expr.kind {
            ExprKind::Use { place, .. } => root(place, f),
            ExprKind::Call(call) => {
                if let Callee::Local(callee) = call.callee {
                    f(Seen::Name(callee));
                }
                for arg in &call.args {
                    if let Arg::Mut(place, _) = arg {
                        root(place, f);
                    }
                }
            }
            ExprKind::Match { arms, .. } => {
                for arm in arms {
                    if let ArmValue::Leave(body) = &arm.value {
                        body.stmts.iter().for_each(|stmt| walk_names(stmt, f));
                    }
                }
            }
            _ => {}
        }
        for child in children(expr, true) {
            value(child, f);
        }
    }
    f(Seen::Start(stmt));
    if let StmtKind::Assign { place, .. } = &stmt.kind {
        root(place, f);
    }
    for expr in statement_values(stmt) {
        value(expr, f);
    }
    if let StmtKind::Match { arms, .. } = &stmt.kind {
        for guard in arms.iter().filter_map(|arm| arm.guard.as_ref()) {
            value(guard, f);
        }
    }
    for block in child_blocks(stmt) {
        block.stmts.iter().for_each(|stmt| walk_names(stmt, f));
    }
    f(Seen::End);
}
