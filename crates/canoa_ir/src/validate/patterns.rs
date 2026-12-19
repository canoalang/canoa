//! Canonical pattern invariants (IR4.10), independent of an arm's control flow.
use super::*;

/// Validate a pattern against its subject type, returning its canonical bindings.
/// `consumed` is the match's ownership decision, not a property of an individual arm.
/// This checks the pattern itself. Its enclosing match must also validate local
/// scope, dominance and copy accounting. Broken invariants panic with their V-rule.
pub fn validate_pattern(
    ir: &FileIr,
    locals: &IdVec<LocalId, Local>,
    pattern: &Pattern,
    ty: TypeId,
    consumed: bool,
    origin: Origin,
) -> Vec<LocalId> {
    let mut bindings: Vec<_> = check(ir, locals, pattern, ty, consumed, origin)
        .into_iter()
        .collect();
    bindings.sort_by_key(|local| local.0);
    bindings
}

fn check(
    ir: &FileIr,
    locals: &IdVec<LocalId, Local>,
    pattern: &Pattern,
    ty: TypeId,
    consumed: bool,
    origin: Origin,
) -> FxHashSet<LocalId> {
    require((ty.0 as usize) < ir.types.len(), "V1", origin);
    let mut bindings = FxHashSet::default();
    let base = match ir.types[ty] {
        Type::Optional(inner) => inner,
        _ => ty,
    };
    require((base.0 as usize) < ir.types.len(), "V1", origin);
    let mut add = |pattern: &Pattern, ty| {
        for local in check(ir, locals, pattern, ty, consumed, origin) {
            require(
                bindings.insert(local),
                "V4 duplicate pattern binding",
                origin,
            );
        }
    };
    match pattern {
        Pattern::Wild => {}
        Pattern::Bind { local, mark } => {
            require((local.0 as usize) < locals.len(), "V1", origin);
            require(locals[*local].kind == LocalKind::PatternBind, "V4", origin);
            require(
                locals[*local].ty == ty && ir.types[ty] != Type::Void,
                "V3",
                origin,
            );
            match mark {
                BindMark::View => {}
                BindMark::Moved => require(consumed, "V8", origin),
                BindMark::Copied(CopyReason::Unproved) => {
                    require(!ir.options.ownership, "V8", origin)
                }
                BindMark::Copied(_) => {}
            }
            bindings.insert(*local);
        }
        Pattern::Null => require(base != ty, "V3", origin),
        Pattern::Lit(literal) => {
            let valid = match (literal, &ir.types[base]) {
                (Lit::Bool(_), Type::Bool)
                | (Lit::Str(_), Type::String)
                | (Lit::Char(_), Type::Char) => true,
                (Lit::Int(value), Type::Int) => {
                    (-9_007_199_254_740_991..=9_007_199_254_740_991).contains(value)
                }
                (Lit::Int(value), Type::Fixed(fixed)) if fixed.is_whole() => {
                    (fixed.range().0..=fixed.range().1).contains(value)
                }
                (Lit::Float(value), Type::Float | Type::Fixed(canoa_base::Fixed::F32)) => {
                    value.is_finite()
                }
                _ => false,
            };
            require(valid, "V3", origin);
        }
        Pattern::Variant { variant, payload } => {
            let variants = ir.enum_variants(base);
            require(variants.is_some(), "V3", origin);
            let fields = &variants
                .expect("validated enum")
                .get(*variant as usize)
                .unwrap_or_else(|| panic!("V1 at {origin:?}"))
                .fields;
            if let Some(parts) = payload {
                require(
                    !parts.is_empty() && parts.len() == fields.len(),
                    "V3",
                    origin,
                );
                for (index, part) in parts.iter().enumerate() {
                    add(
                        part,
                        ir.enum_variant_field(base, *variant as usize, index)
                            .expect("applied enum payload"),
                    );
                }
            }
        }
        Pattern::Tuple(parts) => {
            let Type::Tuple(types) = &ir.types[base] else {
                panic!("V3 at {origin:?}")
            };
            require(parts.len() == types.len(), "V3", origin);
            for (part, ty) in parts.iter().zip(types) {
                add(part, *ty);
            }
        }
        Pattern::Record(fields) => {
            require(ir.record_fields(base).is_some(), "V3", origin);
            let mut seen = FxHashSet::default();
            for (index, part) in fields {
                require(seen.insert(*index), "V3 duplicate pattern field", origin);
                let field = ir
                    .record_field(base, *index as usize)
                    .unwrap_or_else(|| panic!("V1 at {origin:?}"));
                add(part, field.ty);
            }
        }
        Pattern::Or(parts) => {
            require(parts.len() >= 2, "V3", origin);
            for (index, part) in parts.iter().enumerate() {
                let found = check(ir, locals, part, ty, consumed, origin);
                if index == 0 {
                    bindings = found;
                } else {
                    require(bindings == found, "V4 alternative bindings", origin);
                }
            }
        }
    }
    bindings
}
