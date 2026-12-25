//! Row 7 of `toolchain/ir.md`, section 11.4: on TypeScript and Kotlin a function returns the value of each `&`
//! parameter that does not pass itself, and the caller stores it back.
use crate::legalize::statement;
use crate::lower::{generics::walk_block, intern};
use canoa_base::{FxHashMap, IdVec};
use canoa_ir::*;

/// What a call of a function gives back: the positions of the parameters, and whether the function has a result.
#[derive(Clone)]
struct Back {
    params: Vec<usize>,
    result: bool,
}

/// The values that each `return` of a function gives back with its own result.
pub(crate) struct Returned {
    changed: Vec<(LocalId, TypeId)>,
    /// The result without the changed values.
    pub(crate) result: TypeId,
    holder: TypeId,
}

impl Returned {
    pub(crate) fn value(
        &self,
        value: Option<Expr>,
        classes: &IdVec<TypeId, TypeClass>,
        origin: Origin,
    ) -> Expr {
        let mut parts: Vec<_> = value
            .into_iter()
            .chain(
                self.changed
                    .iter()
                    .map(|&(local, ty)| moved(classes, whole(local), ty, origin)),
            )
            .collect();
        if parts.len() == 1 {
            parts.remove(0)
        } else {
            Expr {
                kind: ExprKind::Tuple(parts),
                ty: self.holder,
                origin,
            }
        }
    }
}

/// Gives what the changed functions return, by the index of the item.
pub(crate) fn run(ir: &mut FileIr) -> FxHashMap<usize, Returned> {
    let mut returned = FxHashMap::default();
    let items: Vec<_> = (0..ir.items.len())
        .map(|index| match &ir.items[index].kind {
            ItemKind::Fn(func) => head(ir, func),
            _ => None,
        })
        .collect();
    let others: Vec<_> = (0..ir.others.len())
        .map(|index| match &ir.others[OtherId(index as u32)].kind {
            OtherKind::Fn(func) => head(ir, func),
            _ => None,
        })
        .collect();
    if items.iter().chain(&others).all(Option::is_none) {
        return returned;
    }
    for (index, back) in others.iter().enumerate() {
        let Some(back) = back else { continue };
        let OtherKind::Fn(func) = &ir.others[OtherId(index as u32)].kind else {
            unreachable!()
        };
        let mut func = func.clone();
        declare(ir, &mut func, back);
        ir.others[OtherId(index as u32)].kind = OtherKind::Fn(func);
    }
    let heads = Heads { items, others };
    for index in 0..ir.items.len() {
        let mut item =
            std::mem::replace(&mut ir.items[index].kind, ItemKind::Type(DeclId(u32::MAX)));
        match &mut item {
            ItemKind::Fn(func) => {
                calls(ir, &heads, &mut func.body, &mut func.locals);
                if let Some(back) = &heads.items[index] {
                    let result = func.result;
                    declare(ir, func, back);
                    if func.calls_native()
                        && let Some(native) = &mut func.native
                    {
                        native.back = Some(NativeBack {
                            params: back.params.clone(),
                            result,
                        });
                        ir.items[index].kind = item;
                        continue;
                    }
                    if func.vis == Vis::Public {
                        func.entry.back = Some(NativeBack {
                            params: back.params.clone(),
                            result,
                        });
                    }
                    returned.insert(index, returns(&ir.classes, func, back, result));
                }
            }
            ItemKind::State(StateCell {
                init: StateInit::Lazy(body),
                locals,
                ..
            }) => calls(ir, &heads, body, locals),
            _ => {}
        }
        ir.items[index].kind = item;
    }
    returned
}

struct Heads {
    items: Vec<Option<Back>>,
    others: Vec<Option<Back>>,
}

fn head(ir: &FileIr, func: &Func) -> Option<Back> {
    let params: Vec<_> = func
        .params
        .iter()
        .enumerate()
        .filter(|(_, param)| {
            param.mode == ParamMode::Mut && !ir.passes_itself(func.locals[param.local].ty)
        })
        .map(|(index, _)| index)
        .collect();
    (!params.is_empty()).then(|| Back {
        params,
        result: ir.types[func.result] != Type::Void,
    })
}

/// The type that the function returns: the one value, or all of them in a tuple.
fn holder(ir: &mut FileIr, mut parts: Vec<TypeId>) -> TypeId {
    if parts.len() == 1 {
        parts.remove(0)
    } else {
        intern(ir, Type::Tuple(parts))
    }
}

fn declare(ir: &mut FileIr, func: &mut Func, back: &Back) {
    let mut parts = Vec::new();
    if back.result {
        parts.push(func.result);
    }
    for &index in &back.params {
        let param = &mut func.params[index];
        param.mode = ParamMode::Read;
        parts.push(func.locals[param.local].ty);
    }
    func.result = holder(ir, parts);
}

fn moved(classes: &IdVec<TypeId, TypeClass>, place: Place, ty: TypeId, origin: Origin) -> Expr {
    Expr {
        kind: ExprKind::Use {
            place,
            how: Use::Store(if classes[ty] == TypeClass::Plain {
                StoreMark::Plain
            } else {
                StoreMark::Move
            }),
        },
        ty,
        origin,
    }
}

fn whole(local: LocalId) -> Place {
    Place {
        root: Root::Local(local),
        steps: Vec::new(),
    }
}

fn temporary(locals: &mut IdVec<LocalId, Local>, ty: TypeId, origin: Origin) -> LocalId {
    let local = temporary_local(locals, ty, origin);
    locals.push(local)
}

fn temporary_local(locals: &IdVec<LocalId, Local>, ty: TypeId, origin: Origin) -> Local {
    let next = locals
        .iter()
        .filter_map(|(_, local)| match local.name {
            Name::Temp { n, .. } => Some(n),
            _ => None,
        })
        .max()
        .unwrap_or(0);
    Local {
        name: Name::Temp {
            prefix: TempPrefix::T,
            n: next + 1,
        },
        ty,
        kind: LocalKind::Temp,
        repr: LocalRepr::Plain,
        changed: false,
        unused: false,
        counter: None,
        origin,
    }
}

fn returns(
    classes: &IdVec<TypeId, TypeClass>,
    func: &mut Func,
    back: &Back,
    result: TypeId,
) -> Returned {
    let origin = Origin::Made(origin_span(func.locals[func.params[0].local].origin));
    // A receiver has no second name on Kotlin, so the body changes a variable that starts as the receiver.
    if func.method && back.params[0] == 0 {
        let receiver = func.params[0].local;
        let ty = func.locals[receiver].ty;
        let variable = temporary_local(&func.locals, ty, origin);
        let param = std::mem::replace(&mut func.locals[receiver], variable);
        let param = func.locals.push(param);
        func.params[0].local = param;
        // The checks of the native entry read the receiver that the native code gives.
        walk_block(&mut func.entry.checks, &mut |value| {
            if let ExprKind::Use { place, .. } = &mut value.kind
                && place.root == Root::Local(receiver)
            {
                place.root = Root::Local(param);
            }
        });
        func.body.stmts.insert(
            0,
            statement(
                StmtKind::Let {
                    local: receiver,
                    init: Some(moved(classes, whole(param), ty, origin)),
                },
                origin,
            ),
        );
        return leave(classes, func, back, result, Some(receiver), origin);
    }
    leave(classes, func, back, result, None, origin)
}

fn leave(
    classes: &IdVec<TypeId, TypeClass>,
    func: &mut Func,
    back: &Back,
    result: TypeId,
    receiver: Option<LocalId>,
    origin: Origin,
) -> Returned {
    let changed: Vec<_> = back
        .params
        .iter()
        .map(|&index| match receiver {
            Some(local) if index == 0 => local,
            _ => func.params[index].local,
        })
        .map(|local| (local, func.locals[local].ty))
        .collect();
    let returned = Returned {
        changed,
        result,
        holder: func.result,
    };
    walk_block(&mut func.body, &mut |expr| {
        if let ExprKind::Exit(Exit::Return(found)) = &mut expr.kind {
            let returned = returned.value(found.take().map(|found| *found), classes, expr.origin);
            *found = Some(Box::new(returned));
        }
    });
    blocks(&mut func.body, &mut |body| {
        for statement in &mut body.stmts {
            if let StmtKind::Return(found) = &mut statement.kind {
                let returned = returned.value(found.take(), classes, statement.origin);
                *found = Some(returned);
            }
        }
    });
    if !back.result && completes(&func.body) {
        func.body.stmts.push(statement(
            StmtKind::Return(Some(returned.value(None, classes, origin))),
            origin,
        ));
    }
    returned
}

fn completes(body: &Block) -> bool {
    body.stmts
        .last()
        .is_none_or(|statement| match &statement.kind {
            StmtKind::Return(_) | StmtKind::Unreachable => false,
            StmtKind::If { then, els, .. } | StmtKind::NativeIf { then, els, .. } => {
                completes(then) || completes(els)
            }
            StmtKind::Scope(body) => completes(body),
            StmtKind::Match { arms, .. } => arms.iter().any(|arm| completes(&arm.body)),
            _ => true,
        })
}

/// Visits the block and every block inside it, inner blocks first.
pub(crate) fn blocks(body: &mut Block, visit: &mut impl FnMut(&mut Block)) {
    for statement in &mut body.stmts {
        for value in crate::never::statement_values_mut(statement) {
            crate::never::expr_blocks_mut(value, &mut |body| blocks(body, visit));
        }
        match &mut statement.kind {
            StmtKind::Scope(body)
            | StmtKind::Labeled { body, .. }
            | StmtKind::While { body, .. }
            | StmtKind::ForRange { body, .. }
            | StmtKind::ForEach { body, .. } => blocks(body, visit),
            StmtKind::Match { arms, .. } => {
                for arm in arms {
                    blocks(&mut arm.body, visit);
                }
            }
            StmtKind::If { then, els, .. } | StmtKind::NativeIf { then, els, .. } => {
                blocks(then, visit);
                blocks(els, visit);
            }
            _ => {}
        }
    }
    visit(body);
}

/// The lowering writes a call with `&` arguments as a statement or as the value of a temporary.
fn calls(ir: &mut FileIr, heads: &Heads, body: &mut Block, locals: &mut IdVec<LocalId, Local>) {
    blocks(body, &mut |body| {
        let mut kept = Vec::with_capacity(body.stmts.len());
        for mut made in std::mem::take(&mut body.stmts) {
            let (StmtKind::Let {
                init: Some(value), ..
            }
            | StmtKind::Expr(value)) = &mut made.kind
            else {
                kept.push(made);
                continue;
            };
            let ty = value.ty;
            let (call, awaited) = match &mut value.kind {
                ExprKind::Call(call) => (call, None),
                ExprKind::Await(operand) => {
                    let Expr {
                        kind: ExprKind::Call(call),
                        ty,
                        ..
                    } = &mut **operand
                    else {
                        unreachable!("`await` waits for a call")
                    };
                    (call, Some(ty))
                }
                _ => {
                    kept.push(made);
                    continue;
                }
            };
            let back = match call.callee {
                Callee::Fn(ItemRef::Own(id)) => heads.items[id.0 as usize].clone(),
                Callee::Fn(ItemRef::Other(id)) => heads.others[id.0 as usize].clone(),
                _ => None,
            };
            let Some(back) = back else {
                kept.push(made);
                continue;
            };
            let origin = Origin::Made(origin_span(value.origin));
            let mut places = Vec::new();
            let mut parts = Vec::new();
            if back.result {
                parts.push(ty);
            }
            for index in back.params {
                let Arg::Mut(place, _) = &call.args[index] else {
                    unreachable!("an `&` argument")
                };
                let place = place.clone();
                let root = match place.root {
                    Root::Local(local) => locals[local].ty,
                    Root::State(item) => ir.state_type(item),
                };
                let ty = ir.projected_type(root, &place.steps);
                call.args[index] = Arg::Value(moved(&ir.classes, place.clone(), ty, origin));
                parts.push(ty);
                places.push((place, ty));
            }
            let single = parts.len() == 1;
            let result = ty;
            let ty = holder(ir, parts);
            if let Some(awaited) = awaited {
                *awaited = ty;
            }
            value.ty = ty;
            let held = temporary(locals, ty, origin);
            let value = value.clone();
            kept.push(statement(
                StmtKind::Let {
                    local: held,
                    init: Some(value),
                },
                origin,
            ));
            let part = |index: usize| {
                let mut place = whole(held);
                if !single {
                    place.steps.push(Step::Elem(index as u32));
                }
                place
            };
            for (index, (place, ty)) in places.into_iter().enumerate() {
                kept.push(statement(
                    StmtKind::Assign {
                        place,
                        op: None,
                        value: moved(
                            &ir.classes,
                            part(index + usize::from(back.result)),
                            ty,
                            origin,
                        ),
                        mark: crate::legalize::plain(),
                        scratch: Scratch::default(),
                    },
                    origin,
                ));
            }
            if back.result
                && let StmtKind::Let { local, .. } = made.kind
            {
                kept.push(statement(
                    StmtKind::Let {
                        local,
                        init: Some(moved(&ir.classes, part(0), result, origin)),
                    },
                    made.origin,
                ));
            }
        }
        body.stmts = kept;
    });
}

pub(crate) fn origin_span(origin: Origin) -> canoa_base::Span {
    match origin {
        Origin::Source(span) | Origin::Made(span) | Origin::Raw(span) | Origin::Host(span) => span,
    }
}
