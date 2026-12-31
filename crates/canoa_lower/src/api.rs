//! Body-independent native function signatures, shared by API recording and hover.
use canoa_base::{CfgExpr, CfgName, Configs, FileId, FxHashMap, IdVec, Span, Target};
use canoa_check::{DefId, DefKind, DefSig, Facts, FieldTy, ParamTy, Signatures, Ty, Vis, Written};
use canoa_ir as i;

pub(crate) fn lower(
    file: FileId,
    module: &str,
    signatures: &Signatures,
    facts: &Facts,
    decls: crate::ApiDecls,
    target: Target,
    configs: &Configs,
) -> i::FileIr {
    let ir = i::FileIr {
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
        proved_by_facts: Default::default(),
        counted_results: Default::default(),
        place_changes: Default::default(),
        unchanged: Default::default(),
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
    let mut api = Api {
        ir,
        signatures,
        decls: FxHashMap::default(),
        order: Vec::new(),
    };
    // A name with one value in every configuration of the target in the package is that value
    // (`language/interop.md`, section 10.2, rule 4).
    let value = |name: CfgName| {
        let mut values = (configs.list.iter())
            .filter(|config| config.target == target)
            .map(|config| config.holds(name));
        let first = values.next()?;
        values.all(|value| value == first).then_some(first)
    };
    for (def, signature) in definitions {
        // The item's `cfg` is the condition of its mark `[if]`; a declaration whose condition is false has no entry.
        let cfg = match signatures
            .own_conditions
            .get(def)
            .map(|cond| cond.resolve(&value))
        {
            Some(CfgExpr::False) => continue,
            None | Some(CfgExpr::True) => None,
            cond => cond,
        };
        let kind = match &signature.kind {
            DefKind::Record { .. }
            | DefKind::Enum { .. }
            | DefKind::Alias { .. }
            | DefKind::ExternType { .. } => i::ItemKind::Type(api.declaration(*def)),
            DefKind::Fn {
                type_params,
                receiver,
                params,
                result,
                is_async,
                native,
                ..
            } => {
                let isolation = if facts.free.contains(&canoa_check::FnKey::Def(*def)) {
                    i::Isolation::Nonisolated
                } else {
                    i::Isolation::MainActor
                };
                let mut func =
                    api.function(signature, *receiver, params, result, *is_async, isolation);
                func.type_params = crate::lower::generic_parameters(type_params);
                // An `extern fn` that is not `public` keeps its visibility and its native side, so the printer
                // gives the head of its generated or its host function (`language/interop.md`, section 10.2, rule 6).
                if signature.vis != Vis::Public {
                    func.vis = crate::lower::visibility(signature.vis);
                    func.native = native.as_deref().map(crate::lower::native_head);
                }
                i::ItemKind::Fn(func)
            }
            // The head of a constant has no value, so `null` stands for it.
            DefKind::Const(Some(ty)) if signature.owner.is_none() => {
                let ty = api.ty(ty);
                i::ItemKind::State(i::StateCell {
                    name: i::Name::User(signature.name.clone()),
                    vis: i::Vis::Public,
                    ty,
                    is_let: false,
                    init: i::StateInit::Constant(i::Expr {
                        kind: i::ExprKind::Lit(i::Lit::Null),
                        ty,
                        origin: i::Origin::Made(Span::default()),
                    }),
                    locals: IdVec::new(),
                    labels: IdVec::new(),
                    owner: None,
                })
            }
            _ => continue,
        };
        api.ir.items.push(i::Item {
            attrs: Vec::new(),
            cfg,
            origin: i::Origin::Made(Span::default()),
            kind,
        });
    }
    // Each type that a signature names, with the types of its fields.
    let mut next = 0;
    while let Some(&def) = api.order.get(next) {
        api.fill(def);
        next += 1;
    }
    let types: Vec<_> = api.ir.types.iter().map(|(ty, _)| ty).collect();
    for ty in types {
        api.ir.materialize_record_fields(ty);
    }
    api.ir
}

struct Api<'a> {
    ir: i::FileIr,
    signatures: &'a Signatures,
    decls: FxHashMap<DefId, i::DeclId>,
    order: Vec<DefId>,
}

impl Api<'_> {
    fn function(
        &mut self,
        signature: &DefSig,
        receiver: Option<Written>,
        params: &[ParamTy],
        result: &Ty,
        is_async: bool,
        isolation: i::Isolation,
    ) -> i::Func {
        let owner = signature.owner.and_then(|owner| {
            let DefKind::Impl {
                target: Some(Ty::Named(target, _)),
                type_params,
            } = &self.signatures.defs[&owner].kind
            else {
                return None;
            };
            let args = (0..type_params.len() as u32).map(Ty::Param).collect();
            Some(Ty::Named(*target, args))
        });
        let this = owner.map(|target| self.ty(&target));
        let receiver = receiver
            .zip(this)
            .map(|(written, ty)| ("self".into(), ty, written));
        let mut written: Vec<(Box<str>, i::TypeId, Written)> = receiver.into_iter().collect();
        let method = !written.is_empty();
        for param in params {
            written.push((param.name.clone(), self.ty(&param.ty), param.written));
        }
        let mut locals = IdVec::new();
        let params = written
            .into_iter()
            .map(|(name, ty, written)| i::Param {
                local: locals.push(i::Local {
                    name: i::Name::User(name),
                    ty,
                    kind: i::LocalKind::Param,
                    repr: i::LocalRepr::Plain,
                    changed: false,
                    unused: false,
                    counter: None,
                    origin: i::Origin::Made(Span::default()),
                }),
                mode: match written {
                    Written::Plain => i::ParamMode::Read,
                    Written::Mut => i::ParamMode::Mut,
                },
            })
            .collect();
        i::Func {
            type_params: Vec::new(),
            name: i::Name::User(signature.name.clone()),
            vis: i::Vis::Public,
            params,
            result: self.ty(result),
            is_async,
            isolation,
            kotlin_inline: false,
            recursive: false,
            entry: Default::default(),
            native: None,
            owner: this.map(|ty| match self.ir.types[ty] {
                i::Type::Named { decl, .. } => decl,
                _ => unreachable!("an `impl` names a type"),
            }),
            method,
            locals,
            labels: IdVec::new(),
            body: i::Block { stmts: Vec::new() },
        }
    }

    fn declaration(&mut self, def: DefId) -> i::DeclId {
        if let Some(id) = self.decls.get(&def) {
            return *id;
        }
        let signature = &self.signatures.defs[&def];
        let type_params: &[_] = match &signature.kind {
            DefKind::Record { type_params, .. }
            | DefKind::Enum { type_params, .. }
            | DefKind::Alias { type_params, .. } => type_params,
            _ => &[],
        };
        let (module, source) = self
            .signatures
            .modules
            .get(&def.file)
            .cloned()
            .unwrap_or_else(|| (self.ir.module.clone(), self.ir.source.file.clone()));
        let id = self.ir.decls.push(i::TypeDecl {
            local_name: None,
            cfg: None,
            type_params: crate::lower::generic_parameters(type_params),
            name: if self.signatures.prelude_result == Some(def) {
                i::Name::Made(i::MadeName::Result)
            } else if self.signatures.prelude_error == Some(def) {
                i::Name::Made(i::MadeName::Error)
            } else {
                i::Name::User(signature.name.clone())
            },
            module,
            source,
            vis: crate::lower::visibility(signature.vis),
            kind: i::DeclKind::Record { fields: Vec::new() },
            source_fields: Vec::new(),
            native: i::NativeDerives::default(),
        });
        self.decls.insert(def, id);
        self.order.push(def);
        id
    }

    fn fill(&mut self, def: DefId) {
        let kind = match &self.signatures.defs[&def].kind {
            // `Error` is a type of the runtime; its declaration has no parts.
            DefKind::Opaque { .. } => return,
            DefKind::Alias { ty, .. } => i::DeclKind::Alias(self.ty(ty)),
            DefKind::ExternType { entries } => i::DeclKind::Foreign {
                entries: entries
                    .iter()
                    .map(|(target, text)| i::ForeignEntry {
                        cfg: None,
                        target: *target,
                        text: i::RawText {
                            text: text.clone(),
                            origin: i::Origin::Made(Span::default()),
                        },
                    })
                    .collect(),
            },
            DefKind::Record { fields, .. } => i::DeclKind::Record {
                fields: self.fields(fields),
            },
            DefKind::Enum { raw, variants, .. } => {
                let kind = match raw {
                    Some(Ty::String) => Some(i::RawKind::String),
                    Some(_) => Some(i::RawKind::Int),
                    None => None,
                };
                let raw_type = match raw {
                    Some(Ty::String) => i::Type::String,
                    _ => i::Type::Int,
                };
                let variants = variants
                    .iter()
                    .map(|variant| i::VariantDecl {
                        name: i::Name::User(variant.name.clone()),
                        fields: self.fields(&variant.fields),
                        raw: variant
                            .raw
                            .clone()
                            .map(|value| crate::lower::constant_literal(value, &raw_type)),
                    })
                    .collect();
                i::DeclKind::Enum {
                    variants,
                    raw: kind,
                    swift_moved_case: false,
                }
            }
            kind => panic!("a checked native boundary has the declaration {kind:?}"),
        };
        self.ir.decls[self.decls[&def]].kind = kind;
    }

    fn fields(&mut self, fields: &[FieldTy]) -> Vec<i::FieldDecl> {
        fields
            .iter()
            .map(|field| i::FieldDecl {
                name: i::Name::User(field.name.clone()),
                ty: self.ty(&field.ty),
                optional: field.optional,
                default: None,
                indirect: field.indirect,
            })
            .collect()
    }

    fn ty(&mut self, ty: &Ty) -> i::TypeId {
        let ty = match ty {
            Ty::Param(index) => i::Type::Param(*index),
            Ty::Void => i::Type::Void,
            Ty::Bool => i::Type::Bool,
            Ty::Int => i::Type::Int,
            Ty::Float => i::Type::Float,
            Ty::Fixed(fixed) => i::Type::Fixed(*fixed),
            Ty::Char => i::Type::Char,
            Ty::Bytes => i::Type::Bytes,
            Ty::String => i::Type::String,
            Ty::Optional(inner) => i::Type::Optional(self.ty(inner)),
            Ty::Array(element) => i::Type::Array(self.ty(element)),
            Ty::Set(element) => i::Type::Set(self.ty(element)),
            Ty::Map(key, value) => i::Type::Map(self.ty(key), self.ty(value)),
            Ty::Tuple(parts) => i::Type::Tuple(parts.iter().map(|part| self.ty(part)).collect()),
            Ty::Named(def, args) => i::Type::Named {
                decl: self.declaration(*def),
                args: args.iter().map(|ty| self.ty(ty)).collect(),
            },
            Ty::Fn {
                params,
                result,
                is_async,
            } => i::Type::Fn {
                params: params.iter().map(|ty| self.ty(ty)).collect(),
                result: self.ty(result),
                is_async: *is_async,
            },
            _ => {
                panic!("a checked public function has an unsupported native boundary type: {ty:?}")
            }
        };
        crate::lower::intern(&mut self.ir, ty)
    }
}
