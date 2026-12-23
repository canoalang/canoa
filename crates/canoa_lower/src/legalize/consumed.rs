//! Swift: a `match` that takes its subject over prints `switch consume s` (values-and-ownership.md, section 9.9;
//! TGT4). Each arm binds the parts of the payload that it reads, and a use of the whole subject becomes the variant
//! built again from them, so no part of the subject ever has a second reference.
use canoa_base::{FxHashMap, FxHashSet, IdVec, Idx as _};
use canoa_ir::*;

use crate::matching::PatternTypes;
use crate::never::{children_mut, expr_blocks_mut, statement_values_mut};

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
    let owned = func
        .params
        .iter()
        .filter(|param| param.mode == ParamMode::Owned && func.vis != Vis::Public)
        .map(|param| param.local)
        .chain(taken.iter().copied())
        .collect();
    let mut pass = Pass {
        schema,
        classes,
        locals: &mut func.locals,
        taken,
        subjects: FxHashSet::default(),
    };
    pass.block(&mut func.body, owned);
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
    /// `ends` holds the locals whose last use can be in `body`: no loop runs the block again before they get a value.
    fn block(&mut self, body: &mut Block, mut ends: FxHashSet<LocalId>) {
        // The last statement that names each local: a walk for each question makes a long block slow.
        let mut last_use = FxHashMap::default();
        for (at, stmt) in body.stmts.iter_mut().enumerate() {
            each_mention(stmt, &mut |local| {
                last_use.insert(local, at);
            });
        }
        for (at, stmt) in body.stmts.iter_mut().enumerate() {
            let ended = |local: &LocalId| last_use.get(local).is_none_or(|last| *last <= at);
            if let StmtKind::Let { local, .. } = stmt.kind {
                ends.insert(local);
            }
            if let StmtKind::Match {
                subject,
                arms,
                consumed,
            } = &mut stmt.kind
            {
                let taken = subject
                    .whole_local()
                    .filter(|local| ends.contains(local) && !self.locals[*local].changed)
                    .filter(ended)
                    .and_then(|local| self.arms(arms, local, subject));
                *consumed = taken.is_some();
                if let Some(taken) = taken {
                    self.subjects.extend(subject.whole_local());
                    *arms = taken;
                }
            }
            for value in statement_values_mut(stmt) {
                clear(value);
                expr_blocks_mut(value, &mut |block| self.block(block, FxHashSet::default()));
            }
            // A branch runs one time, so a local that the statements after it do not name can end in it.
            let repeats = matches!(
                stmt.kind,
                StmtKind::ForEach { .. } | StmtKind::ForRange { .. } | StmtKind::While { .. }
            );
            let blocks = blocks_mut(stmt);
            if blocks.is_empty() {
                continue;
            }
            let last: FxHashSet<_> = if repeats {
                FxHashSet::default()
            } else {
                ends.iter().copied().filter(ended).collect()
            };
            for block in blocks {
                self.block(block, last.clone());
            }
        }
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
                    if arm
                        .body
                        .stmts
                        .iter_mut()
                        .any(|stmt| mentions(stmt, subject))
                    {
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
                    .filter(|local| arm.body.stmts.iter_mut().any(|stmt| mentions(stmt, *local)))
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
        for value in statement_values_mut(stmt) {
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

fn blocks_mut(stmt: &mut Stmt) -> Vec<&mut Block> {
    match &mut stmt.kind {
        StmtKind::ForEach { body, .. }
        | StmtKind::ForRange { body, .. }
        | StmtKind::While { body, .. }
        | StmtKind::Scope(body)
        | StmtKind::Labeled { body, .. } => vec![body],
        StmtKind::If { then, els, .. } | StmtKind::NativeIf { then, els, .. } => vec![then, els],
        StmtKind::Match { arms, .. } => arms.iter_mut().map(|arm| &mut arm.body).collect(),
        _ => Vec::new(),
    }
}

fn mentions(stmt: &mut Stmt, local: LocalId) -> bool {
    let mut found = false;
    each_mention(stmt, &mut |named| found |= named == local);
    found
}

fn each_mention(stmt: &mut Stmt, f: &mut dyn FnMut(LocalId)) {
    fn root(place: &Place, f: &mut dyn FnMut(LocalId)) {
        if let Root::Local(local) = place.root {
            f(local);
        }
    }
    fn value(expr: &mut Expr, f: &mut dyn FnMut(LocalId)) {
        match &expr.kind {
            ExprKind::Use { place, .. } => root(place, f),
            ExprKind::Call(call) => {
                if let Callee::Local(callee) = call.callee {
                    f(callee);
                }
                for arg in &call.args {
                    if let Arg::Mut(place, _) = arg {
                        root(place, f);
                    }
                }
            }
            _ => {}
        }
        expr_blocks_mut(expr, &mut |block| {
            for stmt in &mut block.stmts {
                each_mention(stmt, f);
            }
        });
        for child in children_mut(expr) {
            value(child, f);
        }
    }
    if let StmtKind::Assign { place, .. } = &stmt.kind {
        root(place, f);
    }
    for expr in statement_values_mut(stmt) {
        value(expr, f);
    }
    for block in blocks_mut(stmt) {
        for stmt in &mut block.stmts {
            each_mention(stmt, f);
        }
    }
}
