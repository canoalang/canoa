//! `json.encode` on TypeScript (`toolchain/ir.md`, section 8.3.4). When the memory shape of a type is its wire shape,
//! the text is `JSON.stringify` of the value, and no writer of the type is needed.
use super::equality::{expr, read, returned};
use super::*;
use canoa_base::{Fixed, FxHashSet};

pub(crate) fn run(ir: &mut i::FileIr) {
    let encoders: Vec<_> = (0..ir.items.len())
        .map(|index| {
            let i::ItemKind::Fn(func) = &ir.items[index].kind else {
                return false;
            };
            let i::Name::Made(i::MadeName::Json {
                kind: i::JsonFn::Encode,
                ..
            }) = func.name
            else {
                return false;
            };
            let ty = func.locals[func.params[0].local].ty;
            func.type_params.is_empty() && wire_shape(ir, ty, &mut FxHashSet::default())
        })
        .collect();
    if !encoders.contains(&true) {
        return;
    }
    for (index, item) in ir.items.iter_mut().enumerate() {
        let body = match &mut item.kind {
            // A codec that a generic function takes stays a function.
            i::ItemKind::Fn(func) if encoders[index] => {
                let value = func.params[0].local;
                let value = read(value, func.locals[value].ty, item.origin);
                let text = i::ExprKind::call(stringify(vec![i::Arg::Value(value)]));
                let text = expr(text, func.result, item.origin);
                func.body = i::Block {
                    stmts: vec![returned(text, item.origin)],
                };
                continue;
            }
            i::ItemKind::Fn(func) | i::ItemKind::Derived(i::Derived { func, .. }) => &mut func.body,
            i::ItemKind::State(i::StateCell {
                init: i::StateInit::Lazy(body),
                ..
            }) => body,
            _ => continue,
        };
        generics::walk_block(body, &mut |value| {
            if let i::ExprKind::Call(call) = &mut value.kind
                && let i::Callee::Fn(i::ItemRef::Own(item)) = call.callee
                && encoders[item.index()]
            {
                **call = stringify(std::mem::take(&mut call.args));
            }
        });
    }
}

fn stringify(args: Vec<i::Arg>) -> i::Call {
    let callee = i::Callee::Intrinsic(i::Intrinsic::JsonStringify);
    call(callee, args, false, false)
}

/// Whether `JSON.stringify` writes the text of the type.
fn wire_shape(ir: &mut i::FileIr, ty: i::TypeId, seen: &mut FxHashSet<i::TypeId>) -> bool {
    if !seen.insert(ty) {
        return true;
    }
    let parts = match &ir.types[ty] {
        i::Type::Bool | i::Type::Int | i::Type::Float | i::Type::String => return true,
        i::Type::Fixed(fixed) => return !matches!(fixed, Fixed::I64 | Fixed::U64),
        i::Type::Optional(inner) | i::Type::Array(inner) => vec![*inner],
        i::Type::Tuple(parts) => parts.clone(),
        i::Type::Shape { args, .. } => args.clone(),
        i::Type::Named { decl, .. } => {
            let decl = *decl;
            // `Error`, `Headers` and `json.Value` have their own text.
            if ir.is_error(ty)
                || ir.is_headers(ty)
                || ir.decls[decl].name == i::Name::Made(i::MadeName::JsonValue)
            {
                return false;
            }
            ir.materialize_record_fields(ty);
            let declared = &ir.decls[decl];
            // The object of a `public` type has the native names of its fields (MOD5), and the text the Canoa names.
            let renamed = |field: &i::FieldDecl| {
                matches!(&field.name, i::Name::User(name)
                    if declared.vis == i::Vis::Public
                        && canoa_base::native_camel_name(name) != *name.as_ref())
            };
            match &declared.kind {
                i::DeclKind::Record {
                    fields: declared_fields,
                } => {
                    let Some(fields) = ir.record_fields(ty) else {
                        return false;
                    };
                    // A host may leave out the key of an optional field, and a field with another default than `null`
                    // is written also when it is `null`.
                    let optional = |field: &i::RecordField| {
                        matches!(ir.types[field.ty], i::Type::Optional(_))
                            && (declared.vis == i::Vis::Public
                                || field.default.is_some_and(|default| !json::is_null(default)))
                    };
                    if fields.iter().any(optional) || declared_fields.iter().any(renamed) {
                        return false;
                    }
                    fields.iter().map(|field| field.ty).collect()
                }
                i::DeclKind::Enum { variants, .. } => {
                    if variants
                        .iter()
                        .flat_map(|variant| &variant.fields)
                        .any(renamed)
                    {
                        return false;
                    }
                    let fields = variants.iter().enumerate().flat_map(|(variant, declared)| {
                        (0..declared.fields.len()).map(move |field| (variant, field))
                    });
                    fields
                        .map(|(variant, field)| {
                            ir.enum_variant_field(ty, variant, field)
                                .expect("the type of a payload field")
                        })
                        .collect()
                }
                _ => return false,
            }
        }
        _ => return false,
    };
    parts.into_iter().all(|part| wire_shape(ir, part, seen))
}
