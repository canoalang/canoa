//! Swift: a `match` that takes its subject over prints `switch consume s` (values-and-ownership.md, section 9.9;
//! TGT4). Each arm binds the parts of the payload that it reads, and a use of the whole subject becomes the variant
//! built again from them, so no part of the subject ever has a second reference.
use canoa_base::{FxHashSet, IdVec};
use canoa_ir::*;

use crate::matching::PatternTypes;
use crate::never::{children_mut, expr_blocks_mut, statement_values_mut};

/// Sets `consumed` on each `match` statement that takes this form, and clears it on every other one.
pub(super) fn run(func: &mut Func, schema: PatternTypes<'_>, classes: &IdVec<TypeId, TypeClass>) {
    let owned = func
        .params
        .iter()
        .filter(|param| param.mode == ParamMode::Owned && func.vis != Vis::Public)
        .map(|param| param.local)
        .collect();
    let mut pass = Pass {
        schema,
        classes,
        locals: &mut func.locals,
    };
    pass.block(&mut func.body, owned);
}

struct Pass<'a> {
    schema: PatternTypes<'a>,
    classes: &'a IdVec<TypeId, TypeClass>,
    locals: &'a mut IdVec<LocalId, Local>,
}

/// The payload of the variant of an arm: the local of each field, once the arm names it.
struct Payload {
    subject: LocalId,
    ty: TypeId,
    variant: u32,
    fields: Vec<(TypeId, Option<LocalId>)>,
    /// A part that is not plain leaves the subject.
    moves: bool,
}

impl Pass<'_> {
    /// `ends` holds the locals whose last use can be in `body`: no loop runs the block again before they get a value.
    fn block(&mut self, body: &mut Block, mut ends: FxHashSet<LocalId>) {
        for at in 0..body.stmts.len() {
            let (stmt, rest) = body.stmts[at..].split_first_mut().expect("a statement");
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
                    .filter(|local| !rest.iter_mut().any(|stmt| mentions(stmt, *local)))
                    .and_then(|local| self.arms(arms, local, subject));
                *consumed = taken.is_some();
                if let Some(taken) = taken {
                    *arms = taken;
                }
            }
            for value in statement_values_mut(stmt) {
                clear(value);
                expr_blocks_mut(value, &mut |block| self.block(block, FxHashSet::default()));
            }
            for block in blocks_mut(stmt) {
                self.block(block, FxHashSet::default());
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
            ExprKind::Use { place, how } if place.root == Root::Local(payload.subject) => {
                match place.steps.first() {
                    Some(&Step::Payload { variant, field }) if variant == payload.variant => {
                        place.root = Root::Local(self.field(payload, field as usize, origin));
                        place.steps.remove(0);
                        payload.moves |=
                            class != TypeClass::Plain && *how == Use::Store(StoreMark::Move);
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
    fn value(expr: &mut Expr, local: LocalId) -> bool {
        let here = match &expr.kind {
            ExprKind::Use { place, .. } => place.root == Root::Local(local),
            ExprKind::Call(call) => {
                matches!(call.callee, Callee::Local(callee) if callee == local)
                    || call.args.iter().any(
                        |arg| matches!(arg, Arg::Mut(place, _) if place.root == Root::Local(local)),
                    )
            }
            _ => false,
        };
        let mut found = here;
        expr_blocks_mut(expr, &mut |block| {
            found |= block.stmts.iter_mut().any(|stmt| mentions(stmt, local));
        });
        found
            || children_mut(expr)
                .into_iter()
                .any(|child| value(child, local))
    }
    matches!(&stmt.kind, StmtKind::Assign { place, .. } if place.root == Root::Local(local))
        || statement_values_mut(stmt)
            .into_iter()
            .any(|expr| value(expr, local))
        || blocks_mut(stmt)
            .into_iter()
            .any(|block| block.stmts.iter_mut().any(|stmt| mentions(stmt, local)))
}
