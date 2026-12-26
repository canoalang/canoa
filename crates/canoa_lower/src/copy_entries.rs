//! The clean-up of step 12 removes copies: with an unused item, an unused local, or code that cannot run. Their
//! entries in `FileIr::copies` go with them (V8).
use canoa_base::{FxHashMap, Span, Target};
use canoa_ir::*;

use crate::store_back::origin_span;

/// The copies outside derived items, how many of each.
pub(crate) struct Copies(FxHashMap<(Span, TypeId), usize>);

pub(crate) fn note(ir: &FileIr) -> Copies {
    let mut found = FxHashMap::default();
    if ir.copies.is_empty() {
        return Copies(found);
    }
    let mut add = |origin, ty| *found.entry((origin_span(origin), ty)).or_insert(0) += 1;
    for item in &ir.items {
        let body = match &item.kind {
            ItemKind::Fn(func) => &func.body,
            ItemKind::State(StateCell {
                init: StateInit::Lazy(body),
                ..
            }) => body,
            _ => continue,
        };
        walk::each_expr(body, &mut |value| match &value.kind {
            ExprKind::Use {
                how: Use::Store(StoreMark::Copy(_)),
                ..
            } => add(value.origin, value.ty),
            ExprKind::Call(call) if stores(ir, call) => add(value.origin, value.ty),
            ExprKind::ToCanoa(operand) => add(operand.origin, value.ty),
            _ => {}
        });
    }
    Copies(found)
}

/// Whether the call copies a value, or may copy the parts of its receiver.
fn stores(ir: &FileIr, call: &Call) -> bool {
    let copies = |kind: &DerivedKind| *kind == DerivedKind::Copy;
    match call.callee {
        Callee::Hidden { ref kind, .. } => copies(kind),
        Callee::Fn(ItemRef::Own(id)) => {
            matches!(&ir.items[id.0 as usize].kind, ItemKind::Derived(item) if copies(&item.kind))
        }
        Callee::Fn(ItemRef::Other(id)) => {
            matches!(&ir.others[id].kind, OtherKind::Derived(item) if copies(&item.kind))
        }
        Callee::Intrinsic(key) => {
            info(key).consuming || matches!(key, Intrinsic::TaskWait | Intrinsic::TaskAll)
        }
        Callee::Local(_) => false,
    }
}

/// Drops the entry of each copy of `before` that the file does not have any more. Its source may be a part of the
/// copy, such as `x` of `x!`.
pub(crate) fn drop_lost(ir: &mut FileIr, before: Copies) {
    if ir.copies.is_empty() {
        return;
    }
    let Copies(after) = note(ir);
    let mut lost: Vec<_> = (before.0.into_iter())
        .filter_map(|(at, count)| {
            let left = after.get(&at).copied().unwrap_or(0);
            (left < count).then(|| (at, count - left))
        })
        .collect();
    // A copy that only Rust or only Swift makes has no mark, so its entry is not the one of a lost copy around it.
    let alone = [Target::Rust, Target::Swift].map(|target| TargetSet(1 << target.index()));
    // The copy inside another one takes its own entry first.
    lost.sort_by_key(|((span, ty), _)| (span.end - span.start, span.start, *ty));
    for ((span, ty), count) in lost {
        for _ in 0..count {
            let entry = (ir.copies.iter().enumerate())
                .filter(|(_, entry)| !alone.contains(&entry.targets))
                .map(|(index, entry)| (index, origin_span(entry.origin), entry.ty))
                .filter(|(_, at, of)| {
                    span.start <= at.start && at.end <= span.end && !after.contains_key(&(*at, *of))
                })
                .min_by_key(|(_, at, of)| ((*at, *of) != (span, ty), at.end - at.start));
            if let Some((index, ..)) = entry {
                ir.copies.remove(index);
            }
        }
    }
}
