//! The copies that only Rust makes for a generic function (`language/values-and-ownership.md`, section 11.2). The
//! function takes a `&T`. A name that borrows a text or a list holds a `&str` or a `&[E]`, so the argument is a new
//! `String` or `Vec`. When `T` is `V?` and the argument is a `V`, it is a new optional with the value in it.

use std::cell::OnceCell;

use canoa_base::{FxHashSet, IdVec, Idx, Target};
use canoa_ir::walk::{child_blocks, children, each_expr, each_part, expr_blocks, statement_values};
use canoa_ir::{
    Arg, BindMark, Block, Callee, CopyNote, CopyReason, CopySite, Derived, Expr, ExprKind, FileIr,
    Func, ItemKind, ItemRef, Local, LocalId, LocalKind, LocalRepr, OtherKind, Param, ParamMode,
    Pattern, Place, Root, StateCell, StateInit, Step, StmtKind, StoreMark, Type, TypeClass, TypeId,
    Use,
};

use crate::legalize::blocks_mut;
use crate::never::{children_mut, expr_blocks_mut, statement_values_mut};

pub(crate) fn arguments(ir: &FileIr) -> Vec<CopySite> {
    let mut sites = Vec::new();
    for item in &ir.items {
        let (body, locals, params, type_params) = match &item.kind {
            ItemKind::Fn(func) => (
                &func.body,
                &func.locals,
                &func.params[..],
                &func.type_params[..],
            ),
            ItemKind::State(StateCell {
                init: StateInit::Lazy(body),
                locals,
                ..
            }) => (body, locals, &[][..], &[][..]),
            _ => continue,
        };
        // Few functions have such a call.
        let names = OnceCell::new();
        let borrowed = |local: LocalId| {
            names
                .get_or_init(|| borrowed(body, locals, params))
                .contains(&local)
        };
        let splits = OnceCell::new();
        let part = |value| {
            splits
                .get_or_init(|| canoa_ir::split_views(body, locals))
                .part(value)
        };
        let values = OnceCell::new();
        let new = |local: LocalId| {
            values
                .get_or_init(|| new_values(ir, body, locals))
                .contains(&local)
        };
        let rounds = OnceCell::new();
        each_expr(body, &mut |call| {
            for (value, takes) in generic_arguments(ir, call) {
                let ExprKind::Use {
                    place,
                    how: Use::Read,
                } = &value.kind
                else {
                    continue;
                };
                let copied = match takes {
                    Takes::New => {
                        !matches!(ir.classes[value.ty], TypeClass::Plain | TypeClass::Handle)
                            && !value.whole_local().is_some_and(new)
                    }
                    _ => views(ir, place, value.ty, takes, borrowed) || part(value),
                };
                if copied {
                    sites.push(CopySite {
                        origin: value.origin,
                        ty: value.ty,
                        reason: CopyReason::Boundary,
                        in_loop: rounds
                            .get_or_init(|| in_loops(body))
                            .contains(&std::ptr::from_ref(value)),
                        targets: canoa_ir::TargetSet(1 << Target::Rust.index()),
                        what: ir.copied_what(value.ty, type_params).into(),
                        note: CopyNote::text(match takes {
                            Takes::New => {
                                "a generic function takes a new optional with the value in it"
                            }
                            _ => {
                                "a generic function takes the whole value, and only a view of it stands here"
                            }
                        }),
                        fix: None,
                    });
                }
            }
        });
    }
    sites
}

/// The expressions that every round of a loop runs: those of its body, and the condition of a `while`.
fn in_loops(body: &Block) -> FxHashSet<*const Expr> {
    let mut found = FxHashSet::default();
    let mut visit = |value| _ = found.insert(std::ptr::from_ref::<Expr>(value));
    let mut blocks = vec![body];
    while let Some(block) = blocks.pop() {
        for stmt in &block.stmts {
            if let StmtKind::While { cond, .. } = &stmt.kind {
                each_part(cond, &mut visit);
            }
            if let StmtKind::While { body, .. }
            | StmtKind::ForEach { body, .. }
            | StmtKind::ForRange { body, .. } = &stmt.kind
            {
                each_expr(body, &mut visit);
            } else {
                blocks.extend(child_blocks(stmt));
            }
            for value in statement_values(stmt) {
                blocks.extend(expr_blocks(value));
            }
        }
    }
    found
}

/// `legalize` on Rust: a new value that stands only in the new optional of an argument moves into it.
pub(crate) fn move_new_values(ir: &mut FileIr) {
    fn mark(value: &mut Expr, new: &FxHashSet<LocalId>) {
        if value
            .whole_local()
            .is_some_and(|local| new.contains(&local))
            && let ExprKind::Use { how, .. } = &mut value.kind
        {
            *how = Use::Store(StoreMark::Move);
        }
        children_mut(value)
            .into_iter()
            .for_each(|value| mark(value, new));
    }
    fn block(body: &mut Block, new: &FxHashSet<LocalId>) {
        for stmt in &mut body.stmts {
            for value in statement_values_mut(stmt) {
                mark(value, new);
                expr_blocks_mut(value, &mut |body| block(body, new));
            }
            blocks_mut(stmt)
                .into_iter()
                .for_each(|body| block(body, new));
        }
    }
    for index in 0..ir.items.len() {
        let (ItemKind::Fn(Func { body, locals, .. })
        | ItemKind::State(StateCell {
            init: StateInit::Lazy(body),
            locals,
            ..
        })) = &ir.items[index].kind
        else {
            continue;
        };
        let new = new_values(ir, body, locals);
        if new.is_empty() {
            continue;
        }
        if let ItemKind::Fn(Func { body, .. })
        | ItemKind::State(StateCell {
            init: StateInit::Lazy(body),
            ..
        }) = &mut ir.items[index].kind
        {
            block(body, &new);
        }
    }
}

/// What a generic function takes for a read-only parameter of a type `T` or `T?`.
#[derive(Clone, Copy, PartialEq)]
enum Takes {
    /// A `&T`.
    Whole,
    /// An `Option<&T>`.
    Optional,
    /// A `&T` where `T` is an optional and the argument is not: a new optional.
    New,
}

/// The arguments of the call of a generic function for such parameters.
fn generic_arguments<'a>(
    ir: &'a FileIr,
    value: &'a Expr,
) -> impl Iterator<Item = (&'a Expr, Takes)> {
    let call = match &value.kind {
        ExprKind::Call(call) if !call.type_args.is_empty() => match call.callee {
            Callee::Fn(callee) => Some((call, head(ir, callee))),
            _ => None,
        },
        _ => None,
    };
    call.into_iter().flat_map(move |(call, callee)| {
        (callee.params.iter().zip(&call.args)).filter_map(move |(param, arg)| {
            let Arg::Value(value) = arg else {
                return None;
            };
            let formal = &ir.types[callee.locals[param.local].ty];
            let inner = match formal {
                Type::Optional(inner) => &ir.types[*inner],
                _ => formal,
            };
            let Type::Param(index) = inner else {
                return None;
            };
            let takes = match formal {
                Type::Optional(_) => Takes::Optional,
                _ if ir.becomes_optional(value.ty, call.type_args[*index as usize]) => Takes::New,
                _ => Takes::Whole,
            };
            (param.mode == ParamMode::Read).then_some((value, takes))
        })
    })
}

/// The temporaries of new values that `body` names one time, as an argument which becomes an optional.
fn new_values(ir: &FileIr, body: &Block, locals: &IdVec<LocalId, Local>) -> FxHashSet<LocalId> {
    let mut found = FxHashSet::default();
    each_expr(body, &mut |call| {
        found.extend(
            generic_arguments(ir, call)
                .filter(|(value, takes)| {
                    *takes == Takes::New && ir.classes[value.ty] != TypeClass::Plain
                })
                .filter_map(|(value, _)| value.whole_local())
                .filter(|local| locals[*local].kind == LocalKind::Temp),
        );
    });
    if found.is_empty() {
        return found;
    }
    let mut named = FxHashSet::default();
    each_expr(body, &mut |value| {
        if let ExprKind::Use { place, .. } = &value.kind
            && let Root::Local(local) = place.root
            && !named.insert(local)
        {
            found.remove(&local);
        }
    });
    // A loop or a branch between the value and the call would move it more than one time, or move a view.
    let mut moves = FxHashSet::default();
    let mut blocks = vec![body];
    while let Some(block) = blocks.pop() {
        for (index, stmt) in block.stmts.iter().enumerate() {
            if let StmtKind::Let {
                local,
                init: Some(init),
            } = &stmt.kind
                && found.contains(local)
                && !init.is_alias()
                && locals[*local].repr != LocalRepr::View
                && block.stmts[index + 1..].iter().any(|stmt| {
                    !matches!(stmt.kind, StmtKind::While { .. })
                        && (statement_values(stmt).into_iter()).any(|value| names(value, *local))
                })
            {
                moves.insert(*local);
            }
            blocks.extend(child_blocks(stmt));
            for value in statement_values(stmt) {
                blocks.extend(expr_blocks(value));
            }
        }
    }
    moves
}

fn names(value: &Expr, local: LocalId) -> bool {
    value.whole_local() == Some(local)
        || (children(value, true).into_iter()).any(|value| names(value, local))
}

/// Whether Rust has a `&str`, a `&[E]` or an `Option` of a reference for the value of the type `ty` in `place`.
fn views(
    ir: &FileIr,
    place: &Place,
    ty: TypeId,
    takes: Takes,
    borrowed: impl FnOnce(LocalId) -> bool,
) -> bool {
    let cut = |ty: TypeId| matches!(ir.types[ty], Type::String | Type::Bytes | Type::Array(_));
    let held = match &ir.types[ty] {
        // An `Option<&T>` goes on as it is.
        Type::Optional(inner) if takes == Takes::Optional => cut(*inner),
        Type::Optional(inner) => {
            !matches!(ir.classes[*inner], TypeClass::Plain | TypeClass::Handle)
        }
        _ => cut(ty),
    };
    held && match (place.root, place.steps.last()) {
        (_, Some(Step::Unwrap { .. } | Step::Payload { .. })) => true,
        (Root::Local(local), None) => borrowed(local),
        // A plain `const` of Rust holds a `&'static str`.
        (Root::State(item), None) => constant(ir, item),
        _ => false,
    }
}

fn constant(ir: &FileIr, item: ItemRef) -> bool {
    match item {
        ItemRef::Own(id) => {
            matches!(&ir.items[id.index()].kind, ItemKind::State(state)
                if !state.is_let && matches!(state.init, StateInit::Constant(_)))
        }
        ItemRef::Other(id) => matches!(
            ir.others[id].kind,
            OtherKind::State {
                is_let: false,
                constant: true,
                ..
            }
        ),
    }
}

/// The names of a body that hold a reference: its read-only parameters and the views of the pass.
fn borrowed(body: &Block, locals: &IdVec<LocalId, Local>, params: &[Param]) -> FxHashSet<LocalId> {
    let mut found: FxHashSet<_> = (params.iter())
        .filter(|param| param.mode == ParamMode::Read)
        .map(|param| param.local)
        .collect();
    let mut blocks = vec![body];
    while let Some(block) = blocks.pop() {
        for stmt in &block.stmts {
            if let StmtKind::Let {
                local,
                init: Some(init),
            } = &stmt.kind
                && match locals[*local].repr {
                    LocalRepr::View => true,
                    LocalRepr::Copied => false,
                    _ => init.is_alias(),
                }
            {
                found.insert(*local);
            }
            if let StmtKind::Match { arms, .. } = &stmt.kind {
                arms.iter().for_each(|arm| viewed(&arm.pattern, &mut found));
            }
            blocks.extend(child_blocks(stmt));
            for value in statement_values(stmt) {
                blocks.extend(expr_blocks(value));
            }
        }
    }
    each_expr(body, &mut |value| {
        if let ExprKind::Match { arms, .. } = &value.kind {
            arms.iter().for_each(|arm| viewed(&arm.pattern, &mut found));
        }
    });
    found
}

/// The names of `pattern` that are views.
fn viewed(pattern: &Pattern, found: &mut FxHashSet<LocalId>) {
    match pattern {
        Pattern::Bind {
            local,
            mark: BindMark::View,
        } => {
            found.insert(*local);
        }
        Pattern::Variant {
            payload: Some(parts),
            ..
        }
        | Pattern::Tuple(parts)
        | Pattern::Or(parts) => parts.iter().for_each(|part| viewed(part, found)),
        Pattern::Record(fields) => fields.iter().for_each(|(_, part)| viewed(part, found)),
        _ => {}
    }
}

fn head(ir: &FileIr, item: ItemRef) -> &Func {
    match item {
        ItemRef::Own(id) => match &ir.items[id.index()].kind {
            ItemKind::Fn(func) | ItemKind::Derived(Derived { func, .. }) => func,
            _ => unreachable!("a call names a function item"),
        },
        ItemRef::Other(id) => match &ir.others[id].kind {
            OtherKind::Fn(func) | OtherKind::Derived(Derived { func, .. }) => func,
            OtherKind::State { .. } => unreachable!("a call names a function item"),
        },
    }
}
