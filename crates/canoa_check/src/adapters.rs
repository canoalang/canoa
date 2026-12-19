//! A named function used as a value (`language/types-and-checking.md`, section 10.6).
//!
//! A plain function of a module is its own value. A generic function, a static function, a function of the
//! prelude and one with a default or a rest parameter need an adapter (TYP13), and the adapter is the lambda that
//! a person would write: `Math.abs` is `(x) => Math.abs(x)`. The pass writes it into a copy of the HIR, so the
//! checker, the facts and the lowering have one form. The lambda takes the id of the name, and the new nodes
//! stand after the nodes of the body.

use canoa_base::{FileId, FxHashSet};

use crate::{
    Arg, Binding, Body, BodySpans, DefId, DefKind, Expr, FileHir, Local, LocalKind, Pat,
    Signatures, Stmt, Ty, Written,
};

/// The HIR of the file with its adapters, or `None` when the file has none.
pub(crate) fn adapted(file: FileId, hir: &FileHir, sigs: &Signatures) -> Option<FileHir> {
    let mut found = Vec::new();
    for (id, body) in hir.bodies.iter() {
        let heads = heads(body);
        for (expr, _) in body.exprs.iter() {
            if !heads.contains(&expr)
                && let Some(adapter) = adapter(file, hir, sigs, body, expr)
            {
                found.push((id, expr, adapter));
            }
        }
    }
    if found.is_empty() {
        return None;
    }
    let mut hir = hir.clone();
    for (body, expr, (def, last_is_rest, count, is_async)) in found {
        let mut head = expr;
        while let Expr::Member { receiver, .. } = hir.bodies[body].exprs[head] {
            head = receiver;
        }
        let names: Vec<_> = (0..count)
            .map(|index| {
                let name = hir.names.intern(&parameter(index, count));
                // The parameter hides no name of the function that the adapter calls.
                match hir.bodies[body].exprs[head] {
                    Expr::Name(function) if function == name => hir
                        .names
                        .intern(&format!("{}Value", parameter(index, count))),
                    _ => name,
                }
            })
            .collect();
        write(
            &mut hir.bodies[body],
            &mut hir.index.bodies[body],
            expr,
            (def, last_is_rest, is_async),
            &names,
        );
    }
    Some(hir)
}

fn parameter(index: usize, count: usize) -> String {
    if count == 1 {
        "x".into()
    } else {
        format!("x{index}")
    }
}

/// The nodes that name a function, a type or a place without making a value.
fn heads(body: &Body) -> FxHashSet<crate::ExprId> {
    let mut heads = FxHashSet::default();
    for (_, expr) in body.exprs.iter() {
        match expr {
            Expr::Call { callee, args, .. }
            | Expr::New {
                class: callee,
                args,
                ..
            } => {
                heads.insert(*callee);
                heads.extend(args.iter().filter_map(|arg| match arg {
                    Arg::Mut(place) => Some(*place),
                    _ => None,
                }));
            }
            Expr::Member { receiver, .. } | Expr::Index { receiver, .. } => {
                heads.insert(*receiver);
            }
            Expr::Is { value, .. } => {
                heads.insert(*value);
            }
            Expr::Binary(_, left, right) => {
                heads.extend([*left, *right]);
            }
            _ => {}
        }
    }
    for (_, stmt) in body.stmts.iter() {
        if let Stmt::Assign { place, .. } = stmt {
            heads.insert(*place);
        }
    }
    heads
}

type Adapter = (DefId, bool, usize, bool);

fn adapter(
    file: FileId,
    hir: &FileHir,
    sigs: &Signatures,
    body: &Body,
    expr: crate::ExprId,
) -> Option<Adapter> {
    let binding = |name| {
        if body.locals.iter().any(|(_, local)| local.name == name) {
            return None;
        }
        let bindings = sigs.scopes.get(&file)?.get(hir.names.name(name))?;
        match bindings.first()? {
            Binding::Def(def) => Some(*def),
            _ => None,
        }
    };
    let (def, member) = match body.exprs[expr] {
        Expr::Name(name) => (binding(name)?, false),
        Expr::Member {
            receiver,
            name,
            optional: false,
        } => {
            let Expr::Name(owner) = body.exprs[receiver] else {
                return None;
            };
            let owner_name = hir.names.name(owner);
            let target = binding(owner);
            if target.is_none() && body.locals.iter().any(|(_, local)| local.name == owner) {
                return None;
            }
            let name = hir.names.name(name);
            // `Color.from` of an enum with raw values has no declaration of its own (TYP10).
            if let Some(target) = target
                && name == "from"
                && matches!(sigs.defs[&target].kind, DefKind::Enum { raw: Some(_), .. })
            {
                return Some((target, false, 1, false));
            }
            let def = sigs
                .defs
                .iter()
                .filter(|(id, sig)| {
                    sig.name.as_ref() == name
                        && !sigs.twins.contains_key(id)
                        && sig
                            .owner
                            .and_then(|owner| sigs.defs.get(&owner))
                            .is_some_and(|block| match (&block.kind, target) {
                                (
                                    DefKind::Impl {
                                        target: Some(Ty::Named(named, _)),
                                        ..
                                    },
                                    Some(target),
                                ) => *named == target,
                                _ => id.file.is_declaration() && block.name.as_ref() == owner_name,
                            })
                })
                .map(|(id, _)| *id)
                .min_by_key(|id| id.decl)?;
            (def, true)
        }
        _ => return None,
    };
    let DefKind::Fn {
        type_params,
        receiver: None,
        params,
        intrinsic,
        is_async,
        ..
    } = &sigs.defs[&def].kind
    else {
        return None;
    };
    let plain = !member
        && type_params.is_empty()
        && intrinsic.is_none()
        && params
            .iter()
            .all(|param| !param.optional && !param.has_default && !param.rest);
    (!plain && params.iter().all(|param| param.written == Written::Plain)).then(|| {
        (
            def,
            params.last().is_some_and(|param| param.rest),
            params.len(),
            *is_async,
        )
    })
}

fn write(
    body: &mut Body,
    spans: &mut BodySpans,
    expr: crate::ExprId,
    (def, last_is_rest, is_async): (DefId, bool, bool),
    names: &[canoa_base::Symbol],
) {
    let span = spans.exprs[expr];
    let mut node = |body: &mut Body, value: Expr| {
        spans.exprs.push(span);
        body.exprs.push(value)
    };
    let function = body.exprs[expr].clone();
    let callee = node(body, function);
    let mut params = Vec::new();
    let mut args = Vec::new();
    for (index, &name) in names.iter().enumerate() {
        let local = body.locals.push(Local {
            name,
            kind: LocalKind::Param(Written::Plain),
        });
        spans.locals.push(span);
        spans.local_keywords.push(None);
        params.push(body.pats.push(Pat::Bind(local)));
        spans.pats.push(span);
        let value = node(body, Expr::Name(name));
        args.push(if last_is_rest && index + 1 == names.len() {
            Arg::Spread(value)
        } else {
            Arg::Value(value)
        });
    }
    let mut result = node(
        body,
        Expr::Call {
            callee,
            type_args: Vec::new(),
            args,
            optional: false,
        },
    );
    if is_async {
        result = node(body, Expr::Await(result));
    }
    body.exprs[expr] = Expr::Lambda {
        param_types: vec![None; params.len()],
        params,
        result: None,
        body: result,
        is_async,
    };
    body.adapters.insert(expr, (def, callee));
}
