mod chain;
mod choices;
mod comparison;
mod display;
mod equality;
mod error;
mod foreign;
mod generic_records;
pub(crate) mod generics;
mod http;
mod imports;
mod json;
mod lambda;
mod matching;
pub(crate) mod native_checks;
mod owned;
mod probe;
mod result;
mod sorting;
pub(crate) mod stringify;
mod testing;
mod wraps;

use canoa_base::{FileId, FxHashMap, IdVec, Idx, Span, Symbol};
use canoa_check as h;
use canoa_ir as i;

use crate::Branch;

#[allow(clippy::too_many_arguments)] // the inputs of step 5 (architecture, section 11.2)
pub(crate) fn lower(
    file: FileId,
    module: &str,
    hir: &h::FileHir,
    types: &h::FileTypes,
    sigs: &h::Signatures,
    facts: &h::FactsView,
    branches: &[Branch],
    options: &i::LowerOptions,
) -> i::FileIr {
    let mut branches = BranchMap::new(hir, types, sigs, branches);
    let chosen = choices::choose(hir, types, sigs, &mut branches);
    let (hir, types) = (chosen.as_ref()).map_or((hir, types), |(hir, types)| (hir, types));
    let kept = branches.items(hir, sigs);
    let source = sigs
        .modules
        .get(&file)
        .map(|p| p.1.clone())
        .unwrap_or_else(|| format!("{module}.cn").into());
    // Each fast form lands behind its gate (ROAD rule 4).
    let options = i::LowerOptions {
        append_forms: false,
        kotlin_inline: false,
        ..*options
    };
    let mut out = i::FileIr {
        module: module.into(),
        source: i::SourceInfo {
            file: source,
            line_starts: hir.lines.starts().to_vec(),
        },
        options,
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
        place_changes: Default::default(),
        foreign_imports: Vec::new(),
        raw: Vec::new(),
        warnings: Vec::new(),
        legal_for: None,
    };
    for block in &hir.raw {
        let cfg = match branches.at(hir, block.span) {
            Branch::First => None,
            Branch::Second => continue,
            Branch::Native(cond) => Some(cond),
        };
        out.raw.push(i::RawBlock {
            cfg,
            target: block.target,
            text: raw_text(block),
        });
    }
    for (import, site) in hir.summary.imports.iter().zip(&hir.index.imports) {
        let Some((target, spec)) = h::foreign_specifier(&import.spec) else {
            continue;
        };
        let cfg = match branches.at(hir, site.whole) {
            Branch::First => None,
            Branch::Second => continue,
            Branch::Native(cond) => Some(cond),
        };
        let name = |form, local: &str| i::ForeignName {
            form,
            local: local.into(),
            type_only: false,
        };
        out.foreign_imports.push(i::ForeignImport {
            cfg,
            target,
            spec: spec.into(),
            names: match &import.names {
                h::ImportNames::Names(names) => names
                    .iter()
                    .map(|(native, local)| name(i::ForeignForm::Named(native.clone()), local))
                    .collect(),
                h::ImportNames::Default(local) => vec![name(i::ForeignForm::Default, local)],
                h::ImportNames::All(local) => vec![name(i::ForeignForm::Star, local)],
                _ => Vec::new(),
            },
            origin: i::Origin::Source(site.whole),
        });
    }
    let reexports = sigs.reexports.get(&file).into_iter().flatten();
    for ((def, _), branch) in reexports.zip(&branches.reexports) {
        if branches.drops(*def) || *branch == Branch::Second {
            continue;
        }
        let kind = match &sigs.defs[def].kind {
            h::DefKind::Record { .. } | h::DefKind::Enum { .. } | h::DefKind::ExternType { .. } => {
                i::ReExportKind::Type
            }
            // Every use of an alias has its target; the module prints no alias.
            h::DefKind::Alias { .. } => continue,
            h::DefKind::Const(_) if facts.constants.contains(def) => i::ReExportKind::Value,
            h::DefKind::Const(_) => i::ReExportKind::State { is_let: false },
            h::DefKind::Let(_) => i::ReExportKind::State { is_let: true },
            _ => i::ReExportKind::Value,
        };
        let (module, source) = sigs.modules[&def.file].clone();
        out.reexports.push(i::ReExport {
            name: i::Name::User(sigs.defs[def].name.clone()),
            module,
            source,
            kind,
        });
    }
    for ty in [
        i::Type::Void,
        i::Type::Never,
        i::Type::Bool,
        i::Type::Int,
        i::Type::Float,
        i::Type::String,
    ] {
        intern(&mut out, ty);
    }
    let mut own = FxHashMap::default();
    let mut default_own = FxHashMap::default();
    let mut copy_own = FxHashMap::default();
    let mut eq_own = FxHashMap::default();
    let function_types = equality::types_without(sigs, false);
    let no_text = equality::types_without(sigs, true);
    let mut format_own = FxHashMap::default();
    let mut record_items = FxHashMap::default();
    let mut index = 0;
    let mut test_indices = FxHashMap::default();
    let mut next_test = 0;
    for (hir_id, kept) in &kept {
        let hir_id = *hir_id;
        let item = &hir.items[hir_id];
        if matches!(item.kind, h::ItemKind::Test { .. }) {
            test_indices.insert(hir_id, next_test);
            next_test += 1;
            if options.tests {
                index += 1;
            }
        }
        if matches!(item.kind, h::ItemKind::ExternType { .. }) {
            index += u32::from(!kept.again);
            continue;
        }
        let fields = match &item.kind {
            h::ItemKind::Record { fields, .. } => Some(fields.as_slice()),
            h::ItemKind::Enum { .. } => Some(&[][..]),
            _ => None,
        };
        if let Some(fields) = fields {
            let def = kept.def.expect("record declaration");
            if !kept.again {
                own.insert(def, i::ItemId(index));
                record_items.insert(def, hir_id);
                index += 1;
            }
            for (field_index, field) in fields.iter().enumerate() {
                if field.default.is_some() {
                    default_own
                        .entry((def, field_index as u32))
                        .or_insert(i::ItemId(index));
                    index += 1;
                }
            }
            if kept.again {
                continue;
            }
            if matches!(item.kind, h::ItemKind::Record { .. })
                || matches!(&item.kind, h::ItemKind::Enum { variants, .. } if variants.iter().any(|variant| !variant.fields.is_empty()))
            {
                copy_own.insert(def, i::ItemId(index));
                index += 1;
            }
            if function_types.contains(&def) {
                continue;
            }
            eq_own.insert(def, i::ItemId(index));
            index += 1;
            if no_text.contains(&def) {
                continue;
            }
            for kind in [i::DerivedKind::Show, i::DerivedKind::Inner] {
                format_own.insert((def, kind), i::ItemId(index));
                index += 1;
            }
        } else if let h::ItemKind::Fn { sig, .. } = &item.kind {
            if let Some(def) = kept.def {
                own.entry(def).or_insert(i::ItemId(index));
                index += 1;
                for (param_index, param) in sig.params.iter().enumerate() {
                    if param.default.is_some() {
                        default_own
                            .entry((def, param_index as u32))
                            .or_insert(i::ItemId(index));
                        index += 1;
                    }
                }
            } else {
                index += 1;
            }
        } else if matches!(
            item.kind,
            h::ItemKind::Const { .. } | h::ItemKind::Let { .. }
        ) {
            if let Some(def) = kept.def {
                own.entry(def).or_insert(i::ItemId(index));
            }
            index += 1;
        }
    }
    let (lambda_items, lambda_order) =
        lambda::slots(hir, types, &branches, options.tests, &mut index);
    let mut ctx = Module {
        file,
        branches,
        diverged: false,
        hir,
        types,
        sigs,
        facts,
        out,
        type_ids: Vec::new(),
        lambda_items,
        lambda_order,
        raw_from: Vec::new(),
        wraps: Vec::new(),
        raw_from_base: 0,
        fn_bodies: FxHashMap::default(),
        cells: FxHashMap::default(),
        lent_sources: FxHashMap::default(),
        format_fns: FxHashMap::default(),
        format_types: Vec::new(),
        format_own,
        format_other: FxHashMap::default(),
        own,
        default_own,
        copy_own,
        function_types,
        eq_own,
        eq_fns: FxHashMap::default(),
        eq_other: FxHashMap::default(),
        eq_structural: Vec::new(),
        eq_finite: Vec::new(),
        cmp_fns: FxHashMap::default(),
        cmp_other: FxHashMap::default(),
        cmp_types: Vec::new(),
        copy_other: FxHashMap::default(),
        json_fns: Vec::new(),
        default_other: FxHashMap::default(),
        record_items,
        decl_ids: FxHashMap::default(),
        decl_order: Vec::new(),
        finished: None,
        other: FxHashMap::default(),
    };
    for (id, kept) in &kept {
        if matches!(
            hir.items[*id].kind,
            h::ItemKind::Record { .. } | h::ItemKind::Enum { .. } | h::ItemKind::ExternType { .. }
        ) {
            ctx.declaration(kept.def.expect("record declaration"));
        }
    }
    for (_, ty) in types.types.iter() {
        let ty = match ty {
            h::TypeData::Param(index) => i::Type::Param(*index),
            h::TypeData::Void => i::Type::Void,
            h::TypeData::Never => i::Type::Never,
            h::TypeData::Bool => i::Type::Bool,
            h::TypeData::Int => i::Type::Int,
            h::TypeData::Float => i::Type::Float,
            h::TypeData::Fixed(fixed) => i::Type::Fixed(*fixed),
            h::TypeData::String => i::Type::String,
            h::TypeData::Char => i::Type::Char,
            h::TypeData::Bytes => i::Type::Bytes,
            h::TypeData::TextWriter => i::Type::TextWriter,
            h::TypeData::Range => i::Type::Range,
            h::TypeData::Foreign => i::Type::Foreign,
            h::TypeData::Optional(inner) => i::Type::Optional(ctx.type_ids[inner.index()]),
            h::TypeData::Array(element) => i::Type::Array(ctx.type_ids[element.index()]),
            h::TypeData::Map(key, value) => {
                i::Type::Map(ctx.type_ids[key.index()], ctx.type_ids[value.index()])
            }
            h::TypeData::Set(element) => i::Type::Set(ctx.type_ids[element.index()]),
            h::TypeData::Tuple(parts) => i::Type::Tuple(
                parts
                    .iter()
                    .map(|part| ctx.type_ids[part.index()])
                    .collect(),
            ),
            h::TypeData::Shape(fields) => {
                let fields = fields
                    .iter()
                    .map(|(name, ty)| (name.clone(), ctx.type_ids[ty.index()]))
                    .collect();
                ctx.shape(fields)
            }
            // Only a dropped branch can use a type that this build does not have.
            h::TypeData::Named(def, _) if ctx.branches.drops(*def) => i::Type::Void,
            h::TypeData::Named(def, args) => {
                if args.is_empty() && !ctx.nominal_arguments(*def).is_empty() {
                    // A type namespace in a constructor callee is not a closed application.
                    let template = ctx.nominal_type(*def);
                    ctx.out.types[template].clone()
                } else {
                    i::Type::Named {
                        decl: ctx.declaration(*def),
                        args: args.iter().map(|ty| ctx.type_ids[ty.index()]).collect(),
                    }
                }
            }
            h::TypeData::Fn {
                params,
                result,
                is_async,
            } => i::Type::Fn {
                is_async: *is_async,
                params: params.iter().map(|ty| ctx.type_ids[ty.index()]).collect(),
                result: ctx.type_ids[result.index()],
            },
            _ => i::Type::Void,
        };
        let id = intern(&mut ctx.out, ty);
        ctx.type_ids.push(id);
    }
    ctx.finish_declarations(0);
    let pairs = ctx.key_pairs();
    ctx.prepare_equality(index);
    ctx.prepare_comparison(index + ctx.eq_structural.len() as u32, pairs);
    ctx.raw_from_base = index + ctx.eq_structural.len() as u32 + ctx.cmp_types.len() as u32;
    for (id, kept) in &kept {
        let id = *id;
        let item = &hir.items[id];
        if let h::ItemKind::ExternType { entries } = &item.kind {
            let declaration = ctx.decl_ids[&kept.def.expect("type declaration")];
            if !kept.again {
                ctx.out.items.push(i::Item {
                    attrs: attributes(item),
                    cfg: None,
                    kind: i::ItemKind::Type(declaration),
                    origin: i::Origin::Source(hir.index.items[id]),
                });
            }
            if let i::DeclKind::Foreign { entries: lowered } = &mut ctx.out.decls[declaration].kind
            {
                lowered.extend(entries.iter().map(|entry| i::ForeignEntry {
                    cfg: kept.cfg.clone(),
                    target: entry.target,
                    text: raw_text(entry),
                }));
            }
            continue;
        }
        let fields = match &item.kind {
            h::ItemKind::Record { fields, .. } => Some(fields.as_slice()),
            h::ItemKind::Enum { .. } => Some(&[][..]),
            _ => None,
        };
        if let Some(fields) = fields {
            let def = kept.def.expect("record declaration");
            let declaration = ctx.decl_ids[&def];
            let cfg = ctx.branches.native(def);
            if !kept.again {
                ctx.out.items.push(i::Item {
                    attrs: attributes(item),
                    cfg: cfg.clone(),
                    kind: i::ItemKind::Type(declaration),
                    origin: i::Origin::Source(hir.index.items[id]),
                });
            }
            for (index, field) in fields.iter().enumerate() {
                if let Some(body) = field.default {
                    let i::DeclKind::Record { fields } = &ctx.out.decls[declaration].kind else {
                        unreachable!("only records have defaults")
                    };
                    let result = fields[index].ty;
                    let mut body_ctx = Function::new(&mut ctx, body);
                    let root = body_ctx.body.root;
                    let origin = i::Origin::Made(body_ctx.spans.exprs[root]);
                    let h::DefKind::Record { type_params, .. } = &sigs.defs[&def].kind else {
                        unreachable!("only records have defaults")
                    };
                    let type_params = generic_parameters(type_params);
                    let params = body_ctx.codec_params(&type_params);
                    let mut stmts = Vec::new();
                    let value = body_ctx.expr(root, &mut stmts, true);
                    stmts.push(stmt(i::StmtKind::Return(Some(value)), origin));
                    let func = i::Func {
                        type_params,
                        name: default_name(hir.names.name(item.name), hir.names.name(field.name)),
                        vis: if item.vis == h::Vis::Private {
                            i::Vis::Private
                        } else {
                            i::Vis::Export
                        },
                        params,
                        result,
                        is_async: false,
                        isolation: if facts.free.contains(&h::FnKey::Default(def, index as u32)) {
                            i::Isolation::Nonisolated
                        } else {
                            i::Isolation::MainActor
                        },
                        kotlin_inline: false,
                        recursive: false,
                        entry: Default::default(),
                        native: None,
                        owner: None,
                        method: false,
                        locals: body_ctx.locals,
                        labels: body_ctx.labels,
                        body: i::Block { stmts },
                    };
                    assert!(ctx.default_own[&(def, index as u32)].index() <= ctx.out.items.len());
                    ctx.out.items.push(i::Item {
                        attrs: Vec::new(),
                        cfg: kept.cfg.clone(),
                        kind: i::ItemKind::Fn(func),
                        origin,
                    });
                }
            }
            if kept.again {
                continue;
            }
            let origin = i::Origin::Made(hir.index.items[id]);
            if matches!(item.kind, h::ItemKind::Record { .. })
                || matches!(&item.kind, h::ItemKind::Enum { variants, .. } if variants.iter().any(|variant| !variant.fields.is_empty()))
            {
                let derived = ctx.copy_function(def, origin);
                assert_eq!(ctx.copy_own[&def].index(), ctx.out.items.len());
                ctx.out.items.push(i::Item {
                    attrs: Vec::new(),
                    cfg: cfg.clone(),
                    kind: i::ItemKind::Derived(derived),
                    origin,
                });
            }
            if ctx.function_types.contains(&def) {
                continue;
            }
            let ty = ctx.nominal_type(def);
            let derived = ctx.equality_function(ty);
            assert_eq!(ctx.eq_own[&def].index(), ctx.out.items.len());
            ctx.out.items.push(i::Item {
                attrs: Vec::new(),
                cfg: cfg.clone(),
                kind: i::ItemKind::Derived(derived),
                origin,
            });
            for kind in [i::DerivedKind::Show, i::DerivedKind::Inner] {
                let Some(&item) = ctx.format_own.get(&(def, kind)) else {
                    continue;
                };
                ctx.format_fns.insert((kind, ty), i::ItemRef::Own(item));
                let func = ctx.format_function(kind, ty, None);
                assert_eq!(item.index(), ctx.out.items.len());
                ctx.out.items.push(i::Item {
                    attrs: Vec::new(),
                    cfg: cfg.clone(),
                    kind: i::ItemKind::Derived(i::Derived {
                        kind,
                        of: ty,
                        func,
                        native: false,
                    }),
                    origin,
                });
            }
            continue;
        }
        let (body, result) = match &item.kind {
            h::ItemKind::Test { body, .. } if options.tests => (*body, i::TypeId(0)),
            h::ItemKind::Fn { body, .. } => (*body, ctx.type_ids[types.items[id].index()]),
            h::ItemKind::Const { init, .. } | h::ItemKind::Let { init, .. } => {
                (*init, ctx.type_ids[types.items[id].index()])
            }
            _ => continue,
        };
        let def = kept.def;
        if let h::ItemKind::Fn { .. } = item.kind
            && let Some(def) = def
        {
            ctx.fn_bodies.insert(def, body);
        }
        let mut body_ctx = Function::new(&mut ctx, body);
        body_ctx.result = Some(result);
        let kind = match &item.kind {
            h::ItemKind::Test { name, .. } => {
                let mut stmts = Vec::new();
                body_ctx.direct_test = true;
                body_ctx.root(&mut stmts);
                let body = i::Block { stmts };
                let func = i::Func {
                    type_params: Vec::new(),
                    name: i::Name::Made(i::MadeName::Test(test_indices[&id])),
                    vis: i::Vis::Export,
                    params: Vec::new(),
                    result,
                    is_async: body_ctx.waits,
                    isolation: i::Isolation::MainActor,
                    kotlin_inline: false,
                    recursive: false,
                    entry: Default::default(),
                    native: None,
                    owner: None,
                    method: false,
                    locals: body_ctx.locals,
                    labels: body_ctx.labels,
                    body,
                };
                ctx.out.tests.push(i::Test {
                    item: i::ItemId(ctx.out.items.len() as u32),
                    name: name.clone(),
                    line: hir
                        .lines
                        .starts()
                        .partition_point(|&at| at <= hir.index.items[id].start)
                        as u32,
                });
                i::ItemKind::Fn(func)
            }
            h::ItemKind::Fn { sig, .. } => {
                let native = sig.native.as_deref().map(native_texts);
                let def = def.expect("function definition");
                let h::DefKind::Fn { type_params, .. } = &sigs.defs[&def].kind else {
                    unreachable!()
                };
                let vis = visibility(sigs.defs[&def].vis);
                let type_params = generic_parameters(type_params);
                let mut stmts = Vec::new();
                let mut params = body_ctx.parameters(&mut stmts);
                params.extend(body_ctx.codec_params(&type_params));
                if native.is_none() {
                    body_ctx.root(&mut stmts);
                }
                let owner = body_ctx.ctx.owner_decl(def);
                i::ItemKind::Fn(i::Func {
                    type_params,
                    name: i::Name::User(hir.names.name(item.name).into()),
                    vis,
                    params,
                    result,
                    is_async: sig.is_async,
                    isolation: if facts.free.contains(&h::FnKey::Def(def)) {
                        i::Isolation::Nonisolated
                    } else {
                        i::Isolation::MainActor
                    },
                    kotlin_inline: false,
                    recursive: is_recursive(facts, def),
                    entry: Default::default(),
                    native,
                    owner,
                    method: sig.receiver.is_some() && owner.is_some(),
                    locals: body_ctx.locals,
                    labels: body_ctx.labels,
                    body: i::Block { stmts },
                })
            }
            h::ItemKind::Const { .. } | h::ItemKind::Let { .. } => {
                let mut prefix = Vec::new();
                let root = body_ctx.body.root;
                let constant = plain_binding(hir, facts, item, def);
                let expr = if let Some(value) = h::constant_value(hir, body_ctx.body, root) {
                    let ty = match body_ctx.ctx.out.types[result] {
                        i::Type::Optional(inner) if !matches!(value, h::Lit::Null) => inner,
                        _ => result,
                    };
                    let origin = i::Origin::Source(body_ctx.spans.exprs[root]);
                    let kind = i::ExprKind::Lit(match value {
                        h::Lit::Null => i::Lit::Null,
                        value => constant_literal(value, &body_ctx.ctx.out.types[ty]),
                    });
                    i::Expr { kind, ty, origin }
                } else {
                    body_ctx.expr(root, &mut prefix, true)
                };
                let init = if constant && prefix.is_empty() {
                    i::StateInit::Constant(expr)
                } else {
                    prefix.push(stmt(
                        i::StmtKind::Return(Some(expr)),
                        i::Origin::Source(hir.index.items[id]),
                    ));
                    i::StateInit::Lazy(i::Block { stmts: prefix })
                };
                let vis = visibility(def.map_or(item.vis, |d| body_ctx.ctx.sigs.defs[&d].vis));
                let owner = def.and_then(|d| body_ctx.ctx.owner_decl(d));
                let name = hir.names.name(item.name);
                let cell = name
                    .strip_prefix('[')
                    .and_then(|name| name.strip_suffix(']'));
                i::ItemKind::State(i::StateCell {
                    name: match cell {
                        Some(first) => i::Name::Made(i::MadeName::StatePattern {
                            first: first.into(),
                        }),
                        None => i::Name::User(name.into()),
                    },
                    vis,
                    ty: result,
                    is_let: matches!(item.kind, h::ItemKind::Let { .. }),
                    init,
                    locals: body_ctx.locals,
                    labels: body_ctx.labels,
                    owner,
                })
            }
            _ => unreachable!("only M1 items are lowered"),
        };
        let whole = hir.index.items[id];
        // An error in the code around the native text belongs to the name of the `extern fn` (FFI11).
        let native = matches!(&kind, i::ItemKind::Fn(func) if func.native.is_some());
        ctx.out.items.push(i::Item {
            attrs: attributes(item),
            cfg: kept.cfg.clone(),
            kind,
            origin: i::Origin::Source(if native {
                h::name_span(hir, whole)
            } else {
                whole
            }),
        });
        if let h::ItemKind::Fn { sig, .. } = &item.kind
            && let Some(def) = def
        {
            let h::DefKind::Fn {
                type_params,
                params: param_tys,
                ..
            } = &sigs.defs[&def].kind
            else {
                unreachable!()
            };
            let vis = if sigs.defs[&def].vis == h::Vis::Private {
                i::Vis::Private
            } else {
                i::Vis::Export
            };
            let fn_type_params = generic_parameters(type_params);
            let owner_name = sigs.defs[&def]
                .owner
                .map(|owner| sigs.defs[&owner].name.as_ref());
            for (param_index, param) in sig.params.iter().enumerate() {
                if let Some(default_body) = param.default {
                    let result = ctx.type_of(&param_tys[param_index].ty);
                    let mut d_ctx = Function::new(&mut ctx, default_body);
                    let root = d_ctx.body.root;
                    let origin = i::Origin::Made(d_ctx.spans.exprs[root]);
                    let params = d_ctx.codec_params(&fn_type_params);
                    let mut stmts = Vec::new();
                    let value = d_ctx.expr(root, &mut stmts, true);
                    stmts.push(stmt(i::StmtKind::Return(Some(value)), origin));
                    let func = i::Func {
                        type_params: fn_type_params.clone(),
                        name: param_default_name(
                            owner_name,
                            hir.names.name(item.name),
                            param_index as u32,
                        ),
                        vis,
                        params,
                        result,
                        is_async: false,
                        isolation: if facts
                            .free
                            .contains(&h::FnKey::Default(def, param_index as u32))
                        {
                            i::Isolation::Nonisolated
                        } else {
                            i::Isolation::MainActor
                        },
                        kotlin_inline: false,
                        recursive: false,
                        entry: Default::default(),
                        native: None,
                        owner: None,
                        method: false,
                        locals: d_ctx.locals,
                        labels: d_ctx.labels,
                        body: i::Block { stmts },
                    };
                    assert!(
                        ctx.default_own[&(def, param_index as u32)].index() <= ctx.out.items.len()
                    );
                    ctx.out.items.push(i::Item {
                        attrs: Vec::new(),
                        cfg: kept.cfg.clone(),
                        kind: i::ItemKind::Fn(func),
                        origin,
                    });
                }
            }
        }
        if sigs.entry == Some(file)
            && hir.names.name(item.name) == "main"
            && matches!(item.kind, h::ItemKind::Fn { .. })
        {
            // Added after source items below, so all preassigned own item references keep their number.
        }
    }
    ctx.finish_lambdas();
    ctx.finish_equality();
    ctx.finish_comparison();
    for (offset, (def, func, origin)) in std::mem::take(&mut ctx.raw_from).into_iter().enumerate() {
        assert_eq!(ctx.out.items.len(), ctx.raw_from_base as usize + offset);
        ctx.out.items.push(i::Item {
            attrs: Vec::new(),
            cfg: ctx.branches.native(def),
            kind: i::ItemKind::Fn(func),
            origin,
        });
    }
    if sigs.entry == Some(file)
        && let Some((id, kept)) = kept.iter().find(|(id, _)| {
            let item = &hir.items[*id];
            item.parent.is_none()
                && hir.names.name(item.name) == "main"
                && matches!(item.kind, h::ItemKind::Fn { .. })
        })
    {
        let main = ctx.own[&kept.def.expect("main has a declaration")];
        let i::ItemKind::Fn(func) = &ctx.out.items[main.index()].kind else {
            unreachable!("main is a function")
        };
        ctx.out.items.push(i::Item {
            attrs: Vec::new(),
            cfg: None,
            kind: i::ItemKind::Main(i::MainFn {
                main,
                takes_args: !func.params.is_empty(),
                returns_int: ctx.out.types[func.result] == i::Type::Int,
                is_async: func.is_async,
            }),
            origin: i::Origin::Made(hir.index.items[*id]),
        });
    }
    ctx.finish_wraps();
    ctx.finish_json();
    crate::cleanup::isolate_lambdas(&mut ctx.out);
    // The probe reads the liveness of the plain form, so both builds of TEST7 probe the same bindings.
    let probes = options.probe.then(|| ctx.mark_probes());
    ctx.finish_formats();
    ctx.finish_copy_functions();
    ctx.out.copy_fns.sort_by_key(|copy| copy.of);
    // Canoa code has the target of an alias, so only native code needs its name. Its type comes after the
    // helpers, which nothing needs for it.
    for (id, kept) in &kept {
        let Some(def) = kept.def else { continue };
        let h::DefKind::Alias { ty, type_params } = &sigs.defs[&def].kind else {
            continue;
        };
        if kept.again || sigs.defs[&def].vis != h::Vis::Public {
            continue;
        }
        let ty = ctx.type_of(ty);
        ctx.out.classes = ctx.out.type_classes();
        let declaration = ctx.out.decls.push(i::TypeDecl {
            local_name: None,
            cfg: None,
            type_params: generic_parameters(type_params),
            name: i::Name::User(sigs.defs[&def].name.clone()),
            module: ctx.out.module.clone(),
            source: ctx.out.source.file.clone(),
            vis: i::Vis::Public,
            kind: i::DeclKind::Alias(ty),
            source_fields: Vec::new(),
            native: i::NativeDerives::default(),
        });
        ctx.decl_order.push(def);
        ctx.out.items.push(i::Item {
            attrs: attributes(&hir.items[*id]),
            cfg: ctx.branches.native(def),
            kind: i::ItemKind::Type(declaration),
            origin: i::Origin::Source(hir.index.items[*id]),
        });
    }
    // A kept branch that leaves ends its block: a dropped one may be all that proves the rest
    // (ir, section 3.2, rule 5).
    if !ctx.branches.stmts.is_empty() || ctx.diverged {
        crate::locals::trim(&mut ctx.out);
    }
    ctx.out.warnings = h::lost_writes(hir, types, sigs, facts);
    if chosen.is_some() {
        // Each copy of a body has the warnings of the body.
        let mut seen = canoa_base::FxHashSet::default();
        (ctx.out.warnings).retain(|warning| seen.insert((warning.code, warning.span)));
    }
    let take_overs = ctx.own_parameters();
    let mut forwarded = FxHashMap::default();
    if options.ownership {
        let known = ctx.known_effects();
        forwarded = crate::ownership::run(&mut ctx.out, &known, &take_overs);
        let sites = crate::ownership::whole::arguments(&ctx.out);
        ctx.out.copies.extend(sites);
        let sites = crate::lent_parts::sites(&ctx.out, &ctx.lent_sources);
        ctx.out.copies.extend(sites);
    }
    crate::locals::note_unused(&mut ctx.out);
    // The text calls of the probe get their hidden arguments with the others.
    if let Some(probes) = &probes {
        ctx.expand_probes(probes, &forwarded);
    }
    ctx.resolve_hidden_copies();
    if options.interval_proof {
        crate::intervals::run(&mut ctx.out);
    }
    for item in &mut ctx.out.items {
        match &mut item.kind {
            i::ItemKind::Fn(func) | i::ItemKind::Derived(canoa_ir::Derived { func, .. }) => {
                crate::locals::renumber(&func.body, &mut func.locals);
                crate::locals::renumber_labels(&func.body, &mut func.labels);
            }
            i::ItemKind::State(state) => {
                if let i::StateInit::Lazy(body) = &state.init {
                    crate::locals::renumber(body, &mut state.locals);
                    crate::locals::renumber_labels(body, &mut state.labels);
                }
            }
            i::ItemKind::Main(_) | i::ItemKind::Type(_) => {}
        }
    }
    ctx.finish_import_bindings();
    crate::cleanup::order_others(&mut ctx.out);
    ctx.out
}
impl Module<'_> {
    /// What the functions of the source may change, by the facts.
    fn known_effects(&self) -> FxHashMap<i::ItemRef, crate::ownership::Effects> {
        let named = |def: &h::DefId| match self.own.get(def) {
            Some(id) => Some(i::ItemRef::Own(*id)),
            None => self.other.get(def).map(|id| i::ItemRef::Other(*id)),
        };
        (self.facts.fns.iter())
            .filter_map(|(key, facts)| {
                let item = match key {
                    h::FnKey::Def(def) => named(def)?,
                    h::FnKey::Default(def, index) => {
                        let key = (*def, *index);
                        match self.default_own.get(&key) {
                            Some(id) => i::ItemRef::Own(*id),
                            None => i::ItemRef::Other(*self.default_other.get(&key)?),
                        }
                    }
                    h::FnKey::Test(..) => return None,
                };
                let (wild, writes) = match &facts.writes {
                    h::StateSet::All => (true, Default::default()),
                    h::StateSet::Some(defs) => {
                        (facts.unknown, defs.iter().filter_map(named).collect())
                    }
                };
                let reads = match &facts.reads {
                    h::StateSet::All => Default::default(),
                    h::StateSet::Some(defs) => defs.iter().filter_map(named).collect(),
                };
                let effects = crate::ownership::Effects {
                    wild,
                    writes,
                    reads,
                    ..Default::default()
                };
                Some((item, effects))
            })
            .collect()
    }
}

fn is_recursive(facts: &h::FactsView, def: h::DefId) -> bool {
    facts
        .fns
        .binary_search_by_key(&h::FnKey::Def(def), |(key, _)| *key)
        .is_ok_and(|at| facts.fns[at].1.recursive)
}

pub(crate) fn generic_parameters(parameters: &[h::TypeParamTy]) -> Vec<i::TypeParam> {
    parameters
        .iter()
        .map(|parameter| {
            let hashable = parameter.bounds.0 & (1 << 1) != 0;
            let comparable = parameter.bounds.0 & (1 << 2) != 0;
            let equal = parameter.bounds.0 & 1 != 0 || hashable || comparable;
            let display = parameter.bounds.0 & (1 << 3) != 0;
            let mut kinds = vec![i::DerivedKind::Copy];
            for bound in &parameter.order {
                let named: &[_] = match bound {
                    0 | 1 => &[i::DerivedKind::Eq],
                    2 => &[i::DerivedKind::Eq, i::DerivedKind::Cmp],
                    3 => &[i::DerivedKind::Show, i::DerivedKind::Inner],
                    _ => &[],
                };
                for kind in named {
                    if !kinds.contains(kind) {
                        kinds.push(*kind);
                    }
                }
            }
            let needs = kinds
                .into_iter()
                .map(|kind| i::HiddenParam {
                    kind: i::HiddenKind::Derived(kind),
                    unused: false,
                })
                .collect();
            i::TypeParam {
                name: i::Name::User(parameter.name.clone()),
                constraints: i::CapSet {
                    equatable: equal,
                    hashable,
                    comparable,
                    display,
                    json: parameter.bounds.0 & (1 << 4) != 0,
                },
                needs,
            }
        })
        .collect()
}

pub(crate) fn visibility(vis: h::Vis) -> i::Vis {
    match vis {
        h::Vis::Private => i::Vis::Private,
        h::Vis::Export => i::Vis::Export,
        h::Vis::Public => i::Vis::Public,
    }
}
pub(crate) fn intern(ir: &mut i::FileIr, ty: i::Type) -> i::TypeId {
    if let Some((id, _)) = ir.types.iter().find(|(_, t)| **t == ty) {
        return id;
    }
    ir.classes.push(match ty {
        i::Type::String | i::Type::Bytes => i::TypeClass::SharedHeap,
        i::Type::Optional(inner) => ir.classes[inner],
        i::Type::Tuple(ref parts) => parts
            .iter()
            .map(|part| ir.classes[*part])
            .max()
            .unwrap_or(i::TypeClass::Plain),
        i::Type::Named { decl, .. } if matches!(ir.decls[decl].kind, i::DeclKind::Enum { ref variants, .. } if variants.iter().all(|variant| variant.fields.is_empty())) => i::TypeClass::Plain,
        i::Type::Param(_)
        | i::Type::TextWriter
        | i::Type::Array(_)
        | i::Type::Map(_, _)
        | i::Type::Set(_)
        | i::Type::Named { .. }
        | i::Type::Shape { .. } => i::TypeClass::Owned,
        i::Type::Fn { .. } | i::Type::Cell(_) => i::TypeClass::Handle,
        _ => i::TypeClass::Plain,
    });
    ir.types.push(ty)
}
fn raw_text(text: &h::RawText) -> i::RawText {
    i::RawText {
        text: text.text.clone(),
        origin: i::Origin::Raw(text.span),
    }
}
fn attributes(item: &h::Item) -> Vec<i::TargetAttr> {
    let attribute = |attr: &h::RawText| i::TargetAttr {
        target: attr.target,
        text: raw_text(attr),
    };
    item.attrs.iter().map(attribute).collect()
}

/// An `extern fn` of another module: its targets with an inline text.
pub(crate) fn native_head(targets: &[canoa_base::Target]) -> Box<i::Native> {
    let texts = canoa_base::Target::ALL.map(|target| {
        targets.contains(&target).then(|| i::RawText {
            text: "".into(),
            origin: i::Origin::Made(Span::default()),
        })
    });
    Box::new(i::Native {
        texts,
        wrapper: false,
        back: None,
    })
}
/// The inline text of each target of an `extern fn`.
fn native_texts(entries: &[h::RawText]) -> Box<i::Native> {
    let mut texts = [const { None }; 4];
    for entry in entries {
        texts[entry.target.index()] = Some(raw_text(entry));
    }
    Box::new(i::Native {
        texts,
        wrapper: false,
        back: None,
    })
}
fn stmt(kind: i::StmtKind, origin: i::Origin) -> i::Stmt {
    i::Stmt {
        kind,
        origin,
        split: false,
    }
}
fn mark(int: bool, zero: bool) -> i::OpMark {
    i::OpMark {
        proof: if int {
            i::Proof::Checked
        } else {
            i::Proof::NoCheck
        },
        zero_test: zero,
        non_negative: false,
        in_index: false,
    }
}
/// The branch list by what each entry resolves.
#[derive(Default)]
struct BranchMap {
    stmts: FxHashMap<(h::BodyId, h::StmtId), Branch>,
    /// One entry for each region of the source index.
    regions: Vec<Branch>,
    names: FxHashMap<h::DefId, Branch>,
    /// One entry for each re-export of the file.
    reexports: Vec<Branch>,
    /// One entry for each declaration behind a name that has another one in each `#if` branch.
    choices: FxHashMap<h::DefId, Vec<Branch>>,
    /// What the native build decides about an item or a body that uses such a name.
    items: FxHashMap<h::ItemId, i::NativeCond>,
    bodies: FxHashMap<h::BodyId, i::NativeCond>,
}

impl BranchMap {
    fn new(
        hir: &h::FileHir,
        types: &h::FileTypes,
        sigs: &h::Signatures,
        list: &[Branch],
    ) -> BranchMap {
        let mut list = list.iter().cloned();
        BranchMap {
            stmts: crate::conditional_statements(hir)
                .map(|(body, stmt, _)| (body, stmt))
                .zip(list.by_ref())
                .collect(),
            regions: list.by_ref().take(hir.index.regions.len()).collect(),
            names: h::conditional_names(hir, types, sigs)
                .into_iter()
                .zip(list.by_ref())
                .collect(),
            reexports: (list.by_ref())
                .take(sigs.reexports.get(&hir.file).map_or(0, Vec::len))
                .collect(),
            choices: h::used_choices(types, sigs)
                .into_iter()
                .map(|def| (def, list.by_ref().take(sigs.choices[&def].len()).collect()))
                .collect(),
            items: FxHashMap::default(),
            bodies: FxHashMap::default(),
        }
    }

    /// The choice for the `#if` branches around a place.
    fn at(&self, hir: &h::FileHir, span: Span) -> Branch {
        hir.index
            .regions
            .iter()
            .zip(&self.regions)
            .rev()
            .find(|((region, _), _)| region.start <= span.start && span.end <= region.end)
            .map_or(Branch::First, |(_, branch)| branch.clone())
    }

    /// The items of this IR that stand under one name: a type has its first one only.
    fn items(&self, hir: &h::FileHir, sigs: &h::Signatures) -> Vec<(h::ItemId, Kept)> {
        let mut types = canoa_base::FxHashSet::default();
        let mut kept = Vec::new();
        for (id, item) in hir.items.iter() {
            let cfg = match self.at(hir, hir.index.items[id]) {
                Branch::First => None,
                Branch::Second => continue,
                Branch::Native(cond) => Some(cond),
            };
            let cfg = joined(cfg, self.items.get(&id));
            let def = item.decl.map(|decl| {
                let def = h::DefId {
                    file: hir.file,
                    decl,
                };
                sigs.twins.get(&def).copied().unwrap_or(def)
            });
            let again = matches!(
                item.kind,
                h::ItemKind::Record { .. }
                    | h::ItemKind::Enum { .. }
                    | h::ItemKind::ExternType { .. }
            ) && def.is_some_and(|def| !types.insert(def));
            kept.push((id, Kept { def, cfg, again }));
        }
        kept
    }

    fn drops(&self, def: h::DefId) -> bool {
        self.names.get(&def) == Some(&Branch::Second)
    }

    /// What the native build decides about a declaration.
    fn native(&self, def: h::DefId) -> Option<i::NativeCond> {
        match self.names.get(&def) {
            Some(Branch::Native(cond)) => Some(cond.clone()),
            _ => None,
        }
    }

    fn of(&self, body: h::BodyId, stmt: h::StmtId) -> &Branch {
        &self.stmts[&(body, stmt)]
    }
}

/// Both conditions of the native build.
fn joined(cfg: Option<i::NativeCond>, choice: Option<&i::NativeCond>) -> Option<i::NativeCond> {
    match (cfg, choice) {
        (Some(cfg), Some(choice)) => Some(cfg.and(choice)),
        (cfg, choice) => cfg.or_else(|| choice.cloned()),
    }
}

/// An item that the branch list keeps.
struct Kept {
    /// The first declaration of the name: every use resolves to it.
    def: Option<h::DefId>,
    cfg: Option<i::NativeCond>,
    /// A later declaration of a type in another native branch. The two are equal, so one is printed for both;
    /// only its field defaults are its own.
    again: bool,
}

struct Module<'a> {
    file: FileId,
    branches: BranchMap,
    /// A temporary, a condition or a match subject never completes, so no code after it runs.
    diverged: bool,
    hir: &'a h::FileHir,
    types: &'a h::FileTypes,
    sigs: &'a h::Signatures,
    facts: &'a h::FactsView,
    out: i::FileIr,
    type_ids: Vec<i::TypeId>,
    lambda_items: FxHashMap<(h::BodyId, h::ExprId), i::ItemId>,
    lambda_order: Vec<(h::BodyId, h::ExprId)>,
    raw_from: Vec<(h::DefId, i::Func, i::Origin)>,
    /// The functions of the wraps of TYP6 (`wraps.rs`), in the order of their items.
    wraps: Vec<wraps::Wrap>,
    raw_from_base: u32,
    /// The body of each function of the file, for the take-over fix (`owned.rs`).
    fn_bodies: FxHashMap<h::DefId, h::BodyId>,
    /// The cells of each body with lambdas (`lambda::cells`): all its functions read the same ones.
    cells: FxHashMap<h::BodyId, canoa_base::FxHashSet<h::LocalId>>,
    lent_sources: crate::lent_parts::Sources,
    format_fns: FxHashMap<(i::DerivedKind, i::TypeId), i::ItemRef>,
    format_types: Vec<(i::DerivedKind, i::TypeId)>,
    format_own: FxHashMap<(h::DefId, i::DerivedKind), i::ItemId>,
    format_other: FxHashMap<(h::DefId, i::DerivedKind), i::OtherId>,
    own: FxHashMap<h::DefId, i::ItemId>,
    other: FxHashMap<h::DefId, i::OtherId>,
    default_own: FxHashMap<(h::DefId, u32), i::ItemId>,
    copy_own: FxHashMap<h::DefId, i::ItemId>,
    function_types: canoa_base::FxHashSet<h::DefId>,
    eq_own: FxHashMap<h::DefId, i::ItemId>,
    eq_fns: FxHashMap<i::TypeId, i::ItemRef>,
    eq_other: FxHashMap<h::DefId, i::OtherId>,
    eq_structural: Vec<i::TypeId>,
    eq_finite: Vec<bool>,
    cmp_fns: FxHashMap<i::TypeId, i::ItemRef>,
    cmp_other: FxHashMap<h::DefId, i::OtherId>,
    cmp_types: Vec<i::TypeId>,
    copy_other: FxHashMap<h::DefId, i::OtherId>,
    /// The made functions of `json.encode` and `json.decode`, in the order of their items.
    json_fns: Vec<(i::JsonFn, i::TypeId, json::Scope)>,
    default_other: FxHashMap<(h::DefId, u32), i::OtherId>,
    record_items: FxHashMap<h::DefId, h::ItemId>,
    decl_ids: FxHashMap<h::DefId, i::DeclId>,
    decl_order: Vec<h::DefId>,
    /// The declarations that have their fields and variants, after the first `finish_declarations`: one that a body or
    /// a codec names first gets them at once.
    finished: Option<usize>,
}
impl Module<'_> {
    fn copy_function(&mut self, def: h::DefId, origin: i::Origin) -> i::Derived {
        let ty = self.type_of(&h::Ty::Named(def, self.nominal_arguments(def)));
        let declaration = &self.out.decls[self.decl_ids[&def]];
        let func = copy_head(ty, &self.sigs.defs[&def].name, declaration.vis, origin);
        self.fill_copy_function(ty, func, origin)
    }

    fn fill_copy_function(
        &mut self,
        ty: i::TypeId,
        mut func: i::Func,
        origin: i::Origin,
    ) -> i::Derived {
        let finite = |ty: i::TypeId| {
            self.eq_finite
                .get(ty.index())
                .copied()
                .unwrap_or_else(|| self.out.finite_values()[ty.index()])
        };
        let terminal = if !finite(ty) {
            Some(stmt(i::StmtKind::Unreachable, origin))
        } else {
            match self.out.types[ty] {
                i::Type::Array(element) if !finite(element) => Some(equality::returned(
                    equality::expr(i::ExprKind::Array(Vec::new()), ty, origin),
                    origin,
                )),
                i::Type::Map(k, v) if !finite(k) || !finite(v) => Some(equality::returned(
                    equality::expr(
                        i::ExprKind::call(call(
                            i::Callee::Intrinsic(i::Intrinsic::MapConstruct),
                            Vec::new(),
                            false,
                            false,
                        )),
                        ty,
                        origin,
                    ),
                    origin,
                )),
                i::Type::Set(element) if !finite(element) => Some(equality::returned(
                    equality::expr(
                        i::ExprKind::call(call(
                            i::Callee::Intrinsic(i::Intrinsic::SetConstruct),
                            Vec::new(),
                            false,
                            false,
                        )),
                        ty,
                        origin,
                    ),
                    origin,
                )),
                i::Type::Optional(inner) if !finite(inner) => Some(equality::returned(
                    equality::expr(i::ExprKind::Lit(i::Lit::Null), ty, origin),
                    origin,
                )),
                _ => None,
            }
        };
        if let Some(terminal) = terminal {
            func.locals[i::LocalId(0)].unused = true;
            func.body.stmts.push(terminal);
            return i::Derived {
                kind: i::DerivedKind::Copy,
                of: ty,
                func,
                native: false,
            };
        }
        if let i::Type::Optional(inner) = self.out.types[ty] {
            let read = || i::Expr {
                kind: i::ExprKind::Use {
                    place: i::Place {
                        root: i::Root::Local(i::LocalId(0)),
                        steps: Vec::new(),
                    },
                    how: i::Use::Read,
                },
                ty,
                origin,
            };
            let null = i::Expr {
                kind: i::ExprKind::Lit(i::Lit::Null),
                ty,
                origin,
            };
            let boolean = self
                .out
                .types
                .iter()
                .find_map(|(id, ty)| (*ty == i::Type::Bool).then_some(id))
                .expect("bool type");
            func.body.stmts.push(stmt(
                i::StmtKind::If {
                    cond: i::Expr {
                        kind: i::ExprKind::Binary {
                            op: i::BinOp::Eq,
                            lhs: Box::new(read()),
                            rhs: Box::new(null.clone()),
                            mark: mark(false, false),
                            scratch: i::Scratch::default(),
                        },
                        ty: boolean,
                        origin,
                    },
                    then: i::Block {
                        stmts: vec![stmt(i::StmtKind::Return(Some(null)), origin)],
                    },
                    els: i::Block::default(),
                },
                origin,
            ));
            let local = func.locals.push(i::Local {
                name: i::Name::Temp {
                    prefix: i::TempPrefix::T,
                    n: 1,
                },
                ty: inner,
                kind: i::LocalKind::Temp,
                repr: i::LocalRepr::Plain,
                changed: false,
                unused: false,
                counter: None,
                origin,
            });
            func.body.stmts.push(stmt(
                i::StmtKind::Let {
                    local,
                    init: Some(i::Expr {
                        kind: i::ExprKind::Unwrap {
                            operand: Box::new(read()),
                            proved: true,
                        },
                        ty: inner,
                        origin,
                    }),
                },
                origin,
            ));
            func.body.stmts.push(stmt(
                i::StmtKind::Return(Some(i::Expr {
                    kind: i::ExprKind::Use {
                        place: i::Place {
                            root: i::Root::Local(local),
                            steps: Vec::new(),
                        },
                        how: i::Use::Store(i::StoreMark::copy(self.out.classes[inner])),
                    },
                    ty: inner,
                    origin,
                })),
                origin,
            ));
            return i::Derived {
                kind: i::DerivedKind::Copy,
                of: ty,
                func,
                native: false,
            };
        }
        if let i::Type::Map(key_ty, val_ty) = self.out.types[ty] {
            let pair_ty = self
                .out
                .types
                .iter()
                .find_map(|(id, t)| (*t == i::Type::Tuple(vec![key_ty, val_ty])).then_some(id));
            let entries_ty = pair_ty.and_then(|pair| {
                self.out
                    .types
                    .iter()
                    .find_map(|(id, t)| (*t == i::Type::Array(pair)).then_some(id))
            });
            if !self.out.needs_value_copy(val_ty)
                && !self.out.needs_value_copy(key_ty)
                && let Some(entries_ty) = entries_ty
            {
                let entries = i::Expr {
                    kind: i::ExprKind::call(call(
                        i::Callee::Intrinsic(i::Intrinsic::MapEntries),
                        vec![i::Arg::Value(i::Expr {
                            kind: i::ExprKind::Use {
                                place: i::Place {
                                    root: i::Root::Local(i::LocalId(0)),
                                    steps: Vec::new(),
                                },
                                how: i::Use::Read,
                            },
                            ty,
                            origin,
                        })],
                        false,
                        false,
                    )),
                    ty: entries_ty,
                    origin,
                };
                func.body.stmts.push(stmt(
                    i::StmtKind::Return(Some(i::Expr {
                        kind: i::ExprKind::call(call(
                            i::Callee::Intrinsic(i::Intrinsic::MapConstructEntries),
                            vec![i::Arg::Value(entries)],
                            false,
                            false,
                        )),
                        ty,
                        origin,
                    })),
                    origin,
                ));
                return i::Derived {
                    kind: i::DerivedKind::Copy,
                    of: ty,
                    func,
                    native: false,
                };
            }
            let pair_ty = pair_ty
                .unwrap_or_else(|| intern(&mut self.out, i::Type::Tuple(vec![key_ty, val_ty])));
            let entries_ty =
                entries_ty.unwrap_or_else(|| intern(&mut self.out, i::Type::Array(pair_ty)));
            let builder = func.locals.push(i::Local {
                name: i::Name::Temp {
                    prefix: i::TempPrefix::T,
                    n: 1,
                },
                ty,
                kind: i::LocalKind::Let,
                repr: i::LocalRepr::Plain,
                changed: true,
                unused: false,
                counter: None,
                origin,
            });
            func.body.stmts.push(stmt(
                i::StmtKind::Let {
                    local: builder,
                    init: Some(i::Expr {
                        kind: i::ExprKind::call(call(
                            i::Callee::Intrinsic(i::Intrinsic::MapConstruct),
                            Vec::new(),
                            false,
                            false,
                        )),
                        ty,
                        origin,
                    }),
                },
                origin,
            ));
            let entry_local = func.locals.push(i::Local {
                name: i::Name::Temp {
                    prefix: i::TempPrefix::T,
                    n: 2,
                },
                ty: pair_ty,
                kind: i::LocalKind::LoopVar,
                repr: i::LocalRepr::Plain,
                changed: false,
                unused: false,
                counter: None,
                origin,
            });
            let entries = i::Expr {
                kind: i::ExprKind::call(call(
                    i::Callee::Intrinsic(i::Intrinsic::MapEntries),
                    vec![i::Arg::Value(i::Expr {
                        kind: i::ExprKind::Use {
                            place: i::Place {
                                root: i::Root::Local(i::LocalId(0)),
                                steps: Vec::new(),
                            },
                            how: i::Use::Read,
                        },
                        ty,
                        origin,
                    })],
                    false,
                    false,
                )),
                ty: entries_ty,
                origin,
            };
            let store_mark =
                |ty: i::TypeId| i::Use::Store(i::StoreMark::copy(self.out.classes[ty]));
            let key_val = i::Expr {
                kind: i::ExprKind::Use {
                    place: i::Place {
                        root: i::Root::Local(entry_local),
                        steps: vec![i::Step::Elem(0)],
                    },
                    how: store_mark(key_ty),
                },
                ty: key_ty,
                origin,
            };
            let val_val = i::Expr {
                kind: i::ExprKind::Use {
                    place: i::Place {
                        root: i::Root::Local(entry_local),
                        steps: vec![i::Step::Elem(1)],
                    },
                    how: store_mark(val_ty),
                },
                ty: val_ty,
                origin,
            };
            let void = self
                .out
                .types
                .iter()
                .find_map(|(id, t)| (*t == i::Type::Void).then_some(id))
                .expect("void type");
            func.body.stmts.push(stmt(
                i::StmtKind::ForEach {
                    label: None,
                    binding: i::LoopBinding::One(entry_local),
                    over: entries,
                    kind: i::LoopKind::Consume,
                    body: i::Block {
                        stmts: vec![stmt(
                            i::StmtKind::Expr(i::Expr {
                                kind: i::ExprKind::call(call(
                                    i::Callee::Intrinsic(i::Intrinsic::MapSet),
                                    vec![
                                        i::Arg::Mut(
                                            i::Place {
                                                root: i::Root::Local(builder),
                                                steps: Vec::new(),
                                            },
                                            i::MutPass::InPlace,
                                        ),
                                        i::Arg::Value(key_val),
                                        i::Arg::Value(val_val),
                                    ],
                                    false,
                                    false,
                                )),
                                ty: void,
                                origin,
                            }),
                            origin,
                        )],
                    },
                    scratch: i::Scratch::default(),
                },
                origin,
            ));
            func.body.stmts.push(stmt(
                i::StmtKind::Return(Some(i::Expr {
                    kind: i::ExprKind::Use {
                        place: i::Place {
                            root: i::Root::Local(builder),
                            steps: Vec::new(),
                        },
                        how: i::Use::Read,
                    },
                    ty,
                    origin,
                })),
                origin,
            ));
            return i::Derived {
                kind: i::DerivedKind::Copy,
                of: ty,
                func,
                native: false,
            };
        }
        if self.out.types[ty] == i::Type::TextWriter {
            let value = equality::expr(
                i::ExprKind::Use {
                    place: i::Place {
                        root: i::Root::Local(i::LocalId(0)),
                        steps: Vec::new(),
                    },
                    how: i::Use::Read,
                },
                ty,
                origin,
            );
            let copied = equality::expr(
                i::ExprKind::call(call(
                    i::Callee::Intrinsic(i::Intrinsic::TextwriterConstruct),
                    vec![i::Arg::Value(value)],
                    false,
                    false,
                )),
                ty,
                origin,
            );
            func.body
                .stmts
                .push(stmt(i::StmtKind::Return(Some(copied)), origin));
            return i::Derived {
                kind: i::DerivedKind::Copy,
                of: ty,
                func,
                native: false,
            };
        }
        if let i::Type::Set(elem_ty) = self.out.types[ty] {
            let values_ty = intern(&mut self.out, i::Type::Array(elem_ty));
            let values = i::Expr {
                kind: i::ExprKind::call(call(
                    i::Callee::Intrinsic(i::Intrinsic::SetValues),
                    vec![i::Arg::Value(i::Expr {
                        kind: i::ExprKind::Use {
                            place: i::Place {
                                root: i::Root::Local(i::LocalId(0)),
                                steps: Vec::new(),
                            },
                            how: i::Use::Read,
                        },
                        ty,
                        origin,
                    })],
                    false,
                    false,
                )),
                ty: values_ty,
                origin,
            };
            func.body.stmts.push(stmt(
                i::StmtKind::Return(Some(i::Expr {
                    kind: i::ExprKind::call(call(
                        i::Callee::Intrinsic(i::Intrinsic::SetConstructValues),
                        vec![i::Arg::Value(values)],
                        false,
                        false,
                    )),
                    ty,
                    origin,
                })),
                origin,
            ));
            return i::Derived {
                kind: i::DerivedKind::Copy,
                of: ty,
                func,
                native: false,
            };
        }
        if let i::Type::Array(element) = self.out.types[ty] {
            if !self.out.needs_value_copy(element) {
                func.body.stmts.push(stmt(
                    i::StmtKind::Return(Some(i::Expr {
                        kind: i::ExprKind::Array(vec![i::ArrayPart::Spread(i::Expr {
                            kind: i::ExprKind::Use {
                                place: i::Place {
                                    root: i::Root::Local(i::LocalId(0)),
                                    steps: Vec::new(),
                                },
                                how: i::Use::Read,
                            },
                            ty,
                            origin,
                        })]),
                        ty,
                        origin,
                    })),
                    origin,
                ));
                return i::Derived {
                    kind: i::DerivedKind::Copy,
                    of: ty,
                    func,
                    native: false,
                };
            }
            let primitive = |wanted| {
                self.out
                    .types
                    .iter()
                    .find_map(|(id, ty)| (*ty == wanted).then_some(id))
                    .expect("primitive type")
            };
            let int = primitive(i::Type::Int);
            let void = primitive(i::Type::Void);
            let builder = func.locals.push(i::Local {
                name: i::Name::Temp {
                    prefix: i::TempPrefix::T,
                    n: 1,
                },
                ty,
                kind: i::LocalKind::Let,
                repr: i::LocalRepr::Plain,
                changed: true,
                unused: false,
                counter: None,
                origin,
            });
            let counter = func.locals.push(i::Local {
                name: i::Name::Temp {
                    prefix: i::TempPrefix::I,
                    n: 2,
                },
                ty: int,
                kind: i::LocalKind::LoopVar,
                repr: i::LocalRepr::Plain,
                changed: false,
                unused: false,
                counter: Some(i::CounterMark::Counter64),
                origin,
            });
            let read = |local, ty, how| i::Expr {
                kind: i::ExprKind::Use {
                    place: i::Place {
                        root: i::Root::Local(local),
                        steps: Vec::new(),
                    },
                    how,
                },
                ty,
                origin,
            };
            func.body.stmts.push(stmt(
                i::StmtKind::Let {
                    local: builder,
                    init: Some(i::Expr {
                        kind: i::ExprKind::Array(Vec::new()),
                        ty,
                        origin,
                    }),
                },
                origin,
            ));
            let index = read(counter, int, i::Use::Read);
            let value = i::Expr {
                kind: i::ExprKind::Use {
                    place: i::Place {
                        root: i::Root::Local(i::LocalId(0)),
                        steps: vec![i::Step::Index {
                            index: Box::new(index),
                            check: i::IndexCheck {
                                elem_may_be_null: matches!(
                                    self.out.types[element],
                                    i::Type::Optional(_) | i::Type::Param(_)
                                ),
                            },
                        }],
                    },
                    how: i::Use::Store(i::StoreMark::copy(self.out.classes[element])),
                },
                ty: element,
                origin,
            };
            func.body.stmts.push(stmt(
                i::StmtKind::ForRange {
                    label: None,
                    counter,
                    range: i::RangeExpr {
                        from: Box::new(i::Expr {
                            kind: i::ExprKind::Lit(i::Lit::Int(0)),
                            ty: int,
                            origin,
                        }),
                        to: Box::new(i::Expr {
                            kind: i::ExprKind::call(call(
                                i::Callee::Intrinsic(i::Intrinsic::ArrayLength),
                                vec![i::Arg::Value(read(i::LocalId(0), ty, i::Use::Read))],
                                false,
                                false,
                            )),
                            ty: int,
                            origin,
                        }),
                        closed: false,
                    },
                    body: i::Block {
                        stmts: vec![stmt(
                            i::StmtKind::Expr(i::Expr {
                                kind: i::ExprKind::call(call(
                                    i::Callee::Intrinsic(i::Intrinsic::ArrayPush),
                                    vec![
                                        i::Arg::Mut(
                                            i::Place {
                                                root: i::Root::Local(builder),
                                                steps: Vec::new(),
                                            },
                                            i::MutPass::InPlace,
                                        ),
                                        i::Arg::Value(i::Expr {
                                            kind: i::ExprKind::Array(vec![i::ArrayPart::Elem(
                                                value,
                                            )]),
                                            ty,
                                            origin,
                                        }),
                                    ],
                                    false,
                                    false,
                                )),
                                ty: void,
                                origin,
                            }),
                            origin,
                        )],
                    },
                },
                origin,
            ));
            func.body.stmts.push(stmt(
                i::StmtKind::Return(Some(read(builder, ty, i::Use::Store(i::StoreMark::Move)))),
                origin,
            ));
            return i::Derived {
                kind: i::DerivedKind::Copy,
                of: ty,
                func,
                native: false,
            };
        }
        if let i::Type::Tuple(parts) = &self.out.types[ty] {
            let values = parts
                .iter()
                .enumerate()
                .map(|(index, part)| i::Expr {
                    kind: i::ExprKind::Use {
                        place: i::Place {
                            root: i::Root::Local(i::LocalId(0)),
                            steps: vec![i::Step::Elem(index as u32)],
                        },
                        how: i::Use::Store(i::StoreMark::copy(self.out.classes[*part])),
                    },
                    ty: *part,
                    origin,
                })
                .collect();
            func.body.stmts.push(stmt(
                i::StmtKind::Return(Some(i::Expr {
                    kind: i::ExprKind::Tuple(values),
                    ty,
                    origin,
                })),
                origin,
            ));
            return i::Derived {
                kind: i::DerivedKind::Copy,
                of: ty,
                func,
                native: false,
            };
        }
        if let Some(variants) = self.out.enum_variants(ty) {
            for (variant, declaration) in variants.iter().enumerate() {
                let payload = declaration
                    .fields
                    .iter()
                    .enumerate()
                    .map(|(field, declaration)| i::Expr {
                        kind: i::ExprKind::Use {
                            place: i::Place {
                                root: i::Root::Local(i::LocalId(0)),
                                steps: vec![i::Step::Payload {
                                    variant: variant as u32,
                                    field: field as u32,
                                }],
                            },
                            how: i::Use::Store(i::StoreMark::copy(
                                self.out.classes[declaration.ty],
                            )),
                        },
                        ty: declaration.ty,
                        origin,
                    })
                    .collect();
                let value = equality::expr(
                    i::ExprKind::Variant {
                        ty,
                        variant: variant as u32,
                        payload,
                    },
                    ty,
                    origin,
                );
                let test = equality::variant_test(
                    equality::read(i::LocalId(0), ty, origin),
                    variant as u32,
                    origin,
                );
                func.body
                    .stmts
                    .push(equality::conditional(test, value, origin));
            }
            func.body.stmts.push(stmt(i::StmtKind::Unreachable, origin));
            return i::Derived {
                kind: i::DerivedKind::Copy,
                of: ty,
                func,
                native: false,
            };
        }
        let fields = self
            .out
            .record_fields(ty)
            .expect("record copy")
            .iter()
            .enumerate()
            .map(|(index, field)| i::FieldInit {
                field: index as u32,
                from: i::FieldFrom::Written,
                value: i::Expr {
                    kind: i::ExprKind::Use {
                        place: i::Place {
                            root: i::Root::Local(i::LocalId(0)),
                            steps: vec![i::Step::Field(index as u32)],
                        },
                        how: i::Use::Store(i::StoreMark::copy(self.out.classes[field.ty])),
                    },
                    ty: field.ty,
                    origin,
                },
            })
            .collect();
        func.body.stmts.push(stmt(
            i::StmtKind::Return(Some(i::Expr {
                kind: i::ExprKind::Record { ty, fields },
                ty,
                origin,
            })),
            origin,
        ));
        i::Derived {
            kind: i::DerivedKind::Copy,
            of: ty,
            func,
            native: false,
        }
    }

    /// The native condition of a helper of a type: each declaration that the type names must exist.
    fn native_type(&self, ty: i::TypeId) -> Option<i::NativeCond> {
        let mut found: Vec<&i::NativeCond> = Vec::new();
        let mut pending = vec![ty];
        while let Some(ty) = pending.pop() {
            match &self.out.types[ty] {
                i::Type::Optional(inner) | i::Type::Array(inner) | i::Type::Set(inner) => {
                    pending.push(*inner)
                }
                i::Type::Map(key, value) => pending.extend([*key, *value]),
                i::Type::Tuple(parts) => pending.extend(parts),
                i::Type::Shape { args, .. } => pending.extend(args),
                i::Type::Named { decl, args } => {
                    pending.extend(args);
                    if let Some(cond) = &self.out.decls[*decl].cfg
                        && !found.contains(&cond)
                    {
                        found.push(cond);
                    }
                }
                i::Type::Fn { params, result, .. } => {
                    pending.extend(params);
                    pending.push(*result);
                }
                _ => {}
            }
        }
        found
            .into_iter()
            .cloned()
            .reduce(|a, b| i::NativeCond::And(Box::new(a), Box::new(b)))
    }

    fn finish_copy_functions(&mut self) {
        // Formatting may add applied field types. Solve once before generating their copiers.
        self.eq_finite = self.out.finite_values();
        let shapes: Vec<_> = self
            .out
            .types
            .iter()
            .filter_map(|(ty, kind)| {
                (matches!(
                    kind,
                    i::Type::TextWriter
                        | i::Type::Array(_)
                        | i::Type::Map(_, _)
                        | i::Type::Set(_)
                        | i::Type::Tuple(_)
                        | i::Type::Shape { .. }
                        | i::Type::Optional(_)
                ) && self.out.needs_value_copy(ty))
                .then_some(ty)
            })
            .collect();
        for (index, ty) in shapes.into_iter().enumerate() {
            let origin = i::Origin::Made(Span::default());
            let mut func = copy_head(ty, "", i::Vis::Private, origin);
            func.name = i::Name::Made(i::MadeName::Derived {
                kind: i::DerivedKind::Copy,
                of: i::DerivedOf::Numbered(index as u32 + 1),
            });
            let derived = self.fill_copy_function(ty, func, origin);
            let reference = i::ItemRef::Own(i::ItemId(self.out.items.len() as u32));
            self.out.items.push(i::Item {
                attrs: Vec::new(),
                cfg: self.native_type(ty),
                kind: i::ItemKind::Derived(derived),
                origin,
            });
            self.out.copy_fns.push(i::CopyFn {
                type_args: Vec::new(),
                hidden: Vec::new(),
                of: ty,
                callee: i::Callee::Fn(reference),
            });
        }
        let named: Vec<_> = self
            .out
            .types
            .iter()
            .filter_map(|(ty, kind)| match kind {
                i::Type::Named { decl, args }
                    if args.len() == self.out.decls[*decl].type_params.len()
                        && self.out.needs_value_copy(ty) =>
                {
                    Some((ty, *decl))
                }
                _ => None,
            })
            .collect();
        for (ty, declaration) in named {
            let def = self.decl_order[declaration.index()];
            let template = self.nominal_type(def);
            let reference = if self.runtime_data(def) {
                if let Some(id) = self.copy_own.get(&def) {
                    i::ItemRef::Own(*id)
                } else {
                    let origin = i::Origin::Made(Span::default());
                    let head = copy_head(
                        template,
                        &self.out.decls[declaration].name.derived(),
                        i::Vis::Private,
                        origin,
                    );
                    let derived = self.fill_copy_function(template, head, origin);
                    let id = i::ItemId(self.out.items.len() as u32);
                    self.out.items.push(i::Item {
                        attrs: Vec::new(),
                        cfg: None,
                        kind: i::ItemKind::Derived(derived),
                        origin,
                    });
                    self.copy_own.insert(def, id);
                    i::ItemRef::Own(id)
                }
            } else if def.file == self.file {
                i::ItemRef::Own(self.copy_own[&def])
            } else if let Some(id) = self.copy_other.get(&def) {
                i::ItemRef::Other(*id)
            } else {
                let declaration = &self.out.decls[declaration];
                let func = copy_head(
                    template,
                    &self.sigs.defs[&def].name,
                    i::Vis::Export,
                    i::Origin::Made(Span::default()),
                );
                let id = self.out.others.push(i::OtherItem {
                    local_name: None,
                    cfg: self.branches.native(def),
                    module: declaration.module.clone(),
                    source: declaration.source.clone(),
                    kind: i::OtherKind::Derived(i::Derived {
                        kind: i::DerivedKind::Copy,
                        of: template,
                        func,
                        native: false,
                    }),
                });
                self.copy_other.insert(def, id);
                i::ItemRef::Other(id)
            };
            self.out.copy_fns.push(i::CopyFn {
                type_args: Vec::new(),
                hidden: Vec::new(),
                of: ty,
                callee: i::Callee::Fn(reference),
            });
        }
    }

    fn shape(&mut self, fields: Vec<(Box<str>, i::TypeId)>) -> i::Type {
        let declaration = i::ShapeDecl {
            fields: fields
                .iter()
                .map(|(name, _)| i::Name::User(name.clone()))
                .collect(),
        };
        let found = self
            .out
            .shapes
            .iter()
            .find_map(|(id, value)| (*value == declaration).then_some(id));
        let shape = found.unwrap_or_else(|| self.out.shapes.push(declaration));
        i::Type::Shape {
            shape,
            args: fields.into_iter().map(|(_, ty)| ty).collect(),
        }
    }

    fn nominal_arguments(&self, def: h::DefId) -> Box<[h::Ty]> {
        let count = match &self.sigs.defs[&def].kind {
            h::DefKind::Record { type_params, .. }
            | h::DefKind::Enum { type_params, .. }
            | h::DefKind::Opaque { type_params, .. } => type_params.len(),
            _ => 0,
        };
        (0..count).map(|index| h::Ty::Param(index as u32)).collect()
    }
    fn nominal_type(&mut self, def: h::DefId) -> i::TypeId {
        let args = self.nominal_arguments(def);
        self.type_of(&h::Ty::Named(def, args))
    }
    fn declaration(&mut self, def: h::DefId) -> i::DeclId {
        if let Some(id) = self.decl_ids.get(&def) {
            return *id;
        }
        let signature = &self.sigs.defs[&def];
        let (module, source) = self
            .sigs
            .modules
            .get(&def.file)
            .cloned()
            .unwrap_or_else(|| (self.out.module.clone(), self.out.source.file.clone()));
        let id = self.out.decls.push(i::TypeDecl {
            local_name: None,
cfg: None,
            type_params: match &signature.kind {
                h::DefKind::Record { type_params, .. } | h::DefKind::Enum { type_params, .. } | h::DefKind::Opaque { type_params, .. } => generic_parameters(type_params),
                _ => Vec::new(),
            },
            name: self.declared_name(def),
            module,
            source,
            vis: visibility(signature.vis),
            kind: if matches!(signature.kind, h::DefKind::Opaque { .. }) { i::DeclKind::Opaque } else if matches!(signature.kind, h::DefKind::ExternType { .. }) { i::DeclKind::Foreign { entries: Vec::new() } } else if matches!(signature.kind, h::DefKind::Enum { .. }) {
                i::DeclKind::Enum {
                    variants: Vec::new(),
                    raw: None,
                    swift_moved_case: self.sigs.prelude_result != Some(def)
                        && visibility(signature.vis) != i::Vis::Public
                        && matches!(&signature.kind, h::DefKind::Enum { variants, .. }
                            if !variants.is_empty() && variants.iter().all(|variant| !variant.fields.is_empty())),
                }
            } else {
                i::DeclKind::Record { fields: Vec::new() }
            },
            source_fields: Vec::new(),
            native: i::NativeDerives::default(),
        });
        if def.file != self.file
            && let h::DefKind::ExternType { entries } = &signature.kind
        {
            self.swift_entry(id, def.file, entries);
        }
        self.decl_ids.insert(def, id);
        self.decl_order.push(def);
        if let Some(from) = self.finished.take() {
            self.finish_declarations(from);
        }
        id
    }

    /// Swift prints the native text of an `extern type` of another module wherever the type appears
    /// (`targets/swift.md`, section 5.9), so the file gets its entry and the Swift imports of its module.
    fn swift_entry(
        &mut self,
        id: i::DeclId,
        file: FileId,
        entries: &[(canoa_base::Target, Box<str>)],
    ) {
        let swift = entries
            .iter()
            .filter(|(target, _)| *target == canoa_base::Target::Swift);
        let entries: Vec<_> = swift
            .map(|(target, text)| i::ForeignEntry {
                cfg: None,
                target: *target,
                text: i::RawText {
                    text: text.clone(),
                    origin: i::Origin::Made(Span::default()),
                },
            })
            .collect();
        if entries.is_empty() {
            return;
        }
        if let i::DeclKind::Foreign { entries: lowered } = &mut self.out.decls[id].kind {
            *lowered = entries;
        }
        for module in self.sigs.swift_imports.get(&file).into_iter().flatten() {
            let imports = &mut self.out.foreign_imports;
            if !imports
                .iter()
                .any(|import| import.target == canoa_base::Target::Swift && import.spec == *module)
            {
                imports.push(i::ForeignImport {
                    cfg: None,
                    target: canoa_base::Target::Swift,
                    spec: module.clone(),
                    names: Vec::new(),
                    origin: i::Origin::Made(Span::default()),
                });
            }
        }
    }

    fn declared_name(&self, def: h::DefId) -> i::Name {
        let name = &self.sigs.defs[&def].name;
        i::Name::Made(if self.sigs.prelude_result == Some(def) {
            i::MadeName::Result
        } else if self.sigs.prelude_error == Some(def) {
            i::MadeName::Error
        } else if self.sigs.prelude_task == Some(def) {
            i::MadeName::Task
        } else if def.file == h::JSON_FILE {
            match &**name {
                "JsonError" => i::MadeName::JsonError,
                "Value" => i::MadeName::JsonValue,
                _ => i::MadeName::JsonReader,
            }
        } else if def.file == h::HTTP_FILE {
            let mut all = i::HttpType::ALL.into_iter();
            let ty = all.find(|ty| format!("{ty:?}") == **name);
            i::MadeName::Http(ty.expect("a type of `std:http`"))
        } else {
            return i::Name::User(name.clone());
        })
    }

    /// Whether the runtime declares this record or enum: each module then has its own derived functions.
    fn runtime_data(&self, def: h::DefId) -> bool {
        def.file.is_declaration()
            && matches!(
                self.sigs.defs[&def].kind,
                h::DefKind::Record { .. } | h::DefKind::Enum { .. }
            )
    }

    fn finish_declarations(&mut self, from: usize) {
        let mut index = from;
        while index < self.decl_order.len() {
            let def = self.decl_order[index];
            if matches!(
                self.sigs.defs[&def].kind,
                h::DefKind::Opaque { .. }
                    | h::DefKind::ExternType { .. }
                    | h::DefKind::Alias { .. }
            ) {
                index += 1;
                continue;
            }
            if let h::DefKind::Enum { raw, variants, .. } = &self.sigs.defs[&def].kind {
                let raw = raw.as_ref().map(|raw| match raw {
                    h::Ty::String => i::RawKind::String,
                    h::Ty::Int => i::RawKind::Int,
                    _ => unreachable!("checked raw type"),
                });
                let swift_moved_case = self.sigs.prelude_result != Some(def)
                    && self.out.decls[self.decl_ids[&def]].vis != i::Vis::Public
                    && !variants.is_empty()
                    && variants.iter().all(|variant| !variant.fields.is_empty());
                let variants = variants.clone();
                let variants = variants
                    .into_iter()
                    .map(|variant| i::VariantDecl {
                        name: i::Name::User(variant.name),
                        fields: variant
                            .fields
                            .into_iter()
                            .map(|field| i::FieldDecl {
                                ty: self.type_of(&field.ty),
                                name: i::Name::User(field.name),
                                optional: false,
                                default: None,
                                indirect: field.indirect,
                            })
                            .collect(),
                        raw: variant.raw.map(|value| {
                            constant_literal(
                                value,
                                &if raw == Some(i::RawKind::String) {
                                    i::Type::String
                                } else {
                                    i::Type::Int
                                },
                            )
                        }),
                    })
                    .collect();
                self.out.decls[self.decl_ids[&def]].kind = i::DeclKind::Enum {
                    variants,
                    raw,
                    swift_moved_case,
                };
                index += 1;
                continue;
            }
            let h::DefKind::Record { fields, .. } = &self.sigs.defs[&def].kind else {
                unreachable!("only implemented record declarations are lowered")
            };
            let fields = fields.clone();
            let mut lowered = Vec::new();
            for (field_index, field) in fields.iter().enumerate() {
                let ty = self.type_of(&field.ty);
                let default = if field.has_default {
                    let constant = if def.file == self.file {
                        let h::ItemKind::Record { fields, .. } =
                            &self.hir.items[self.record_items[&def]].kind
                        else {
                            unreachable!()
                        };
                        let body = fields[field_index].default.expect("explicit default body");
                        let origin = i::Origin::Made(
                            self.hir.index.bodies[body].exprs[self.hir.bodies[body].root],
                        );
                        h::constant_value(
                            self.hir,
                            &self.hir.bodies[body],
                            self.hir.bodies[body].root,
                        )
                        .map(|value| {
                            let ty = match self.out.types[ty] {
                                i::Type::Optional(inner) if !matches!(value, h::Lit::Null) => inner,
                                _ => ty,
                            };
                            i::Expr {
                                kind: i::ExprKind::Lit(constant_literal(
                                    value,
                                    &self.out.types[ty],
                                )),
                                ty,
                                origin,
                            }
                        })
                    } else {
                        None
                    };
                    Some(match constant {
                        Some(value) => i::FieldDefault::Constant(value),
                        None => {
                            i::FieldDefault::Hidden(self.field_default(def, field_index as u32))
                        }
                    })
                } else {
                    None
                };
                lowered.push(i::FieldDecl {
                    name: i::Name::User(field.name.clone()),
                    ty,
                    optional: field.optional,
                    default,
                    indirect: field.indirect,
                });
            }
            self.out.decls[i::DeclId(index as u32)].kind = i::DeclKind::Record { fields: lowered };
            index += 1;
        }
        for index in from..self.decl_order.len() {
            let def = self.decl_order[index];
            if !matches!(self.sigs.defs[&def].kind, h::DefKind::Alias { .. }) {
                let ty = self.nominal_type(def);
                self.out.materialize_record_fields(ty);
            }
        }
        self.finished = Some(self.decl_order.len());
    }

    /// The hidden arguments that a call of a generic function with these type arguments passes.
    fn hidden_arguments(
        &mut self,
        parameters: &[i::TypeParam],
        type_args: &[i::TypeId],
    ) -> Vec<i::HiddenArg> {
        let mut hidden = Vec::new();
        for (index, need) in i::hidden_params(parameters) {
            let of = type_args[index];
            let i::HiddenKind::Derived(kind) = need.kind;
            let item = match kind {
                i::DerivedKind::Eq => self.eq_fns.get(&of).copied(),
                i::DerivedKind::Show | i::DerivedKind::Inner => self.format_reference(kind, of),
                _ => None,
            };
            hidden.push(i::HiddenArg {
                type_args: Vec::new(),
                kind: need.kind,
                of,
                item,
                hidden: Vec::new(),
            });
        }
        hidden
    }

    fn field_default(&mut self, def: h::DefId, field: u32) -> i::ItemRef {
        if def.file == self.file {
            return i::ItemRef::Own(self.default_own[&(def, field)]);
        }
        if let Some(id) = self.default_other.get(&(def, field)) {
            return i::ItemRef::Other(*id);
        }
        let signature = &self.sigs.defs[&def];
        let h::DefKind::Record {
            type_params,
            fields,
        } = &signature.kind
        else {
            unreachable!()
        };
        let fn_type_params = generic_parameters(type_params);
        let name = default_name(&signature.name, &fields[field as usize].name);
        let result = fields[field as usize].ty.clone();
        let result = self.type_of(&result);
        let declaration = self.declaration(def);
        let declaration = &self.out.decls[declaration];
        let module = declaration.module.clone();
        let source = declaration.source.clone();
        let mut locals = IdVec::new();
        let params = self.codec_params(&fn_type_params, &mut locals, &mut 0);
        let id = self.out.others.push(i::OtherItem {
            local_name: None,
            cfg: self.branches.native(def),
            module: module.clone(),
            source: source.clone(),
            kind: i::OtherKind::Fn(i::Func {
                type_params: fn_type_params,
                name,
                vis: i::Vis::Export,
                params,
                result,
                is_async: false,
                isolation: if self.facts.free.contains(&h::FnKey::Default(def, field)) {
                    i::Isolation::Nonisolated
                } else {
                    i::Isolation::MainActor
                },
                kotlin_inline: false,
                recursive: false,
                entry: Default::default(),
                native: None,
                owner: None,
                method: false,
                locals,
                labels: IdVec::new(),
                body: i::Block::default(),
            }),
        });
        self.default_other.insert((def, field), id);
        self.add_import(module, source, i::ImportName::Item(id));
        i::ItemRef::Other(id)
    }

    fn param_default(&mut self, def: h::DefId, param: u32) -> i::ItemRef {
        if def.file == self.file {
            return i::ItemRef::Own(self.default_own[&(def, param)]);
        }
        if let Some(id) = self.default_other.get(&(def, param)) {
            return i::ItemRef::Other(*id);
        }
        let signature = &self.sigs.defs[&def];
        let h::DefKind::Fn {
            type_params,
            params,
            ..
        } = &signature.kind
        else {
            unreachable!()
        };
        let owner_name = signature
            .owner
            .map(|owner| self.sigs.defs[&owner].name.as_ref());
        let name = param_default_name(owner_name, &signature.name, param);
        let result = params[param as usize].ty.clone();
        let result = self.type_of(&result);
        let fn_type_params = generic_parameters(type_params);
        let (module, source) = self.sigs.modules[&def.file].clone();
        let mut locals = IdVec::new();
        let params = self.codec_params(&fn_type_params, &mut locals, &mut 0);
        let id = self.out.others.push(i::OtherItem {
            local_name: None,
            cfg: self.branches.native(def),
            module: module.clone(),
            source: source.clone(),
            kind: i::OtherKind::Fn(i::Func {
                type_params: fn_type_params,
                name,
                vis: i::Vis::Export,
                params,
                result,
                is_async: false,
                isolation: if self.facts.free.contains(&h::FnKey::Default(def, param)) {
                    i::Isolation::Nonisolated
                } else {
                    i::Isolation::MainActor
                },
                kotlin_inline: false,
                recursive: false,
                entry: Default::default(),
                native: None,
                owner: None,
                method: false,
                locals,
                labels: IdVec::new(),
                body: i::Block::default(),
            }),
        });
        self.default_other.insert((def, param), id);
        self.add_import(module, source, i::ImportName::Item(id));
        i::ItemRef::Other(id)
    }

    fn subst(&mut self, ty: i::TypeId, args: &[i::TypeId]) -> i::TypeId {
        if args.is_empty() {
            return ty;
        }
        let mapped = match self.out.types[ty].clone() {
            i::Type::Param(index) => return args[index as usize],
            i::Type::Optional(inner) => i::Type::Optional(self.subst(inner, args)),
            i::Type::Array(inner) => i::Type::Array(self.subst(inner, args)),
            i::Type::Map(key, value) => {
                i::Type::Map(self.subst(key, args), self.subst(value, args))
            }
            i::Type::Set(element) => i::Type::Set(self.subst(element, args)),
            i::Type::Tuple(parts) => {
                i::Type::Tuple(parts.into_iter().map(|t| self.subst(t, args)).collect())
            }
            i::Type::Named { decl, args: inner } => i::Type::Named {
                decl,
                args: inner.into_iter().map(|t| self.subst(t, args)).collect(),
            },
            i::Type::Shape { shape, args: inner } => i::Type::Shape {
                shape,
                args: inner.into_iter().map(|t| self.subst(t, args)).collect(),
            },
            i::Type::Fn {
                params,
                result,
                is_async,
            } => i::Type::Fn {
                params: params.into_iter().map(|t| self.subst(t, args)).collect(),
                result: self.subst(result, args),
                is_async,
            },
            _ => return ty,
        };
        intern(&mut self.out, mapped)
    }

    fn add_import(&mut self, module: Box<str>, source: Box<str>, name: i::ImportName) {
        if let Some(import) = self
            .out
            .imports
            .iter_mut()
            .find(|import| import.module == module)
        {
            import.names.push(name);
        } else {
            self.out.imports.push(i::Import {
                module,
                source,
                names: vec![name],
            });
        }
    }
    fn raw_from_function(&mut self, def: h::DefId, origin: i::Origin) -> i::ItemRef {
        if let Some(index) = self
            .raw_from
            .iter()
            .position(|(candidate, _, _)| *candidate == def)
        {
            return i::ItemRef::Own(i::ItemId(self.raw_from_base + index as u32));
        }
        let h::DefKind::Enum {
            raw: Some(raw),
            variants,
            ..
        } = &self.sigs.defs[&def].kind
        else {
            unreachable!()
        };
        let raw = raw.clone();
        let variants = variants.clone();
        let enum_ty = self.type_of(&h::Ty::Named(def, self.nominal_arguments(def)));
        let optional = self.type_of(&h::Ty::Optional(Box::new(h::Ty::Named(
            def,
            self.nominal_arguments(def),
        ))));
        let raw_ty = self.type_of(&raw);
        let origin = i::Origin::Made(origin_span(origin));
        let index = self.raw_from.len() as u32;
        let mut locals = IdVec::new();
        let local = locals.push(i::Local {
            name: i::Name::Made(i::MadeName::DerivedValue),
            ty: raw_ty,
            kind: i::LocalKind::Param,
            repr: i::LocalRepr::Plain,
            changed: false,
            unused: false,
            counter: None,
            origin,
        });
        let mut body = i::Block::default();
        for (index, variant) in variants.into_iter().enumerate() {
            let value = i::Expr {
                kind: i::ExprKind::Lit(constant_literal(
                    variant.raw.unwrap(),
                    &self.out.types[raw_ty],
                )),
                ty: raw_ty,
                origin,
            };
            let condition = equality::binary(
                i::BinOp::Eq,
                equality::read(local, raw_ty, origin),
                value,
                origin,
            );
            let value = i::Expr {
                kind: i::ExprKind::Variant {
                    ty: enum_ty,
                    variant: index as u32,
                    payload: Vec::new(),
                },
                ty: enum_ty,
                origin,
            };
            body.stmts
                .push(equality::conditional(condition, value, origin));
        }
        body.stmts.push(equality::returned(
            i::Expr {
                kind: i::ExprKind::Lit(i::Lit::Null),
                ty: optional,
                origin,
            },
            origin,
        ));
        let func = i::Func {
            type_params: Vec::new(),
            name: i::Name::Made(i::MadeName::EnumFrom(index + 1)),
            vis: i::Vis::Private,
            params: vec![i::Param {
                local,
                mode: i::ParamMode::Read,
            }],
            result: optional,
            is_async: false,
            isolation: i::Isolation::Nonisolated,
            kotlin_inline: false,
            recursive: false,
            entry: Default::default(),
            native: None,
            owner: None,
            method: false,
            locals,
            labels: IdVec::new(),
            body,
        };
        self.raw_from.push((def, func, origin));
        i::ItemRef::Own(i::ItemId(self.raw_from_base + index))
    }

    fn type_of(&mut self, ty: &h::Ty) -> i::TypeId {
        let ty = match ty {
            h::Ty::Param(index) => i::Type::Param(*index),
            h::Ty::Int => i::Type::Int,
            h::Ty::Float => i::Type::Float,
            h::Ty::Fixed(fixed) => i::Type::Fixed(*fixed),
            h::Ty::Bool => i::Type::Bool,
            h::Ty::String => i::Type::String,
            h::Ty::Char => i::Type::Char,
            h::Ty::Bytes => i::Type::Bytes,
            h::Ty::TextWriter => i::Type::TextWriter,
            h::Ty::Range => i::Type::Range,
            h::Ty::Foreign => i::Type::Foreign,
            h::Ty::Optional(inner) => i::Type::Optional(self.type_of(inner)),
            h::Ty::Array(element) => i::Type::Array(self.type_of(element)),
            h::Ty::Map(key, value) => i::Type::Map(self.type_of(key), self.type_of(value)),
            h::Ty::Set(element) => i::Type::Set(self.type_of(element)),
            h::Ty::Tuple(parts) => {
                i::Type::Tuple(parts.iter().map(|part| self.type_of(part)).collect())
            }
            h::Ty::Never => i::Type::Never,
            h::Ty::Fn {
                params,
                result,
                is_async,
            } => i::Type::Fn {
                is_async: *is_async,
                params: params.iter().map(|part| self.type_of(part)).collect(),
                result: self.type_of(result),
            },
            h::Ty::Shape(fields) => {
                let fields = fields
                    .iter()
                    .map(|(name, ty)| (name.clone(), self.type_of(ty)))
                    .collect();
                self.shape(fields)
            }
            h::Ty::Named(def, args) => i::Type::Named {
                decl: self.declaration(*def),
                args: args.iter().map(|ty| self.type_of(ty)).collect(),
            },
            _ => i::Type::Void,
        };
        intern(&mut self.out, ty)
    }
    fn owner_target(&mut self, def: h::DefId) -> Option<(h::DefId, i::DeclId)> {
        let owner_def = self.sigs.defs.get(&def)?.owner?;
        let h::DefKind::Impl {
            target: Some(h::Ty::Named(target_def, _)),
            ..
        } = &self.sigs.defs.get(&owner_def)?.kind
        else {
            return None;
        };
        let target_def = *target_def;
        if matches!(
            self.sigs.defs.get(&target_def)?.kind,
            h::DefKind::Record { .. } | h::DefKind::Enum { .. }
        ) {
            Some((target_def, self.declaration(target_def)))
        } else {
            None
        }
    }
    fn owner_decl(&mut self, def: h::DefId) -> Option<i::DeclId> {
        self.owner_target(def).map(|(_, decl)| decl)
    }
    fn item(&mut self, def: h::DefId) -> i::ItemRef {
        if def.file == self.file {
            return i::ItemRef::Own(self.own[&def]);
        }
        if let Some(id) = self.other.get(&def) {
            return i::ItemRef::Other(*id);
        }
        let owner_target = self.owner_target(def);
        let owner_decl = owner_target.map(|(_, decl)| decl);
        let sig = &self.sigs.defs[&def];
        let (module, source) = self
            .sigs
            .modules
            .get(&def.file)
            .cloned()
            .unwrap_or_else(|| ("module".into(), "module.cn".into()));
        let kind = match &sig.kind {
            h::DefKind::Fn {
                native,
                type_params,
                receiver,
                params,
                result,
                is_async,
                ..
            } => {
                let mut locals = IdVec::new();
                let method = receiver.is_some() && owner_target.is_some();
                let mut lowered_params = Vec::new();
                if let Some((target_def, _)) = owner_target
                    && method
                {
                    let count = match &self.sigs.defs[&target_def].kind {
                        h::DefKind::Record { type_params, .. }
                        | h::DefKind::Enum { type_params, .. } => type_params.len(),
                        _ => 0,
                    };
                    let self_ty = self.type_of(&h::Ty::Named(
                        target_def,
                        (0..count).map(|i| h::Ty::Param(i as u32)).collect(),
                    ));
                    let local = locals.push(i::Local {
                        name: i::Name::User("self".into()),
                        ty: self_ty,
                        kind: i::LocalKind::Param,
                        repr: i::LocalRepr::Plain,
                        changed: false,
                        unused: false,
                        counter: None,
                        origin: i::Origin::Made(Span::default()),
                    });
                    lowered_params.push(i::Param {
                        local,
                        mode: written_mode(receiver.expect("a method has a receiver")),
                    });
                }
                for (index, param) in params.iter().enumerate() {
                    let ty = self.type_of(&param.ty);
                    let local = locals.push(i::Local {
                        name: if param.name.is_empty() {
                            i::Name::Made(i::MadeName::PatternParam {
                                index: index as u32,
                            })
                        } else {
                            i::Name::User(param.name.clone())
                        },
                        ty,
                        kind: i::LocalKind::Param,
                        repr: i::LocalRepr::Plain,
                        changed: false,
                        unused: false,
                        counter: None,
                        origin: i::Origin::Made(Span::default()),
                    });
                    lowered_params.push(i::Param {
                        local,
                        mode: written_mode(param.written),
                    });
                }
                let result = self.type_of(result);
                let type_params = generic_parameters(type_params);
                lowered_params.extend(self.codec_params(&type_params, &mut locals, &mut 0));
                i::OtherKind::Fn(i::Func {
                    type_params,
                    name: i::Name::User(sig.name.clone()),
                    vis: visibility(sig.vis),
                    params: lowered_params,
                    result,
                    is_async: *is_async,
                    isolation: if self.facts.free.contains(&h::FnKey::Def(def)) {
                        i::Isolation::Nonisolated
                    } else {
                        i::Isolation::MainActor
                    },
                    kotlin_inline: false,
                    recursive: is_recursive(self.facts, def),
                    entry: Default::default(),
                    native: native.as_deref().map(native_head),
                    owner: owner_decl,
                    method,
                    locals,
                    labels: IdVec::new(),
                    body: i::Block::default(),
                })
            }
            h::DefKind::Const(ty) | h::DefKind::Let(ty) => {
                let ty = self.type_of(
                    ty.as_ref()
                        .expect("an exported binding has a signature type"),
                );
                i::OtherKind::State {
                    name: i::Name::User(sig.name.clone()),
                    vis: visibility(sig.vis),
                    ty,
                    is_let: matches!(sig.kind, h::DefKind::Let(_)),
                    constant: matches!(sig.kind, h::DefKind::Const(_))
                        && self.facts.constants.contains(&def),
                    literal: self.sigs.initializers_run_no_code.contains(&def),
                    owner: owner_decl,
                }
            }
            _ => unreachable!("a checked M1 reference names a function or a binding"),
        };
        let id = self.out.others.push(i::OtherItem {
            local_name: None,
            cfg: self.branches.native(def),
            module: module.clone(),
            source: source.clone(),
            kind,
        });
        self.other.insert(def, id);
        self.add_import(module, source, i::ImportName::Item(id));
        i::ItemRef::Other(id)
    }
}

/// Whether a top-level binding has no state and no guard, because its initializer is constant
/// (`language/execution.md`, section 4.1). An exported `let` keeps its cell: another module writes it through the
/// access functions.
fn plain_binding(
    hir: &h::FileHir,
    facts: &h::FactsView,
    item: &h::Item,
    def: Option<h::DefId>,
) -> bool {
    let h::ItemKind::Let { init, .. } = &item.kind else {
        return def.is_some_and(|def| facts.constants.contains(&def));
    };
    let body = &hir.bodies[*init];
    let literal = |id: h::ExprId| h::constant_value(hir, body, id).is_some();
    let pattern = hir.names.name(item.name).starts_with('[');
    item.vis == h::Vis::Private
        && !pattern
        && match &body.exprs[body.root] {
            h::Expr::Array(parts) => (parts.iter())
                .all(|part| matches!(part, h::ArrayPart::Item(element) if literal(*element))),
            _ => literal(body.root),
        }
}

fn default_name(ty: &str, field: &str) -> i::Name {
    i::Name::Made(i::MadeName::DefaultField {
        ty: ty.into(),
        field: field.into(),
    })
}

fn param_default_name(owner: Option<&str>, fn_name: &str, index: u32) -> i::Name {
    let name: Box<str> = if let Some(owner) = owner {
        format!(
            "{}_{}",
            owner.replace('_', "_0"),
            fn_name.replace('_', "_0")
        )
        .into()
    } else {
        fn_name.into()
    };
    i::Name::Made(i::MadeName::DefaultParam { name, index })
}

fn copy_head(ty: i::TypeId, name: &str, vis: i::Vis, origin: i::Origin) -> i::Func {
    let mut locals = IdVec::new();
    let local = locals.push(i::Local {
        name: i::Name::Made(i::MadeName::DerivedValue),
        ty,
        kind: i::LocalKind::Param,
        repr: i::LocalRepr::Plain,
        changed: false,
        unused: false,
        counter: None,
        origin,
    });
    i::Func {
        type_params: Vec::new(),
        name: i::Name::Made(i::MadeName::Derived {
            kind: i::DerivedKind::Copy,
            of: i::DerivedOf::Named(name.into()),
        }),
        vis: if vis == i::Vis::Private {
            vis
        } else {
            i::Vis::Export
        },
        params: vec![i::Param {
            local,
            mode: i::ParamMode::Read,
        }],
        result: ty,
        is_async: false,
        isolation: i::Isolation::Nonisolated,
        kotlin_inline: false,
        recursive: false,
        entry: Default::default(),
        native: None,
        owner: None,
        method: false,
        locals,
        labels: IdVec::new(),
        body: i::Block::default(),
    }
}

pub(crate) fn constant_literal(value: h::Lit, ty: &i::Type) -> i::Lit {
    match value {
        h::Lit::Null => i::Lit::Null,
        h::Lit::Bool(value) => i::Lit::Bool(value),
        h::Lit::Str(value) => i::Lit::Str(value),
        h::Lit::Char(value) => i::Lit::Char(value),
        h::Lit::Float(value) if *ty == i::Type::Fixed(canoa_base::Fixed::F32) => {
            let single: f32 = value.replace('_', "").parse().expect("checked f32");
            i::Lit::Float(single.into())
        }
        h::Lit::Int(value)
            if matches!(ty, i::Type::Float | i::Type::Fixed(canoa_base::Fixed::F32)) =>
        {
            i::Lit::Float(h::whole_literal_float(&value).expect("exact floating literal"))
        }
        h::Lit::Float(value) if !matches!(ty, i::Type::Int | i::Type::Fixed(_)) => {
            i::Lit::Float(value.replace('_', "").parse().expect("checked float"))
        }
        h::Lit::Int(value) | h::Lit::Float(value) => {
            i::Lit::Int(h::whole_value(&value).expect("a checked whole literal"))
        }
    }
}
struct Function<'a, 'b> {
    body_id: h::BodyId,
    result: Option<i::TypeId>,
    local_ids: Vec<Option<i::LocalId>>,
    /// The names of parameters that no other local takes (`unshadow`).
    taken_names: Vec<Symbol>,
    chain_inputs: FxHashMap<h::ExprId, i::Expr>,
    chain_places: FxHashMap<h::ExprId, i::Place>,
    entries: Vec<Entry>,
    /// Where the map entries of the optional chain around a change begin in `entries`.
    chain_entries: Option<usize>,
    /// The calls that a `spawn` starts.
    spawned: canoa_base::FxHashSet<h::ExprId>,
    /// The body holds an `await`.
    waits: bool,
    cells: canoa_base::FxHashSet<h::LocalId>,
    /// The lambda that each `const` names.
    bound_lambdas: FxHashMap<h::LocalId, h::ExprId>,
    ctx: &'b mut Module<'a>,
    body: &'a h::Body,
    spans: &'a h::BodySpans,
    typed: &'a h::BodyTypes,
    locals: IdVec<i::LocalId, i::Local>,
    labels: IdVec<i::LabelId, i::Name>,
    loop_labels: Vec<(Option<Symbol>, Option<i::LabelId>)>,
    /// The `&` loops over a copy of a shared variable or over a map entry, each with its place in `loop_labels`.
    copied_loops: Vec<(usize, LoopCopy)>,
    temps: u32,
    in_loop: bool,
    direct_test: bool,
    /// Values captured by each lambda, snapshotted at its declaration.
    lambda_captures: FxHashMap<h::ExprId, Vec<i::Expr>>,
    /// Each temporary of `lambda_captures` with the variable that it holds.
    snapshots: Vec<(h::LocalId, i::LocalId)>,
    /// The function is a lambda that TypeScript code calls.
    callback: bool,
    /// Where `return` goes in the body of an inlined lambda.
    inline: Option<lambda::InlineExit>,
    /// The type parameters in scope, with the codecs of those with `Json`.
    scope: json::Scope,
}
// Keep branch-local work attached to the condition that establishes its facts.
struct Condition {
    origin: i::Origin,
    kind: ConditionKind,
}
enum ConditionKind {
    Value(i::Expr, Vec<i::Stmt>),
    And(Box<Condition>, Box<Condition>),
    Or(Box<Condition>, Box<Condition>),
    Not(Box<Condition>),
}
impl Condition {
    fn work(&self) -> bool {
        match &self.kind {
            ConditionKind::Value(_, prefix) => !prefix.is_empty(),
            ConditionKind::And(a, b) | ConditionKind::Or(a, b) => a.work() || b.work(),
            ConditionKind::Not(value) => value.work(),
        }
    }
    fn structured(&self) -> bool {
        !matches!(self.kind, ConditionKind::Value(..)) && self.work()
    }
}
/// A place inside the value of a map, `m.get(k)!` (TYP5): a variable holds the value while it changes.
#[derive(Clone)]
struct Entry {
    map: i::Place,
    key: i::Expr,
    local: i::LocalId,
    loaded: bool,
}
/// What the end of an `&` loop, and each exit from it, stores back.
#[derive(Clone)]
enum LoopCopy {
    Entries(Vec<Entry>),
    Variable { place: i::Place, held: i::Expr },
}
/// The statements around a call that copy its `&` arguments in and out.
#[derive(Default)]
struct Access {
    before: Vec<i::Stmt>,
    after: Vec<i::Stmt>,
}
#[derive(Clone, Copy)]
struct ExprTarget {
    original: i::TypeId,
    ty: i::TypeId,
    origin: i::Origin,
    store: bool,
}

impl<'a, 'b> Function<'a, 'b> {
    fn new(ctx: &'b mut Module<'a>, body: h::BodyId) -> Self {
        Self::new_scoped(ctx, body, None)
    }
    fn new_scoped(ctx: &'b mut Module<'a>, body: h::BodyId, lambda: Option<h::ExprId>) -> Self {
        let hir = &ctx.hir.bodies[body];
        let typed = &ctx.types.bodies[body];
        let spans = &ctx.hir.index.bodies[body];
        let included = lambda::local_scope(hir, typed, spans, lambda);
        let mut cells = (ctx.cells.entry(body))
            .or_insert_with(|| lambda::cells(hir, typed, spans))
            .clone();
        cells.extend((lambda.into_iter()).flat_map(|it| lambda::lent_cells(hir, typed, spans, it)));
        let callback = lambda
            .is_some_and(|lambda| ctx.types.types[typed.exprs[lambda]] == h::TypeData::Foreign);
        let mut function = Self {
            body_id: body,
            result: None,
            local_ids: vec![None; hir.locals.len()],
            taken_names: Vec::new(),
            chain_inputs: FxHashMap::default(),
            chain_places: FxHashMap::default(),
            entries: Vec::new(),
            chain_entries: None,
            spawned: canoa_base::FxHashSet::default(),
            waits: false,
            cells,
            bound_lambdas: lambda::bound_lambdas(hir),
            ctx,
            body: hir,
            spans,
            typed,
            locals: IdVec::new(),
            labels: IdVec::new(),
            loop_labels: Vec::new(),
            copied_loops: Vec::new(),
            temps: 0,
            in_loop: false,
            direct_test: false,
            lambda_captures: FxHashMap::default(),
            snapshots: Vec::new(),
            callback,
            inline: None,
            scope: json::Scope::default(),
        };
        function.declare_locals(&included);
        function
    }
    /// Gives each source local in `included` a new local of this function.
    fn declare_locals(&mut self, included: &canoa_base::FxHashSet<h::LocalId>) {
        let (hir, typed, spans) = (self.body, self.typed, self.spans);
        let named: canoa_base::FxHashSet<_> = (typed.res.iter())
            .filter_map(|(_, res)| match res {
                Some(h::Res::Local(id)) => Some(*id),
                _ => None,
            })
            .collect();
        let changed: canoa_base::FxHashSet<_> = (hir.stmts.iter())
            .filter_map(|(_, stmt)| match stmt {
                h::Stmt::Assign { place, .. } | h::Stmt::Step { place, .. } => {
                    let mut root = *place;
                    loop {
                        match hir.exprs[root] {
                            h::Expr::Member { receiver, .. }
                                if matches!(
                                    typed.res[root],
                                    Some(
                                        h::Res::Field(..)
                                            | h::Res::ShapeField(_)
                                            | h::Res::Payload(..)
                                    )
                                ) =>
                            {
                                root = receiver
                            }
                            h::Expr::Index { receiver, .. } => root = receiver,
                            h::Expr::Force(value) => root = value,
                            _ => break,
                        }
                    }
                    match typed.res[root] {
                        Some(h::Res::Local(id)) => Some(id),
                        _ => None,
                    }
                }
                _ => None,
            })
            .collect();
        for (id, local) in hir.locals.iter() {
            if !included.contains(&id) {
                continue;
            }
            self.local_ids[id.index()] = Some(i::LocalId(self.locals.len() as u32));
            let cell = self.cells.contains(&id);
            let mut ty = self.ctx.type_ids[typed.locals[id].index()];
            if cell {
                ty = self.primitive(i::Type::Cell(ty));
            }
            let ctx = &*self.ctx;
            let unused = !named.contains(&id);
            let changed = changed.contains(&id);
            self.locals.push(i::Local {
                name: i::Name::User(ctx.hir.names.name(local.name).into()),
                ty,
                kind: match local.kind {
                    _ if cell => i::LocalKind::Const,
                    h::LocalKind::Param(_) => i::LocalKind::Const,
                    h::LocalKind::Const | h::LocalKind::Bind => i::LocalKind::Const,
                    h::LocalKind::Let => i::LocalKind::Let,
                    h::LocalKind::LoopVar { .. } => i::LocalKind::LoopVar,
                },
                repr: i::LocalRepr::Plain,
                changed,
                unused,
                counter: matches!(local.kind, h::LocalKind::LoopVar { .. })
                    .then_some(i::CounterMark::Counter64),
                origin: i::Origin::Source(spans.locals[id]),
            });
            if self.taken_names.contains(&local.name) {
                self.rename(i::LocalId(self.locals.len() as u32 - 1));
            }
        }
    }
    fn local(&self, local: h::LocalId) -> i::LocalId {
        self.local_ids[local.index()].expect("a runtime local in this function scope")
    }
    fn parameters(&mut self, out: &mut Vec<i::Stmt>) -> Vec<i::Param> {
        let mut params = Vec::new();
        if let Some(self_local) = self.body.self_local {
            let local = self.local(self_local);
            self.locals[local].kind = i::LocalKind::Param;
            self.locals[local].unused = false;
            params.push(i::Param {
                local,
                mode: self.parameter_mode(self_local),
            });
        }
        for (index, &pat) in self.body.params.iter().enumerate() {
            let mut mode = i::ParamMode::Read;
            let local = if let h::Pat::Bind(local) = self.body.pats[pat] {
                mode = self.parameter_mode(local);
                let local = self.local(local);
                self.locals[local].kind = i::LocalKind::Param;
                local
            } else {
                let origin = i::Origin::Source(self.spans.pats[pat]);
                let local = self.locals.push(i::Local {
                    name: i::Name::Made(i::MadeName::PatternParam {
                        index: index as u32,
                    }),
                    ty: self.ctx.type_ids[self.typed.pats[pat].index()],
                    kind: i::LocalKind::Param,
                    repr: i::LocalRepr::Plain,
                    changed: false,
                    unused: false,
                    counter: None,
                    origin,
                });
                let value = self.read(local, origin);
                self.bind_pattern(pat, value, out, origin);
                local
            };
            params.push(i::Param { local, mode });
        }
        params
    }
    fn parameter_mode(&self, local: h::LocalId) -> i::ParamMode {
        match self.body.locals[local].kind {
            h::LocalKind::Param(h::Written::Mut) => i::ParamMode::Mut,
            _ => i::ParamMode::Read,
        }
    }
    fn root(&mut self, out: &mut Vec<i::Stmt>) {
        match self.body.exprs[self.body.root].clone() {
            h::Expr::Block(stmts) => self.block(&stmts, out),
            _ => {
                let expr = self.expr(self.body.root, out, false);
                out.push(stmt(
                    i::StmtKind::Expr(expr),
                    i::Origin::Source(self.spans.exprs[self.body.root]),
                ));
            }
        }
    }
    fn block(&mut self, stmts: &[h::StmtId], out: &mut Vec<i::Stmt>) {
        for &id in stmts {
            self.statement(id, out);
        }
    }
    fn primitive(&mut self, ty: i::Type) -> i::TypeId {
        intern(&mut self.ctx.out, ty)
    }
    fn temp(&mut self, expr: i::Expr, out: &mut Vec<i::Stmt>) -> i::Expr {
        let ty = expr.ty;
        self.temp_as(expr, ty, out)
    }
    fn temp_as(&mut self, expr: i::Expr, ty: i::TypeId, out: &mut Vec<i::Stmt>) -> i::Expr {
        let init = self.store(expr);
        self.hold(init, ty, out)
    }
    /// A temporary for a value that is stored already.
    fn hold(&mut self, init: i::Expr, ty: i::TypeId, out: &mut Vec<i::Stmt>) -> i::Expr {
        self.hold_as(init, ty, i::TempPrefix::T, out)
    }
    fn hold_as(
        &mut self,
        init: i::Expr,
        ty: i::TypeId,
        prefix: i::TempPrefix,
        out: &mut Vec<i::Stmt>,
    ) -> i::Expr {
        self.temps += 1;
        self.ctx.diverged |= self.ctx.out.types[init.ty] == i::Type::Never;
        let origin = i::Origin::Made(origin_span(init.origin));
        let local = self.locals.push(i::Local {
            name: i::Name::Temp {
                prefix,
                n: self.temps,
            },
            ty,
            kind: i::LocalKind::Temp,
            repr: i::LocalRepr::Plain,
            changed: false,
            unused: false,
            counter: None,
            origin,
        });
        out.push(stmt(
            i::StmtKind::Let {
                local,
                init: Some(init),
            },
            origin,
        ));
        self.read(local, origin)
    }
    fn read(&self, local: i::LocalId, origin: i::Origin) -> i::Expr {
        i::Expr {
            kind: i::ExprKind::Use {
                place: i::Place {
                    steps: Vec::new(),
                    root: i::Root::Local(local),
                },
                how: i::Use::Read,
            },
            ty: self.locals[local].ty,
            origin,
        }
    }
    /// A read of a whole local that holds a number or a `bool`: simple in the sense of ir.md, section 9.1.
    fn scalar_local(&self, expr: &i::Expr) -> bool {
        matches!(&expr.kind, i::ExprKind::Use { place, how: i::Use::Read }
            if matches!(place.root, i::Root::Local(_)) && place.steps.is_empty())
            && matches!(
                self.ctx.out.types[expr.ty],
                i::Type::Int | i::Type::Float | i::Type::Bool | i::Type::Fixed(_)
            )
    }
    fn store(&mut self, mut expr: i::Expr) -> i::Expr {
        if let i::Type::Param(param) = self.ctx.out.types[expr.ty]
            && matches!(expr.kind, i::ExprKind::Use { .. })
        {
            let ty = expr.ty;
            let origin = expr.origin;
            return i::Expr {
                kind: i::ExprKind::call(call(
                    i::Callee::Hidden {
                        kind: i::DerivedKind::Copy,
                        param,
                    },
                    vec![i::Arg::Value(expr)],
                    false,
                    false,
                )),
                ty,
                origin,
            };
        }
        if let i::ExprKind::Use { how, .. } = &mut expr.kind {
            *how = i::Use::Store(i::StoreMark::copy(self.ctx.out.classes[expr.ty]));
        }
        expr
    }
    fn expr(&mut self, id: h::ExprId, out: &mut Vec<i::Stmt>, store: bool) -> i::Expr {
        if let Some(value) = self.chain_inputs.get(&id).cloned() {
            return if store { self.store(value) } else { value };
        }
        if self.wrapped(id) {
            let value = self.own_value(id, out);
            return self.wrap(value, id, out);
        }
        if self.typed.chains[id].is_some() {
            let ty = self.ctx.type_ids[self.typed.exprs[id].index()];
            let Some(value) = self.chain_expr(id, out) else {
                // A chain without a value is the body of a lambda without a result.
                return self.void_marker(ty, i::Origin::Source(self.spans.exprs[id]));
            };
            if self.ctx.out.types[ty] == i::Type::Foreign {
                let value = self.store(value);
                return self.given(value);
            }
            return self.convert_and_store(value, ty, store);
        }
        self.plain_expr(id, out, store, false)
    }
    fn chain_expr(&mut self, id: h::ExprId, out: &mut Vec<i::Stmt>) -> Option<i::Expr> {
        let (base, steps) = self
            .body
            .optional_chain(id)
            .expect("checked optional chain");
        let mut ty = self.typed.exprs[id];
        if self.ctx.types.types[ty] == h::TypeData::Foreign {
            ty = self.typed.uncoerced[id];
        }
        let ty = self.ctx.type_ids[ty.index()];
        let mut chain_entries = None;
        let (value, rest) = if matches!(self.body.exprs[steps[0]], h::Expr::Call { .. })
            && matches!(
                self.ctx.types.types[self.typed.uncoerced[base]],
                h::TypeData::Fn { .. }
            ) {
            // Redundant `?.` on a known function still calls it; no function value is materialized.
            (self.plain_expr(steps[0], out, false, true), &steps[1..])
        } else {
            let mutating = steps.last().is_some_and(|last| matches!(self.typed.res[*last], Some(h::Res::Def(def))
                if matches!(&self.ctx.sigs.defs[&def].kind, h::DefKind::Fn { receiver: Some(h::Written::Mut), .. })));
            let value = if mutating {
                let entries = self.entries.len();
                let mut place = self.place(base, out);
                let ty = self.ctx.type_ids[self.typed.exprs[base].index()];
                let found = (self.ctx.out).projected_type(self.root_type(place.root), &place.steps);
                // `?.` after a test: the place holds the optional, and the base has the type without `?`.
                if self.typed.narrowed[base] && found != ty {
                    push_unwrap(&mut place, self.typed.store_narrowed[base]);
                }
                self.load_entries(entries, out);
                chain_entries = Some(entries);
                i::Expr {
                    kind: i::ExprKind::Use {
                        place,
                        how: i::Use::Read,
                    },
                    ty,
                    origin: i::Origin::Source(self.spans.exprs[base]),
                }
            } else {
                self.expr(base, out, false)
            };
            (value, &steps[..])
        };
        let outer = std::mem::replace(&mut self.chain_entries, chain_entries);
        let value = self.chain_tail(value, rest, out, ty, None, false);
        self.chain_entries = outer;
        value
    }
    /// Where the map entries of a changed place begin: the call of a chain stores those of its base.
    fn changed_entries(&self, place: h::ExprId) -> usize {
        self.chain_entries
            .filter(|_| self.chain_places.contains_key(&place))
            .unwrap_or(self.entries.len())
    }
    fn chain_tail(
        &mut self,
        mut value: i::Expr,
        steps: &[h::ExprId],
        out: &mut Vec<i::Stmt>,
        result: i::TypeId,
        storage: Option<i::Place>,
        store: bool,
    ) -> Option<i::Expr> {
        let mut storage = storage.or_else(|| match &value.kind {
            i::ExprKind::Use { place, .. } => Some(place.clone()),
            _ => None,
        });
        for (index, &id) in steps.iter().enumerate() {
            let (input, optional) = self.body.postfix_input(id).expect("chain step");
            let origin = i::Origin::Source(self.spans.exprs[id]);
            if optional && let i::Type::Optional(inner) = self.ctx.out.types[value.ty] {
                // Capture the receiver once, before any effects in the remaining chain.
                let captured = self.temp(value, out);
                let boolean = self.primitive(i::Type::Bool);
                let cond = i::Expr {
                    kind: i::ExprKind::Binary {
                        op: i::BinOp::Ne,
                        lhs: Box::new(captured.clone()),
                        rhs: Box::new(i::Expr {
                            kind: i::ExprKind::Lit(i::Lit::Null),
                            ty: captured.ty,
                            origin,
                        }),
                        mark: mark(false, false),
                        scratch: i::Scratch::default(),
                    },
                    ty: boolean,
                    origin,
                };
                let i::ExprKind::Use { mut place, .. } = captured.kind else {
                    unreachable!()
                };
                push_unwrap(&mut place, true);
                let present = i::Expr {
                    kind: i::ExprKind::Use {
                        place,
                        how: i::Use::Read,
                    },
                    ty: inner,
                    origin,
                };
                let mut branch = Vec::new();
                let storage = storage.map(|mut place| {
                    place.steps.push(i::Step::Unwrap { proved: false });
                    place
                });
                let then =
                    self.chain_tail(present, &steps[index..], &mut branch, result, storage, true);
                if self.ctx.out.types[result] == i::Type::Void {
                    if let Some(then) = then.filter(|then| !lambda::is_void_marker(then)) {
                        branch.push(stmt(i::StmtKind::Expr(then), origin));
                    }
                    out.push(stmt(
                        i::StmtKind::If {
                            cond,
                            then: i::Block { stmts: branch },
                            els: i::Block::default(),
                        },
                        origin,
                    ));
                    return None;
                }
                let then = then.expect("a value branch");
                let missing = i::Expr {
                    kind: i::ExprKind::Lit(i::Lit::Null),
                    ty: result,
                    origin,
                };
                return Some(self.conditional(
                    cond,
                    (then, branch),
                    (missing, Vec::new()),
                    out,
                    origin,
                    result,
                ));
            }
            // A method member is represented by the call's callee, not a function value.
            if matches!(self.body.exprs[id], h::Expr::Member { .. })
                && matches!(self.typed.res[id], Some(h::Res::Def(_)))
                && steps.get(index + 1).is_some_and(|next| {
                    matches!(self.body.exprs[*next], h::Expr::Call { callee, .. } if callee == id)
                })
            {
                continue;
            }
            let input = match self.body.exprs[id] {
                h::Expr::Call { callee, .. } => match self.body.exprs[callee] {
                    // The call of a method takes the receiver; a field gives the function itself.
                    h::Expr::Member { receiver, .. }
                        if matches!(self.typed.res[callee], Some(h::Res::Def(_))) =>
                    {
                        receiver
                    }
                    _ => input,
                },
                _ => input,
            };
            let previous_storage = storage
                .as_ref()
                .and_then(|place| self.chain_places.insert(input, place.clone()));
            let previous = self.chain_inputs.insert(input, value);
            value = self.plain_expr(id, out, false, true);
            storage = storage.and_then(|mut place| {
                match self.body.exprs[id] {
                    h::Expr::Member { .. } => match self.typed.res[id] {
                        Some(h::Res::Field(_, index) | h::Res::ShapeField(index)) => {
                            place.steps.push(i::Step::Field(index))
                        }
                        Some(h::Res::Payload(_, variant, field)) => {
                            place.steps.push(i::Step::Payload { variant, field })
                        }
                        _ => return None,
                    },
                    h::Expr::Index { .. } => {
                        let i::ExprKind::Use { place: read, .. } = &value.kind else {
                            return None;
                        };
                        place.steps.push(read.steps.last()?.clone());
                    }
                    h::Expr::Force(_) => place.steps.push(i::Step::Unwrap { proved: false }),
                    _ => return None,
                }
                Some(place)
            });
            if let Some(previous) = previous_storage {
                self.chain_places.insert(input, previous);
            } else {
                self.chain_places.remove(&input);
            }
            if let Some(previous) = previous {
                self.chain_inputs.insert(input, previous);
            } else {
                self.chain_inputs.remove(&input);
            }
        }
        Some(self.convert_and_store(value, result, store))
    }
    #[inline(never)]
    fn finish_plain(&mut self, kind: i::ExprKind, target: ExprTarget) -> i::Expr {
        let actual = match &kind {
            i::ExprKind::Lit(lit) => match lit {
                i::Lit::Null => target.original,
                i::Lit::Bool(_) => self.primitive(i::Type::Bool),
                i::Lit::Int(_) => self.primitive(i::Type::Int),
                i::Lit::Float(_) => self.primitive(i::Type::Float),
                i::Lit::Str(_) => self.primitive(i::Type::String),
                i::Lit::Char(_) => self.primitive(i::Type::Char),
            },
            i::ExprKind::Binary { op, lhs, rhs, .. }
                if !matches!(
                    op,
                    i::BinOp::Eq
                        | i::BinOp::Ne
                        | i::BinOp::Lt
                        | i::BinOp::Le
                        | i::BinOp::Gt
                        | i::BinOp::Ge
                ) =>
            {
                if matches!(self.ctx.out.types[lhs.ty], i::Type::Fixed(_)) {
                    lhs.ty
                } else if *op == i::BinOp::Div
                    || self.ctx.out.types[lhs.ty] == i::Type::Float
                    || self.ctx.out.types[rhs.ty] == i::Type::Float
                {
                    self.primitive(i::Type::Float)
                } else {
                    lhs.ty
                }
            }
            i::ExprKind::Unary {
                operand,
                op: i::UnOp::Neg | i::UnOp::BitNot,
                ..
            } => operand.ty,
            _ => target.original,
        };
        let value = i::Expr {
            kind,
            ty: actual,
            origin: target.origin,
        };
        self.convert_and_store(value, target.ty, target.store)
    }

    #[inline(never)]
    fn expr_variant(
        &mut self,
        id: h::ExprId,
        variant: u32,
        target: ExprTarget,
        out: &mut Vec<i::Stmt>,
    ) -> i::Expr {
        let ExprTarget {
            original,
            ty,
            origin,
            store,
        } = target;
        let constructed = match self.ctx.out.types[original] {
            i::Type::Optional(inner) => inner,
            _ => original,
        };
        self.ctx.out.materialize_record_fields(constructed);
        let payload = if let h::Expr::Call { args, .. } = self.body.exprs[id].clone() {
            args.into_iter()
                .map(|arg| {
                    let h::Arg::Value(value) = arg else {
                        unreachable!("checked payload argument")
                    };
                    let value = self.expr(value, out, true);
                    self.field_value(value, out)
                })
                .collect()
        } else {
            Vec::new()
        };
        let value = i::Expr {
            kind: i::ExprKind::Variant {
                ty: constructed,
                variant,
                payload,
            },
            ty: constructed,
            origin,
        };
        self.convert_and_store(value, ty, store)
    }

    #[inline(never)]
    fn expr_name(
        &mut self,
        id: h::ExprId,
        ty: i::TypeId,
        origin: i::Origin,
        store: bool,
    ) -> i::Expr {
        if let Some(lambda) = self.lambda_callee(id) {
            let item = i::ItemRef::Own(self.ctx.lambda_items[&(self.body_id, lambda)]);
            return self.function_value(item, Vec::new(), ty, origin);
        }
        if let Some(h::Res::Def(def)) = self.typed.res[id]
            && matches!(self.ctx.sigs.defs[&def].kind, h::DefKind::Fn { .. })
        {
            let item = self.ctx.item(def);
            return self.function_value(item, Vec::new(), ty, origin);
        }
        let root = match self.typed.res[id].expect("a checked name resolves") {
            h::Res::Local(local) => i::Root::Local(self.local(local)),
            h::Res::Def(def) => i::Root::State(self.ctx.item(def)),
            _ => unreachable!("an M1 value names storage"),
        };
        let actual = self.root_type(root);
        let steps = match root {
            i::Root::Local(_) => self.cell_step(id),
            i::Root::State(_) => Vec::new(),
        };
        let raw = i::Expr {
            ty: self.ctx.out.projected_type(actual, &steps),
            kind: i::ExprKind::Use {
                place: i::Place { root, steps },
                how: i::Use::Read,
            },
            origin,
        };
        let raw = self.narrow_read(id, raw);
        self.convert_and_store(raw, ty, store)
    }

    #[inline(never)]
    fn expr_index(
        &mut self,
        receiver: h::ExprId,
        index: h::ExprId,
        target: ExprTarget,
        out: &mut Vec<i::Stmt>,
    ) -> i::Expr {
        let ExprTarget {
            original: _,
            ty,
            origin,
            store,
        } = target;
        let receiver = self.expr(receiver, out, false);
        if self.ctx.out.types[receiver.ty] == i::Type::Never {
            return receiver;
        }
        let element = match self.ctx.out.types[receiver.ty] {
            i::Type::Array(element) => Some(element),
            i::Type::Bytes => Some(self.ctx.out.byte_type()),
            _ => None,
        };
        if let Some(element) = element {
            let mut index_prefix = Vec::new();
            let index = self.index_expr(index, &mut index_prefix);
            let plain_index = simple(&index)
                || matches!(&index.kind, i::ExprKind::Use {
                place: i::Place { root: i::Root::Local(_), steps }, ..
            } if steps.is_empty());
            let receiver = if index_prefix.is_empty() && plain_index && stable_read(&receiver) {
                receiver
            } else {
                self.temp(receiver, out)
            };
            out.extend(index_prefix);
            let index = self.temp(index, out);
            let value = self.project_step(
                receiver,
                i::Step::Index {
                    index: Box::new(index),
                    check: i::IndexCheck {
                        elem_may_be_null: matches!(
                            self.ctx.out.types[element],
                            i::Type::Optional(_) | i::Type::Param(_)
                        ),
                    },
                },
                out,
                origin,
            );
            return self.convert_and_store(value, ty, store);
        }
        let index = self.expr(index, out, false);
        let i::ExprKind::Lit(i::Lit::Int(index)) = index.kind else {
            unreachable!("tuple literal index checked")
        };
        let value = self.project_step(receiver, i::Step::Elem(index as u32), out, origin);
        self.convert_and_store(value, ty, store)
    }

    #[inline(never)]
    fn expr_member(
        &mut self,
        id: h::ExprId,
        receiver: h::ExprId,
        name: Symbol,
        target: ExprTarget,
        out: &mut Vec<i::Stmt>,
    ) -> i::Expr {
        let ExprTarget {
            original,
            ty,
            origin,
            store,
        } = target;
        if let Some(h::Res::Def(def)) = self.typed.res[id]
            && let h::DefKind::Fn {
                intrinsic: Some(ref key),
                ..
            } = self.ctx.sigs.defs[&def].kind
            && matches!(
                key.as_ref(),
                "map.size" | "set.size" | "string.isEmpty" | "char.code" | "bytes.length"
            )
        {
            let op = intrinsic(key);
            let receiver = self.expr(receiver, out, false);
            if self.ctx.out.types[receiver.ty] == i::Type::Never {
                return receiver;
            }
            let receiver = if simple(&receiver) || stable_read(&receiver) || text_bytes(&receiver) {
                receiver
            } else {
                self.temp(receiver, out)
            };
            let result = i::Expr {
                kind: i::ExprKind::call(call(
                    i::Callee::Intrinsic(op),
                    vec![i::Arg::Value(receiver)],
                    false,
                    false,
                )),
                ty: original,
                origin,
            };
            return self.convert_and_store(result, ty, store);
        }
        if let Some(h::Res::Def(def)) = self.typed.res[id]
            && let h::DefKind::Fn {
                intrinsic: Some(key),
                ..
            } = &self.ctx.sigs.defs[&def].kind
            && matches!(key.as_ref(), "error.name" | "error.message")
        {
            let key = key.clone();
            let value = self.expr(receiver, out, false);
            let value = equality::expr(
                i::ExprKind::call(call(
                    i::Callee::Intrinsic(intrinsic(&key)),
                    vec![i::Arg::Value(value)],
                    false,
                    false,
                )),
                original,
                origin,
            );
            return self.convert_and_store(value, ty, store);
        }
        let receiver_ty = self
            .chain_inputs
            .get(&receiver)
            .map(|value| value.ty)
            .unwrap_or(self.ctx.type_ids[self.typed.exprs[receiver].index()]);
        if self.ctx.hir.names.name(name) == "length"
            && matches!(self.ctx.out.types[receiver_ty], i::Type::Array(_))
        {
            if let Some(chain) = self.chain(receiver, None, false) {
                let value = self.chain_length(chain, out, origin);
                return self.convert_and_store(value, ty, store);
            }
            let receiver = self.expr(receiver, out, false);
            return self.convert_and_store(
                i::Expr {
                    kind: i::ExprKind::call(call(
                        i::Callee::Intrinsic(i::Intrinsic::ArrayLength),
                        vec![i::Arg::Value(receiver)],
                        false,
                        false,
                    )),
                    ty: original,
                    origin,
                },
                ty,
                store,
            );
        }

        if let Some(h::Res::Payload(_, variant, field)) = self.typed.res[id] {
            let receiver = self.expr(receiver, out, false);
            let value =
                self.project_step(receiver, i::Step::Payload { variant, field }, out, origin);
            let value = self.narrow_read(id, value);
            return self.convert_and_store(value, ty, store);
        }
        if let Some(h::Res::Field(_, index) | h::Res::ShapeField(index)) = self.typed.res[id] {
            let receiver = self.expr(receiver, out, false);
            let value = self.project(receiver, index, out, origin);
            let value = self.narrow_read(id, value);
            return self.convert_and_store(value, ty, store);
        }
        if let Some(h::Res::Def(def)) = self.typed.res[id]
            && let h::DefKind::Fn {
                intrinsic: Some(ref key),
                ..
            } = self.ctx.sigs.defs[&def].kind
            && matches!(
                key.as_ref(),
                "map.size" | "set.size" | "string.isEmpty" | "char.code" | "bytes.length"
            )
        {
            let op = intrinsic(key);
            let receiver = self.expr(receiver, out, false);
            if self.ctx.out.types[receiver.ty] == i::Type::Never {
                return receiver;
            }
            let receiver = if simple(&receiver) || stable_read(&receiver) {
                receiver
            } else {
                self.temp(receiver, out)
            };
            let result = i::Expr {
                kind: i::ExprKind::call(call(
                    i::Callee::Intrinsic(op),
                    vec![i::Arg::Value(receiver)],
                    false,
                    false,
                )),
                ty: original,
                origin,
            };
            return self.convert_and_store(result, ty, store);
        }
        if let Some(h::Res::Def(def)) = self.typed.res[id]
            && !def.file.is_declaration()
            && matches!(self.ctx.sigs.defs[&def].kind, h::DefKind::Const(_))
        {
            return self.expr_name(id, ty, origin, store);
        }
        let name = self.ctx.hir.names.name(name);
        let primitive = if let h::Expr::Name(owner) = self.body.exprs[receiver] {
            self.ctx.hir.names.name(owner)
        } else {
            ""
        };
        let kind = match (primitive, name) {
            (owner, "MIN" | "MAX") if let Some(fixed) = canoa_base::Fixed::named(owner) => {
                let range = fixed.range();
                let value = i::Expr {
                    kind: i::ExprKind::Lit(i::Lit::Int(if name == "MIN" {
                        range.0
                    } else {
                        range.1
                    })),
                    ty: original,
                    origin,
                };
                return self.convert_and_store(value, ty, store);
            }
            ("int", "MAX") => i::ExprKind::Lit(if self.ctx.out.types[ty] == i::Type::Float {
                i::Lit::Float(9_007_199_254_740_991.0)
            } else {
                i::Lit::Int(9_007_199_254_740_991)
            }),
            ("int", "MIN") => i::ExprKind::Lit(if self.ctx.out.types[ty] == i::Type::Float {
                i::Lit::Float(-9_007_199_254_740_991.0)
            } else {
                i::Lit::Int(-9_007_199_254_740_991)
            }),
            ("float", "MAX") => i::ExprKind::Lit(i::Lit::Float(f64::MAX)),
            ("float", "EPSILON") => i::ExprKind::Lit(i::Lit::Float(f64::EPSILON)),
            ("Math", name) => i::ExprKind::Lit(i::Lit::Float({
                use std::f64::consts as math;
                match name {
                    "E" => math::E,
                    "LN10" => math::LN_10,
                    "LN2" => math::LN_2,
                    "LOG10E" => math::LOG10_E,
                    "LOG2E" => math::LOG2_E,
                    "PI" => math::PI,
                    "SQRT1_2" => math::FRAC_1_SQRT_2,
                    "SQRT2" => math::SQRT_2,
                    _ => unreachable!("a constant of `Math`"),
                }
            })),
            ("float", "NaN") => i::ExprKind::call(call(
                i::Callee::Intrinsic(i::Intrinsic::FloatNaN),
                Vec::new(),
                false,
                false,
            )),
            ("float", "Infinity") => i::ExprKind::call(call(
                i::Callee::Intrinsic(i::Intrinsic::FloatInfinity),
                Vec::new(),
                false,
                false,
            )),
            _ => unreachable!(
                "unresolved member {id:?}: {receiver:?}.{name}, resolution {:?}",
                self.typed.res[id]
            ),
        };
        self.finish_plain(kind, target)
    }

    #[inline(never)]
    fn expr_call(
        &mut self,
        id: h::ExprId,
        callee: h::ExprId,
        args: Vec<h::Arg>,
        target: ExprTarget,
        out: &mut Vec<i::Stmt>,
    ) -> i::Expr {
        let ExprTarget {
            original,
            ty,
            origin,
            store,
        } = target;
        if let Some(lambda) = self.lambda_callee(callee) {
            return self.lambda_call(lambda, args, target, out);
        }
        let declared = match self.typed.res[callee] {
            Some(h::Res::Def(def)) => matches!(
                self.ctx.sigs.defs[&def].kind,
                h::DefKind::Fn { .. } | h::DefKind::Opaque { .. }
            ),
            _ => false,
        };
        if !declared
            && (self.chain_inputs.contains_key(&callee)
                || matches!(
                    self.ctx.types.types[self.typed.exprs[callee]],
                    h::TypeData::Fn { .. }
                ))
        {
            return self.function_value_call(id, callee, args, target, out);
        }
        let def = match self.typed.res[callee] {
            Some(h::Res::Def(def)) => def,
            _ => unreachable!("M1 calls name functions"),
        };
        let sig = &self.ctx.sigs.defs[&def];
        let key = match &sig.kind {
            h::DefKind::Fn { intrinsic, .. } => intrinsic.as_deref(),
            h::DefKind::Opaque { intrinsic, .. } => Some(intrinsic.as_ref()),
            _ => None,
        };
        if matches!(key, Some("type.Map" | "type.Set" | "type.TextWriter")) {
            return self.collection_constructor(
                args,
                key.expect("collection type key"),
                original,
                ty,
                out,
                store,
                origin,
            );
        }
        if key.is_some_and(|key| {
            ["map.", "set.", "textwriter."]
                .iter()
                .any(|owner| key.starts_with(owner))
        }) {
            return self.collection_call(
                callee,
                args,
                key.expect("collection key"),
                original,
                ty,
                out,
                store,
                origin,
            );
        }
        if key.is_some_and(|key| key.starts_with("array.")) {
            return self.array_call(
                callee,
                args,
                key.expect("array key"),
                original,
                ty,
                out,
                store,
                origin,
            );
        }
        if matches!(key, Some("result.map" | "result.mapErr")) {
            return self.result_map(
                callee,
                &args[0],
                key == Some("result.mapErr"),
                original,
                ty,
                out,
                store,
                origin,
            );
        }
        if key == Some("core.assertEqual") || self.direct_test && key == Some("core.assert") {
            let common = self
                .typed
                .type_args
                .get(&id)
                .and_then(|args| args.first())
                .map(|ty| self.ctx.type_ids[ty.index()]);
            return self.test_assertion(args, key == Some("core.assertEqual"), common, out, origin);
        }
        if key == Some("core.compare") {
            let common = self.ctx.type_ids[self.typed.type_args[&id][0].index()];
            let mut values = Vec::new();
            for arg in args {
                let h::Arg::Value(value) = arg else {
                    unreachable!("checked compare argument")
                };
                let value = self.expr(value, out, false);
                if self.ctx.out.types[value.ty] == i::Type::Never {
                    return value;
                }
                values.push(self.temp_as(value, common, out));
            }
            let right = values.pop().expect("the second value");
            let left = values.pop().expect("the first value");
            let result = self.ctx.compare(left, right, origin);
            return self.convert_and_store(result, ty, store);
        }
        if let Some(
            key @ ("http.headers.entries"
            | "http.request.text"
            | "http.request.json"
            | "http.response.text"
            | "http.response.html"
            | "http.response.json"
            | "http.response.text.read"
            | "http.response.json.read"),
        ) = key
        {
            let of = self.typed.type_args.get(&id);
            let of = of.map(|args| self.ctx.type_ids[args[0].index()]);
            let target = http::Target {
                original,
                ty,
                origin,
                store,
            };
            return self.http_call(callee, &args, key, of, target, out);
        }
        if let Some(kind) = match key {
            Some("json.encode") => Some(i::JsonFn::Encode),
            Some("json.decode") => Some(i::JsonFn::Decode),
            _ => None,
        } {
            let of = self.ctx.type_ids[self.typed.type_args[&id][0].index()];
            let h::Arg::Value(value) = args[0] else {
                unreachable!("checked codec argument")
            };
            let value = self.expr(value, out, false);
            if self.ctx.out.types[value.ty] == i::Type::Never {
                return value;
            }
            let value = self.temp(value, out);
            let args = vec![i::Arg::Value(value)];
            let scope = self.scope.clone();
            let call = self.ctx.json_call(&scope, kind, of, args, original, origin);
            return self.convert_and_store(call, ty, store);
        }
        if matches!(
            key,
            Some("math.abs" | "math.sign" | "math.min" | "math.max")
        ) {
            let operation = key.map(intrinsic).expect("the key of a function");
            return self.exact_math(operation, args, original, ty, out, store, origin);
        }
        let operation = key.map(intrinsic);
        let callee_kind = if let Some(op) = operation {
            i::Callee::Intrinsic(op)
        } else {
            i::Callee::Fn(self.ctx.item(def))
        };
        let mut values = Vec::new();
        let mut access = Access::default();
        let mut lent = Vec::new();
        let changes_receiver = matches!(
            &sig.kind,
            h::DefKind::Fn {
                receiver: Some(h::Written::Mut),
                ..
            }
        );
        if key == Some("error.construct") {
            values.push(i::Arg::Value(equality::expr(
                i::ExprKind::Lit(i::Lit::Str("Error".into())),
                self.primitive(i::Type::String),
                origin,
            )));
        }
        let has_receiver = operation.map_or(
            matches!(
                &sig.kind,
                h::DefKind::Fn {
                    receiver: Some(_),
                    ..
                }
            ),
            |op| i::info(op).receiver,
        );
        if let h::Expr::Member { receiver, .. } = self.body.exprs[callee]
            && has_receiver
        {
            if changes_receiver {
                lent.push((values.len(), receiver));
                values.push(self.mut_argument(receiver, out, &mut access));
            } else {
                let mut value = self.expr(receiver, out, false);
                if self.ctx.out.types[value.ty] == i::Type::Never {
                    return value;
                }
                // `isNaN`, `isFinite` and `toFixed` of an `int` (NUM6).
                if key.is_some_and(|key| key.starts_with("float.")) {
                    let float = self.primitive(i::Type::Float);
                    value = self.convert_and_store(value, float, false);
                }
                // With no argument to change it before the call, a text or the bytes need no copy.
                let direct = args.is_empty()
                    && stable_read(&value)
                    && matches!(operation, Some(canoa_ir::text_intrinsics!()));
                // A range with a literal step stays whole for the head of a loop (`range_head`).
                let whole = value.range_parts().is_some()
                    && args.iter().all(|arg| {
                        matches!(arg, h::Arg::Value(value)
                            if matches!(self.body.exprs[*value], h::Expr::Lit(_)))
                    });
                let built = operation == Some(i::Intrinsic::StringCount) && writer_text(&value);
                let value = if simple(&value) || direct || whole || built {
                    value
                } else {
                    self.temp(value, out)
                };
                values.push(i::Arg::Value(value));
            }
        }
        let param_sigs = match &sig.kind {
            h::DefKind::Fn { params, .. } => params.clone(),
            _ => unreachable!(),
        };
        let has_rest = param_sigs.last().is_some_and(|p| p.rest);
        let fixed_len = if has_rest {
            param_sigs.len() - 1
        } else {
            param_sigs.len()
        };
        let call_type_args: Vec<i::TypeId> = self
            .typed
            .type_args
            .get(&id)
            .map(|arguments| {
                arguments
                    .iter()
                    .map(|ty| self.ctx.type_ids[ty.index()])
                    .collect()
            })
            .unwrap_or_default();
        let call_type_params = match &sig.kind {
            h::DefKind::Fn { type_params, .. } if !call_type_args.is_empty() => {
                generic_parameters(type_params)
            }
            _ => Vec::new(),
        };
        let call_hidden = self
            .ctx
            .hidden_arguments(&call_type_params, &call_type_args);
        let provided_fixed = args.len().min(fixed_len);
        for arg in &args[..provided_fixed] {
            let id = match *arg {
                h::Arg::Value(id) => id,
                h::Arg::Mut(id) => {
                    lent.push((values.len(), id));
                    values.push(self.mut_argument(id, out, &mut access));
                    continue;
                }
                h::Arg::Spread(_) => unreachable!("a spread stands in a rest argument"),
            };
            let value = self.expr(id, out, false);
            if self.ctx.out.types[value.ty] == i::Type::Never {
                return value;
            }
            let value = if operation == Some(i::Intrinsic::CorePrint)
                || operation == Some(i::Intrinsic::StringConstruct)
            {
                self.display_value(value, out)
            } else {
                value
            };
            // `Bytes.from([..])` has one argument, so the new array needs no name.
            let value = if simple(&value) || operation == Some(i::Intrinsic::BytesFrom) {
                value
            } else {
                self.temp(value, out)
            };
            values.push(i::Arg::Value(value));
        }
        if operation != Some(i::Intrinsic::CoreAssert)
            && !matches!(key, Some("array.slice" | "array.join"))
            && !matches!(
                operation,
                Some(canoa_ir::text_intrinsics!() | canoa_ir::number_intrinsics!())
            )
        {
            for (p_idx, param_sig) in param_sigs
                .iter()
                .enumerate()
                .take(fixed_len)
                .skip(provided_fixed)
            {
                let param_ty = self.ctx.type_of(&param_sig.ty);
                let param_ty = self.ctx.subst(param_ty, &call_type_args);
                if param_sig.optional {
                    values.push(i::Arg::Value(i::Expr {
                        kind: i::ExprKind::Lit(i::Lit::Null),
                        ty: param_ty,
                        origin,
                    }));
                } else if operation == Some(i::Intrinsic::HttpHeadersConstruct) {
                    let none = equality::expr(i::ExprKind::Array(Vec::new()), param_ty, origin);
                    values.push(i::Arg::Value(self.temp(none, out)));
                } else {
                    let default_item = self.ctx.param_default(def, p_idx as u32);
                    let codecs = self.codec_args(&call_type_params, &call_type_args, out, origin);
                    let mut d_call = call(i::Callee::Fn(default_item), codecs, false, false);
                    d_call.type_args = call_type_args.clone();
                    d_call.hidden = call_hidden.clone();
                    let expr = i::Expr {
                        kind: i::ExprKind::call(d_call),
                        ty: param_ty,
                        origin,
                    };
                    let expr = self.temp(expr, out);
                    values.push(i::Arg::Value(expr));
                }
            }
        }
        if has_rest {
            let rest_ty = self.ctx.type_of(&param_sigs[fixed_len].ty);
            let rest_ty = self.ctx.subst(rest_ty, &call_type_args);
            let rest_args = &args[provided_fixed..];
            let expr = if rest_args.len() == 1
                && let h::Arg::Spread(spread_id) = rest_args[0]
            {
                let v = self.expr(spread_id, out, false);
                if self.ctx.out.types[v.ty] == i::Type::Never {
                    return v;
                }
                v
            } else {
                let mut parts = Vec::with_capacity(rest_args.len());
                for arg in rest_args {
                    match *arg {
                        h::Arg::Value(id) => {
                            let v = self.expr(id, out, true);
                            if self.ctx.out.types[v.ty] == i::Type::Never {
                                return v;
                            }
                            parts.push(i::ArrayPart::Elem(self.field_value(v, out)));
                        }
                        h::Arg::Spread(id) => {
                            let v = self.expr(id, out, true);
                            if self.ctx.out.types[v.ty] == i::Type::Never {
                                return v;
                            }
                            parts.push(i::ArrayPart::Spread(self.field_value(v, out)));
                        }
                        h::Arg::Mut(_) => unreachable!("rest argument has no &"),
                    }
                }
                i::Expr {
                    kind: i::ExprKind::Array(parts),
                    ty: rest_ty,
                    origin,
                }
            };
            let expr = if simple(&expr) {
                expr
            } else {
                self.temp(expr, out)
            };
            values.push(i::Arg::Value(expr));
        }
        if operation.is_none() {
            values.extend(self.codec_args(&call_type_params, &call_type_args, out, origin));
        }
        if operation == Some(i::Intrinsic::CoreAssert) {
            values.truncate(1);
        }
        self.text_defaults(operation, &mut values, origin);
        let div = key == Some("int.div");
        let zero = div
            || operation == Some(i::Intrinsic::FixedDiv)
                && values
                    .get(1)
                    .and_then(i::Arg::as_value)
                    .is_some_and(nonliteral_divisor);
        let fit = operation.is_some_and(|operation| {
            matches!(
                operation,
                i::Intrinsic::IntConstruct | i::Intrinsic::FixedConstruct
            ) && values[0]
                .as_value()
                .is_some_and(|value| !self.conversion_fits(value.ty, original))
        });
        if lent.len() > 1 {
            let at = crate::legalize::span(origin);
            let sources = (lent.into_iter()).map(|(index, id)| ((at, index), self.spans.exprs[id]));
            self.ctx.lent_sources.extend(sources);
        }
        let mut invocation = call(callee_kind, values, div, zero);
        invocation.fit_test = fit;
        if !call_type_args.is_empty() {
            invocation.type_args = call_type_args;
            invocation.hidden = call_hidden;
        }
        if matches!(
            operation,
            Some(i::Intrinsic::StringConstruct | i::Intrinsic::TaskAll)
        ) {
            invocation.type_args.clear();
            invocation.hidden.clear();
        }
        let result = match &sig.kind {
            h::DefKind::Fn { result, .. } => result.clone(),
            _ => unreachable!("a checked function"),
        };
        let actual = if matches!(
            operation,
            Some(i::Intrinsic::ResultOk | i::Intrinsic::ResultErr | i::Intrinsic::TaskAll)
        ) || !invocation.type_args.is_empty()
        {
            original
        } else {
            self.ctx.type_of(&result)
        };
        let changes = invocation
            .args
            .iter()
            .any(|argument| matches!(argument, i::Arg::Mut(..)));
        let mut value = i::Expr {
            kind: i::ExprKind::call(invocation),
            ty: actual,
            origin,
        };
        // The wait is a statement of its own, so it never stands in a closure that a printer writes.
        let waits = matches!(sig.kind, h::DefKind::Fn { is_async: true, .. });
        if self.spawned.remove(&id) {
            self.spawned_call(&mut value, out);
            return value;
        }
        if waits {
            value.kind = i::ExprKind::Await(Box::new(value.clone()));
            self.waits = true;
        }
        if !changes && !waits {
            return self.convert_and_store(value, ty, store);
        }
        out.extend(access.before);
        match self.ctx.out.types[actual] {
            i::Type::Void => {
                out.push(stmt(i::StmtKind::Expr(value), origin));
                out.extend(access.after);
                self.void_marker(ty, origin)
            }
            i::Type::Never => value,
            _ => {
                let value = self.field_value(value, out);
                out.extend(access.after);
                if value.ty == ty && store {
                    value
                } else {
                    self.convert_and_store(value, ty, store)
                }
            }
        }
    }

    /// Whether every value of one number type is a value of the other.
    fn conversion_fits(&self, from: i::TypeId, to: i::TypeId) -> bool {
        let range = |ty: i::TypeId| match self.ctx.out.types[ty] {
            i::Type::Int => Some((-9_007_199_254_740_991, 9_007_199_254_740_991)),
            i::Type::Fixed(fixed) if fixed.is_whole() => Some(fixed.range()),
            _ => None,
        };
        match (range(from), range(to)) {
            (Some(from), Some(to)) => to.0 <= from.0 && from.1 <= to.1,
            _ => true,
        }
    }

    fn root_type(&self, root: i::Root) -> i::TypeId {
        match root {
            i::Root::Local(local) => self.locals[local].ty,
            // The binding may stand below this code, so it need not be lowered yet.
            i::Root::State(i::ItemRef::Own(item)) => {
                let ctx = &self.ctx;
                let (def, _) = (ctx.own.iter().find(|(_, own)| **own == item)).expect("own item");
                let (hir, _) = (ctx.hir.items.iter())
                    .find(|(_, item)| item.decl == Some(def.decl))
                    .expect("own declaration");
                ctx.type_ids[ctx.types.items[hir].index()]
            }
            i::Root::State(item) => self.ctx.out.state_type(item),
        }
    }

    /// Whether the code that runs while the place is lent may use its variable by name (VAL6). The plain form
    /// copies every shared variable in and out.
    fn copies_in_and_out(&self, place: h::ExprId) -> bool {
        (self.typed.lent.iter().find(|lent| lent.place == place))
            .is_some_and(|lent| !self.ctx.out.options.ownership || self.ctx.facts.reached(lent))
    }

    /// The copy that goes in and out for a place below a payload field: the whole enum value. The code that runs while
    /// the place is lent can give the variable another variant, and the payload field is then no place to store back.
    fn whole_value(
        &mut self,
        source: h::ExprId,
        entries: usize,
        place: &mut i::Place,
        out: &mut Vec<i::Stmt>,
    ) -> Option<LoopCopy> {
        if !self.copies_in_and_out(source) {
            return None;
        }
        // The outermost map of a map entry stands in the shared variable.
        let lent = (self.entries.get(entries)).map_or(&*place, |entry| &entry.map);
        let at = (lent.steps.iter()).position(|step| matches!(step, i::Step::Payload { .. }))?;
        let mut whole = i::Place {
            root: lent.root,
            steps: lent.steps[..at].to_vec(),
        };
        let inside = lent.steps[at..].to_vec();
        let origin = i::Origin::Made(self.spans.exprs[source]);
        let ty = (self.ctx.out).projected_type(self.root_type(whole.root), &whole.steps);
        let held = self.temp(self.use_place(whole.clone(), ty, origin), out);
        let lent = i::Place {
            root: i::Root::Local(lambda::temp_local(&held)),
            steps: inside,
        };
        match self.entries.get_mut(entries) {
            Some(entry) => entry.map = lent,
            None => *place = lent,
        }
        store_whole(&mut whole);
        Some(LoopCopy::Variable { place: whole, held })
    }

    /// An `&` argument (VAL6). A value that the callee can reach by its name, or that lies inside an optional,
    /// goes in and out through a variable of the caller.
    fn mut_argument(
        &mut self,
        source: h::ExprId,
        out: &mut Vec<i::Stmt>,
        access: &mut Access,
    ) -> i::Arg {
        self.payload_copy_sites(source);
        let entries = self.changed_entries(source);
        let mut place = if let Some(place) = self.chain_places.get(&source) {
            place.clone()
        } else {
            self.place(source, out)
        };
        let whole = self.whole_value(source, entries, &mut place, &mut access.before);
        let copies = whole.is_none() && self.copies_in_and_out(source);
        let argument = self.lent_argument(source, place, entries, copies, access);
        if let Some(whole) = whole {
            self.store_copy(whole, &mut access.after);
        }
        argument
    }

    fn lent_argument(
        &mut self,
        source: h::ExprId,
        mut place: i::Place,
        entries: usize,
        copies: bool,
        access: &mut Access,
    ) -> i::Arg {
        let root = self.root_type(place.root);
        let mut ty = self.ctx.out.projected_type(root, &place.steps);
        let passed = self.ctx.type_ids[self.typed.exprs[source].index()];
        if self.typed.narrowed[source] && ty != passed {
            push_unwrap(&mut place, self.typed.store_narrowed[source]);
            ty = passed;
        }
        if !copies && self.ctx.out.passes_itself(ty) {
            let direct = (self.entries[entries..].iter().rev())
                .try_fold(place.clone(), |place, entry| {
                    (!entry.loaded).then(|| Self::in_entry(entry, &place))?
                });
            // The function could read a shared map by its name.
            if let Some(direct) = direct
                && self.entries.len() > entries
                && matches!(direct.root, i::Root::Local(_))
                && !matches!(direct.steps.first(), Some(i::Step::Cell))
            {
                self.entries.truncate(entries);
                return i::Arg::Mut(direct, i::MutPass::InPlace);
            }
        }
        self.load_entries(entries, &mut access.before);
        let mut written = Vec::new();
        self.store_entries(entries, &mut written);
        if !copies && !matches!(place.steps.last(), Some(i::Step::Unwrap { .. })) {
            access.after.extend(written);
            return i::Arg::Mut(place, i::MutPass::InPlace);
        }
        let origin = i::Origin::Made(self.spans.exprs[source]);
        let value = i::Expr {
            kind: i::ExprKind::Use {
                place: place.clone(),
                how: i::Use::Read,
            },
            ty,
            origin,
        };
        let held = self.temp(value, &mut access.before);
        store_whole(&mut place);
        access
            .after
            .push(self.store_back(place, held.clone(), origin));
        let i::ExprKind::Use {
            place: variable, ..
        } = held.kind
        else {
            unreachable!("a temporary")
        };
        access.after.extend(written);
        i::Arg::Mut(variable, i::MutPass::InPlace)
    }

    #[inline(never)]
    fn expr_binary(
        &mut self,
        op: h::BinOp,
        left: h::ExprId,
        right: h::ExprId,
        target: ExprTarget,
        out: &mut Vec<i::Stmt>,
    ) -> i::Expr {
        let ExprTarget {
            original: _,
            ty,
            origin,
            store,
        } = target;
        let null_test = matches!(op, h::BinOp::Eq | h::BinOp::Ne);
        let tested = if null_test && matches!(self.body.exprs[right], h::Expr::Lit(h::Lit::Null)) {
            Some(left)
        } else if null_test && matches!(self.body.exprs[left], h::Expr::Lit(h::Lit::Null)) {
            Some(right)
        } else {
            None
        };
        if let Some(tested) = tested.filter(|tested| self.is_foreign(*tested)) {
            let value = self.expr(tested, out, false);
            return self.absent(value, op == h::BinOp::Ne, origin);
        }
        if let Some(tested) = tested
            && let Some(value) =
                self.optional_path_test(tested, op == h::BinOp::Ne, None, out, origin)
        {
            return self.convert_and_store(value, ty, store);
        }
        let logical = matches!(op, h::BinOp::And | h::BinOp::Or);
        let lhs = if logical {
            self.condition_value(left, out)
        } else {
            self.expr(left, out, false)
        };
        if self.ctx.out.types[lhs.ty] == i::Type::Never {
            return lhs;
        }
        // A stable test must keep the identity of its source place (V5).
        // Lazy operands are evaluated once by their branch form itself.
        let keep = logical || (tested.is_some() || op == h::BinOp::Coalesce) && stable_read(&lhs);
        // A read of a local waits until the right side shows whether it can write the local (ir.md, section 9.2).
        let wait = !logical && op != h::BinOp::Coalesce && self.scalar_local(&lhs);
        let mut lhs = if simple(&lhs) || keep || wait {
            lhs
        } else {
            self.temp(lhs, out)
        };
        if let i::ExprKind::Lit(i::Lit::Bool(value)) = lhs.kind
            && (op == h::BinOp::And && !value || op == h::BinOp::Or && value)
        {
            return self.convert_and_store(lhs, ty, store);
        }
        let mut right_prefix = Vec::new();
        let rhs = if logical {
            self.condition_value(right, &mut right_prefix)
        } else {
            let rhs = self.expr(right, &mut right_prefix, op == h::BinOp::Coalesce);
            self.match_statement_value(rhs, ty, &mut right_prefix)
        };
        let kind = if op == h::BinOp::Coalesce {
            let i::Type::Optional(inner) = self.ctx.out.types[lhs.ty] else {
                return self.convert_and_store(lhs, ty, store);
            };
            if !right_prefix.is_empty()
                || inner != ty
                || matches!(rhs.kind, i::ExprKind::Template(_))
            {
                let lhs = if matches!(lhs.kind, i::ExprKind::Use { .. }) {
                    lhs
                } else {
                    self.temp(lhs, out)
                };
                let bool_ty = self.primitive(i::Type::Bool);
                let mut cond = i::Expr {
                    kind: i::ExprKind::Binary {
                        op: i::BinOp::Ne,
                        lhs: Box::new(lhs.clone()),
                        rhs: Box::new(i::Expr {
                            kind: i::ExprKind::Lit(i::Lit::Null),
                            ty: lhs.ty,
                            origin,
                        }),
                        mark: mark(false, false),
                        scratch: i::Scratch::default(),
                    },
                    ty: bool_ty,
                    origin,
                };
                let i::ExprKind::Use { mut place, .. } = lhs.kind else {
                    unreachable!("captured optional receiver")
                };
                push_unwrap(&mut place, true);
                let present = i::Expr {
                    kind: i::ExprKind::Use {
                        place,
                        how: i::Use::Read,
                    },
                    ty: inner,
                    origin,
                };
                let present = self.convert_and_store(present, ty, true);
                if let i::ExprKind::Exit(exit) = rhs.kind {
                    let leave = match exit {
                        i::Exit::Return(value) => i::StmtKind::Return(value.map(|value| *value)),
                        i::Exit::Break(label) => i::StmtKind::Break(label),
                        i::Exit::Continue(label) => i::StmtKind::Continue(label),
                    };
                    right_prefix.push(stmt(leave, rhs.origin));
                    let i::ExprKind::Binary { op, .. } = &mut cond.kind else {
                        unreachable!()
                    };
                    *op = i::BinOp::Eq;
                    out.push(stmt(
                        i::StmtKind::If {
                            cond,
                            then: i::Block {
                                stmts: right_prefix,
                            },
                            els: i::Block::default(),
                        },
                        origin,
                    ));
                    return self.convert_and_store(present, ty, store);
                }
                let rhs = if self.ctx.out.types[rhs.ty] == i::Type::Never {
                    rhs
                } else {
                    self.convert_and_store(rhs, ty, true)
                };
                return self.conditional(
                    cond,
                    (present, Vec::new()),
                    (rhs, right_prefix),
                    out,
                    origin,
                    ty,
                );
            }
            let lhs = self.store(lhs);
            i::ExprKind::Coalesce(Box::new(lhs), Box::new(rhs))
        } else if matches!(op, h::BinOp::And | h::BinOp::Or) {
            if matches!(lhs.kind, i::ExprKind::Lit(i::Lit::Bool(_))) {
                out.append(&mut right_prefix);
                if self.ctx.out.types[rhs.ty] != i::Type::Never {
                    return self.convert_and_store(rhs, ty, store);
                }
            }
            if !right_prefix.is_empty() {
                return self.lazy_bool(lhs, rhs, right_prefix, op == h::BinOp::And, out, origin);
            }
            if op == h::BinOp::And {
                i::ExprKind::And(Box::new(lhs), Box::new(rhs))
            } else {
                i::ExprKind::Or(Box::new(lhs), Box::new(rhs))
            }
        } else {
            if wait && !(right_prefix.is_empty() && (simple(&rhs) || self.scalar_local(&rhs))) {
                lhs = self.temp(lhs, out);
            }
            out.extend(right_prefix);
            if self.ctx.out.types[rhs.ty] == i::Type::Never {
                return rhs;
            }
            let rhs =
                if simple(&rhs) || self.scalar_local(&rhs) || tested.is_some() && stable_read(&rhs)
                {
                    rhs
                } else {
                    self.temp(rhs, out)
                };
            let lhs_type = self.ctx.out.types[lhs.ty].clone();
            let common = self.ctx.type_ids[self.typed.exprs[left].index()];
            if matches!(op, h::BinOp::Eq | h::BinOp::Ne)
                && tested.is_none()
                && (self.ctx.eq_fns.contains_key(&common)
                    || self.ctx.out.is_error(common)
                    || matches!(self.ctx.out.types[common], i::Type::Param(_)))
            {
                let equal = self.ctx.equal_as(common, lhs, rhs, origin);
                let value = if op == h::BinOp::Eq {
                    equal
                } else {
                    i::Expr {
                        kind: i::ExprKind::Unary {
                            op: i::UnOp::Not,
                            operand: Box::new(equal),
                            mark: mark(false, false),
                            scratch: i::Scratch::default(),
                        },
                        ty,
                        origin,
                    }
                };
                return self.convert_and_store(value, ty, store);
            }
            if matches!(
                op,
                h::BinOp::Lt | h::BinOp::Le | h::BinOp::Gt | h::BinOp::Ge
            ) && (matches!(
                lhs_type,
                i::Type::Param(_) | i::Type::Array(_) | i::Type::Tuple(_) | i::Type::Shape { .. }
            ) || !comparison::native_order(&lhs_type)
                && self.ctx.cmp_fns.contains_key(&lhs.ty))
            {
                let comparison = self.ctx.compare(lhs, rhs, origin);
                return i::Expr {
                    kind: i::ExprKind::Binary {
                        op: binary(op),
                        lhs: Box::new(comparison),
                        rhs: Box::new(i::Expr {
                            kind: i::ExprKind::Lit(i::Lit::Int(0)),
                            ty: i::TypeId(3),
                            origin,
                        }),
                        mark: mark(false, false),
                        scratch: i::Scratch::default(),
                    },
                    ty,
                    origin,
                };
            }
            let zero = matches!(op, h::BinOp::Rem)
                && (lhs_type == i::Type::Int || fixed_divisor(&lhs_type, &rhs));
            i::ExprKind::Binary {
                op: binary(op),
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                mark: mark(lhs_type == i::Type::Int, zero),
                scratch: i::Scratch::default(),
            }
        };
        self.finish_plain(kind, target)
    }

    fn plain_expr(
        &mut self,
        id: h::ExprId,
        out: &mut Vec<i::Stmt>,
        store: bool,
        chain_part: bool,
    ) -> i::Expr {
        let ty = self.ctx.type_ids[if chain_part {
            self.typed.chains[id].expect("chain part").inner
        } else {
            self.typed.exprs[id]
        }
        .index()];
        let original = if chain_part {
            ty
        } else {
            self.ctx.type_ids[self.typed.uncoerced[id].index()]
        };
        let origin = i::Origin::Source(self.spans.exprs[id]);
        let target = ExprTarget {
            original,
            ty,
            origin,
            store,
        };
        let foreign = |ty: i::TypeId| self.ctx.out.types[ty] == i::Type::Foreign;
        match (foreign(original), foreign(ty)) {
            (false, false) => {
                let value = self.target_expr(id, target, out);
                // An argument that never completes gives `never` in place of the call. The value keeps the checked
                // type, so no operation on it needs a rule for this, and `trim` drops what follows.
                let kind = |ty: i::TypeId| &self.ctx.out.types[ty];
                if *kind(value.ty) == i::Type::Never && *kind(ty) != i::Type::Never {
                    let void = *kind(ty) == i::Type::Void;
                    self.ctx.diverged = true;
                    if !void && !self.spawned.contains(&id) {
                        return self.temp_as(value, ty, out);
                    }
                }
                value
            }
            // A Canoa value given to TypeScript code is a store (interop, section 6.5).
            (false, true) => {
                let target = ExprTarget {
                    ty: original,
                    store: true,
                    ..target
                };
                let value = self.target_expr(id, target, out);
                self.given(value)
            }
            (true, converted) => {
                let value = self.foreign_value(id, out).unwrap_or_else(|| {
                    let ty = original;
                    self.target_expr(id, ExprTarget { ty, ..target }, out)
                });
                if converted {
                    return value;
                }
                self.converted(value, ty, origin)
            }
        }
    }
    fn target_expr(
        &mut self,
        id: h::ExprId,
        target: ExprTarget,
        out: &mut Vec<i::Stmt>,
    ) -> i::Expr {
        let ExprTarget {
            original,
            ty,
            origin,
            store,
        } = target;
        if let Some(res @ (h::Res::EnumRaw(_) | h::Res::EnumFrom(_) | h::Res::EnumAll(_))) =
            self.typed.res[id]
            // The adapter of `E.from` as a value names the function that it calls.
            && !matches!(self.body.exprs[id], h::Expr::Lambda { .. })
        {
            let value = self.raw_enum(id, res, original, out, origin);
            return self.convert_and_store(value, ty, store);
        }
        if let Some(h::Res::Variant(_, variant)) = self.typed.res[id] {
            return self.expr_variant(id, variant, target, out);
        }
        let expression = self.body.exprs[id].clone();
        let kind = match expression {
            h::Expr::Is { value, .. } => {
                let variant = self.typed.variant_tests[&id];
                if let Some(test) = self.optional_path_test(value, true, Some(variant), out, origin)
                {
                    return self.convert_and_store(test, ty, store);
                }
                let mut value = self.expr(value, out, false);
                if matches!(self.ctx.out.types[value.ty], i::Type::Optional(_)) {
                    if !stable_read(&value) {
                        value = self.temp(value, out);
                    }
                    let i::Type::Optional(inner) = self.ctx.out.types[value.ty] else {
                        unreachable!()
                    };
                    let test = equality::binary(
                        i::BinOp::Ne,
                        value.clone(),
                        equality::expr(i::ExprKind::Lit(i::Lit::Null), value.ty, origin),
                        origin,
                    );
                    let inner = equality::project(value, i::Step::Unwrap { proved: true }, inner);
                    i::ExprKind::And(
                        Box::new(test),
                        Box::new(equality::variant_test(inner, variant, origin)),
                    )
                } else {
                    i::ExprKind::Is {
                        operand: Box::new(value),
                        variant,
                    }
                }
            }
            h::Expr::Await(operand)
                if self.typed.exprs[operand] != self.typed.uncoerced[id]
                    && self
                        .ctx
                        .out
                        .is_task(self.ctx.type_ids[self.typed.exprs[operand].index()]) =>
            {
                let task = self.expr(operand, out, false);
                let task = if simple(&task) {
                    task
                } else {
                    self.temp(task, out)
                };
                let wait = i::Expr {
                    kind: i::ExprKind::call(call(
                        i::Callee::Intrinsic(i::Intrinsic::TaskWait),
                        vec![i::Arg::Value(task)],
                        false,
                        false,
                    )),
                    ty: original,
                    origin,
                };
                return self.waited_value(wait, ty, store, out);
            }
            h::Expr::Await(operand) => {
                // The operand has the awaited type; a join or an operator converts the `await`.
                let value = self.expr(operand, out, store);
                return self.convert_and_store(value, ty, store);
            }
            h::Expr::Spawn(operand) => {
                self.spawned.insert(operand);
                let value = self.expr(operand, out, false);
                // An argument that never completes stands in the place of the call and starts no task.
                if self.spawned.remove(&operand) || !matches!(value.kind, i::ExprKind::Call(_)) {
                    self.ctx.diverged |= self.ctx.out.types[value.ty] == i::Type::Never;
                    return value;
                }
                self.ctx.out.spawns = true;
                let value = i::Expr {
                    kind: i::ExprKind::Spawn(Box::new(value)),
                    ty: original,
                    origin,
                };
                return self.convert_and_store(value, ty, store);
            }
            h::Expr::Try(operand) => {
                let value = self.expr(operand, out, true);
                if self.ctx.out.types[value.ty] == i::Type::Never {
                    return value;
                }
                let mut value = self.convert_error(value, out, origin);
                if self.inline.is_some() {
                    let held = self.return_error(value, out, origin);
                    let i::Type::Named { args, .. } = &self.ctx.out.types[held.ty] else {
                        unreachable!("checked try operand")
                    };
                    let success = args[0];
                    if success == i::TypeId(0) {
                        return self.void_marker(success, origin);
                    }
                    let step = i::Step::Payload {
                        variant: 0,
                        field: 0,
                    };
                    let value = equality::project(held, step, success);
                    return self.convert_and_store(value, ty, store);
                }
                if !self.copied_loops.is_empty() {
                    value = self.return_error(value, out, origin);
                }
                i::ExprKind::Try(Box::new(value))
            }
            h::Expr::Lit(lit) => i::ExprKind::Lit(match lit {
                h::Lit::Null => i::Lit::Null,
                lit => {
                    let literal = constant_literal(lit, &self.ctx.out.types[original]);
                    if matches!(self.ctx.out.types[original], i::Type::Fixed(_)) {
                        let value = i::Expr {
                            kind: i::ExprKind::Lit(literal),
                            ty: original,
                            origin,
                        };
                        return self.convert_and_store(value, ty, store);
                    }
                    literal
                }
            }),
            h::Expr::Name(_) => return self.expr_name(id, ty, origin, store),
            h::Expr::Lambda { .. } => return self.lambda_value(id, ty, out, origin),
            h::Expr::Range { from, to, closed } => self.range_value(from, to, closed, out, origin),
            h::Expr::Array(parts) if matches!(self.ctx.out.types[original], i::Type::Tuple(_)) => {
                let values = parts
                    .into_iter()
                    .map(|part| {
                        let h::ArrayPart::Item(value) = part else {
                            unreachable!("tuple spread rejected")
                        };
                        let value = self.expr(value, out, true);
                        self.field_value(value, out)
                    })
                    .collect();
                i::ExprKind::Tuple(values)
            }
            h::Expr::Array(parts) => {
                let mut values = Vec::new();
                for part in parts {
                    let (value, spread) = match part {
                        h::ArrayPart::Item(value) => (value, false),
                        h::ArrayPart::Spread(value) => (value, true),
                    };
                    let value = self.expr(value, out, true);
                    if spread && self.ctx.out.types[value.ty] == i::Type::Never {
                        return value;
                    }
                    let value = if spread && value.ty != original {
                        self.convert_spread(value, original, out)
                    } else {
                        self.field_value(value, out)
                    };
                    values.push(if spread {
                        i::ArrayPart::Spread(value)
                    } else {
                        i::ArrayPart::Elem(value)
                    });
                }
                i::ExprKind::Array(values)
            }
            h::Expr::Index {
                receiver, index, ..
            } => return self.expr_index(receiver, index, target, out),
            h::Expr::Member { receiver, name, .. } => {
                return self.expr_member(id, receiver, name, target, out);
            }
            h::Expr::Call { callee, args, .. } => {
                return self.expr_call(id, callee, args, target, out);
            }
            h::Expr::Record(parts) => {
                let value = self.record(parts, original, out, origin);
                return self.convert_and_store(value, ty, store);
            }
            h::Expr::Force(value) => {
                let operand = self.expr(value, out, false);
                if !matches!(self.ctx.out.types[operand.ty], i::Type::Optional(_)) {
                    return self.convert_and_store(operand, ty, store);
                }
                if matches!(operand.kind, i::ExprKind::Use { .. }) {
                    let i::ExprKind::Use { mut place, .. } = operand.kind else {
                        unreachable!("a source place lowers to a use")
                    };
                    place.steps.push(i::Step::Unwrap { proved: false });
                    let value = i::Expr {
                        kind: i::ExprKind::Use {
                            place,
                            how: i::Use::Read,
                        },
                        ty: original,
                        origin,
                    };
                    return self.convert_and_store(value, ty, store);
                }
                i::ExprKind::Unwrap {
                    operand: Box::new(operand),
                    proved: false,
                }
            }
            h::Expr::Unary(h::UnOp::Not, value) if self.is_foreign(value) => {
                let operand = self.expr(value, out, false);
                return self.truth(operand, true);
            }
            h::Expr::Unary(op, value) => {
                let operand = self.expr(value, out, false);
                if self.ctx.out.types[operand.ty] == i::Type::Never {
                    return operand;
                }
                if let i::ExprKind::Lit(i::Lit::Int(v)) = operand.kind
                    && op == h::UnOp::Neg
                    && !matches!(self.ctx.out.types[operand.ty], i::Type::Fixed(_))
                {
                    return self.finish_plain(i::ExprKind::Lit(i::Lit::Int(-v)), target);
                }
                if let i::ExprKind::Lit(i::Lit::Float(v)) = operand.kind
                    && op == h::UnOp::Neg
                {
                    return i::Expr {
                        kind: i::ExprKind::Lit(i::Lit::Float(-v)),
                        ty,
                        origin,
                    };
                }
                i::ExprKind::Unary {
                    op: match op {
                        h::UnOp::Not => i::UnOp::Not,
                        h::UnOp::Neg => i::UnOp::Neg,
                        h::UnOp::BitNot => i::UnOp::BitNot,
                    },
                    operand: Box::new(operand),
                    mark: mark(self.ctx.out.types[ty] == i::Type::Int, false),
                    scratch: i::Scratch::default(),
                }
            }
            h::Expr::Binary(op, left, right) => {
                return self.expr_binary(op, left, right, target, out);
            }
            h::Expr::Template(parts) => {
                // An escaped text stays in the template, so that a printer can write it with no text in between.
                // It gets its temporary when a later hole has a statement of its own.
                let mut escaped = Vec::new();
                let mut lowered = Vec::new();
                for (index, part) in parts.into_iter().enumerate() {
                    lowered.push(match part {
                        h::TemplatePart::Text(s) => i::TemplatePart::Text(s),
                        h::TemplatePart::Value(id) => {
                            let expr = self.expr(id, out, false);
                            if self.ctx.out.types[expr.ty] == i::Type::Never {
                                return expr;
                            }
                            let expr = self.display_value(expr, out);
                            i::TemplatePart::Hole(if simple(&expr) {
                                expr
                            } else if stable_escape(&expr) {
                                escaped.push((index, out.len()));
                                expr
                            } else {
                                self.temp(expr, out)
                            })
                        }
                    });
                }
                let mut parts = lowered;
                let end = out.len();
                for (index, at) in escaped.into_iter().rev().filter(|&(_, at)| at < end) {
                    let i::TemplatePart::Hole(hole) = &mut parts[index] else {
                        unreachable!()
                    };
                    let mut bound = Vec::new();
                    *hole = self.temp(hole.clone(), &mut bound);
                    out.splice(at..at, bound);
                }
                i::ExprKind::template(i::Template {
                    parts,
                    scratch: i::Scratch::default(),
                })
            }
            h::Expr::Match { on, arms } => {
                let value = self.match_value(id, on, arms, out, original);
                return self.convert_and_store(value, ty, store);
            }
            h::Expr::Cond {
                cond,
                then,
                otherwise,
            } => {
                let cond = self.source_condition(cond);
                // Each branch stores its value in the temporary of the result, whose type can be wider.
                let mut a = Vec::new();
                let then = self.expr(then, &mut a, true);
                let then = self.convert_and_store(then, ty, false);
                let mut b = Vec::new();
                let els = self.expr(otherwise, &mut b, true);
                let els = self.convert_and_store(els, ty, false);
                let (value, then, els) =
                    self.conditional_parts((then, a), (els, b), out, origin, ty);
                self.condition_branch(cond, then, els, out, origin);
                return value;
            }
            h::Expr::Return(value) => {
                let mut value = value.map(|id| self.expr(id, out, true));
                if self.callback && self.inline.is_none() {
                    value = value.map(|value| self.given(value));
                }
                if let Some(value) = &value
                    && self.ctx.out.types[value.ty] == i::Type::Never
                {
                    return value.clone();
                }
                let value = self.leave_copied_loops(0, value, out);
                if self.inline.is_some() {
                    i::ExprKind::Exit(i::Exit::Break(Some(self.inline_return(value, out, origin))))
                } else {
                    i::ExprKind::Exit(i::Exit::Return(value.map(Box::new)))
                }
            }
            h::Expr::Break(name) | h::Expr::Continue(name) => {
                let label = self.loop_exit(name, out);
                i::ExprKind::Exit(if matches!(self.body.exprs[id], h::Expr::Break(_)) {
                    i::Exit::Break(label)
                } else {
                    i::Exit::Continue(label)
                })
            }
            other => unreachable!("unsupported source expression {id:?}: {other:?}"),
        };
        self.finish_plain(kind, target)
    }
    #[allow(clippy::too_many_arguments)]
    fn collection_constructor(
        &mut self,
        args: Vec<h::Arg>,
        key: &str,
        actual: i::TypeId,
        want: i::TypeId,
        out: &mut Vec<i::Stmt>,
        store: bool,
        origin: i::Origin,
    ) -> i::Expr {
        let operation = match (key, args.len()) {
            ("type.Map", 0) => i::Intrinsic::MapConstruct,
            ("type.Map", 1) => i::Intrinsic::MapConstructEntries,
            ("type.Set", 0) => i::Intrinsic::SetConstruct,
            ("type.Set", 1) => i::Intrinsic::SetConstructValues,
            ("type.TextWriter", 0) => i::Intrinsic::TextwriterConstruct,
            _ => unreachable!("checked collection constructor"),
        };
        let mut arguments = Vec::new();
        for arg in args {
            let h::Arg::Value(value) = arg else {
                unreachable!("checked collection constructor arg");
            };
            let value = self.expr(value, out, true);
            let value = self.field_value(value, out);
            arguments.push(i::Arg::Value(value));
        }
        let result = i::Expr {
            kind: i::ExprKind::call(call(
                i::Callee::Intrinsic(operation),
                arguments,
                false,
                false,
            )),
            ty: actual,
            origin,
        };
        self.convert_and_store(result, want, store)
    }
    #[allow(clippy::too_many_arguments)]
    fn collection_call(
        &mut self,
        callee: h::ExprId,
        args: Vec<h::Arg>,
        key: &str,
        actual: i::TypeId,
        want: i::TypeId,
        out: &mut Vec<i::Stmt>,
        store: bool,
        origin: i::Origin,
    ) -> i::Expr {
        let h::Expr::Member { receiver, .. } = self.body.exprs[callee] else {
            unreachable!()
        };
        if matches!(key, "map.forEach" | "set.forEach") {
            let receiver_expr = self.expr(receiver, out, false);
            if self.ctx.out.types[receiver_expr.ty] == i::Type::Never {
                return receiver_expr;
            }
            let h::Arg::Value(cb_expr) = args[0] else {
                unreachable!("checked forEach callback");
            };
            let callback = match self.callback(cb_expr, out) {
                Ok(callback) => callback,
                Err(never) => return never,
            };
            let receiver_expr = self.callback_receiver(&callback, receiver_expr, out);
            let receiver_expr = self.typed_source(receiver_expr, out);
            let (over, elem_ty, call_args_from) = match self.ctx.out.types[receiver_expr.ty] {
                i::Type::Map(k, v) => {
                    let pair = self.primitive(i::Type::Tuple(vec![k, v]));
                    let entries_ty = self.primitive(i::Type::Array(pair));
                    let entries = i::Expr {
                        kind: i::ExprKind::call(call(
                            i::Callee::Intrinsic(i::Intrinsic::MapEntries),
                            vec![i::Arg::Value(receiver_expr)],
                            false,
                            false,
                        )),
                        ty: entries_ty,
                        origin: i::Origin::Made(origin_span(origin)),
                    };
                    (entries, pair, Some((k, v)))
                }
                i::Type::Set(elem) => {
                    let values_ty = self.primitive(i::Type::Array(elem));
                    let values = i::Expr {
                        kind: i::ExprKind::call(call(
                            i::Callee::Intrinsic(i::Intrinsic::SetValues),
                            vec![i::Arg::Value(receiver_expr)],
                            false,
                            false,
                        )),
                        ty: values_ty,
                        origin: i::Origin::Made(origin_span(origin)),
                    };
                    (values, elem, None)
                }
                _ => unreachable!("checked map/set forEach receiver"),
            };
            self.temps += 1;
            let elem_local = self.locals.push(i::Local {
                name: i::Name::Temp {
                    prefix: i::TempPrefix::T,
                    n: self.temps,
                },
                ty: elem_ty,
                kind: i::LocalKind::LoopVar,
                repr: i::LocalRepr::Plain,
                changed: false,
                unused: false,
                counter: None,
                origin,
            });
            let elem_use = i::Expr {
                kind: i::ExprKind::Use {
                    place: i::Place {
                        root: i::Root::Local(elem_local),
                        steps: Vec::new(),
                    },
                    how: i::Use::Read,
                },
                ty: elem_ty,
                origin,
            };
            let cb_args = if let Some((k, v)) = call_args_from {
                vec![
                    equality::project(elem_use.clone(), i::Step::Elem(1), v),
                    equality::project(elem_use, i::Step::Elem(0), k),
                ]
            } else {
                vec![elem_use]
            };
            let mut body = Vec::new();
            if let Some(value) = self.invoke(&callback, cb_args, actual, &mut body, origin) {
                body.push(stmt(i::StmtKind::Expr(value), origin));
            }
            let for_stmt = stmt(
                i::StmtKind::ForEach {
                    label: None,
                    binding: i::LoopBinding::One(elem_local),
                    over,
                    kind: i::LoopKind::Consume,
                    body: i::Block { stmts: body },
                    scratch: i::Scratch::default(),
                },
                origin,
            );
            out.push(for_stmt);
            return self.void_marker(actual, origin);
        }
        let operation = intrinsic(key);
        if i::info(operation).changes_receiver {
            let entries = self.changed_entries(receiver);
            self.payload_copy_sites(receiver);
            let mut target = if let Some(place) = self.chain_places.get(&receiver) {
                place.clone()
            } else {
                self.place(receiver, out)
            };
            let root_ty = self.root_type(target.root);
            let collection_ty = self.ctx.out.projected_type(root_ty, &target.steps);
            if matches!(self.ctx.out.types[collection_ty], i::Type::Optional(_))
                && self.typed.narrowed[receiver]
            {
                push_unwrap(&mut target, self.typed.store_narrowed[receiver]);
            }
            let mut arguments = vec![i::Arg::Mut(target, i::MutPass::InPlace)];
            let stored = matches!(operation, i::Intrinsic::MapSet | i::Intrinsic::SetAdd);
            for arg in args {
                let h::Arg::Value(value) = arg else {
                    unreachable!("checked collection argument")
                };
                let value = self.expr(value, out, stored);
                let value = if stored {
                    self.field_value(value, out)
                } else if operation == i::Intrinsic::TextwriterWrite
                    && (simple(&value) || matches!(value.kind, i::ExprKind::Template(_)))
                {
                    // The parts of a template go into the buffer one by one (STR4).
                    value
                } else {
                    self.temp(value, out)
                };
                arguments.push(i::Arg::Value(value));
            }
            let result = i::Expr {
                kind: i::ExprKind::call(call(
                    i::Callee::Intrinsic(operation),
                    arguments,
                    false,
                    false,
                )),
                ty: actual,
                origin,
            };
            return self.changed_result(result, entries, want, store, out);
        }
        let receiver = self.expr(receiver, out, false);
        if self.ctx.out.types[receiver.ty] == i::Type::Never {
            return receiver;
        }
        let receiver = if simple(&receiver)
            || operation == i::Intrinsic::TextwriterToString && stable_read(&receiver)
        {
            receiver
        } else {
            self.temp(receiver, out)
        };
        let mut arguments = vec![i::Arg::Value(receiver)];
        for arg in args {
            let h::Arg::Value(value) = arg else {
                unreachable!("checked collection argument")
            };
            let value = self.expr(value, out, false);
            let value = self.temp(value, out);
            arguments.push(i::Arg::Value(value));
        }
        let result = i::Expr {
            kind: i::ExprKind::call(call(
                i::Callee::Intrinsic(operation),
                arguments,
                false,
                false,
            )),
            ty: actual,
            origin,
        };
        self.convert_and_store(result, want, store)
    }
    /// `forEach`, `some`, `every` and `count` of an array: a loop over its elements that calls
    /// the callback with the value and, when the callback takes it, the index.
    #[allow(clippy::too_many_arguments)]
    fn array_loop_call(
        &mut self,
        callee: h::ExprId,
        args: Vec<h::Arg>,
        key: &str,
        actual: i::TypeId,
        want: i::TypeId,
        out: &mut Vec<i::Stmt>,
        store: bool,
        origin: i::Origin,
    ) -> i::Expr {
        let h::Expr::Member { receiver, .. } = self.body.exprs[callee] else {
            unreachable!()
        };
        let h::Arg::Value(cb_expr) = args[0] else {
            unreachable!("checked array callback")
        };
        let first_values = if key == "array.reduce" { 2 } else { 1 };
        // A chain under the call runs its steps in the loop of the call (STD1).
        let stops = matches!(key, "array.some" | "array.every" | "array.find");
        let ends = stops
            || matches!(
                key,
                "array.count" | "array.map" | "array.flatMap" | "array.filter" | "array.reduce"
            );
        let chain = ends
            .then(|| self.chain(receiver, Some((cb_expr, first_values)), stops))
            .flatten();
        let array = self.expr(
            chain.as_ref().map_or(receiver, |chain| chain.source),
            out,
            false,
        );
        if self.ctx.out.types[array.ty] == i::Type::Never {
            return array;
        }
        let i::Type::Array(element) = self.ctx.out.types[array.ty] else {
            unreachable!("checked array receiver")
        };
        // The operation walks the value of the receiver at the call.
        let array = self.temp(array, out);
        let links = match &chain {
            Some(chain) => match self.links(chain, out, origin) {
                Ok(links) => links,
                Err(never) => return never,
            },
            None => chain::Links::default(),
        };
        let element = links.last().map_or(element, |last| self.locals[last].ty);
        let callback = match self.callback(cb_expr, out) {
            Ok(callback) => callback,
            Err(never) => return never,
        };
        let int = self.primitive(i::Type::Int);
        let boolean = self.primitive(i::Type::Bool);
        let new_local = |this: &mut Self, ty: i::TypeId, kind: i::LocalKind, changed: bool| {
            this.temps += 1;
            this.locals.push(i::Local {
                name: i::Name::Temp {
                    prefix: i::TempPrefix::T,
                    n: this.temps,
                },
                ty,
                kind,
                repr: i::LocalRepr::Plain,
                changed,
                unused: false,
                counter: None,
                origin,
            })
        };
        let backward = key.starts_with("array.findLast");
        let item = match links.last() {
            Some(last) => last,
            None => new_local(
                self,
                element,
                if backward {
                    i::LocalKind::Temp
                } else {
                    i::LocalKind::LoopVar
                },
                false,
            ),
        };
        let value_use = self.read(item, origin);
        // The element that the call keeps has a name of its own: its store is a store of the call, at the
        // receiver (section 7.7).
        let at = i::Origin::Source(self.spans.exprs[receiver]);
        let kept = |this: &mut Self| {
            this.temps += 1;
            let local = this.locals.push(i::Local {
                name: i::Name::Temp {
                    prefix: i::TempPrefix::E,
                    n: this.temps,
                },
                ty: element,
                kind: i::LocalKind::Temp,
                repr: i::LocalRepr::Plain,
                changed: false,
                unused: false,
                counter: None,
                origin,
            });
            let bind = stmt(
                i::StmtKind::Let {
                    local,
                    init: Some(value_use.clone()),
                },
                origin,
            );
            (bind, this.read(local, at))
        };
        let counted = callback.takes() > first_values || key == "array.findIndex" || backward;
        let index = counted.then(|| new_local(self, int, i::LocalKind::Temp, true));
        let index_use = index.map(|index| self.read(index, origin));
        if key == "array.reduce" {
            let h::Arg::Value(init_expr) = args[1] else {
                unreachable!("checked reduce start")
            };
            let init = self.expr(init_expr, out, false);
            let init = self.convert_and_store(init, actual, true);
            let acc = new_local(self, actual, i::LocalKind::Temp, true);
            out.push(stmt(
                i::StmtKind::Let {
                    local: acc,
                    init: Some(init),
                },
                origin,
            ));
            let mut body = Vec::new();
            let values = [self.read(acc, origin), value_use]
                .into_iter()
                .chain(index_use)
                .collect();
            if let Some(step) = self.invoke(&callback, values, actual, &mut body, origin) {
                body.push(stmt(
                    i::StmtKind::Assign {
                        place: i::Place {
                            root: i::Root::Local(acc),
                            steps: Vec::new(),
                        },
                        op: None,
                        value: step,
                        mark: mark(false, false),
                        scratch: i::Scratch::default(),
                    },
                    origin,
                ));
            }
            if chain.is_some() {
                self.chain_walk(array, links, body, out, origin);
            } else {
                self.walk(array, item, index, backward, body, out, origin);
            }
            let result = self.read(acc, origin);
            return self.convert_and_store(result, want, store);
        }
        let callback_result = match key {
            "array.forEach" => actual,
            "array.flatMap" => actual,
            "array.map" => match self.ctx.out.types[actual] {
                i::Type::Array(mapped) => mapped,
                _ => unreachable!("checked array result"),
            },
            _ => boolean,
        };
        let mut body = Vec::new();
        let cb_call = self.invoke(
            &callback,
            [value_use.clone()]
                .into_iter()
                .chain(index_use.clone())
                .collect(),
            callback_result,
            &mut body,
            origin,
        );
        let literal = |this: &mut Self, lit: i::Lit, ty: i::TypeId| {
            let _ = this;
            i::Expr {
                kind: i::ExprKind::Lit(lit),
                ty,
                origin,
            }
        };
        let completes = cb_call.is_some();
        let cb_call = cb_call.unwrap_or_else(|| literal(self, i::Lit::Bool(true), boolean));
        let filter = key == "array.filter";
        let flat = key == "array.flatMap";
        let named = if filter || matches!(key, "array.find" | "array.findLast") {
            kept(self)
        } else {
            (stmt(i::StmtKind::Unreachable, origin), value_use.clone())
        };
        let (accumulator, consume, value) = if key == "array.map" || flat || filter {
            let builder = new_local(self, actual, i::LocalKind::Temp, true);
            out.push(stmt(
                i::StmtKind::Let {
                    local: builder,
                    init: Some(i::Expr {
                        kind: i::ExprKind::Array(Vec::new()),
                        ty: actual,
                        origin,
                    }),
                },
                origin,
            ));
            let void = self.primitive(i::Type::Void);
            let push = i::Expr {
                kind: i::ExprKind::call(call(
                    i::Callee::Intrinsic(i::Intrinsic::ArrayPush),
                    vec![
                        i::Arg::Mut(
                            i::Place {
                                root: i::Root::Local(builder),
                                steps: Vec::new(),
                            },
                            i::MutPass::InPlace,
                        ),
                        i::Arg::Value(i::Expr {
                            kind: i::ExprKind::Array(vec![if flat {
                                i::ArrayPart::Spread(cb_call.clone())
                            } else {
                                i::ArrayPart::Elem(if filter {
                                    named.1.clone()
                                } else {
                                    cb_call.clone()
                                })
                            }]),
                            ty: actual,
                            origin,
                        }),
                    ],
                    false,
                    false,
                )),
                ty: void,
                origin,
            };
            let push = stmt(i::StmtKind::Expr(push), origin);
            let body = if filter {
                stmt(
                    i::StmtKind::If {
                        cond: cb_call,
                        then: i::Block {
                            stmts: vec![named.0.clone(), push],
                        },
                        els: i::Block::default(),
                    },
                    origin,
                )
            } else {
                push
            };
            (Some(builder), vec![body], None)
        } else if key == "array.forEach" {
            (None, vec![stmt(i::StmtKind::Expr(cb_call), origin)], None)
        } else {
            let (ty, init) = match key {
                "array.some" => (boolean, literal(self, i::Lit::Bool(false), boolean)),
                "array.every" => (boolean, literal(self, i::Lit::Bool(true), boolean)),
                "array.findIndex" | "array.findLastIndex" => {
                    let maybe = self.primitive(i::Type::Optional(int));
                    (maybe, literal(self, i::Lit::Null, maybe))
                }
                "array.find" | "array.findLast" => (actual, literal(self, i::Lit::Null, actual)),
                _ => (int, literal(self, i::Lit::Int(0), int)),
            };
            let acc = new_local(self, ty, i::LocalKind::Temp, true);
            out.push(stmt(
                i::StmtKind::Let {
                    local: acc,
                    init: Some(init),
                },
                origin,
            ));
            let assign = |value: i::Expr| {
                stmt(
                    i::StmtKind::Assign {
                        place: i::Place {
                            root: i::Root::Local(acc),
                            steps: Vec::new(),
                        },
                        op: None,
                        value,
                        mark: mark(false, false),
                        scratch: i::Scratch::default(),
                    },
                    origin,
                )
            };
            let body = match key {
                "array.some" => i::StmtKind::If {
                    cond: cb_call,
                    then: i::Block {
                        stmts: vec![
                            assign(literal(self, i::Lit::Bool(true), boolean)),
                            stmt(i::StmtKind::Break(None), origin),
                        ],
                    },
                    els: i::Block::default(),
                },
                "array.find" | "array.findLast" => i::StmtKind::If {
                    cond: cb_call,
                    then: i::Block {
                        stmts: vec![
                            named.0.clone(),
                            assign(named.1.clone()),
                            stmt(i::StmtKind::Break(None), origin),
                        ],
                    },
                    els: i::Block::default(),
                },
                "array.findIndex" | "array.findLastIndex" => i::StmtKind::If {
                    cond: cb_call,
                    then: i::Block {
                        stmts: vec![
                            assign(index_use.expect("a counted loop")),
                            stmt(i::StmtKind::Break(None), origin),
                        ],
                    },
                    els: i::Block::default(),
                },
                "array.every" => i::StmtKind::If {
                    cond: cb_call,
                    then: i::Block::default(),
                    els: i::Block {
                        stmts: vec![
                            assign(literal(self, i::Lit::Bool(false), boolean)),
                            stmt(i::StmtKind::Break(None), origin),
                        ],
                    },
                },
                _ => i::StmtKind::If {
                    cond: cb_call,
                    then: i::Block {
                        stmts: vec![self.step(acc, i::BinOp::Add, origin)],
                    },
                    els: i::Block::default(),
                },
            };
            (Some(acc), vec![stmt(body, origin)], Some(ty))
        };
        if completes {
            body.extend(consume);
        }
        if chain.is_some() {
            self.chain_walk(array, links, body, out, origin);
        } else {
            self.walk(array, item, index, backward, body, out, origin);
        }
        let result = match accumulator {
            Some(acc) => self.read(acc, origin),
            None => self.void_marker(actual, origin),
        };
        let _ = value;
        self.convert_and_store(result, want, store)
    }
    /// The loop of an operation over the elements of `array`. `index` counts them.
    #[allow(clippy::too_many_arguments)]
    fn walk(
        &mut self,
        array: i::Expr,
        item: i::LocalId,
        index: Option<i::LocalId>,
        backward: bool,
        mut body: Vec<i::Stmt>,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) {
        let int = self.primitive(i::Type::Int);
        let zero = equality::expr(i::ExprKind::Lit(i::Lit::Int(0)), int, origin);
        let length = self.array_intrinsic(i::Intrinsic::ArrayLength, array.clone(), int);
        if let Some(index) = index {
            let init = if backward { length } else { zero.clone() };
            out.push(stmt(
                i::StmtKind::Let {
                    local: index,
                    init: Some(init),
                },
                origin,
            ));
        }
        if !backward {
            body.extend(index.map(|index| self.step(index, i::BinOp::Add, origin)));
            out.push(sorting::for_each(item, array, body, origin));
            return;
        }
        let index = index.expect("a loop from the end counts");
        let element = self.locals[item].ty;
        let elem_may_be_null = matches!(
            self.ctx.out.types[element],
            i::Type::Optional(_) | i::Type::Param(_)
        );
        let step = i::Step::Index {
            index: Box::new(self.read(index, origin)),
            check: i::IndexCheck { elem_may_be_null },
        };
        let value = equality::project(array, step, element);
        let value = self.convert_and_store(value, element, true);
        let more = i::ExprKind::Binary {
            op: i::BinOp::Gt,
            lhs: Box::new(self.read(index, origin)),
            rhs: Box::new(zero),
            mark: mark(false, false),
            scratch: i::Scratch::default(),
        };
        let boolean = self.primitive(i::Type::Bool);
        let init = stmt(
            i::StmtKind::Let {
                local: item,
                init: Some(value),
            },
            origin,
        );
        let stmts = [self.step(index, i::BinOp::Sub, origin), init];
        out.push(stmt(
            i::StmtKind::While {
                label: None,
                cond: equality::expr(more, boolean, origin),
                body: i::Block {
                    stmts: stmts.into_iter().chain(body).collect(),
                },
            },
            origin,
        ));
    }
    /// `count += 1` of a counter that stays inside the length of an array.
    fn step(&self, count: i::LocalId, op: i::BinOp, origin: i::Origin) -> i::Stmt {
        let ty = self.locals[count].ty;
        let value = i::ExprKind::Binary {
            op,
            lhs: Box::new(self.read(count, origin)),
            rhs: Box::new(equality::expr(i::ExprKind::Lit(i::Lit::Int(1)), ty, origin)),
            mark: i::OpMark {
                proof: i::Proof::In53,
                ..mark(false, false)
            },
            scratch: i::Scratch::default(),
        };
        stmt(
            i::StmtKind::Assign {
                place: i::Place {
                    root: i::Root::Local(count),
                    steps: Vec::new(),
                },
                op: None,
                value: equality::expr(value, ty, origin),
                mark: mark(false, false),
                scratch: i::Scratch::default(),
            },
            origin,
        )
    }
    /// The place of an array that a method changes, and its type.
    fn changed_array(
        &mut self,
        receiver: h::ExprId,
        out: &mut Vec<i::Stmt>,
    ) -> (i::Place, i::TypeId) {
        self.payload_copy_sites(receiver);
        let mut target = if let Some(place) = self.chain_places.get(&receiver) {
            place.clone()
        } else {
            self.place(receiver, out)
        };
        let root_ty = self.root_type(target.root);
        let mut array = self.ctx.out.projected_type(root_ty, &target.steps);
        if let i::Type::Optional(inner) = self.ctx.out.types[array]
            && self.typed.narrowed[receiver]
        {
            push_unwrap(&mut target, self.typed.store_narrowed[receiver]);
            array = inner;
        }
        (target, array)
    }
    #[allow(clippy::too_many_arguments)]
    fn array_call(
        &mut self,
        callee: h::ExprId,
        args: Vec<h::Arg>,
        key: &str,
        actual: i::TypeId,
        want: i::TypeId,
        out: &mut Vec<i::Stmt>,
        store: bool,
        origin: i::Origin,
    ) -> i::Expr {
        if matches!(
            key,
            "array.forEach"
                | "array.some"
                | "array.every"
                | "array.count"
                | "array.findIndex"
                | "array.find"
                | "array.findLast"
                | "array.findLastIndex"
                | "array.map"
                | "array.flatMap"
                | "array.filter"
                | "array.reduce"
        ) {
            return self.array_loop_call(callee, args, key, actual, want, out, store, origin);
        }
        if matches!(
            key,
            "array.sort.cmp" | "array.sortBy" | "array.toSorted.cmp"
        ) {
            return self.sort_call(callee, &args, key, actual, want, out, store, origin);
        }
        let operation = intrinsic(key);
        if operation == i::Intrinsic::ArrayFilled {
            let i::Type::Array(element) = self.ctx.out.types[actual] else {
                unreachable!("filled array type")
            };
            let mut arguments = Vec::new();
            for (position, arg) in args.into_iter().enumerate() {
                let h::Arg::Value(value) = arg else {
                    unreachable!("checked filled value")
                };
                let value = self.expr(value, out, false);
                let ty = if position == 0 { value.ty } else { element };
                arguments.push(i::Arg::Value(self.temp_as(value, ty, out)));
            }
            let mut call = call(i::Callee::Intrinsic(operation), arguments, false, false);
            call.type_args.push(element);
            let mut parameters = Vec::new();
            generics::collect_parameters(&self.ctx.out.types, element, &mut parameters);
            if !parameters.is_empty() {
                call.hidden.push(i::HiddenArg {
                    type_args: Vec::new(),
                    kind: i::HiddenKind::Derived(i::DerivedKind::Copy),
                    of: element,
                    item: None,
                    hidden: Vec::new(),
                });
            }
            let result = i::Expr {
                kind: i::ExprKind::call(call),
                ty: actual,
                origin,
            };
            return self.convert_and_store(result, want, store);
        }
        let h::Expr::Member { receiver, .. } = self.body.exprs[callee] else {
            unreachable!()
        };
        if i::info(operation).changes_receiver {
            let entries = self.changed_entries(receiver);
            let (target, array) = self.changed_array(receiver, out);
            let mut arguments = vec![i::Arg::Mut(target, i::MutPass::InPlace)];
            if matches!(
                operation,
                i::Intrinsic::ArrayPush | i::Intrinsic::ArrayUnshift | i::Intrinsic::ArraySplice
            ) {
                let mut args = args.into_iter();
                if operation == i::Intrinsic::ArraySplice {
                    for position in 0..2 {
                        let value = if let Some(arg) = args.next() {
                            let h::Arg::Value(value) = arg else {
                                unreachable!("checked splice bound")
                            };
                            let value = self.expr(value, out, false);
                            self.temp(value, out)
                        } else {
                            assert_eq!(position, 1, "checked splice start");
                            i::Expr {
                                kind: i::ExprKind::Lit(i::Lit::Int(9_007_199_254_740_991)),
                                ty: self.primitive(i::Type::Int),
                                origin,
                            }
                        };
                        arguments.push(i::Arg::Value(value));
                    }
                }
                let mut parts = Vec::new();
                for arg in args {
                    let (value, spread) = match arg {
                        h::Arg::Value(value) => (value, false),
                        h::Arg::Spread(value) => (value, true),
                        h::Arg::Mut(_) => unreachable!("checked value argument"),
                    };
                    let value = self.expr(value, out, true);
                    let value = self.field_value(value, out);
                    parts.push(if spread {
                        i::ArrayPart::Spread(value)
                    } else {
                        i::ArrayPart::Elem(value)
                    });
                }
                // The values stay a list literal in the call, as in `@array.push(&xs, v)` (section 10.2),
                // so a printer writes one push with no list in between; each value is already a temporary.
                arguments.push(i::Arg::Value(i::Expr {
                    kind: i::ExprKind::Array(parts),
                    ty: array,
                    origin,
                }));
            } else {
                for arg in args {
                    let h::Arg::Value(value) = arg else {
                        unreachable!("checked value argument")
                    };
                    let value = self.expr(value, out, false);
                    let value = self.temp(value, out);
                    arguments.push(i::Arg::Value(value));
                }
            }
            let mut invocation = call(i::Callee::Intrinsic(operation), arguments, false, false);
            if operation == i::Intrinsic::ArraySort {
                let i::Type::Array(element) = self.ctx.out.types[array] else {
                    unreachable!()
                };
                invocation.type_args.push(element);
                invocation.hidden.push(i::HiddenArg {
                    type_args: Vec::new(),
                    kind: i::HiddenKind::Derived(i::DerivedKind::Cmp),
                    of: element,
                    item: self.ctx.cmp_fns.get(&element).copied(),
                    hidden: Vec::new(),
                });
            }
            let result = i::Expr {
                kind: i::ExprKind::call(invocation),
                ty: actual,
                origin,
            };
            return self.changed_result(result, entries, want, store, out);
        }
        let receiver = self.expr(receiver, out, false);
        if matches!(
            operation,
            i::Intrinsic::ArrayIncludes
                | i::Intrinsic::ArrayIndexOf
                | i::Intrinsic::ArrayLastIndexOf
        ) {
            if self.ctx.out.types[receiver.ty] == i::Type::Never {
                return receiver;
            }
            let i::Type::Array(element) = self.ctx.out.types[receiver.ty] else {
                unreachable!()
            };
            let h::Arg::Value(value) = args[0] else {
                unreachable!("checked search argument")
            };
            let mut prefix = Vec::new();
            let value = self.expr(value, &mut prefix, false);
            let stable_query = prefix.is_empty()
                && (simple(&value)
                    || matches!(&value.kind, i::ExprKind::Use { place, .. } if place.steps.is_empty()));
            // A quiet query can read the original receiver. Otherwise freeze it
            // before the query's effects, as for other read-only array calls.
            let receiver = if stable_read(&receiver) && stable_query {
                receiver
            } else {
                self.temp(receiver, out)
            };
            out.extend(prefix);
            if self.ctx.out.types[value.ty] == i::Type::Never {
                return value;
            }
            // A callback must evaluate its query exactly once, even when it
            // compares many elements or no element at all.
            let value = if stable_query && value.ty == element {
                value
            } else {
                self.temp_as(value, element, out)
            };
            let mut search = call(
                i::Callee::Intrinsic(operation),
                vec![i::Arg::Value(receiver), i::Arg::Value(value)],
                false,
                false,
            );
            search.type_args.push(element);
            search.hidden.push(i::HiddenArg {
                type_args: Vec::new(),
                kind: i::HiddenKind::Derived(i::DerivedKind::Eq),
                of: element,
                item: self.ctx.eq_fns.get(&element).copied(),
                hidden: Vec::new(),
            });
            let result = i::Expr {
                kind: i::ExprKind::call(search),
                ty: actual,
                origin,
            };
            return self.convert_and_store(result, want, store);
        }
        if operation == i::Intrinsic::ArrayConcat {
            let receiver = self.temp(receiver, out);
            let mut parts = Vec::new();
            for argument in args {
                let (value, spread) = match argument {
                    h::Arg::Value(value) => (value, false),
                    h::Arg::Spread(value) => (value, true),
                    h::Arg::Mut(_) => unreachable!("checked concat argument"),
                };
                let value = self.expr(value, out, true);
                let value = self.field_value(value, out);
                parts.push(if spread {
                    i::ArrayPart::Spread(value)
                } else {
                    i::ArrayPart::Elem(value)
                });
            }
            let others = i::Expr {
                kind: i::ExprKind::Array(parts),
                ty: self.primitive(i::Type::Array(actual)),
                origin,
            };
            let others = self.temp(others, out);
            let result = i::Expr {
                kind: i::ExprKind::call(call(
                    i::Callee::Intrinsic(operation),
                    vec![i::Arg::Value(receiver), i::Arg::Value(others)],
                    false,
                    false,
                )),
                ty: actual,
                origin,
            };
            return self.convert_and_store(result, want, store);
        }
        let mut arguments = Vec::new();
        let mut prefix = Vec::new();
        let mut stable_args = true;
        for arg in args {
            let h::Arg::Value(value) = arg else {
                unreachable!("checked array argument")
            };
            let before = prefix.len();
            let value = self.expr(value, &mut prefix, false);
            if self.ctx.out.types[value.ty] == i::Type::Never {
                self.temp(receiver, out);
                out.extend(prefix);
                return value;
            }
            stable_args &= before == prefix.len()
                && (simple(&value)
                    || matches!(&value.kind, i::ExprKind::Use { place, .. } if place.steps.is_empty()));
            arguments.push(i::Arg::Value(self.temp(value, &mut prefix)));
        }
        let receiver = if stable_read(&receiver) && stable_args {
            receiver
        } else {
            self.temp(receiver, out)
        };
        out.extend(prefix);
        if operation == i::Intrinsic::ArraySlice {
            let int = self.primitive(i::Type::Int);
            for default in [0, 9_007_199_254_740_991].into_iter().skip(arguments.len()) {
                arguments.push(i::Arg::Value(i::Expr {
                    kind: i::ExprKind::Lit(i::Lit::Int(default)),
                    ty: int,
                    origin,
                }));
            }
        }
        if operation == i::Intrinsic::ArrayJoin && arguments.is_empty() {
            arguments.push(i::Arg::Value(i::Expr {
                kind: i::ExprKind::Lit(i::Lit::Str(",".into())),
                ty: self.primitive(i::Type::String),
                origin: i::Origin::Made(origin_span(origin)),
            }));
        }
        let receiver_ty = receiver.ty;
        arguments.insert(0, i::Arg::Value(receiver));
        let mut invocation = call(i::Callee::Intrinsic(operation), arguments, false, false);
        if matches!(
            operation,
            i::Intrinsic::ArrayToSorted | i::Intrinsic::ArrayMin | i::Intrinsic::ArrayMax
        ) {
            let i::Type::Array(element) = self.ctx.out.types[receiver_ty] else {
                unreachable!()
            };
            invocation.type_args.push(element);
            invocation.hidden.push(i::HiddenArg {
                type_args: Vec::new(),
                kind: i::HiddenKind::Derived(i::DerivedKind::Cmp),
                of: element,
                item: self.ctx.cmp_fns.get(&element).copied(),
                hidden: Vec::new(),
            });
        }
        let result = i::Expr {
            kind: i::ExprKind::call(invocation),
            ty: actual,
            origin,
        };
        // A view result becomes independent at a later store, just like an indexed read.
        let result = if i::info(operation).view_result {
            self.temp(result, out)
        } else {
            result
        };
        self.convert_and_store(result, want, store)
    }
    /// `Math.abs`, `Math.sign`, `Math.min` and `Math.max`; more than two arguments nest from the left.
    #[allow(clippy::too_many_arguments)]
    fn exact_math(
        &mut self,
        operation: i::Intrinsic,
        args: Vec<h::Arg>,
        original: i::TypeId,
        ty: i::TypeId,
        out: &mut Vec<i::Stmt>,
        store: bool,
        origin: i::Origin,
    ) -> i::Expr {
        let mut values = Vec::with_capacity(args.len());
        let mut spread = args.len();
        for (position, arg) in args.into_iter().enumerate() {
            let id = match arg {
                h::Arg::Value(id) => id,
                h::Arg::Spread(id) => {
                    spread = spread.min(position);
                    id
                }
                h::Arg::Mut(_) => unreachable!("a checked argument of `Math`"),
            };
            let value = self.expr(id, out, false);
            if self.ctx.out.types[value.ty] == i::Type::Never {
                return value;
            }
            values.push(if simple(&value) {
                value
            } else {
                self.temp(value, out)
            });
        }
        let rest = values.split_off(spread);
        let invoke = |values: Vec<i::Expr>| {
            equality::expr(
                i::ExprKind::call(call(
                    i::Callee::Intrinsic(operation),
                    values.into_iter().map(i::Arg::Value).collect(),
                    false,
                    false,
                )),
                original,
                origin,
            )
        };
        let mut values = values.into_iter();
        let first = values.next().expect("a checked argument of `Math`");
        let result = match values.next() {
            None => invoke(vec![first]),
            Some(second) => values.fold(invoke(vec![first, second]), |left, right| {
                invoke(vec![left, right])
            }),
        };
        if rest.is_empty() {
            return self.convert_and_store(result, ty, store);
        }
        // From the first spread on, a variable holds the result so far.
        let new_local = |this: &mut Self, ty, kind, changed| {
            this.temps += 1;
            this.locals.push(i::Local {
                name: i::Name::Temp {
                    prefix: i::TempPrefix::T,
                    n: this.temps,
                },
                ty,
                kind,
                repr: i::LocalRepr::Plain,
                changed,
                unused: false,
                counter: None,
                origin,
            })
        };
        let total = new_local(self, original, i::LocalKind::Temp, true);
        out.push(stmt(
            i::StmtKind::Let {
                local: total,
                init: Some(result),
            },
            origin,
        ));
        for value in rest {
            let element = match self.ctx.out.types[value.ty] {
                i::Type::Array(element) => Some(element),
                _ => None,
            };
            let item =
                element.map(|element| new_local(self, element, i::LocalKind::LoopVar, false));
            let next = match item {
                Some(item) => {
                    let item = self.read(item, origin);
                    self.convert_and_store(item, original, false)
                }
                None => value.clone(),
            };
            let step = stmt(
                i::StmtKind::Assign {
                    place: i::Place {
                        root: i::Root::Local(total),
                        steps: Vec::new(),
                    },
                    op: None,
                    value: invoke(vec![self.read(total, origin), next]),
                    mark: mark(false, false),
                    scratch: i::Scratch::default(),
                },
                origin,
            );
            out.push(match item {
                Some(item) => stmt(
                    i::StmtKind::ForEach {
                        label: None,
                        binding: i::LoopBinding::One(item),
                        over: value,
                        kind: i::LoopKind::Consume,
                        body: i::Block { stmts: vec![step] },
                        scratch: i::Scratch::default(),
                    },
                    origin,
                ),
                None => step,
            });
        }
        let result = self.read(total, origin);
        self.convert_and_store(result, ty, store)
    }

    /// The arguments that a call of a `string` method leaves out (numbers-and-text, sections 9.2 and
    /// 10.9). A `null` end of `slice` is the end of the text.
    fn text_defaults(
        &mut self,
        operation: Option<i::Intrinsic>,
        values: &mut Vec<i::Arg>,
        origin: i::Origin,
    ) {
        let literal = |this: &mut Self, value, ty| {
            equality::expr(i::ExprKind::Lit(value), this.primitive(ty), origin)
        };
        match operation {
            Some(i::Intrinsic::StringSlice | i::Intrinsic::BytesSlice) => {
                if values.len() == 1 {
                    let start = literal(self, i::Lit::Int(0), i::Type::Int);
                    values.push(i::Arg::Value(start));
                }
                let last = literal(self, i::Lit::Int(9_007_199_254_740_991), i::Type::Int);
                if values.len() == 2 {
                    values.push(i::Arg::Value(last));
                } else if let Some(i::Arg::Value(end)) = values.get_mut(2)
                    && matches!(self.ctx.out.types[end.ty], i::Type::Optional(_))
                {
                    let ty = last.ty;
                    *end = equality::expr(
                        i::ExprKind::Coalesce(Box::new(end.clone()), Box::new(last)),
                        ty,
                        origin,
                    );
                }
            }
            Some(i::Intrinsic::StringPadStart | i::Intrinsic::StringPadEnd)
                if values.len() == 2 =>
            {
                let space = literal(self, i::Lit::Str(" ".into()), i::Type::String);
                values.push(i::Arg::Value(space));
            }
            _ => {}
        }
    }
    fn enum_raw_value(
        &mut self,
        input: i::Expr,
        mut values: Vec<i::Lit>,
        ty: i::TypeId,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) -> i::Expr {
        let mut result = i::Expr {
            kind: i::ExprKind::Lit(values.pop().unwrap()),
            ty,
            origin,
        };
        for (index, literal) in values.into_iter().enumerate().rev() {
            let value = i::Expr {
                kind: i::ExprKind::Lit(literal),
                ty,
                origin,
            };
            let condition = equality::variant_test(input.clone(), index as u32, origin);
            result = self.conditional(
                condition,
                (value, Vec::new()),
                (result, Vec::new()),
                out,
                origin,
                ty,
            );
        }
        result
    }

    fn display_value(&mut self, value: i::Expr, _out: &mut Vec<i::Stmt>) -> i::Expr {
        // `float(n)` of an `int` has the text of `n`.
        if let i::ExprKind::Call(call) = &value.kind
            && matches!(
                call.callee,
                i::Callee::Intrinsic(i::Intrinsic::FloatConstruct)
            )
            && let [i::Arg::Value(whole)] = &call.args[..]
            && self.ctx.out.types[whole.ty] == i::Type::Int
        {
            return whole.clone();
        }
        if matches!(
            self.ctx.out.types[value.ty],
            i::Type::Bool
                | i::Type::Int
                | i::Type::Float
                | i::Type::Fixed(_)
                | i::Type::String
                | i::Type::Char
        ) {
            return value;
        }
        let origin = value.origin;
        self.ctx.show_text(value, origin)
    }

    fn raw_enum(
        &mut self,
        id: h::ExprId,
        resolution: h::Res,
        ty: i::TypeId,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) -> i::Expr {
        let (h::Res::EnumRaw(def) | h::Res::EnumFrom(def) | h::Res::EnumAll(def)) = resolution
        else {
            unreachable!()
        };
        let h::DefKind::Enum {
            raw: Some(raw),
            variants,
            ..
        } = &self.ctx.sigs.defs[&def].kind
        else {
            unreachable!("checked raw-value enum")
        };
        let raw = raw.clone();
        let variants = variants.clone();
        let enum_ty = self.ctx.nominal_type(def);
        let raw_ty = self.ctx.type_of(&raw);
        let variant = |index| i::Expr {
            kind: i::ExprKind::Variant {
                ty: enum_ty,
                variant: index,
                payload: Vec::new(),
            },
            ty: enum_ty,
            origin,
        };
        if matches!(resolution, h::Res::EnumAll(_)) {
            return i::Expr {
                kind: i::ExprKind::Array(
                    (0..variants.len())
                        .map(|index| i::ArrayPart::Elem(variant(index as u32)))
                        .collect(),
                ),
                ty,
                origin,
            };
        }
        let input = match self.body.exprs[id].clone() {
            h::Expr::Member { receiver, .. } => receiver,
            h::Expr::Call { args, .. } => {
                let h::Arg::Value(value) = args[0] else {
                    unreachable!("checked raw argument")
                };
                value
            }
            _ => unreachable!(),
        };
        let input = self.expr(input, out, false);
        let input = self.temp(input, out);
        let raw_kind = self.ctx.out.types[raw_ty].clone();
        if matches!(resolution, h::Res::EnumRaw(_)) {
            let values = variants
                .iter()
                .map(|variant| constant_literal(variant.raw.clone().unwrap(), &raw_kind))
                .collect();
            self.enum_raw_value(input, values, raw_ty, out, origin)
        } else {
            let callee = self.ctx.raw_from_function(def, origin);
            i::Expr {
                kind: i::ExprKind::call(call(
                    i::Callee::Fn(callee),
                    vec![i::Arg::Value(input)],
                    false,
                    false,
                )),
                ty,
                origin,
            }
        }
    }

    fn convert_and_store(&mut self, expr: i::Expr, want: i::TypeId, store: bool) -> i::Expr {
        let base = match self.ctx.out.types[want] {
            i::Type::Optional(inner) => inner,
            _ => want,
        };
        let expr = if expr.ty != want
            && self.ctx.out.types[expr.ty] == i::Type::Int
            && self.ctx.out.types[base] == i::Type::Float
        {
            let origin = expr.origin;
            i::Expr {
                kind: i::ExprKind::call(call(
                    i::Callee::Intrinsic(i::Intrinsic::FloatConstruct),
                    vec![i::Arg::Value(expr)],
                    false,
                    false,
                )),
                ty: base,
                origin,
            }
        } else {
            expr
        };
        if store { self.store(expr) } else { expr }
    }
    fn conditional(
        &mut self,
        cond: i::Expr,
        then_branch: (i::Expr, Vec<i::Stmt>),
        else_branch: (i::Expr, Vec<i::Stmt>),
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
        ty: i::TypeId,
    ) -> i::Expr {
        let (value, then, els) = self.conditional_parts(then_branch, else_branch, out, origin, ty);
        out.push(stmt(i::StmtKind::If { cond, then, els }, origin));
        value
    }
    fn conditional_parts(
        &mut self,
        then_branch: (i::Expr, Vec<i::Stmt>),
        else_branch: (i::Expr, Vec<i::Stmt>),
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
        ty: i::TypeId,
    ) -> (i::Expr, i::Block, i::Block) {
        let (then, mut a) = then_branch;
        let (els, mut b) = else_branch;
        self.temps += 1;
        let local = self.locals.push(i::Local {
            name: i::Name::Temp {
                prefix: i::TempPrefix::T,
                n: self.temps,
            },
            ty,
            kind: i::LocalKind::Temp,
            repr: i::LocalRepr::Plain,
            changed: false,
            unused: false,
            counter: None,
            origin,
        });
        out.push(stmt(i::StmtKind::Let { local, init: None }, origin));
        let place = || i::Place {
            steps: Vec::new(),
            root: i::Root::Local(local),
        };
        a.push(stmt(
            i::StmtKind::Assign {
                place: place(),
                op: None,
                value: then,
                mark: mark(false, false),
                scratch: i::Scratch::default(),
            },
            origin,
        ));
        b.push(stmt(
            i::StmtKind::Assign {
                place: place(),
                op: None,
                value: els,
                mark: mark(false, false),
                scratch: i::Scratch::default(),
            },
            origin,
        ));
        (
            self.read(local, origin),
            i::Block { stmts: a },
            i::Block { stmts: b },
        )
    }
    /// A match that never completes is a statement (ir 11.5): an operand that may not run needs it in its branch.
    fn match_statement_value(
        &mut self,
        value: i::Expr,
        ty: i::TypeId,
        out: &mut Vec<i::Stmt>,
    ) -> i::Expr {
        if self.ctx.out.types[value.ty] == i::Type::Never
            && matches!(value.kind, i::ExprKind::Match { .. })
        {
            self.temp_as(value, ty, out)
        } else {
            value
        }
    }
    fn condition_value(&mut self, id: h::ExprId, out: &mut Vec<i::Stmt>) -> i::Expr {
        let value = self.expr(id, out, false);
        self.ctx.diverged |= self.ctx.out.types[value.ty] == i::Type::Never;
        let boolean = self.primitive(i::Type::Bool);
        let value = self.match_statement_value(value, boolean, out);
        if self.is_foreign(id) {
            self.truth(value, false)
        } else {
            value
        }
    }
    fn source_condition(&mut self, id: h::ExprId) -> Condition {
        let kind = match self.body.exprs[id] {
            h::Expr::Binary(h::BinOp::And, a, b) => ConditionKind::And(
                Box::new(self.source_condition(a)),
                Box::new(self.source_condition(b)),
            ),
            h::Expr::Binary(h::BinOp::Or, a, b) => ConditionKind::Or(
                Box::new(self.source_condition(a)),
                Box::new(self.source_condition(b)),
            ),
            h::Expr::Unary(h::UnOp::Not, value) if !self.is_foreign(value) => {
                ConditionKind::Not(Box::new(self.source_condition(value)))
            }
            _ => {
                let mut prefix = Vec::new();
                let value = self.condition_value(id, &mut prefix);
                ConditionKind::Value(value, prefix)
            }
        };
        Condition {
            origin: i::Origin::Source(self.spans.exprs[id]),
            kind,
        }
    }
    fn condition_header_jumps(&mut self, condition: &mut Condition) {
        match &mut condition.kind {
            ConditionKind::And(a, b) | ConditionKind::Or(a, b) => {
                self.condition_header_jumps(a);
                self.condition_header_jumps(b);
            }
            ConditionKind::Not(value) => self.condition_header_jumps(value),
            ConditionKind::Value(value, prefix) => {
                let mut header = i::Block {
                    stmts: std::mem::take(prefix),
                };
                header
                    .stmts
                    .push(stmt(i::StmtKind::Drop(value.clone()), value.origin));
                crate::matching::header_jumps(&mut header, &mut |label| {
                    if label.is_none() {
                        let frame = self.loop_labels.last_mut().expect("checked enclosing loop");
                        *label = Some(*frame.1.get_or_insert_with(|| {
                            self.labels
                                .push(i::Name::Label(self.labels.len() as u32 + 1))
                        }));
                    }
                });
                let i::StmtKind::Drop(expr) = header.stmts.pop().expect("condition").kind else {
                    unreachable!()
                };
                *value = expr;
                *prefix = header.stmts;
            }
        }
    }
    fn condition_expr(&mut self, condition: Condition, out: &mut Vec<i::Stmt>) -> i::Expr {
        let kind = match condition.kind {
            ConditionKind::Value(value, mut prefix) => {
                out.append(&mut prefix);
                return value;
            }
            ConditionKind::And(a, b) => i::ExprKind::And(
                Box::new(self.condition_expr(*a, out)),
                Box::new(self.condition_expr(*b, out)),
            ),
            ConditionKind::Or(a, b) => i::ExprKind::Or(
                Box::new(self.condition_expr(*a, out)),
                Box::new(self.condition_expr(*b, out)),
            ),
            ConditionKind::Not(value) => i::ExprKind::Unary {
                op: i::UnOp::Not,
                operand: Box::new(self.condition_expr(*value, out)),
                mark: mark(false, false),
                scratch: i::Scratch::default(),
            },
        };
        i::Expr {
            kind,
            ty: self.primitive(i::Type::Bool),
            origin: condition.origin,
        }
    }
    fn condition_label(&mut self) -> i::LabelId {
        self.labels
            .push(i::Name::Label(self.labels.len() as u32 + 1))
    }
    fn condition_jumps(
        &mut self,
        condition: Condition,
        yes: i::LabelId,
        no: i::LabelId,
    ) -> Vec<i::Stmt> {
        let origin = i::Origin::Made(origin_span(condition.origin));
        match condition.kind {
            ConditionKind::Not(value) => self.condition_jumps(*value, no, yes),
            ConditionKind::And(a, b) => {
                let next = self.condition_label();
                let first = self.condition_jumps(*a, next, no);
                let mut stmts = vec![stmt(
                    i::StmtKind::Labeled {
                        label: next,
                        body: i::Block { stmts: first },
                    },
                    origin,
                )];
                stmts.extend(self.condition_jumps(*b, yes, no));
                stmts
            }
            ConditionKind::Or(a, b) => {
                let next = self.condition_label();
                let first = self.condition_jumps(*a, yes, next);
                let mut stmts = vec![stmt(
                    i::StmtKind::Labeled {
                        label: next,
                        body: i::Block { stmts: first },
                    },
                    origin,
                )];
                stmts.extend(self.condition_jumps(*b, yes, no));
                stmts
            }
            ConditionKind::Value(cond, mut prefix) => {
                prefix.push(stmt(
                    i::StmtKind::If {
                        cond,
                        then: i::Block {
                            stmts: vec![stmt(i::StmtKind::Break(Some(yes)), origin)],
                        },
                        els: i::Block {
                            stmts: vec![stmt(i::StmtKind::Break(Some(no)), origin)],
                        },
                    },
                    origin,
                ));
                prefix
            }
        }
    }
    fn condition_branch(
        &mut self,
        condition: Condition,
        mut then: i::Block,
        els: i::Block,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) {
        if !condition.structured() {
            let cond = self.condition_expr(condition, out);
            out.push(stmt(i::StmtKind::If { cond, then, els }, origin));
            return;
        }
        let origin = i::Origin::Made(origin_span(origin));
        let done = self.condition_label();
        let no = self.condition_label();
        let yes = self.condition_label();
        let decisions = self.condition_jumps(condition, yes, no);
        let mut matched = vec![stmt(
            i::StmtKind::Labeled {
                label: yes,
                body: i::Block { stmts: decisions },
            },
            origin,
        )];
        matched.append(&mut then.stmts);
        matched.push(stmt(i::StmtKind::Break(Some(done)), origin));
        let mut body = vec![stmt(
            i::StmtKind::Labeled {
                label: no,
                body: i::Block { stmts: matched },
            },
            origin,
        )];
        body.extend(els.stmts);
        out.push(stmt(
            i::StmtKind::Labeled {
                label: done,
                body: i::Block { stmts: body },
            },
            origin,
        ));
    }
    fn lazy_bool(
        &mut self,
        lhs: i::Expr,
        rhs: i::Expr,
        prefix: Vec<i::Stmt>,
        and: bool,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) -> i::Expr {
        let boolean = self.primitive(i::Type::Bool);
        let fixed = i::Expr {
            kind: i::ExprKind::Lit(i::Lit::Bool(!and)),
            ty: boolean,
            origin,
        };
        if and {
            self.conditional(
                lhs,
                (rhs, prefix),
                (fixed, Vec::new()),
                out,
                origin,
                boolean,
            )
        } else {
            self.conditional(
                lhs,
                (fixed, Vec::new()),
                (rhs, prefix),
                out,
                origin,
                boolean,
            )
        }
    }
    fn convert_spread(
        &mut self,
        source: i::Expr,
        target: i::TypeId,
        out: &mut Vec<i::Stmt>,
    ) -> i::Expr {
        let i::Type::Array(element) = self.ctx.out.types[source.ty] else {
            unreachable!()
        };
        let i::Type::Array(wanted) = self.ctx.out.types[target] else {
            unreachable!()
        };
        let origin = source.origin;
        let source = self.temp(source, out);
        let builder = self.temp(
            i::Expr {
                kind: i::ExprKind::Array(Vec::new()),
                ty: target,
                origin,
            },
            out,
        );
        let i::ExprKind::Use {
            place: builder_place,
            ..
        } = builder.kind
        else {
            unreachable!()
        };
        let i::Root::Local(builder_local) = builder_place.root else {
            unreachable!()
        };
        self.locals[builder_local].kind = i::LocalKind::Let;
        self.locals[builder_local].changed = true;
        self.temps += 1;
        let int = self.primitive(i::Type::Int);
        let counter = self.locals.push(i::Local {
            name: i::Name::Temp {
                prefix: i::TempPrefix::I,
                n: self.temps,
            },
            ty: int,
            kind: i::LocalKind::LoopVar,
            repr: i::LocalRepr::Plain,
            changed: false,
            unused: false,
            counter: Some(i::CounterMark::Counter64),
            origin,
        });
        let length = i::Expr {
            kind: i::ExprKind::call(call(
                i::Callee::Intrinsic(i::Intrinsic::ArrayLength),
                vec![i::Arg::Value(source.clone())],
                false,
                false,
            )),
            ty: int,
            origin,
        };
        let mut body = Vec::new();
        let value = self.project_step(
            source,
            i::Step::Index {
                index: Box::new(self.read(counter, origin)),
                check: i::IndexCheck {
                    elem_may_be_null: matches!(
                        self.ctx.out.types[element],
                        i::Type::Optional(_) | i::Type::Param(_)
                    ),
                },
            },
            &mut body,
            origin,
        );
        let value = self.convert_and_store(value, wanted, true);
        let void = self.primitive(i::Type::Void);
        body.push(stmt(
            i::StmtKind::Expr(i::Expr {
                kind: i::ExprKind::call(call(
                    i::Callee::Intrinsic(i::Intrinsic::ArrayPush),
                    vec![
                        i::Arg::Mut(builder_place.clone(), i::MutPass::InPlace),
                        i::Arg::Value(i::Expr {
                            kind: i::ExprKind::Array(vec![i::ArrayPart::Elem(value)]),
                            ty: target,
                            origin,
                        }),
                    ],
                    false,
                    false,
                )),
                ty: void,
                origin,
            }),
            origin,
        ));
        out.push(stmt(
            i::StmtKind::ForRange {
                label: None,
                counter,
                range: i::RangeExpr {
                    from: Box::new(i::Expr {
                        kind: i::ExprKind::Lit(i::Lit::Int(0)),
                        ty: int,
                        origin,
                    }),
                    to: Box::new(length),
                    closed: false,
                },
                body: i::Block { stmts: body },
            },
            origin,
        ));
        i::Expr {
            kind: i::ExprKind::Use {
                place: builder_place,
                how: i::Use::Store(i::StoreMark::Move),
            },
            ty: target,
            origin,
        }
    }

    fn index_expr(&mut self, id: h::ExprId, out: &mut Vec<i::Stmt>) -> i::Expr {
        if let h::Expr::Binary(op @ (h::BinOp::Add | h::BinOp::Mul), lhs, rhs) = self.body.exprs[id]
            && matches!(
                self.ctx.types.types[self.typed.uncoerced[id]],
                h::TypeData::Int
            )
        {
            let lhs = self.index_expr(lhs, out);
            let lhs = if simple(&lhs) {
                lhs
            } else {
                self.temp(lhs, out)
            };
            let rhs = self.index_expr(rhs, out);
            let mut operation = mark(true, false);
            operation.in_index = true;
            return i::Expr {
                kind: i::ExprKind::Binary {
                    op: binary(op),
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                    mark: operation,
                    scratch: i::Scratch::default(),
                },
                ty: self.primitive(i::Type::Int),
                origin: i::Origin::Source(self.spans.exprs[id]),
            };
        }
        self.expr(id, out, false)
    }

    /// Compare a stable optional field path without losing the receiver facts
    /// in a joined temporary: p?.child != null is p != null && p!.child != null.
    fn optional_path_test(
        &mut self,
        source: h::ExprId,
        non_null: bool,
        variant: Option<u32>,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) -> Option<i::Expr> {
        let (base, steps) = self.body.optional_chain(source)?;
        let mut at = base;
        loop {
            match self.body.exprs[at] {
                h::Expr::Name(_)
                | h::Expr::Member {
                    optional: false, ..
                } if matches!(self.typed.res[at], Some(h::Res::Local(_) | h::Res::Def(_))) => {
                    break;
                }
                h::Expr::Member {
                    receiver,
                    optional: false,
                    ..
                } if matches!(
                    self.typed.res[at],
                    Some(h::Res::Field(..) | h::Res::ShapeField(_) | h::Res::Payload(..))
                ) =>
                {
                    at = receiver
                }
                _ => return None,
            }
        }
        for &step in &steps {
            if !matches!(self.body.exprs[step], h::Expr::Member { .. })
                || !matches!(
                    self.typed.res[step],
                    Some(h::Res::Field(..) | h::Res::ShapeField(_) | h::Res::Payload(..))
                )
            {
                return None;
            }
        }
        let boolean = self.primitive(i::Type::Bool);
        let mut guards = Vec::new();
        let mut value = self.expr(base, out, false);
        for step in steps {
            let h::Expr::Member { optional, .. } = self.body.exprs[step] else {
                unreachable!()
            };
            if optional && let i::Type::Optional(inner) = self.ctx.out.types[value.ty] {
                guards.push(i::Expr {
                    kind: i::ExprKind::Binary {
                        op: i::BinOp::Ne,
                        lhs: Box::new(value.clone()),
                        rhs: Box::new(i::Expr {
                            kind: i::ExprKind::Lit(i::Lit::Null),
                            ty: value.ty,
                            origin,
                        }),
                        mark: mark(false, false),
                        scratch: i::Scratch::default(),
                    },
                    ty: boolean,
                    origin,
                });
                let i::ExprKind::Use { place, .. } = &mut value.kind else {
                    unreachable!("stable path")
                };
                push_unwrap(place, true);
                value.ty = inner;
            }
            let projection = match self.typed.res[step] {
                Some(h::Res::Field(_, index) | h::Res::ShapeField(index)) => i::Step::Field(index),
                Some(h::Res::Payload(_, variant, field)) => i::Step::Payload { variant, field },
                _ => unreachable!(),
            };
            value = self.project_step(
                value,
                projection,
                out,
                i::Origin::Source(self.spans.exprs[step]),
            );
        }
        if matches!(self.ctx.out.types[value.ty], i::Type::Optional(_)) {
            guards.push(i::Expr {
                kind: i::ExprKind::Binary {
                    op: i::BinOp::Ne,
                    lhs: Box::new(value.clone()),
                    rhs: Box::new(i::Expr {
                        kind: i::ExprKind::Lit(i::Lit::Null),
                        ty: value.ty,
                        origin,
                    }),
                    mark: mark(false, false),
                    scratch: i::Scratch::default(),
                },
                ty: boolean,
                origin,
            });
        }
        if let Some(variant) = variant {
            if let i::Type::Optional(inner) = self.ctx.out.types[value.ty] {
                value = self.project_step(value, i::Step::Unwrap { proved: true }, out, origin);
                debug_assert_eq!(value.ty, inner);
            }
            guards.push(equality::variant_test(value, variant, origin));
        }
        let mut result = guards
            .into_iter()
            .reduce(|a, b| i::Expr {
                kind: i::ExprKind::And(Box::new(a), Box::new(b)),
                ty: boolean,
                origin,
            })
            .unwrap_or(i::Expr {
                kind: i::ExprKind::Lit(i::Lit::Bool(true)),
                ty: boolean,
                origin,
            });
        if !non_null {
            result = i::Expr {
                kind: i::ExprKind::Unary {
                    op: i::UnOp::Not,
                    operand: Box::new(result),
                    mark: mark(false, false),
                    scratch: i::Scratch::default(),
                },
                ty: boolean,
                origin,
            };
        }
        Some(result)
    }
    fn narrow_read(&mut self, id: h::ExprId, mut value: i::Expr) -> i::Expr {
        if self.typed.narrowed[id]
            && let i::Type::Optional(inner) = self.ctx.out.types[value.ty]
        {
            let kind = match value.kind {
                i::ExprKind::Use { mut place, how } => {
                    push_unwrap(&mut place, true);
                    i::ExprKind::Use { place, how }
                }
                _ => i::ExprKind::Unwrap {
                    operand: Box::new(value.clone()),
                    proved: true,
                },
            };
            value.kind = kind;
            value.ty = inner;
        }
        value
    }
    fn payload_copy_sites(&mut self, mut source: h::ExprId) {
        loop {
            match self.body.exprs[source] {
                h::Expr::Member { receiver, .. } => {
                    if let Some(h::Res::Payload(def, ..)) = self.typed.res[source]
                        && visibility(self.ctx.sigs.defs[&def].vis) == i::Vis::Public
                    {
                        let mut ty = self.typed.chains[receiver]
                            .map_or(self.typed.exprs[receiver], |chain| chain.inner);
                        while let h::TypeData::Optional(inner) = self.ctx.types.types[ty] {
                            ty = inner;
                        }
                        let ty = self.ctx.type_ids[ty.index()];
                        let name = self.ctx.out.source_type(ty, &[]);
                        self.ctx.out.copies.push(i::CopySite {
                            origin: i::Origin::Source(self.spans.exprs[receiver]),
                            ty,
                            reason: i::CopyReason::SwiftPayload,
                            in_loop: self.in_loop,
                            targets: i::TargetSet(1 << canoa_base::Target::Swift.index()),
                            what: format!("one {name}").into(),
                            note: i::CopyNote::text(format!(
                                "the payload of the `public` enum `{name}` changes in place"
                            )),
                            fix: None,
                        });
                    }
                    source = receiver;
                }
                h::Expr::Index { receiver, .. } => source = receiver,
                h::Expr::Force(value) => source = value,
                _ => break,
            }
        }
    }
    fn place(&mut self, id: h::ExprId, out: &mut Vec<i::Stmt>) -> i::Place {
        enum SourceStep {
            Projection(i::Step),
            Index(h::ExprId, bool),
        }
        let mut root_id = id;
        let mut steps = Vec::new();
        let mut explicit = false;
        let mut entry = None;
        loop {
            if root_id != id && self.typed.narrowed[root_id] && !explicit {
                steps.push(SourceStep::Projection(i::Step::Unwrap {
                    proved: self.typed.store_narrowed[root_id],
                }));
            }
            explicit = false;
            match self.body.exprs[root_id] {
                h::Expr::Member { receiver, .. } => {
                    let step = match self.typed.res[root_id] {
                        Some(h::Res::Field(_, index) | h::Res::ShapeField(index)) => {
                            i::Step::Field(index)
                        }
                        Some(h::Res::Payload(_, variant, field)) => {
                            i::Step::Payload { variant, field }
                        }
                        _ => break,
                    };
                    steps.push(SourceStep::Projection(step));
                    root_id = receiver;
                }
                h::Expr::Index {
                    receiver, index, ..
                } => {
                    let h::TypeData::Array(element) =
                        self.ctx.types.types[self.typed.exprs[receiver]]
                    else {
                        unreachable!("checked array place")
                    };
                    steps.push(SourceStep::Index(
                        index,
                        matches!(
                            self.ctx.types.types[element],
                            h::TypeData::Optional(_) | h::TypeData::Param(_)
                        ),
                    ));
                    root_id = receiver;
                }
                h::Expr::Force(value) => {
                    if self.typed.narrowed[value]
                        || matches!(
                            self.ctx.types.types[self.typed.exprs[value]],
                            h::TypeData::Optional(_)
                        )
                    {
                        steps.push(SourceStep::Projection(i::Step::Unwrap {
                            proved: self.typed.store_narrowed[value],
                        }));
                    }
                    explicit = true;
                    root_id = value;
                }
                h::Expr::Call {
                    callee, ref args, ..
                } if self.map_entry(callee) => {
                    let h::Expr::Member { receiver, .. } = self.body.exprs[callee] else {
                        unreachable!("a checked map entry")
                    };
                    let h::Arg::Value(key) = args[0] else {
                        unreachable!("a checked key")
                    };
                    entry = Some((receiver, key, self.typed.uncoerced[root_id]));
                    break;
                }
                _ => break,
            }
        }
        steps.reverse();
        let root = if let Some((map, key, ty)) = entry {
            i::Root::Local(self.entry(map, key, ty, out))
        } else {
            match self.typed.res[root_id].expect("a checked place resolves") {
                h::Res::Local(local) => i::Root::Local(self.local(local)),
                h::Res::Def(def) => i::Root::State(self.ctx.item(def)),
                _ => unreachable!("a record place ends at storage"),
            }
        };
        let cell = self
            .cell_step(root_id)
            .into_iter()
            .map(SourceStep::Projection);
        let steps: Vec<_> = cell
            .chain(steps)
            .map(|step| match step {
                SourceStep::Projection(step) => step,
                SourceStep::Index(index, elem_may_be_null) => {
                    let index = self.index_expr(index, out);
                    let index = self.temp(index, out);
                    i::Step::Index {
                        index: Box::new(index),
                        check: i::IndexCheck { elem_may_be_null },
                    }
                }
            })
            .collect();
        let mut place = i::Place { root, steps };
        check_indexed_unwraps(&mut place);
        place
    }

    /// The step from a shared variable to its value.
    fn cell_step(&self, name: h::ExprId) -> Vec<i::Step> {
        match self.typed.res[name] {
            Some(h::Res::Local(local)) if self.cells.contains(&local) => vec![i::Step::Cell],
            _ => Vec::new(),
        }
    }

    fn map_entry(&self, callee: h::ExprId) -> bool {
        matches!(self.typed.res[callee], Some(h::Res::Def(def))
            if matches!(&self.ctx.sigs.defs[&def].kind, h::DefKind::Fn { intrinsic: Some(key), .. } if key.as_ref() == "map.get"))
    }

    /// The variable for the value of a map entry. `load_entries` fills it and `store_entries` writes it back.
    fn entry(
        &mut self,
        map: h::ExprId,
        key: h::ExprId,
        ty: h::TypeId,
        out: &mut Vec<i::Stmt>,
    ) -> i::LocalId {
        let origin = i::Origin::Made(self.spans.exprs[map]);
        let source = map;
        let mut map = self.place(source, out);
        let found = (self.ctx.out).projected_type(self.root_type(map.root), &map.steps);
        if self.typed.narrowed[source] && matches!(self.ctx.out.types[found], i::Type::Optional(_))
        {
            push_unwrap(&mut map, self.typed.store_narrowed[source]);
        }
        let key = self.expr(key, out, true);
        let key = self.field_value(key, out);
        self.temps += 1;
        let local = self.locals.push(i::Local {
            name: i::Name::Temp {
                prefix: i::TempPrefix::T,
                n: self.temps,
            },
            ty: self.ctx.type_ids[ty.index()],
            kind: i::LocalKind::Let,
            repr: i::LocalRepr::Plain,
            changed: true,
            unused: false,
            counter: None,
            origin,
        });
        self.entries.push(Entry {
            map,
            key,
            local,
            loaded: false,
        });
        local
    }

    /// Reads the entries from `from` on, again when the code after the first read may have changed the map.
    fn load_entries(&mut self, from: usize, out: &mut Vec<i::Stmt>) {
        for index in from..self.entries.len() {
            let entry = self.entries[index].clone();
            let ty = self.locals[entry.local].ty;
            let origin = self.locals[entry.local].origin;
            let root = self.root_type(entry.map.root);
            let map = i::Expr {
                ty: self.ctx.out.projected_type(root, &entry.map.steps),
                kind: i::ExprKind::Use {
                    place: entry.map,
                    how: i::Use::Read,
                },
                origin,
            };
            let value = i::Expr {
                kind: i::ExprKind::call(call(
                    i::Callee::Intrinsic(i::Intrinsic::MapGet),
                    vec![i::Arg::Value(map), i::Arg::Value(entry.key)],
                    false,
                    false,
                )),
                ty,
                origin,
            };
            out.push(if entry.loaded {
                self.assign_result(entry.local, value, origin)
            } else {
                stmt(
                    i::StmtKind::Let {
                        local: entry.local,
                        init: Some(value),
                    },
                    origin,
                )
            });
            self.entries[index].loaded = true;
        }
    }

    /// The place inside the map that `target`, a place inside the local of the entry, stands for.
    fn in_entry(entry: &Entry, target: &i::Place) -> Option<i::Place> {
        let [i::Step::Unwrap { proved: false }, steps @ ..] = target.steps.as_slice() else {
            return None;
        };
        if target.root != i::Root::Local(entry.local)
            || steps.iter().any(|step| {
                matches!(
                    step,
                    i::Step::Elem(_) | i::Step::Payload { .. } | i::Step::Unwrap { proved: true }
                )
            })
        {
            return None;
        }
        let mut key = entry.key.clone();
        if let i::ExprKind::Use { how, .. } = &mut key.kind {
            *how = i::Use::Read;
        }
        let mut place = entry.map.clone();
        place.steps.push(i::Step::Entry { key: Box::new(key) });
        place.steps.extend(steps.iter().cloned());
        Some(place)
    }

    /// Makes the last statement change the entry in its map (TYP5), when nothing else can see the map during the
    /// change. Then the value needs no copy.
    fn change_in_place(&mut self, entry: &Entry, out: &mut Vec<i::Stmt>) -> bool {
        let root = i::Root::Local(entry.local);
        let of_state = matches!(entry.map.root, i::Root::State(_));
        let shared = of_state || matches!(entry.map.steps.first(), Some(i::Step::Cell));
        // A `let` after the load holds a part of the change.
        let Some(at) = out.iter().rposition(|statement| match &statement.kind {
            i::StmtKind::Let { local, .. } => *local == entry.local,
            i::StmtKind::Assign { place, .. } => place.root == root && place.steps.is_empty(),
            _ => false,
        }) else {
            return false;
        };
        let (load, rest) = out[at..].split_first().expect("the load");
        let Some((change, between)) = rest.split_last() else {
            return false;
        };
        let is_load = |value: &i::Expr| {
            matches!(&value.kind, i::ExprKind::Call(call)
                if matches!(call.callee, i::Callee::Intrinsic(i::Intrinsic::MapGet)))
        };
        let again = match &load.kind {
            i::StmtKind::Let {
                local,
                init: Some(value),
            } if *local == entry.local && is_load(value) => false,
            i::StmtKind::Assign { place, value, .. } if place.root == root && is_load(value) => {
                true
            }
            _ => return false,
        };
        let (target, others) = match &change.kind {
            i::StmtKind::Assign {
                place,
                op: None,
                value,
                ..
            } => (place, vec![value]),
            i::StmtKind::Expr(value)
            | i::StmtKind::Let {
                init: Some(value), ..
            } => {
                let i::ExprKind::Call(call) = &value.kind else {
                    return false;
                };
                let Some(i::Arg::Mut(target, _)) = call.args.first() else {
                    return false;
                };
                // Code of the program could see a map that it shares.
                if shared && !matches!(call.callee, i::Callee::Intrinsic(_)) {
                    return false;
                }
                let mut others = Vec::new();
                for arg in &call.args[1..] {
                    match arg {
                        i::Arg::Value(value) => others.push(value),
                        i::Arg::Mut(..) => return false,
                    }
                }
                (target, others)
            }
            _ => return false,
        };
        let Some(place) = Self::in_entry(entry, target) else {
            return false;
        };
        let assigns = matches!(change.kind, i::StmtKind::Assign { .. });
        let changed = self
            .ctx
            .out
            .projected_type(self.locals[entry.local].ty, &target.steps);
        // TypeScript and Kotlin change only a value that they pass by itself.
        if target.steps.len() == 1 && (assigns || !self.ctx.out.passes_itself(changed)) {
            return false;
        }
        let mut reads = false;
        let mut free = true;
        for statement in between {
            let i::StmtKind::Let {
                init: Some(value), ..
            } = &statement.kind
            else {
                return false;
            };
            i::walk::each_part(value, &mut |part| {
                reads |= matches!(&part.kind, i::ExprKind::Use { place, .. } if place.root == root);
                free &= !matches!(&part.kind, i::ExprKind::Call(call)
                    if call.args.iter().any(|arg| matches!(arg, i::Arg::Mut(..))));
            });
        }
        for value in others.into_iter().chain(target.indices()) {
            i::walk::each_part(value, &mut |part| {
                free &= !shared || !matches!(self.ctx.out.types[part.ty], i::Type::Fn { .. });
                match &part.kind {
                    i::ExprKind::Use { place, .. } => {
                        reads |= place.root == root;
                        free &= place.root != entry.map.root;
                    }
                    i::ExprKind::Call(call) => {
                        free &= !shared || matches!(call.callee, i::Callee::Intrinsic(_));
                        free &= !call.args.iter().any(
                            |arg| matches!(arg, i::Arg::Mut(place, _) if place.root == entry.map.root),
                        );
                    }
                    i::ExprKind::Await(_) | i::ExprKind::Spawn(_) | i::ExprKind::Foreign(_) => {
                        free &= !shared
                    }
                    _ => {}
                }
            });
        }
        if !free || reads && !assigns {
            return false;
        }
        let mut change = out.pop().expect("the change");
        if again || !reads {
            out.remove(at);
        }
        // What is left only reads the entry.
        self.locals[entry.local].changed = false;
        let target = match &mut change.kind {
            i::StmtKind::Assign { place, .. } => place,
            i::StmtKind::Expr(value)
            | i::StmtKind::Let {
                init: Some(value), ..
            } => {
                let i::ExprKind::Call(call) = &mut value.kind else {
                    unreachable!("a change")
                };
                let Some(i::Arg::Mut(target, _)) = call.args.first_mut() else {
                    unreachable!("a change")
                };
                target
            }
            _ => unreachable!("a change"),
        };
        *target = place;
        out.push(change);
        true
    }

    /// Writes the entries from `from` on back to their maps, the innermost map first.
    fn store_entries(&mut self, from: usize, out: &mut Vec<i::Stmt>) {
        for entry in self.entries.split_off(from).into_iter().rev() {
            if self.change_in_place(&entry, out) {
                continue;
            }
            let origin = self.locals[entry.local].origin;
            let ty = self.locals[entry.local].ty;
            let root = self.root_type(entry.map.root);
            let map = self.ctx.out.projected_type(root, &entry.map.steps);
            let i::Type::Map(_, want) = self.ctx.out.types[map] else {
                unreachable!("a map entry")
            };
            let i::Type::Optional(inner) = self.ctx.out.types[ty] else {
                unreachable!("the result of `get`")
            };
            let value = i::Expr {
                kind: i::ExprKind::Use {
                    place: i::Place {
                        root: i::Root::Local(entry.local),
                        steps: vec![i::Step::Unwrap { proved: false }],
                    },
                    how: i::Use::Store(if self.ctx.out.classes[inner] == i::TypeClass::Plain {
                        i::StoreMark::Plain
                    } else {
                        i::StoreMark::Move
                    }),
                },
                ty: inner,
                origin,
            };
            let value = self.hold(value, want, out);
            let void = self.primitive(i::Type::Void);
            out.push(stmt(
                i::StmtKind::Expr(i::Expr {
                    kind: i::ExprKind::call(call(
                        i::Callee::Intrinsic(i::Intrinsic::MapSet),
                        vec![
                            i::Arg::Mut(entry.map, i::MutPass::InPlace),
                            i::Arg::Value(entry.key),
                            i::Arg::Value(value),
                        ],
                        false,
                        false,
                    )),
                    ty: void,
                    origin,
                }),
                origin,
            ));
        }
    }

    /// The result of a call that changes its receiver, with the write back of the map entries around it.
    #[allow(clippy::too_many_arguments)]
    fn changed_result(
        &mut self,
        result: i::Expr,
        entries: usize,
        want: i::TypeId,
        store: bool,
        out: &mut Vec<i::Stmt>,
    ) -> i::Expr {
        if self.entries.len() == entries {
            return self.convert_and_store(result, want, store);
        }
        let origin = result.origin;
        self.load_entries(entries, out);
        if self.ctx.out.types[result.ty] == i::Type::Void {
            out.push(stmt(i::StmtKind::Expr(result), origin));
            self.store_entries(entries, out);
            return self.void_marker(want, origin);
        }
        let value = self.temp(result, out);
        self.store_entries(entries, out);
        self.convert_and_store(value, want, store)
    }

    fn project(
        &mut self,
        receiver: i::Expr,
        index: u32,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) -> i::Expr {
        self.project_step(receiver, i::Step::Field(index), out, origin)
    }
    fn project_step(
        &mut self,
        receiver: i::Expr,
        step: i::Step,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) -> i::Expr {
        let receiver = if matches!(receiver.kind, i::ExprKind::Use { .. }) {
            receiver
        } else {
            self.temp(receiver, out)
        };
        if matches!(step, i::Step::Field(_) | i::Step::Payload { .. }) {
            self.ctx.out.materialize_record_fields(receiver.ty);
        }
        let ty = self
            .ctx
            .out
            .projected_type(receiver.ty, std::slice::from_ref(&step));
        let i::ExprKind::Use { mut place, .. } = receiver.kind else {
            unreachable!()
        };
        place.steps.push(step);
        i::Expr {
            kind: i::ExprKind::Use {
                place,
                how: i::Use::Read,
            },
            ty,
            origin,
        }
    }

    /// The call that a task runs: each argument is a value of its own, because the body starts later (ASY5).
    /// Waits for a call in a statement of its own, and gives the result.
    fn waited_value(
        &mut self,
        call: i::Expr,
        ty: i::TypeId,
        store: bool,
        out: &mut Vec<i::Stmt>,
    ) -> i::Expr {
        self.waits = true;
        let origin = call.origin;
        let value = i::Expr {
            ty: call.ty,
            origin,
            kind: i::ExprKind::Await(Box::new(call)),
        };
        match self.ctx.out.types[value.ty] {
            i::Type::Void => {
                out.push(stmt(i::StmtKind::Expr(value), origin));
                self.void_marker(ty, origin)
            }
            i::Type::Never => value,
            _ => {
                let value = self.field_value(value, out);
                if value.ty == ty && store {
                    value
                } else {
                    self.convert_and_store(value, ty, store)
                }
            }
        }
    }

    fn spawned_call(&mut self, value: &mut i::Expr, out: &mut Vec<i::Stmt>) {
        let i::ExprKind::Call(invocation) = &mut value.kind else {
            unreachable!("a task runs a call")
        };
        if let i::Callee::Local(local) = &mut invocation.callee {
            let function = self.store(self.read(*local, value.origin));
            *local = lambda::temp_local(&self.temp(function, out));
        }
        for argument in &mut invocation.args {
            let i::Arg::Value(argument) = argument else {
                unreachable!("a task holds no `&`")
            };
            if !matches!(argument.kind, i::ExprKind::Lit(_)) {
                let owned = self.store(argument.clone());
                *argument = self.temp(owned, out);
            }
        }
    }

    fn field_value(&mut self, value: i::Expr, out: &mut Vec<i::Stmt>) -> i::Expr {
        let mut value = self.temp(value, out);
        let i::ExprKind::Use { how, .. } = &mut value.kind else {
            unreachable!()
        };
        *how = i::Use::Store(if self.ctx.out.classes[value.ty] == i::TypeClass::Plain {
            i::StoreMark::Plain
        } else {
            i::StoreMark::Move
        });
        value
    }

    fn record(
        &mut self,
        parts: Vec<h::RecordPart>,
        ty: i::TypeId,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) -> i::Expr {
        self.ctx.out.materialize_record_fields(ty);
        let declarations = self
            .ctx
            .out
            .record_fields(ty)
            .expect("checked record constructor")
            .into_iter()
            .map(|field| i::FieldDecl {
                name: field.name.clone(),
                ty: field.ty,
                optional: field.optional,
                default: None,
                indirect: field.indirect,
            })
            .collect::<Vec<_>>();
        let ids: FxHashMap<_, _> = declarations
            .iter()
            .enumerate()
            .map(|(index, field)| {
                let i::Name::User(name) = &field.name else {
                    unreachable!("source record field")
                };
                (name.as_ref(), index)
            })
            .collect();
        let mut last = vec![None; declarations.len()];
        let mut spread_fields = FxHashMap::default();
        for (part_index, part) in parts.iter().enumerate() {
            match part {
                h::RecordPart::Field { name, .. } => {
                    last[ids[self.ctx.hir.names.name(*name)]] = Some(part_index)
                }
                h::RecordPart::Spread(value) => {
                    let source_ty = self.ctx.type_ids[self.typed.exprs[*value].index()];
                    self.ctx.out.materialize_record_fields(source_ty);
                    let fields: Vec<_> = self
                        .ctx
                        .out
                        .record_fields(source_ty)
                        .expect("record spread")
                        .iter()
                        .enumerate()
                        .filter_map(|(source_index, field)| {
                            let i::Name::User(name) = &field.name else {
                                unreachable!()
                            };
                            ids.get(name.as_ref())
                                .map(|&destination| (source_index as u32, destination))
                        })
                        .collect();
                    for &(_, destination) in &fields {
                        last[destination] = Some(part_index);
                    }
                    spread_fields.insert(*value, fields);
                }
                h::RecordPart::Shorthand(_) => unreachable!("builder expands shorthand names"),
            }
        }
        let mut fields = Vec::new();
        for (part_index, part) in parts.into_iter().enumerate() {
            match part {
                h::RecordPart::Field { name, value, .. } => {
                    let index = ids[self.ctx.hir.names.name(name)];
                    let value = self.expr(value, out, true);
                    let value = self.field_value(value, out);
                    fields.push(i::FieldInit {
                        field: index as u32,
                        value,
                        from: i::FieldFrom::Written,
                    });
                }
                h::RecordPart::Spread(value) => {
                    let receiver = self.expr(value, out, false);
                    let receiver = if matches!(receiver.kind, i::ExprKind::Use { .. }) {
                        receiver
                    } else {
                        self.temp(receiver, out)
                    };
                    for &(source, destination) in &spread_fields[&value] {
                        if last[destination] != Some(part_index) {
                            continue;
                        }
                        let value = self.project(receiver.clone(), source, out, origin);
                        let value =
                            self.convert_and_store(value, declarations[destination].ty, true);
                        let value = self.field_value(value, out);
                        fields.push(i::FieldInit {
                            field: destination as u32,
                            value,
                            from: i::FieldFrom::Spread,
                        });
                    }
                }
                h::RecordPart::Shorthand(_) => unreachable!(),
            }
        }
        let (type_params, type_args) = match &self.ctx.out.types[ty] {
            i::Type::Named { decl, args } => {
                (self.ctx.out.decls[*decl].type_params.clone(), args.clone())
            }
            _ => Default::default(),
        };
        for (index, declaration) in declarations.iter().enumerate() {
            if last[index].is_some() {
                continue;
            }
            let default = self
                .ctx
                .out
                .record_field(ty, index)
                .expect("record field")
                .default
                .cloned();
            let from = if default.is_some() {
                i::FieldFrom::Default
            } else {
                i::FieldFrom::Absent
            };
            let mut value = match default {
                Some(i::FieldDefault::Constant(mut value)) => {
                    value.ty = self.ctx.subst(value.ty, &type_args);
                    value
                }
                Some(i::FieldDefault::Hidden(reference)) => {
                    let codecs = self.codec_args(&type_params, &type_args, out, origin);
                    let mut invocation = call(i::Callee::Fn(reference), codecs, false, false);
                    invocation.type_args = type_args.clone();
                    invocation.hidden = self.ctx.hidden_arguments(&type_params, &type_args);
                    i::Expr {
                        kind: i::ExprKind::call(invocation),
                        ty: declaration.ty,
                        origin,
                    }
                }
                None => {
                    assert!(matches!(
                        self.ctx.out.types[declaration.ty],
                        i::Type::Optional(_)
                    ));
                    i::Expr {
                        kind: i::ExprKind::Lit(i::Lit::Null),
                        ty: declaration.ty,
                        origin,
                    }
                }
            };
            value.origin = i::Origin::Made(origin_span(origin));
            let value = self.field_value(value, out);
            fields.push(i::FieldInit {
                field: index as u32,
                value,
                from,
            });
        }
        i::Expr {
            kind: i::ExprKind::Record { ty, fields },
            ty,
            origin,
        }
    }
    fn prepare_state_store(&self, target: &i::Place, out: &mut Vec<i::Stmt>, origin: i::Origin) {
        let i::Root::State(item) = target.root else {
            return;
        };
        let (ty, lazy) = match item {
            i::ItemRef::Own(id) => {
                let def = *self
                    .ctx
                    .own
                    .iter()
                    .find(|(_, item)| **item == id)
                    .expect("own state definition")
                    .0;
                let (item, _) = self
                    .ctx
                    .hir
                    .items
                    .iter()
                    .find(|(_, item)| item.decl == Some(def.decl))
                    .expect("state HIR item");
                (
                    self.ctx.type_ids[self.ctx.types.items[item].index()],
                    !plain_binding(
                        self.ctx.hir,
                        self.ctx.facts,
                        &self.ctx.hir.items[item],
                        Some(def),
                    ),
                )
            }
            i::ItemRef::Other(id) => {
                let i::OtherKind::State { ty, constant, .. } = self.ctx.out.others[id].kind else {
                    unreachable!()
                };
                (ty, !constant)
            }
        };
        if lazy {
            out.push(stmt(
                i::StmtKind::Expr(i::Expr {
                    kind: i::ExprKind::Use {
                        place: i::Place {
                            root: target.root,
                            steps: Vec::new(),
                        },
                        how: i::Use::Read,
                    },
                    ty,
                    origin,
                }),
                origin,
            ));
        }
    }
    fn assignment_read(
        &mut self,
        source: h::ExprId,
        target: &i::Place,
        out: &mut Vec<i::Stmt>,
    ) -> i::Expr {
        if target.indices().next().is_none()
            && !self
                .entries
                .iter()
                .any(|entry| target.root == i::Root::Local(entry.local))
        {
            return self.expr(source, out, false);
        }
        i::Expr {
            kind: i::ExprKind::Use {
                place: target.clone(),
                how: i::Use::Read,
            },
            ty: self.ctx.type_ids[self.typed.exprs[source].index()],
            origin: i::Origin::Source(self.spans.exprs[source]),
        }
    }
    fn store_assignment(
        &mut self,
        source: h::ExprId,
        mut target: i::Place,
        mut value: i::Expr,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) {
        if self.ctx.out.types[value.ty] == i::Type::Never {
            out.push(stmt(i::StmtKind::Expr(value), origin));
            return;
        }
        self.payload_copy_sites(source);
        if target
            .steps
            .iter()
            .any(|step| matches!(step, i::Step::Unwrap { .. } | i::Step::Index { .. }))
        {
            // VAL12: the complete value, including operation checks, precedes the store checks.
            value = self.temp(value, out);
            if matches!(target.steps.last(), Some(i::Step::Unwrap { .. })) {
                let ty = self.ctx.type_ids[self.typed.exprs[source].index()];
                let read = i::Expr {
                    kind: i::ExprKind::Use {
                        place: target.clone(),
                        how: i::Use::Read,
                    },
                    ty,
                    origin: i::Origin::Source(self.spans.exprs[source]),
                };
                let check_origin = read.origin;
                out.push(stmt(i::StmtKind::Drop(read), check_origin));
                target.steps.pop();
            }
        }
        // A remaining checked projection belongs to the complete source place,
        // just as a read of that place does; the RHS keeps its own expression map.
        let store_origin = if target.steps.iter().any(|step| {
            matches!(
                step,
                i::Step::Unwrap { proved: false } | i::Step::Index { .. }
            )
        }) {
            i::Origin::Source(self.spans.exprs[source])
        } else {
            origin
        };
        out.push(stmt(
            i::StmtKind::Assign {
                place: target,
                op: None,
                value,
                mark: mark(false, false),
                scratch: i::Scratch::default(),
            },
            store_origin,
        ));
    }
    /// A range as a value. A function of its own: each frame of `target_expr` pays for what stands there.
    fn range_value(
        &mut self,
        from: h::ExprId,
        to: h::ExprId,
        closed: bool,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) -> i::ExprKind {
        let from = self.expr(from, out, false);
        let from = if simple(&from) {
            from
        } else {
            self.temp(from, out)
        };
        let to = self.expr(to, out, false);
        let closed = i::Expr {
            kind: i::ExprKind::Lit(i::Lit::Bool(closed)),
            ty: self.primitive(i::Type::Bool),
            origin,
        };
        i::ExprKind::call(call(
            i::Callee::Intrinsic(i::Intrinsic::RangeNew),
            [from, to, closed].map(i::Arg::Value).into(),
            false,
            false,
        ))
    }
    /// `index` is the name of the index in `for (const [i, x] of xs.entries())`: a counter gives it, so the loop
    /// makes no list of the pairs.
    fn array_each(
        &mut self,
        label: Option<Symbol>,
        (index, pat): (Option<h::PatId>, h::PatId),
        source: i::Expr,
        body: &[h::StmtId],
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) {
        // The plain form consumes an independent snapshot. Ownership analysis
        // can later retain a view when the loop cannot change its source.
        let (source, element) = match self.ctx.out.types[source.ty] {
            i::Type::Array(element) => (self.temp(source, out), element),
            i::Type::String => {
                self.unshadow_source(&source);
                let source = if simple(&source) {
                    source
                } else {
                    let ty = source.ty;
                    let init = self.store(source);
                    self.hold_as(init, ty, i::TempPrefix::S, out)
                };
                (source, self.primitive(i::Type::Char))
            }
            // No part of a range can change, so the loop reads it in place.
            i::Type::Range => (source, self.primitive(i::Type::Int)),
            _ => unreachable!("checked array iteration"),
        };
        let binding = if let h::Pat::Bind(local) = self.body.pats[pat] {
            let local = self.local(local);
            self.locals[local].kind = i::LocalKind::LoopVar;
            self.locals[local].counter = None;
            local
        } else {
            self.temps += 1;
            self.locals.push(i::Local {
                name: i::Name::Temp {
                    prefix: i::TempPrefix::T,
                    n: self.temps,
                },
                ty: element,
                kind: i::LocalKind::LoopVar,
                repr: i::LocalRepr::Plain,
                changed: false,
                unused: false,
                counter: None,
                origin: i::Origin::Made(origin_span(origin)),
            })
        };
        let counter = index.map(|index| (index, self.counting(out, origin)));
        let label_id = self.label(label);
        self.loop_labels.push((label, label_id));
        let before = self.in_loop;
        self.in_loop = true;
        let mut stmts = Vec::new();
        if let Some((index, count)) = counter {
            self.bind_pattern(index, self.read(count, origin), &mut stmts, origin);
            stmts.push(self.step(count, i::BinOp::Add, origin));
        }
        if !matches!(self.body.pats[pat], h::Pat::Bind(_)) {
            self.bind_pattern(pat, self.read(binding, origin), &mut stmts, origin);
        }
        self.block(body, &mut stmts);
        self.in_loop = before;
        let label_id = self.loop_labels.pop().expect("loop frame").1;
        out.push(stmt(
            i::StmtKind::ForEach {
                label: label_id,
                binding: i::LoopBinding::One(binding),
                over: source,
                kind: i::LoopKind::Consume,
                body: i::Block { stmts },
                scratch: i::Scratch::default(),
            },
            origin,
        ));
    }
    #[allow(clippy::too_many_arguments)]
    fn mutable_array_each(
        &mut self,
        label: Option<Symbol>,
        pat: h::PatId,
        (over, source): (h::ExprId, i::Expr),
        (entries, whole): (usize, Option<LoopCopy>),
        body: &[h::StmtId],
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) {
        let h::Pat::Bind(local) = self.body.pats[pat] else {
            unreachable!("checked mutable loop name")
        };
        let local = self.local(local);
        self.locals[local].kind = i::LocalKind::LoopVar;
        self.locals[local].counter = None;
        self.unshadow_source(&source);
        let (source, copy) = if self.entries.len() > entries {
            let entries = self.entries.split_off(entries);
            (source, Some(LoopCopy::Entries(entries)))
        } else if whole.is_some() {
            (source, None)
        } else {
            self.copied_source(over, source, out)
        };
        let label_id = self.label(label);
        self.loop_labels.push((label, label_id));
        let before = self.in_loop;
        self.in_loop = true;
        let mut stmts = Vec::new();
        let outer = self.copied_loops.len();
        let copies: Vec<_> = whole.into_iter().chain(copy).collect();
        let depth = self.loop_labels.len() - 1;
        (self.copied_loops).extend(copies.iter().map(|copy| (depth, copy.clone())));
        self.block(body, &mut stmts);
        self.copied_loops.truncate(outer);
        self.in_loop = before;
        let label_id = self.loop_labels.pop().expect("loop frame").1;
        out.push(stmt(
            i::StmtKind::ForEach {
                label: label_id,
                binding: i::LoopBinding::One(local),
                over: source,
                kind: i::LoopKind::Mut(i::MutPass::InPlace),
                body: i::Block { stmts },
                scratch: i::Scratch::default(),
            },
            origin,
        ));
        for copy in copies.into_iter().rev() {
            self.store_copy(copy, out);
        }
    }
    /// What an `&` loop walks: a copy of a shared variable that the body may reach, or the place
    /// itself (values-and-ownership 9.8).
    fn copied_source(
        &mut self,
        over: h::ExprId,
        source: i::Expr,
        out: &mut Vec<i::Stmt>,
    ) -> (i::Expr, Option<LoopCopy>) {
        if !self.copies_in_and_out(over) {
            return (source, None);
        }
        let i::ExprKind::Use { place, .. } = &source.kind else {
            unreachable!("the place of an `&` loop")
        };
        let mut place = place.clone();
        let held = self.temp(source, out);
        store_whole(&mut place);
        (held.clone(), Some(LoopCopy::Variable { place, held }))
    }
    fn store_copy(&mut self, copy: LoopCopy, out: &mut Vec<i::Stmt>) {
        match copy {
            LoopCopy::Entries(entries) => {
                let from = self.entries.len();
                self.entries.extend(entries);
                self.store_entries(from, out);
            }
            LoopCopy::Variable { place, held } => {
                let origin = held.origin;
                out.push(self.store_back(place, held, origin));
            }
        }
    }
    /// What a loop walks: a new `Map()` or `Set()` goes to a variable, which gives it its type.
    fn typed_source(&mut self, source: i::Expr, out: &mut Vec<i::Stmt>) -> i::Expr {
        // The plain form walks a copy of a map whose entries can change in place, as `array_each` does.
        let entries = matches!(self.ctx.out.types[source.ty], i::Type::Map(_, value) if self.ctx.out.needs_value_copy(value));
        match entries || empty_collection(&source) {
            true => self.temp(source, out),
            false => source,
        }
    }
    /// Moves the variable that holds a copy back to its place.
    fn store_back(&self, place: i::Place, held: i::Expr, origin: i::Origin) -> i::Stmt {
        let i::ExprKind::Use { place: from, .. } = held.kind else {
            unreachable!("a temporary")
        };
        let mark = if self.ctx.out.classes[held.ty] == i::TypeClass::Plain {
            i::StoreMark::Plain
        } else {
            i::StoreMark::Move
        };
        let value = equality::expr(
            i::ExprKind::Use {
                place: from,
                how: i::Use::Store(mark),
            },
            held.ty,
            origin,
        );
        stmt(
            i::StmtKind::Assign {
                place,
                op: None,
                value,
                mark: self::mark(false, false),
                scratch: i::Scratch::default(),
            },
            origin,
        )
    }
    /// Stores back the copies of the loops from `depth` on that an exit leaves. The value of the
    /// exit comes first.
    fn leave_copied_loops(
        &mut self,
        depth: usize,
        value: Option<i::Expr>,
        out: &mut Vec<i::Stmt>,
    ) -> Option<i::Expr> {
        let back: Vec<_> = self
            .copied_loops
            .iter()
            .rev()
            .filter(|(at, _)| *at >= depth)
            .map(|(_, copy)| copy.clone())
            .collect();
        if back.is_empty() {
            return value;
        }
        let value = value.map(|value| {
            let held = self.temp(value, out);
            self.store(held)
        });
        for copy in back {
            self.store_copy(copy, out);
        }
        value
    }
    /// The label of a `break` or a `continue`, after the copies of the loops that it leaves.
    fn loop_exit(&mut self, name: Option<Symbol>, out: &mut Vec<i::Stmt>) -> Option<i::LabelId> {
        let name = name?;
        let at = self
            .loop_labels
            .iter()
            .rposition(|(label, _)| *label == Some(name))?;
        self.leave_copied_loops(at + 1, None, out);
        self.loop_labels[at].1
    }
    /// Leaves the function, or the lambda that is written in place, with the error of `value`. The copies of
    /// the loops around the `try` are stored back first.
    fn return_error(
        &mut self,
        value: i::Expr,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) -> i::Expr {
        let held = self.temp(value, out);
        let i::Type::Named { args, .. } = &self.ctx.out.types[held.ty] else {
            unreachable!("checked try operand")
        };
        let error = equality::project(
            held.clone(),
            i::Step::Payload {
                variant: 1,
                field: 0,
            },
            args[1],
        );
        let error = self.store(error);
        let result = self.result.expect("try inside function");
        let returned = equality::expr(
            i::ExprKind::Variant {
                ty: result,
                variant: 1,
                payload: vec![error],
            },
            result,
            origin,
        );
        let mut stmts = Vec::new();
        let returned = self.leave_copied_loops(0, Some(returned), &mut stmts);
        let leave = if self.inline.is_some() {
            i::StmtKind::Break(Some(self.inline_return(returned, &mut stmts, origin)))
        } else {
            i::StmtKind::Return(returned)
        };
        stmts.push(stmt(leave, origin));
        out.push(stmt(
            i::StmtKind::If {
                cond: equality::variant_test(held.clone(), 1, origin),
                then: i::Block { stmts },
                els: i::Block::default(),
            },
            origin,
        ));
        self.store(held)
    }
    fn iteration_counter(&mut self, origin: i::Origin) -> i::LocalId {
        self.temps += 1;
        let int = self.primitive(i::Type::Int);
        self.locals.push(i::Local {
            name: i::Name::Temp {
                prefix: i::TempPrefix::I,
                n: self.temps,
            },
            ty: int,
            kind: i::LocalKind::LoopVar,
            repr: i::LocalRepr::Plain,
            changed: false,
            unused: false,
            counter: Some(i::CounterMark::Counter64),
            origin,
        })
    }
    fn bind_pattern(
        &mut self,
        pat: h::PatId,
        value: i::Expr,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) {
        match self.body.pats[pat].clone() {
            h::Pat::Bind(local) => {
                let cell = self.cells.contains(&local);
                let local = self.local(local);
                if self.locals[local].kind == i::LocalKind::LoopVar {
                    self.locals[local].kind = i::LocalKind::Const;
                    self.locals[local].counter = None;
                }
                let mut value = self.store(value);
                if cell {
                    value = i::Expr {
                        kind: i::ExprKind::call(call(
                            i::Callee::Intrinsic(i::Intrinsic::CellNew),
                            vec![i::Arg::Value(value)],
                            false,
                            false,
                        )),
                        ty: self.locals[local].ty,
                        origin,
                    };
                }
                out.push(stmt(
                    i::StmtKind::Let {
                        local,
                        init: Some(value),
                    },
                    origin,
                ));
            }
            h::Pat::Wild => out.extend(dropped(value, origin)),
            h::Pat::Tuple(parts) => {
                let value = if stable_read(&value) {
                    value
                } else {
                    self.temp(value, out)
                };
                for (index, part) in parts.into_iter().enumerate() {
                    let part_value =
                        self.project_step(value.clone(), i::Step::Elem(index as u32), out, origin);
                    self.bind_pattern(part, part_value, out, origin);
                }
            }
            h::Pat::Record(parts) => {
                self.ctx.out.materialize_record_fields(value.ty);
                let value = if stable_read(&value) {
                    value
                } else {
                    self.temp(value, out)
                };
                for (name, part) in parts {
                    let field_name = i::Name::User(self.ctx.hir.names.name(name).into());
                    let index = self
                        .ctx
                        .out
                        .record_fields(value.ty)
                        .expect("record binding")
                        .iter()
                        .position(|field| *field.name == field_name)
                        .expect("checked record field");
                    let field =
                        self.project_step(value.clone(), i::Step::Field(index as u32), out, origin);
                    self.bind_pattern(part, field, out, origin);
                }
            }
            _ => unreachable!("checked binding pattern"),
        }
    }

    fn expression_statement(&mut self, expr: h::ExprId, out: &mut Vec<i::Stmt>, origin: i::Origin) {
        if self.typed.chains[expr].is_some()
            && self.ctx.types.types[self.typed.exprs[expr]] == h::TypeData::Void
        {
            if let Some(value) = self.chain_expr(expr, out)
                && !lambda::is_void_marker(&value)
            {
                out.push(stmt(i::StmtKind::Expr(value), origin));
            }
            return;
        }
        match self.body.exprs[expr].clone() {
            h::Expr::Match { on, arms } => self.match_statement(expr, on, arms, out, origin),
            h::Expr::Return(value) => {
                let value = value.map(|id| self.expr(id, out, true));
                let value = self.leave_copied_loops(0, value, out);
                let leave = if self.inline.is_some() {
                    i::StmtKind::Break(Some(self.inline_return(value, out, origin)))
                } else {
                    i::StmtKind::Return(value)
                };
                out.push(stmt(leave, origin));
            }
            h::Expr::Break(name) | h::Expr::Continue(name) => {
                let label = self.loop_exit(name, out);
                out.push(stmt(
                    if matches!(self.body.exprs[expr], h::Expr::Break(_)) {
                        i::StmtKind::Break(label)
                    } else {
                        i::StmtKind::Continue(label)
                    },
                    origin,
                ));
            }
            h::Expr::Block(stmts) => {
                let mut block = Vec::new();
                self.block(&stmts, &mut block);
                out.push(stmt(i::StmtKind::Scope(i::Block { stmts: block }), origin));
            }
            _ => {
                let value = self.expr(expr, out, false);
                let assertion_marker = lambda::is_void_marker(&value)
                    || self.direct_test
                        && matches!(&value.kind,
                    i::ExprKind::Call(invocation) if matches!(invocation.callee, i::Callee::Intrinsic(i::Intrinsic::CoreAssert))
                        && matches!(invocation.args.as_slice(), [i::Arg::Value(i::Expr { kind: i::ExprKind::Lit(i::Lit::Bool(true)), .. })]));
                if !assertion_marker {
                    out.push(stmt(i::StmtKind::Expr(value), origin));
                }
            }
        }
    }
    fn statement(&mut self, id: h::StmtId, out: &mut Vec<i::Stmt>) {
        let origin = i::Origin::Source(self.spans.stmts[id]);
        match self.body.stmts[id].clone() {
            h::Stmt::Bind { pat, init, .. } => {
                if matches!(self.body.exprs[init], h::Expr::Lambda { .. })
                    && !self.typed.lambda_values.contains(&init)
                    && matches!(self.body.pats[pat], h::Pat::Bind(local) if self.local_ids[local.index()].is_none())
                {
                    self.snapshot_captures(init, out, origin);
                    return;
                }
                let value = self.expr(init, out, true);
                self.bind_pattern(pat, value, out, origin);
            }
            h::Stmt::Assign { place, value, .. }
                if matches!(
                    self.body.exprs[place],
                    h::Expr::Member { .. } | h::Expr::Index { .. }
                ) && self.is_foreign(place) =>
            {
                self.foreign_assignment(place, value, out, origin);
            }
            h::Stmt::Assign { place, op, value } => {
                let entries = self.entries.len();
                let target = self.place(place, out);
                if op.is_some() {
                    self.load_entries(entries, out);
                }
                if op.is_none() {
                    self.prepare_state_store(&target, out, origin);
                }
                if op == Some(h::BinOp::Coalesce) {
                    let old = self.assignment_read(place, &target, out);
                    let boolean = self.primitive(i::Type::Bool);
                    let null = i::Expr {
                        kind: i::ExprKind::Lit(i::Lit::Null),
                        ty: old.ty,
                        origin,
                    };
                    let cond = i::Expr {
                        kind: i::ExprKind::Binary {
                            op: i::BinOp::Eq,
                            lhs: Box::new(old),
                            rhs: Box::new(null),
                            mark: mark(false, false),
                            scratch: i::Scratch::default(),
                        },
                        ty: boolean,
                        origin,
                    };
                    let mut branch = Vec::new();
                    let value = self.expr(value, &mut branch, true);
                    self.load_entries(entries, &mut branch);
                    self.store_assignment(place, target, value, &mut branch, origin);
                    self.store_entries(entries, &mut branch);
                    out.push(stmt(
                        i::StmtKind::If {
                            cond,
                            then: i::Block { stmts: branch },
                            els: i::Block::default(),
                        },
                        origin,
                    ));
                    return;
                }
                let old = if op.is_some() {
                    let expr = self.assignment_read(place, &target, out);
                    Some(self.temp(expr, out))
                } else {
                    None
                };
                let mut value = self.expr(value, out, true);
                if self.ctx.out.types[value.ty] == i::Type::Never {
                    self.entries.truncate(entries);
                    out.push(stmt(i::StmtKind::Expr(value), origin));
                    return;
                }
                if let Some(op) = op {
                    let lhs = old.expect("compound assignment has its old value");
                    let ty = lhs.ty;
                    let zero = fixed_divisor(&self.ctx.out.types[ty], &value);
                    value = i::Expr {
                        kind: i::ExprKind::Binary {
                            op: binary(op),
                            lhs: Box::new(lhs),
                            rhs: Box::new(value),
                            mark: mark(
                                self.ctx.out.types[ty] == i::Type::Int,
                                op == h::BinOp::Rem
                                    && (self.ctx.out.types[ty] == i::Type::Int || zero),
                            ),
                            scratch: i::Scratch::default(),
                        },
                        ty,
                        origin,
                    };
                }
                if self.entries.len() > entries {
                    value = self.temp(value, out);
                    self.load_entries(entries, out);
                }
                self.store_assignment(place, target, value, out, origin);
                self.store_entries(entries, out);
            }
            h::Stmt::Step { place, up } => {
                let entries = self.entries.len();
                let target = self.place(place, out);
                self.load_entries(entries, out);
                let lhs = self.assignment_read(place, &target, out);
                let ty = lhs.ty;
                let rhs = i::Expr {
                    kind: i::ExprKind::Lit(
                        if matches!(
                            self.ctx.out.types[ty],
                            i::Type::Float | i::Type::Fixed(canoa_base::Fixed::F32)
                        ) {
                            i::Lit::Float(1.0)
                        } else {
                            i::Lit::Int(1)
                        },
                    ),
                    ty,
                    origin,
                };
                let value = i::Expr {
                    kind: i::ExprKind::Binary {
                        op: if up { i::BinOp::Add } else { i::BinOp::Sub },
                        lhs: Box::new(lhs),
                        rhs: Box::new(rhs),
                        mark: mark(self.ctx.out.types[ty] == i::Type::Int, false),
                        scratch: i::Scratch::default(),
                    },
                    ty,
                    origin,
                };
                self.store_assignment(place, target, value, out, origin);
                self.store_entries(entries, out);
            }
            h::Stmt::Drop(id) => {
                let value = self.expr(id, out, false);
                out.extend(dropped(value, origin));
            }
            h::Stmt::Expr(expr) => self.expression_statement(expr, out, origin),
            h::Stmt::If {
                cond,
                then,
                otherwise,
            } => {
                let cond = self.source_condition(cond);
                let mut a = Vec::new();
                self.block(&then, &mut a);
                let mut b = Vec::new();
                if let Some(els) = otherwise {
                    self.block(&els, &mut b);
                }
                self.condition_branch(
                    cond,
                    i::Block { stmts: a },
                    i::Block { stmts: b },
                    out,
                    origin,
                );
            }
            h::Stmt::While { label, cond, body } => {
                let before = self.in_loop;
                self.in_loop = true;
                let mut source_condition = self.source_condition(cond);
                let structured = source_condition.structured();
                if structured {
                    self.condition_header_jumps(&mut source_condition);
                }
                let mut condition = Vec::new();
                let mut cond = if structured {
                    self.condition_branch(
                        source_condition,
                        i::Block::default(),
                        i::Block {
                            stmts: vec![stmt(i::StmtKind::Break(None), origin)],
                        },
                        &mut condition,
                        origin,
                    );
                    i::Expr {
                        kind: i::ExprKind::Lit(i::Lit::Bool(true)),
                        ty: self.primitive(i::Type::Bool),
                        origin,
                    }
                } else {
                    self.condition_expr(source_condition, &mut condition)
                };
                condition.push(stmt(i::StmtKind::Drop(cond), origin));
                let mut header = i::Block { stmts: condition };
                if !structured {
                    crate::matching::header_jumps(&mut header, &mut |label| {
                        if label.is_none() {
                            let frame =
                                self.loop_labels.last_mut().expect("checked enclosing loop");
                            *label = Some(*frame.1.get_or_insert_with(|| {
                                self.labels
                                    .push(i::Name::Label(self.labels.len() as u32 + 1))
                            }));
                        }
                    });
                }
                let i::StmtKind::Drop(value) = header.stmts.pop().expect("condition").kind else {
                    unreachable!()
                };
                cond = value;
                let mut condition = header.stmts;
                let label_id = self.label(label);
                self.loop_labels.push((label, label_id));

                let has_prefix = !condition.is_empty();
                let mut stmts = Vec::new();
                if has_prefix {
                    stmts.append(&mut condition);
                }
                if has_prefix && !structured {
                    let ty = self.primitive(i::Type::Bool);
                    let not = i::Expr {
                        kind: i::ExprKind::Unary {
                            op: i::UnOp::Not,
                            operand: Box::new(cond.clone()),
                            mark: mark(false, false),
                            scratch: i::Scratch::default(),
                        },
                        ty,
                        origin,
                    };
                    stmts.push(stmt(
                        i::StmtKind::If {
                            cond: not,
                            then: i::Block {
                                stmts: vec![stmt(i::StmtKind::Break(None), origin)],
                            },
                            els: i::Block::default(),
                        },
                        origin,
                    ));
                }
                self.block(&body, &mut stmts);
                self.in_loop = before;
                let label_id = self.loop_labels.pop().expect("loop frame").1;
                let cond = if has_prefix {
                    i::Expr {
                        kind: i::ExprKind::Lit(i::Lit::Bool(true)),
                        ty: self.primitive(i::Type::Bool),
                        origin,
                    }
                } else {
                    cond
                };
                out.push(stmt(
                    i::StmtKind::While {
                        label: label_id,
                        cond,
                        body: i::Block { stmts },
                    },
                    origin,
                ));
            }
            h::Stmt::For {
                label,
                pat,
                over,
                body,
                in_place,
            } => {
                let entries = self.entries.len();
                let mut whole = None;
                let (from, to, closed, counter) = if let h::Expr::Range { from, to, closed } =
                    self.body.exprs[over]
                {
                    let from = self.expr(from, out, false);
                    let from = if simple(&from) {
                        from
                    } else {
                        self.temp(from, out)
                    };
                    let to = self.expr(to, out, false);
                    let to = if simple(&to) { to } else { self.temp(to, out) };
                    let counter = if let h::Pat::Bind(local) = self.body.pats[pat] {
                        self.local(local)
                    } else {
                        self.iteration_counter(origin)
                    };
                    (from, to, closed, counter)
                } else {
                    let mut source = if in_place {
                        self.payload_copy_sites(over);
                        let mut place = self.place(over, out);
                        whole = self.whole_value(over, entries, &mut place, out);
                        self.load_entries(entries, out);
                        if self.typed.narrowed[over] {
                            push_unwrap(&mut place, true);
                        }
                        i::Expr {
                            kind: i::ExprKind::Use {
                                place,
                                how: i::Use::Read,
                            },
                            ty: self.ctx.type_ids[self.typed.exprs[over].index()],
                            origin,
                        }
                    } else {
                        self.expr(over, out, false)
                    };
                    if self.ctx.out.types[source.ty] == i::Type::Never {
                        // A nonreturning source never initializes its loop binding.
                        // A nonempty body is already rejected as unreachable.
                        if let h::Pat::Bind(local) = self.body.pats[pat] {
                            let local = self.local(local);
                            self.locals[local].kind = i::LocalKind::Const;
                            self.locals[local].counter = None;
                            out.push(stmt(
                                i::StmtKind::Scope(i::Block {
                                    stmts: vec![stmt(
                                        i::StmtKind::Let { local, init: None },
                                        origin,
                                    )],
                                }),
                                origin,
                            ));
                        }
                        let kind = match source.kind {
                            i::ExprKind::Exit(i::Exit::Return(value)) => {
                                i::StmtKind::Return(value.map(|value| *value))
                            }
                            i::ExprKind::Exit(i::Exit::Break(label)) => i::StmtKind::Break(label),
                            i::ExprKind::Exit(i::Exit::Continue(label)) => {
                                i::StmtKind::Continue(label)
                            }
                            _ => i::StmtKind::Expr(source),
                        };
                        out.push(stmt(kind, origin));
                        return;
                    }
                    if !in_place {
                        // `xs.entries()` in the head walks `xs`.
                        if let h::Pat::Tuple(parts) = &self.body.pats[pat]
                            && let [index, element] = parts[..]
                            && let i::ExprKind::Call(call) = &mut source.kind
                            && matches!(
                                call.callee,
                                i::Callee::Intrinsic(i::Intrinsic::ArrayEntries)
                            )
                            && let Some(i::Arg::Value(list)) = call.args.pop()
                        {
                            let index =
                                (!matches!(self.body.pats[index], h::Pat::Wild)).then_some(index);
                            self.array_each(label, (index, element), list, &body, out, origin);
                            return;
                        }
                        // `m.entries()` in the head walks the entries as `m` does.
                        let (source, listing) = match source.kind {
                            i::ExprKind::Call(mut call) if matches!(call.callee, i::Callee::Intrinsic(key) if i::is_listing(key)) =>
                            {
                                let Some(i::Arg::Value(map)) = call.args.pop() else {
                                    unreachable!("the receiver of a listing")
                                };
                                (map, Some((call.callee, source.ty)))
                            }
                            _ => (source, None),
                        };
                        let source = self.typed_source(source, out);
                        let source = match self.ctx.out.types[source.ty] {
                            _ if let Some((listing, ty)) = listing => i::Expr {
                                kind: i::ExprKind::call(call(
                                    listing,
                                    vec![i::Arg::Value(source)],
                                    false,
                                    false,
                                )),
                                ty,
                                origin: i::Origin::Made(origin_span(origin)),
                            },
                            i::Type::Map(k, v) => {
                                let pair = self.primitive(i::Type::Tuple(vec![k, v]));
                                let entries_ty = self.primitive(i::Type::Array(pair));
                                i::Expr {
                                    kind: i::ExprKind::call(call(
                                        i::Callee::Intrinsic(i::Intrinsic::MapEntries),
                                        vec![i::Arg::Value(source)],
                                        false,
                                        false,
                                    )),
                                    ty: entries_ty,
                                    origin: i::Origin::Made(origin_span(origin)),
                                }
                            }
                            i::Type::Set(elem) => {
                                let values_ty = self.primitive(i::Type::Array(elem));
                                i::Expr {
                                    kind: i::ExprKind::call(call(
                                        i::Callee::Intrinsic(i::Intrinsic::SetValues),
                                        vec![i::Arg::Value(source)],
                                        false,
                                        false,
                                    )),
                                    ty: values_ty,
                                    origin: i::Origin::Made(origin_span(origin)),
                                }
                            }
                            _ => source,
                        };
                        self.array_each(label, (None, pat), source, &body, out, origin);
                        return;
                    }
                    self.mutable_array_each(
                        label,
                        pat,
                        (over, source),
                        (entries, whole),
                        &body,
                        out,
                        origin,
                    );
                    return;
                };
                let label_id = self.label(label);
                self.loop_labels.push((label, label_id));
                let before = self.in_loop;
                self.in_loop = true;
                let mut stmts = Vec::new();
                self.block(&body, &mut stmts);
                self.in_loop = before;
                let label_id = self.loop_labels.pop().expect("loop frame").1;
                out.push(stmt(
                    i::StmtKind::ForRange {
                        label: label_id,
                        counter,
                        range: i::RangeExpr {
                            from: Box::new(from),
                            to: Box::new(to),
                            closed,
                        },
                        body: i::Block { stmts },
                    },
                    origin,
                ));
            }
            h::Stmt::CfgIf {
                then, otherwise, ..
            } => {
                let branch = self.ctx.branches.of(self.body_id, id).clone();
                let lowered = |this: &mut Self, stmts: &[h::StmtId]| {
                    let mut body = Vec::new();
                    this.block(stmts, &mut body);
                    // A branch that declares a name in its own scope stays one block (FFI4).
                    if stmts
                        .iter()
                        .any(|stmt| matches!(this.body.stmts[*stmt], h::Stmt::Bind { .. }))
                    {
                        body = vec![stmt(i::StmtKind::Scope(i::Block { stmts: body }), origin)];
                    }
                    body
                };
                match branch {
                    Branch::First => out.extend(lowered(self, &then)),
                    Branch::Second => out.extend(lowered(self, &otherwise)),
                    Branch::Native(cond) => {
                        let then = lowered(self, &then);
                        let els = lowered(self, &otherwise);
                        out.push(stmt(
                            i::StmtKind::NativeIf {
                                cond,
                                then: i::Block { stmts: then },
                                els: i::Block { stmts: els },
                            },
                            origin,
                        ));
                    }
                }
            }
        }
    }
    fn label(&mut self, label: Option<Symbol>) -> Option<i::LabelId> {
        label.map(|name| {
            self.labels
                .push(i::Name::User(self.ctx.hir.names.name(name).into()))
        })
    }
}
// ponytail: IR proofs stop at indices; retain null checks until element-view proofs exist.
fn check_indexed_unwraps(place: &mut i::Place) {
    let mut indexed = false;
    for step in &mut place.steps {
        match step {
            i::Step::Index { .. } => indexed = true,
            i::Step::Unwrap { proved } if indexed => *proved = false,
            _ => {}
        }
    }
}
fn written_mode(written: h::Written) -> i::ParamMode {
    match written {
        h::Written::Mut => i::ParamMode::Mut,
        h::Written::Plain => i::ParamMode::Read,
    }
}
fn push_unwrap(place: &mut i::Place, proved: bool) {
    place.steps.push(i::Step::Unwrap { proved });
    check_indexed_unwraps(place);
}
fn origin_span(origin: i::Origin) -> Span {
    match origin {
        i::Origin::Source(s) | i::Origin::Made(s) | i::Origin::Raw(s) | i::Origin::Host(s) => s,
    }
}
/// The place that a store of the whole value writes: `x`, not `x!`.
pub(super) fn store_whole(place: &mut i::Place) {
    while matches!(place.steps.last(), Some(i::Step::Unwrap { .. })) {
        place.steps.pop();
    }
}

/// `_ = value`. The new `Map()` or `Set()` of a target takes its type from what uses it, so none is built here.
fn dropped(value: i::Expr, origin: i::Origin) -> Option<i::Stmt> {
    (!empty_collection(&value)).then(|| stmt(i::StmtKind::Drop(value), origin))
}

/// `Map()` and `Set()`.
fn empty_collection(value: &i::Expr) -> bool {
    matches!(&value.kind, i::ExprKind::Call(call) if matches!(
        call.callee,
        i::Callee::Intrinsic(i::Intrinsic::MapConstruct | i::Intrinsic::SetConstruct)
    ))
}

pub(super) fn stable_read(expr: &i::Expr) -> bool {
    matches!(
        expr.kind,
        i::ExprKind::Use {
            how: i::Use::Read,
            ..
        }
    ) && stable_place(expr)
}
/// `w.toString()` of a `TextWriter`. `count` takes it with no temporary: a target can count the buffer of `w`.
fn writer_text(expr: &i::Expr) -> bool {
    matches!(&expr.kind, i::ExprKind::Call(call)
        if matches!(call.callee, i::Callee::Intrinsic(i::Intrinsic::TextwriterToString)))
}
/// `s.bytes()`. Its length takes it with no temporary: a target can count the bytes of `s`.
fn text_bytes(expr: &i::Expr) -> bool {
    matches!(&expr.kind, i::ExprKind::Call(call)
        if matches!(call.callee, i::Callee::Intrinsic(i::Intrinsic::StringBytes)))
}
/// `html.escape(x)` of a read that can wait for the statement that follows it.
fn stable_escape(expr: &i::Expr) -> bool {
    matches!(&expr.kind, i::ExprKind::Call(call)
        if matches!(call.callee, i::Callee::Intrinsic(i::Intrinsic::HtmlEscape))
            && matches!(call.args.as_slice(), [i::Arg::Value(text)] if stable_read(text)))
}
pub(super) fn stable_place(expr: &i::Expr) -> bool {
    matches!(&expr.kind, i::ExprKind::Use { place, .. } if place.steps.iter().all(|step| !matches!(step, i::Step::Unwrap { proved: false } | i::Step::Index { .. })))
}
/// Whether a remainder on a fixed width has to test its divisor for zero (CD-numtext-13).
fn fixed_divisor(ty: &i::Type, divisor: &i::Expr) -> bool {
    matches!(ty, i::Type::Fixed(fixed) if fixed.is_whole()) && nonliteral_divisor(divisor)
}
fn nonliteral_divisor(divisor: &i::Expr) -> bool {
    !matches!(divisor.kind, i::ExprKind::Lit(i::Lit::Int(value)) if value != 0)
}
fn simple(e: &i::Expr) -> bool {
    matches!(e.kind, i::ExprKind::Lit(_))
        || matches!(&e.kind, i::ExprKind::Variant { payload, .. } if payload.is_empty())
}
fn call(callee: i::Callee, args: Vec<i::Arg>, int: bool, zero: bool) -> i::Call {
    i::Call {
        callee,
        type_args: Vec::new(),
        hidden: Vec::new(),
        args,
        mark: mark(int, zero),
        fit_test: false,
        scratch: i::Scratch::default(),
    }
}
fn intrinsic(key: &str) -> i::Intrinsic {
    match key {
        "error.construct" => i::Intrinsic::ErrorFrom,
        "error.name" => i::Intrinsic::ErrorName,
        "error.message" => i::Intrinsic::ErrorMessage,
        "core.print" => i::Intrinsic::CorePrint,
        "core.assert" => i::Intrinsic::CoreAssert,
        "core.trap" => i::Intrinsic::CoreTrap,
        "int.parse" => i::Intrinsic::IntParse,
        "int.construct" => i::Intrinsic::IntConstruct,
        "float.construct" => i::Intrinsic::FloatConstruct,
        "math.floor" => i::Intrinsic::MathFloor,
        "math.ceil" => i::Intrinsic::MathCeil,
        "math.trunc" => i::Intrinsic::MathTrunc,
        "math.round" => i::Intrinsic::MathRound,
        "math.sqrt" => i::Intrinsic::MathSqrt,
        "float.parse" => i::Intrinsic::FloatParse,
        "float.isNaN" => i::Intrinsic::FloatIsNaN,
        "float.isFinite" => i::Intrinsic::FloatIsFinite,
        "float.toFixed" => i::Intrinsic::FloatToFixed,
        "math.abs" => i::Intrinsic::MathAbs,
        "math.sign" => i::Intrinsic::MathSign,
        "math.min" => i::Intrinsic::MathMin,
        "math.max" => i::Intrinsic::MathMax,
        "math.sin" => i::Intrinsic::MathSin,
        "math.cos" => i::Intrinsic::MathCos,
        "math.tan" => i::Intrinsic::MathTan,
        "math.asin" => i::Intrinsic::MathAsin,
        "math.acos" => i::Intrinsic::MathAcos,
        "math.atan" => i::Intrinsic::MathAtan,
        "math.exp" => i::Intrinsic::MathExp,
        "math.log" => i::Intrinsic::MathLog,
        "math.log2" => i::Intrinsic::MathLog2,
        "math.log10" => i::Intrinsic::MathLog10,
        "math.cbrt" => i::Intrinsic::MathCbrt,
        "math.atan2" => i::Intrinsic::MathAtan2,
        "math.hypot" => i::Intrinsic::MathHypot,
        "char.construct" => i::Intrinsic::CharConstruct,
        "char.code" => i::Intrinsic::CharCode,
        "int.div" => i::Intrinsic::IntDiv,
        key if let Some((owner, member)) = key.split_once('.')
            && canoa_base::Fixed::named(owner).is_some() =>
        {
            match member {
                "construct" => i::Intrinsic::FixedConstruct,
                "wrap" => i::Intrinsic::FixedWrap,
                "div" => i::Intrinsic::FixedDiv,
                _ => unreachable!("a function of a fixed-width type"),
            }
        }
        "string.construct" => i::Intrinsic::StringConstruct,
        "string.count" => i::Intrinsic::StringCount,
        "string.isEmpty" => i::Intrinsic::StringIsEmpty,
        "bytes.from" => i::Intrinsic::BytesFrom,
        "bytes.toArray" => i::Intrinsic::BytesToArray,
        "bytes.length" => i::Intrinsic::BytesLength,
        "bytes.slice" => i::Intrinsic::BytesSlice,
        "string.bytes" => i::Intrinsic::StringBytes,
        "string.fromUtf8" => i::Intrinsic::StringFromUtf8,
        "string.chars" => i::Intrinsic::StringChars,
        "string.at" => i::Intrinsic::StringAt,
        "string.slice" => i::Intrinsic::StringSlice,
        "string.indexOf" => i::Intrinsic::StringIndexOf,
        "string.lastIndexOf" => i::Intrinsic::StringLastIndexOf,
        "string.includes" => i::Intrinsic::StringIncludes,
        "string.startsWith" => i::Intrinsic::StringStartsWith,
        "string.endsWith" => i::Intrinsic::StringEndsWith,
        "string.split" => i::Intrinsic::StringSplit,
        "string.lines" => i::Intrinsic::StringLines,
        "string.trim" => i::Intrinsic::StringTrim,
        "string.trimStart" => i::Intrinsic::StringTrimStart,
        "string.trimEnd" => i::Intrinsic::StringTrimEnd,
        "string.replaceAll" => i::Intrinsic::StringReplaceAll,
        "string.toUpperCase" => i::Intrinsic::StringToUpperCase,
        "string.toLowerCase" => i::Intrinsic::StringToLowerCase,
        "string.padStart" => i::Intrinsic::StringPadStart,
        "string.padEnd" => i::Intrinsic::StringPadEnd,
        "string.repeat" => i::Intrinsic::StringRepeat,
        "string.before" => i::Intrinsic::StringBefore,
        "string.after" => i::Intrinsic::StringAfter,
        "string.beforeLast" => i::Intrinsic::StringBeforeLast,
        "string.afterLast" => i::Intrinsic::StringAfterLast,
        "string.stripPrefix" => i::Intrinsic::StringStripPrefix,
        "string.stripSuffix" => i::Intrinsic::StringStripSuffix,
        "string.splitOnce" => i::Intrinsic::StringSplitOnce,
        "array.at" => i::Intrinsic::ArrayAt,
        "array.includes" => i::Intrinsic::ArrayIncludes,
        "array.indexOf" => i::Intrinsic::ArrayIndexOf,
        "array.lastIndexOf" => i::Intrinsic::ArrayLastIndexOf,
        "array.sort" => i::Intrinsic::ArraySort,
        "array.sort.cmp" => i::Intrinsic::ArraySortCmp,
        "array.toSorted" => i::Intrinsic::ArrayToSorted,
        "array.min" => i::Intrinsic::ArrayMin,
        "array.max" => i::Intrinsic::ArrayMax,
        "array.join" => i::Intrinsic::ArrayJoin,
        "array.push" => i::Intrinsic::ArrayPush,
        "array.first" => i::Intrinsic::ArrayFirst,
        "array.last" => i::Intrinsic::ArrayLast,
        "array.pop" => i::Intrinsic::ArrayPop,
        "array.shift" => i::Intrinsic::ArrayShift,
        "array.unshift" => i::Intrinsic::ArrayUnshift,
        "array.clear" => i::Intrinsic::ArrayClear,
        "array.swap" => i::Intrinsic::ArraySwap,
        "array.reverse" => i::Intrinsic::ArrayReverse,
        "array.slice" => i::Intrinsic::ArraySlice,
        "array.splice" => i::Intrinsic::ArraySplice,
        "array.concat" => i::Intrinsic::ArrayConcat,
        "array.filled" => i::Intrinsic::ArrayFilled,
        "array.toReversed" => i::Intrinsic::ArrayToReversed,
        "array.entries" => i::Intrinsic::ArrayEntries,
        "map.construct" => i::Intrinsic::MapConstruct,
        "map.constructEntries" => i::Intrinsic::MapConstructEntries,
        "map.size" => i::Intrinsic::MapSize,
        "map.get" => i::Intrinsic::MapGet,
        "map.set" => i::Intrinsic::MapSet,
        "map.has" => i::Intrinsic::MapHas,
        "map.delete" => i::Intrinsic::MapDelete,
        "map.clear" => i::Intrinsic::MapClear,
        "map.keys" => i::Intrinsic::MapKeys,
        "map.values" => i::Intrinsic::MapValues,
        "map.entries" => i::Intrinsic::MapEntries,
        "set.construct" => i::Intrinsic::SetConstruct,
        "set.constructValues" => i::Intrinsic::SetConstructValues,
        "set.size" => i::Intrinsic::SetSize,
        "set.has" => i::Intrinsic::SetHas,
        "set.add" => i::Intrinsic::SetAdd,
        "set.delete" => i::Intrinsic::SetDelete,
        "set.clear" => i::Intrinsic::SetClear,
        "textwriter.write" => i::Intrinsic::TextwriterWrite,
        "textwriter.toString" => i::Intrinsic::TextwriterToString,
        "range.reversed" => i::Intrinsic::RangeReversed,
        "range.step" => i::Intrinsic::RangeStep,
        "set.values" => i::Intrinsic::SetValues,
        "result.ok" => i::Intrinsic::ResultOk,
        "task.all" => i::Intrinsic::TaskAll,
        "time.now" => i::Intrinsic::TimeNow,
        "time.monotonic" => i::Intrinsic::TimeMonotonic,
        "time.sleep" => i::Intrinsic::TimeSleep,
        "env.get" => i::Intrinsic::EnvGet,
        "process.exit" => i::Intrinsic::ProcessExit,
        "process.args" => i::Intrinsic::ProcessArgs,
        "html.escape" => i::Intrinsic::HtmlEscape,
        "http.headers.construct" => i::Intrinsic::HttpHeadersConstruct,
        "http.headers.get" => i::Intrinsic::HttpHeadersGet,
        "http.headers.set" => i::Intrinsic::HttpHeadersSet,
        "http.fetch" => i::Intrinsic::HttpFetch,
        "http.serve" => i::Intrinsic::HttpServe,
        "result.err" => i::Intrinsic::ResultErr,
        _ => unreachable!("an intrinsic outside M1 is rejected by the checker"),
    }
}
fn binary(op: h::BinOp) -> i::BinOp {
    match op {
        h::BinOp::Add => i::BinOp::Add,
        h::BinOp::Sub => i::BinOp::Sub,
        h::BinOp::Mul => i::BinOp::Mul,
        h::BinOp::Div => i::BinOp::Div,
        h::BinOp::Rem => i::BinOp::Rem,
        h::BinOp::Pow => i::BinOp::Pow,
        h::BinOp::Eq => i::BinOp::Eq,
        h::BinOp::Ne => i::BinOp::Ne,
        h::BinOp::Lt => i::BinOp::Lt,
        h::BinOp::Le => i::BinOp::Le,
        h::BinOp::Gt => i::BinOp::Gt,
        h::BinOp::Ge => i::BinOp::Ge,
        h::BinOp::BitAnd => i::BinOp::BitAnd,
        h::BinOp::BitOr => i::BinOp::BitOr,
        h::BinOp::BitXor => i::BinOp::BitXor,
        h::BinOp::Shl => i::BinOp::Shl,
        h::BinOp::Shr => i::BinOp::Shr,
        _ => unreachable!("unsupported binary operator"),
    }
}
