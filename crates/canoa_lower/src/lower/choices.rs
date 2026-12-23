//! A name with another declaration in each `#if` branch (`language/interop.md`, section 7.3, rule 2): each body that
//! uses it gets the declaration of the build. Where only the native build knows which one that is, the item stands
//! one time for each, as the declarations of one name in several branches do.
use super::*;
use canoa_base::CfgExpr;

/// The declaration that each such name has in one build.
type Chosen = FxHashMap<h::DefId, h::DefId>;

/// The HIR and the types with the chosen declarations; `None` when no body uses such a name.
pub(super) fn choose(
    hir: &h::FileHir,
    types: &h::FileTypes,
    sigs: &h::Signatures,
    branches: &mut BranchMap,
) -> Option<(h::FileHir, h::FileTypes)> {
    if branches.choices.is_empty() {
        return None;
    }
    let (mut hir, mut types) = (hir.clone(), types.clone());
    for index in 0..hir.items.len() {
        let id = h::ItemId::new(index);
        let mut used: Vec<h::DefId> = bodies(&hir.items[id])
            .into_iter()
            .flat_map(|body| {
                let spans = &hir.index.bodies[body].exprs;
                (types.bodies[body].res.iter())
                    .filter(|(expr, _)| branches.at(&hir, spans[*expr]) != Branch::Second)
                    .filter_map(|(_, res)| match res {
                        Some(h::Res::Def(def)) if sigs.choices.contains_key(def) => Some(*def),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        used.sort_unstable();
        used.dedup();
        if used.is_empty() {
            continue;
        }
        let around = match branches.at(&hir, hir.index.items[id]) {
            Branch::Native(cond) => cond,
            _ => CfgExpr::True,
        };
        let mut builds: Vec<(CfgExpr, Chosen)> = vec![(CfgExpr::True, Chosen::default())];
        for def in used {
            let options = options(&sigs.choices[&def], &branches.choices[&def]);
            let mut next = Vec::new();
            for (cond, chosen) in &builds {
                for (choice, own) in &options {
                    let cond = cond.and(own);
                    if crate::native_value(&around.and(&cond)) != Some(false) {
                        let mut chosen = chosen.clone();
                        chosen.insert(def, *choice);
                        next.push((cond, chosen));
                    }
                }
            }
            builds = next;
        }
        // The later builds copy the item as it is written, so the first one changes it last.
        for (number, (cond, chosen)) in builds.iter().enumerate().rev() {
            let at = if number == 0 {
                id
            } else {
                copy(&mut hir, &mut types, branches, id)
            };
            for body in bodies(&hir.items[at]) {
                let res = &mut types.bodies[body].res;
                for index in 0..res.len() {
                    if let Some(h::Res::Def(def)) = &mut res[h::ExprId::new(index)]
                        && let Some(choice) = chosen.get(def)
                    {
                        *def = *choice;
                    }
                }
                for (def, _) in hir.bodies[body].adapters.values_mut() {
                    *def = chosen.get(def).copied().unwrap_or(*def);
                }
                if *cond != CfgExpr::True {
                    branches.bodies.insert(body, cond.clone());
                }
            }
            if *cond != CfgExpr::True {
                branches.items.insert(at, cond.clone());
            }
        }
    }
    Some((hir, types))
}

/// The declarations that a build can have, each with its condition. A use stands only where one exists, so the
/// builds without one take the first.
fn options(list: &[(h::DefId, CfgExpr)], branches: &[Branch]) -> Vec<(h::DefId, CfgExpr)> {
    let mut found = Vec::new();
    let mut rest = CfgExpr::True;
    for ((def, _), branch) in list.iter().zip(branches) {
        match branch {
            Branch::First => return vec![(*def, CfgExpr::True)],
            Branch::Second => {}
            Branch::Native(cond) => {
                found.push((*def, cond.clone()));
                rest = rest.and(&cond.negated());
            }
        }
    }
    if crate::native_value(&rest) != Some(false) {
        let first = found.first().map_or(list[0].0, |(def, _)| *def);
        found.push((first, rest));
    }
    found
}

fn bodies(item: &h::Item) -> Vec<h::BodyId> {
    match &item.kind {
        h::ItemKind::Fn { sig, body } => std::iter::once(*body)
            .chain(sig.params.iter().filter_map(|param| param.default))
            .collect(),
        h::ItemKind::Const { init, .. } | h::ItemKind::Let { init, .. } => vec![*init],
        h::ItemKind::Test { body, .. } => vec![*body],
        h::ItemKind::Record { fields, .. } => {
            fields.iter().filter_map(|field| field.default).collect()
        }
        _ => Vec::new(),
    }
}

/// A copy of the item and of its bodies, which stands where the item stands.
fn copy(
    hir: &mut h::FileHir,
    types: &mut h::FileTypes,
    branches: &mut BranchMap,
    id: h::ItemId,
) -> h::ItemId {
    let mut item = hir.items[id].clone();
    let mut body = |body: &mut h::BodyId| {
        let from = *body;
        *body = hir.bodies.push(hir.bodies[from].clone());
        hir.index.bodies.push(hir.index.bodies[from].clone());
        types.bodies.push(types.bodies[from].clone());
        let stmts: Vec<_> = (branches.stmts.iter())
            .filter(|((of, _), _)| *of == from)
            .map(|((_, stmt), branch)| ((*body, *stmt), branch.clone()))
            .collect();
        branches.stmts.extend(stmts);
    };
    match &mut item.kind {
        h::ItemKind::Fn { sig, body: root } => {
            body(root);
            let defaults = sig.params.iter_mut();
            defaults
                .filter_map(|param| param.default.as_mut())
                .for_each(body);
        }
        h::ItemKind::Const { init, .. } | h::ItemKind::Let { init, .. } => body(init),
        h::ItemKind::Test { body: root, .. } => body(root),
        h::ItemKind::Record { fields, .. } => {
            let defaults = fields.iter_mut();
            defaults
                .filter_map(|field| field.default.as_mut())
                .for_each(body);
        }
        _ => {}
    }
    let parent = item.parent;
    let new = hir.items.push(item);
    hir.index.items.push(hir.index.items[id]);
    types.items.push(types.items[id]);
    if let Some(parent) = parent
        && let h::ItemKind::Impl { members, .. } = &mut hir.items[parent].kind
    {
        members.push(new);
    }
    new
}
