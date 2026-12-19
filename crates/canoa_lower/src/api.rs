//! Body-independent native function signatures, shared by API recording and hover.
use canoa_base::{FileId, IdVec, Span};
use canoa_check::{DefKind, Facts, Signatures, Ty, Vis};
use canoa_ir as i;

pub(crate) fn lower(
    file: FileId,
    module: &str,
    signatures: &Signatures,
    facts: &Facts,
    decls: crate::ApiDecls,
) -> i::FileIr {
    let mut ir = i::FileIr {
        module: module.into(),
        source: i::SourceInfo {
            file: signatures
                .modules
                .get(&file)
                .map(|p| p.1.clone())
                .unwrap_or_else(|| format!("{module}.cn").into()),
            line_starts: vec![0],
        },
        options: crate::plain_options(),
        types: IdVec::new(),
        classes: IdVec::new(),
        decls: Default::default(),
        shapes: Default::default(),
        others: IdVec::new(),
        imports: Vec::new(),
        reexports: Vec::new(),
        spawns: false,
        tests: Vec::new(),
        items: Vec::new(),
        copies: Vec::new(),
        copy_fns: Vec::new(),
        warnings: Vec::new(),
        foreign_imports: Vec::new(),
        raw: Vec::new(),
        legal_for: None,
    };
    let mut definitions: Vec<_> = signatures
        .defs
        .iter()
        .filter(|(id, signature)| {
            id.file == file
                && match decls {
                    crate::ApiDecls::Public => signature.vis == Vis::Public,
                    crate::ApiDecls::One(decl) => id.decl == decl,
                }
        })
        .collect();
    definitions
        .sort_by(|(left, a), (right, b)| a.name.cmp(&b.name).then(left.decl.cmp(&right.decl)));
    for (def, signature) in definitions {
        let DefKind::Fn {
            type_params,
            params,
            result,
            is_async,
            ..
        } = &signature.kind
        else {
            continue;
        };
        assert!(
            type_params.is_empty(),
            "checked native function has no type parameters"
        );
        let mut locals = IdVec::new();
        let params = params
            .iter()
            .map(|param| {
                let ty = ty(&mut ir, &param.ty);
                let local = locals.push(i::Local {
                    name: i::Name::User(param.name.clone()),
                    ty,
                    kind: i::LocalKind::Param,
                    repr: i::LocalRepr::Plain,
                    changed: false,
                    unused: false,
                    counter: None,
                    origin: i::Origin::Made(Span::default()),
                });
                i::Param {
                    local,
                    mode: i::ParamMode::Read,
                }
            })
            .collect();
        let result = ty(&mut ir, result);
        ir.items.push(i::Item {
            attrs: Vec::new(),
            cfg: None,
            origin: i::Origin::Made(Span::default()),
            kind: i::ItemKind::Fn(i::Func {
                type_params: Vec::new(),
                name: i::Name::User(signature.name.clone()),
                vis: i::Vis::Public,
                params,
                result,
                is_async: *is_async,
                isolation: if facts.free.contains(&canoa_check::FnKey::Def(*def)) {
                    i::Isolation::Nonisolated
                } else {
                    i::Isolation::MainActor
                },
                kotlin_inline: false,
                recursive: false,
                native: None,
                owner: None,
                method: false,
                locals,
                labels: IdVec::new(),
                body: i::Block { stmts: Vec::new() },
            }),
        });
    }
    ir
}
fn ty(ir: &mut i::FileIr, ty: &Ty) -> i::TypeId {
    let ty = match ty {
        Ty::Void => i::Type::Void,
        Ty::Bool => i::Type::Bool,
        Ty::Int => i::Type::Int,
        Ty::Float => i::Type::Float,
        Ty::Fixed(fixed) => i::Type::Fixed(*fixed),
        Ty::Char => i::Type::Char,
        Ty::Bytes => i::Type::Bytes,
        Ty::TextWriter => i::Type::TextWriter,
        Ty::String => i::Type::String,
        _ => panic!("a checked public function has an unsupported native boundary type: {ty:?}"),
    };
    crate::lower::intern(ir, ty)
}
