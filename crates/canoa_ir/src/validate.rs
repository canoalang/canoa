//! Linear validation of the invariants that apply to the M1 node set.

mod patterns;
mod proofs;

pub use patterns::validate_pattern;

use crate::*;
use canoa_base::{FxHashMap, FxHashSet, IdVec};

fn require(ok: bool, check: &str, origin: Origin) {
    assert!(ok, "{check} at {origin:?}");
}

pub fn validate(ir: &FileIr) {
    let origin = Origin::Made(canoa_base::Span::default());
    require(ir.options.tests || ir.tests.is_empty(), "V2", origin);
    let mut test_items = FxHashSet::default();
    let mut test_names = FxHashSet::default();
    for test in &ir.tests {
        require(
            test_items.insert(test.item) && (test.item.0 as usize) < ir.items.len(),
            "V1",
            origin,
        );
        require(
            test.line > 0
                && !test.name.is_empty()
                && !test.name.chars().any(|c| c <= '\u{1f}' || c == '\u{7f}')
                && test_names.insert(&test.name),
            "V2",
            origin,
        );
        let ItemKind::Fn(function) = &ir.items[test.item.0 as usize].kind else {
            panic!("V3 at {origin:?}")
        };
        require((function.result.0 as usize) < ir.types.len(), "V1", origin);
        require(
            function.params.is_empty()
                && function.type_params.is_empty()
                && ir.types[function.result] == Type::Void,
            "V3",
            origin,
        );
    }
    require(ir.types.len() == ir.classes.len(), "V2", origin);
    let mut seen = FxHashSet::default();
    for (_, t) in ir.types.iter() {
        require(seen.insert(t), "V2", origin);
        if let Type::Optional(inner) = t {
            require((inner.0 as usize) < ir.types.len(), "V1", origin);
            require(!matches!(ir.types[*inner], Type::Optional(_)), "V2", origin);
        }
        if let Type::Array(element) = t {
            require((element.0 as usize) < ir.types.len(), "V1", origin);
            require(!matches!(ir.types[*element], Type::Void), "V3", origin);
        }
        if let Type::Map(key, value) = t {
            require((key.0 as usize) < ir.types.len(), "V1", origin);
            require((value.0 as usize) < ir.types.len(), "V1", origin);
            require(!matches!(ir.types[*key], Type::Void), "V3", origin);
            require(!matches!(ir.types[*value], Type::Void), "V3", origin);
        }
        if let Type::Set(element) = t {
            require((element.0 as usize) < ir.types.len(), "V1", origin);
            require(!matches!(ir.types[*element], Type::Void), "V3", origin);
        }
        if let Type::Tuple(parts) = t {
            require((2..=6).contains(&parts.len()), "V2", origin);
            require(
                parts.iter().all(|part| (part.0 as usize) < ir.types.len()),
                "V1",
                origin,
            );
        }
        if let Type::Named { decl, args } = t {
            require((decl.0 as usize) < ir.decls.len(), "V1", origin);
            require(
                args.iter().all(|id| (id.0 as usize) < ir.types.len()),
                "V1",
                origin,
            );
            require(
                args.len() == ir.decls[*decl].type_params.len(),
                "V3",
                origin,
            );
        }
    }
    // Validate graph edges before the shared capability analysis follows them.
    for (_, kind) in ir.types.iter() {
        if let Type::Shape { shape, args } = kind {
            require((shape.0 as usize) < ir.shapes.len(), "V1", origin);
            require(
                args.iter().all(|ty| (ty.0 as usize) < ir.types.len()),
                "V1",
                origin,
            );
        }
    }
    for (_, declaration) in ir.decls.iter() {
        let mut fields = declaration.kind.fields();
        require(
            fields.all(|field| (field.ty.0 as usize) < ir.types.len()),
            "V1",
            origin,
        );
    }
    require(crate::classes::finite_layouts(ir), "V2", origin);
    let classes = ir.type_classes();
    require(
        ir.classes.iter().all(|(ty, class)| *class == classes[ty]),
        "V2",
        origin,
    );
    let comparable = ir.comparable_types();
    let mut shapes = FxHashSet::default();
    for (_, shape) in ir.shapes.iter() {
        require(shapes.insert(&shape.fields), "V2", origin);
        let mut names = FxHashSet::default();
        require(
            shape.fields.iter().all(|field| names.insert(field)),
            "V2",
            origin,
        );
    }
    for (_, ty) in ir.types.iter() {
        if let Type::Shape { shape, args } = ty {
            require((shape.0 as usize) < ir.shapes.len(), "V1", origin);
            require(args.len() == ir.shapes[*shape].fields.len(), "V3", origin);
            require(
                args.iter().all(|id| (id.0 as usize) < ir.types.len()),
                "V1",
                origin,
            );
        }
    }
    let mut others = FxHashSet::default();
    for (_, other) in ir.others.iter() {
        // A method and a function of one module may have one name.
        let n = match &other.kind {
            OtherKind::Fn(f) | OtherKind::Derived(Derived { func: f, .. }) => (&f.name, f.owner),
            OtherKind::State { name, .. } => (name, None),
        };
        require(others.insert((&*other.module, n)), "V1", origin);
    }
    let mut visited = Vec::new();
    let mut copies = Vec::new();
    for item in &ir.items {
        check_origin(item.origin);
        require(
            item.cfg.is_none()
                || !matches!(
                    ir.legal_for,
                    Some(canoa_base::Target::Ts | canoa_base::Target::Kotlin)
                ),
            "V10",
            item.origin,
        );
        match &item.kind {
            ItemKind::Type(decl) => {
                require((decl.0 as usize) < ir.decls.len(), "V1", item.origin);
                require(ir.decls[*decl].module == ir.module, "V1", item.origin);
            }
            ItemKind::Main(m) => require(
                matches!(
                    ir.items.get(m.main.0 as usize).map(|i| &i.kind),
                    Some(ItemKind::Fn(_))
                ),
                "V1",
                item.origin,
            ),
            ItemKind::Fn(f) | ItemKind::Derived(Derived { func: f, .. }) => {
                let fn_comparable = ir.comparable_types_for(&f.type_params);
                // The copies of a derived item have no entries (section 8.6).
                let mut derived_copies = Vec::new();
                let mut v = Visitor::new(
                    ir,
                    &fn_comparable,
                    &f.locals,
                    &f.labels,
                    Some(f.result),
                    &mut visited,
                    if matches!(item.kind, ItemKind::Derived(_)) {
                        &mut derived_copies
                    } else {
                        &mut copies
                    },
                );
                v.type_params = &f.type_params;
                v.ty(f.result, item.origin);
                if let Some(decl) = f.owner {
                    require((decl.0 as usize) < ir.decls.len(), "V1", item.origin);
                    let owner_k = ir.decls[decl].type_params.len();
                    require(f.type_params.len() >= owner_k, "V3", item.origin);
                    if f.method {
                        require(!f.params.is_empty(), "V3", item.origin);
                        let self_ty = &ir.types[f.locals[f.params[0].local].ty];
                        require(
                            matches!(
                                self_ty,
                                Type::Named { decl: d, args }
                                if *d == decl
                                    && args.len() == owner_k
                                    && args.iter().enumerate().all(|(i, a)| ir.types[*a] == Type::Param(i as u32))
                            ),
                            "V3",
                            item.origin,
                        );
                    }
                }
                for p in &f.params {
                    v.declare(p.local, true, item.origin);
                    v.mutable_elements[p.local.0 as usize] = p.mode == ParamMode::Mut;
                    require(
                        v.locals[p.local].kind == LocalKind::Param,
                        "V4",
                        item.origin,
                    );
                }
                // The value of the native text, which the checks of the body read (interop, section 9.4).
                if f.calls_native() && f.locals.len() > f.params.len() {
                    v.declare(LocalId(f.params.len() as u32), true, item.origin);
                }
                if let ItemKind::Derived(derived) = &item.kind
                    && matches!(
                        derived.kind,
                        DerivedKind::Eq | DerivedKind::Cmp | DerivedKind::Show | DerivedKind::Inner
                    )
                {
                    v.ty(derived.of, item.origin);
                    if derived.kind == DerivedKind::Cmp {
                        require(v.comparable[derived.of.0 as usize], "V3", item.origin);
                    }
                    require(
                        f.params.len()
                            == if matches!(derived.kind, DerivedKind::Show | DerivedKind::Inner) {
                                1
                            } else {
                                2
                            }
                            && ir.types[f.result]
                                == match derived.kind {
                                    DerivedKind::Eq => Type::Bool,
                                    DerivedKind::Cmp => Type::Int,
                                    _ => Type::String,
                                },
                        "V3",
                        item.origin,
                    );
                    for param in &f.params {
                        require(
                            param.mode == ParamMode::Read && f.locals[param.local].ty == derived.of,
                            "V3",
                            item.origin,
                        );
                    }
                }
                v.block(&f.body);
                v.finish();
            }
            ItemKind::State(s) => {
                if let Some(decl) = s.owner {
                    require((decl.0 as usize) < ir.decls.len(), "V1", item.origin);
                }
                let mut v = Visitor::new(
                    ir,
                    &comparable,
                    &s.locals,
                    &s.labels,
                    Some(s.ty),
                    &mut visited,
                    &mut copies,
                );
                v.ty(s.ty, item.origin);
                match &s.init {
                    StateInit::Constant(e) => {
                        v.expr(e);
                        v.same(e.ty, s.ty, e.origin);
                    }
                    StateInit::Lazy(b) => {
                        v.block(b);
                    }
                }
                v.finish();
            }
        }
    }
    require(
        ir.copy_fns.windows(2).all(|pair| pair[0].of < pair[1].of),
        "V2",
        origin,
    );
    for copy in &ir.copy_fns {
        require((copy.of.0 as usize) < ir.types.len(), "V1", origin);
        require(
            copy.type_args
                .iter()
                .all(|ty| (ty.0 as usize) < ir.types.len()),
            "V1",
            origin,
        );
        require(ir.needs_value_copy(copy.of), "V3", origin);
        let empty_locals = IdVec::new();
        let empty_labels = IdVec::new();
        let mut visitor = Visitor::new(
            ir,
            &comparable,
            &empty_locals,
            &empty_labels,
            None,
            &mut visited,
            &mut copies,
        );
        let Callee::Fn(reference) = copy.callee else {
            require(false, "V3", origin);
            unreachable!()
        };
        let ItemType::Fn(func) = visitor.item(reference, origin) else {
            require(false, "V3", origin);
            unreachable!()
        };
        require(
            func.params.len() == 1
                && func.type_params.len() == copy.type_args.len()
                && ir.substitute_type(func.result, &copy.type_args) == Some(copy.of),
            "V3",
            origin,
        );
        require(
            ir.substitute_type(func.locals[func.params[0].local].ty, &copy.type_args)
                == Some(copy.of),
            "V3",
            origin,
        );
        // Open copy applications live in a symbolic binder scope; consuming calls
        // separately validate the dictionaries against their actual function binders.
        let count = ir
            .types
            .iter()
            .filter_map(|(_, ty)| match ty {
                Type::Param(index) => Some(*index as usize + 1),
                _ => None,
            })
            .max()
            .unwrap_or(0);
        let symbolic: Vec<_> = (0..count)
            .map(|index| TypeParam {
                name: Name::User(format!("T{index}").into()),
                constraints: CapSet {
                    equatable: true,
                    ..Default::default()
                },
                needs: [DerivedKind::Copy, DerivedKind::Eq]
                    .into_iter()
                    .map(|kind| HiddenParam {
                        kind: HiddenKind::Derived(kind),
                        unused: false,
                    })
                    .collect(),
            })
            .collect();
        visitor.type_params = &symbolic;
        let needs: Vec<_> = hidden_params(&func.type_params)
            .map(|(index, need)| (index, need.kind))
            .collect();
        require(needs.len() == copy.hidden.len(), "V3", origin);
        for ((index, kind), argument) in needs.into_iter().zip(&copy.hidden) {
            require(
                argument.kind == kind && copy.type_args.get(index) == Some(&argument.of),
                "V3",
                origin,
            );
            visitor.hidden_argument(argument, origin);
        }
    }
    for (id, declaration) in ir.decls.iter() {
        if matches!(declaration.kind, DeclKind::Opaque) {
            require(
                matches!(
                    declaration.name,
                    Name::Made(MadeName::Error | MadeName::JsonReader)
                ) && declaration.type_params.is_empty()
                    || declaration.name == Name::Made(MadeName::Task)
                        && declaration.type_params.len() == 1,
                "V3",
                origin,
            );
        }
        if let DeclKind::Enum {
            variants,
            raw,
            swift_moved_case,
        } = &declaration.kind
        {
            require(!variants.is_empty(), "V2", origin);
            require(
                raw.is_none() || variants.iter().all(|variant| variant.fields.is_empty()),
                "V3",
                origin,
            );
            require(
                !*swift_moved_case
                    || (declaration.vis != Vis::Public
                        && variants.iter().all(|variant| !variant.fields.is_empty())),
                "V3",
                origin,
            );
            let unit = variants.iter().all(|variant| variant.fields.is_empty());
            let copy = ir.rust_enum_copyable(id);
            let rust = ir.legal_for == Some(canoa_base::Target::Rust);
            let swift = ir.legal_for == Some(canoa_base::Target::Swift);
            let native = declaration.native;
            require(
                native.rust_clone == rust
                    && native.rust_copy == (rust && copy)
                    && native.rust_partial_eq == (rust && !ir.holds_function(id))
                    && native.rust_eq_hash == (rust && unit)
                    && native.swift_equatable == (swift && unit)
                    && native.swift_hashable == (swift && unit),
                "V7",
                origin,
            );
            require(
                !native.rust_shared && !native.rust_lists && native.rust_texts == 0,
                "V7",
                origin,
            );
            let mut names = FxHashSet::default();
            let mut raw_values = FxHashSet::default();
            for variant in variants {
                require(names.insert(&variant.name), "V2", origin);
                let mut fields = FxHashSet::default();
                for field in &variant.fields {
                    require(fields.insert(&field.name), "V2", origin);
                    require(
                        !matches!(&field.name, Name::User(name) if name.as_ref() == "kind"),
                        "V2",
                        origin,
                    );
                    require(!field.optional && field.default.is_none(), "V3", origin);
                }
                require(
                    matches!(
                        (raw, &variant.raw),
                        (None, None)
                            | (Some(RawKind::String), Some(Lit::Str(_)))
                            | (Some(RawKind::Int), Some(Lit::Int(_)))
                    ),
                    "V3",
                    origin,
                );
                if let Some(value) = &variant.raw {
                    let key = match value {
                        Lit::Str(value) => value.to_string(),
                        Lit::Int(value) => {
                            require(
                                (-9_007_199_254_740_991..=9_007_199_254_740_991).contains(value),
                                "V3",
                                origin,
                            );
                            value.to_string()
                        }
                        _ => unreachable!("validated raw literal"),
                    };
                    require(raw_values.insert(key), "V2", origin);
                }
            }
        }
        let fields = declaration.kind.fields();
        let mut names = FxHashSet::default();
        for field in fields {
            if matches!(declaration.kind, DeclKind::Record { .. }) {
                require(names.insert(&field.name), "V2", origin);
            }
            require((field.ty.0 as usize) < ir.types.len(), "V1", origin);
            if let Some(default) = &field.default {
                let empty_locals = IdVec::new();
                let empty_labels = IdVec::new();
                let mut visitor = Visitor::new(
                    ir,
                    &comparable,
                    &empty_locals,
                    &empty_labels,
                    None,
                    &mut visited,
                    &mut copies,
                );
                match default {
                    FieldDefault::Hidden(reference) => match visitor.item(*reference, origin) {
                        ItemType::Fn(func) => require(
                            // Two codecs for each type parameter with `Json`.
                            func.params.len()
                                == 2 * func
                                    .type_params
                                    .iter()
                                    .filter(|p| p.constraints.json)
                                    .count()
                                && func.result == field.ty,
                            "V3",
                            origin,
                        ),
                        ItemType::State(_) => require(false, "V3", origin),
                    },
                    FieldDefault::Constant(value) => {
                        visitor.expr(value);
                        visitor.same(value.ty, field.ty, value.origin);
                    }
                }
            }
        }
    }
    require(
        visited.len() == ir.others.len()
            && visited.iter().enumerate().all(|(n, id)| id.0 as usize == n),
        "V1",
        origin,
    );
    for import in &ir.imports {
        for name in &import.names {
            match *name {
                ImportName::Item(id) => {
                    require((id.0 as usize) < ir.others.len(), "V1", origin);
                    require(ir.others[id].module == import.module, "V17", origin);
                }
                ImportName::Type(id) => {
                    require((id.0 as usize) < ir.decls.len(), "V1", origin);
                    require(ir.decls[id].module == import.module, "V17", origin);
                }
            }
        }
    }
    // Swift payload copies have no StoreCopy node (IR6.2.8): the Swift
    // accessor copies a public enum while rebuilding its selected case.
    for site in ir
        .copies
        .iter()
        .filter(|site| site.reason == CopyReason::SwiftPayload)
    {
        check_origin(site.origin);
        require((site.ty.0 as usize) < ir.types.len(), "V1", site.origin);
        let Type::Named { decl, .. } = ir.types[site.ty] else {
            require(false, "V8", site.origin);
            unreachable!()
        };
        require(
            ir.decls[decl].vis == Vis::Public
                && matches!(ir.decls[decl].kind, DeclKind::Enum { .. }),
            "V8",
            site.origin,
        );
        require(
            site.targets == TargetSet(1 << canoa_base::Target::Swift.index()),
            "V8",
            site.origin,
        );
    }
    // An argument, or a part in a box, that only the Rust printer copies has no mark either.
    let rust = TargetSet(1 << canoa_base::Target::Rust.index());
    for site in ir.copies.iter().filter(|site| site.targets == rust) {
        check_origin(site.origin);
        require(
            matches!(
                site.reason,
                CopyReason::Boundary | CopyReason::ChangesWhileViewed
            ),
            "V8",
            site.origin,
        );
    }
    // The value that row 27 of `legalize` moves out and in on Swift has no copy mark.
    let swift = TargetSet(1 << canoa_base::Target::Swift.index());
    for site in ir.copies.iter().filter(|site| site.targets == swift) {
        check_origin(site.origin);
        require(
            matches!(
                site.reason,
                CopyReason::SwiftPayload | CopyReason::CopyInOut
            ),
            "V8",
            site.origin,
        );
    }
    // Copy reports are a multiset: two copies at one origin still have two entries.
    let mut reports = ir
        .copies
        .iter()
        .filter(|site| site.targets != swift && site.targets != rust)
        .map(|c| (c.origin, c.ty, c.reason))
        .collect::<Vec<_>>();
    let span = |origin: Origin| match origin {
        Origin::Source(s) | Origin::Made(s) | Origin::Raw(s) | Origin::Host(s) => s,
    };
    // Exact entries first, so that a looser match below takes no entry that another copy names exactly.
    let mut loose = Vec::new();
    let mut resolved = Vec::new();
    for (origin, ty, reason) in copies {
        let Some(reason) = reason else {
            resolved.push((origin, ty));
            continue;
        };
        match reports.iter().position(|r| *r == (origin, ty, reason)) {
            Some(at) => {
                reports.swap_remove(at);
            }
            None => loose.push((origin, ty, reason)),
        }
    }
    // A resolved call takes the entry of its own source before the looser matches, else the narrowest entry inside it.
    resolved.retain(
        |&copy| match reports.iter().position(|r| (r.0, r.1) == copy) {
            Some(at) => {
                reports.swap_remove(at);
                false
            }
            None => true,
        },
    );
    // Legalization may write a copy on a part of its source, such as `x!` for the source `x` of `x ?? e`.
    let inside = |copy: (Origin, TypeId), r: &(Origin, TypeId, CopyReason)| {
        (r.1 == copy.1 || ir.legal_for.is_some())
            && span(copy.0).start <= span(r.0).start
            && span(r.0).end <= span(copy.0).end
    };
    // The narrowest first: the listing of a loop has the source of the whole loop, and takes no entry of its body.
    loose.sort_by_key(|copy| span(copy.0).end - span(copy.0).start);
    for (origin, ty, reason) in loose {
        let at = (reports.iter()).position(|r| {
            inside((origin, ty), r) && (r.2 == reason || reason == CopyReason::Unproved)
        });
        require(at.is_some(), "V8", origin);
        reports.swap_remove(at.expect("checked"));
    }
    for copy in resolved {
        let at = (0..reports.len())
            .filter(|&at| inside(copy, &reports[at]))
            .min_by_key(|&at| span(reports[at].0).end - span(reports[at].0).start);
        if let Some(at) = at {
            reports.swap_remove(at);
        }
    }
    require(reports.is_empty(), "V8", origin);
    proofs::validate(ir);
}

// spec gap: SourceInfo has line starts but no byte length; V13 can check ordering, not the last line bound.
fn check_origin(origin: Origin) {
    match origin {
        Origin::Source(s) | Origin::Made(s) => require(s.start <= s.end, "V13", origin),
        Origin::Raw(_) | Origin::Host(_) => require(false, "V13", origin),
    }
}

struct Visitor<'a, 'b> {
    ir: &'a FileIr,
    comparable: &'a [bool],
    locals: &'a IdVec<LocalId, Local>,
    labels: &'a IdVec<LabelId, Name>,
    result: Option<TypeId>,
    void_try_statement: bool,
    declared: Vec<bool>,
    available: Vec<bool>,
    initialized: Vec<bool>,
    element_views: Vec<bool>,
    mutable_elements: Vec<bool>,
    reads: Vec<bool>,
    writes: Vec<usize>,
    loops: Vec<Option<LabelId>>,
    block_exits: FxHashMap<LabelId, Vec<Vec<bool>>>,
    reachable: bool,
    scratch: FxHashSet<LocalId>,
    type_params: &'a [TypeParam],
    next_temp: u32,
    next_label: u32,
    others: &'b mut Vec<OtherId>,
    copies: &'b mut Vec<(Origin, TypeId, Option<CopyReason>)>,
}
impl<'a, 'b> Visitor<'a, 'b> {
    fn new(
        ir: &'a FileIr,
        comparable: &'a [bool],
        locals: &'a IdVec<LocalId, Local>,
        labels: &'a IdVec<LabelId, Name>,
        result: Option<TypeId>,
        others: &'b mut Vec<OtherId>,
        copies: &'b mut Vec<(Origin, TypeId, Option<CopyReason>)>,
    ) -> Self {
        Self {
            ir,
            comparable,
            locals,
            labels,
            result,
            void_try_statement: false,
            declared: vec![false; locals.len()],
            available: vec![false; locals.len()],
            initialized: vec![false; locals.len()],
            element_views: vec![false; locals.len()],
            mutable_elements: vec![false; locals.len()],
            reads: vec![false; locals.len()],
            writes: vec![0; locals.len()],
            loops: Vec::new(),
            block_exits: FxHashMap::default(),
            reachable: true,
            scratch: FxHashSet::default(),
            type_params: &[],
            next_temp: 1,
            next_label: 1,
            others,
            copies,
        }
    }
    fn ty(&self, t: TypeId, o: Origin) -> &Type {
        require((t.0 as usize) < self.ir.types.len(), "V1", o);
        if let Type::Param(index) = self.ir.types[t] {
            require((index as usize) < self.type_params.len(), "V3", o);
        }
        &self.ir.types[t]
    }
    fn same(&self, actual: TypeId, want: TypeId, o: Origin) {
        if let Type::Optional(inner) = self.ty(want, o)
            && !matches!(self.ty(actual, o), Type::Optional(_))
        {
            self.same(actual, *inner, o);
            return;
        }
        require(
            self.ty(actual, o) == self.ty(want, o)
                || self.ty(actual, o) == &Type::Never
                || self.ty(want, o) == &Type::Foreign,
            "V3",
            o,
        );
    }
    fn same_bound(&self, actual: TypeId, want: TypeId, bindings: &[TypeId], origin: Origin) {
        match (&self.ir.types[actual], &self.ir.types[want]) {
            (_, Type::Param(index)) => {
                require((*index as usize) < bindings.len(), "V3", origin);
                self.same(actual, bindings[*index as usize], origin);
            }
            (Type::Optional(actual), Type::Optional(want))
            | (Type::Array(actual), Type::Array(want))
            | (Type::Set(actual), Type::Set(want)) => {
                self.same_bound(*actual, *want, bindings, origin)
            }
            (Type::Map(ak, av), Type::Map(wk, wv)) => {
                self.same_bound(*ak, *wk, bindings, origin);
                self.same_bound(*av, *wv, bindings, origin);
            }
            (_, Type::Optional(want)) => self.same_bound(actual, *want, bindings, origin),
            (Type::Shape { shape: a, args: aa }, Type::Shape { shape: b, args: bb }) => {
                require(a == b && aa.len() == bb.len(), "V3", origin);
                for (a, b) in aa.iter().zip(bb) {
                    self.same_bound(*a, *b, bindings, origin);
                }
            }
            (Type::Named { decl: a, args: aa }, Type::Named { decl: b, args: bb }) => {
                require(a == b && aa.len() == bb.len(), "V3", origin);
                for (a, b) in aa.iter().zip(bb) {
                    self.same_bound(*a, *b, bindings, origin);
                }
            }
            (Type::Tuple(a), Type::Tuple(b)) => {
                require(a.len() == b.len(), "V3", origin);
                for (a, b) in a.iter().zip(b) {
                    self.same_bound(*a, *b, bindings, origin);
                }
            }
            (
                Type::Fn {
                    params: a,
                    result: ar,
                    is_async: aw,
                },
                Type::Fn {
                    params: b,
                    result: br,
                    is_async: bw,
                },
            ) => {
                require(a.len() == b.len() && aw == bw, "V3", origin);
                for (a, b) in a.iter().zip(b).chain([(ar, br)]) {
                    self.same_bound(*a, *b, bindings, origin);
                }
            }
            _ => self.same(actual, want, origin),
        }
    }

    fn is(&self, t: TypeId, want: Type, o: Origin) {
        require(
            *self.ty(t, o) == want || *self.ty(t, o) == Type::Never,
            "V3",
            o,
        );
    }
    fn local(&self, id: LocalId, o: Origin) -> &Local {
        require((id.0 as usize) < self.locals.len(), "V1", o);
        &self.locals[id]
    }
    fn declare(&mut self, id: LocalId, init: bool, o: Origin) {
        let l = self.local(id, o);
        self.ty(l.ty, l.origin);
        check_origin(l.origin);
        if let Name::Temp { n, .. } = l.name {
            require(n == self.next_temp, "V12", o);
            self.next_temp += 1;
        }
        let n = id.0 as usize;
        require(!self.declared[n], "V4", o);
        self.declared[n] = true;
        self.available[n] = true;
        self.initialized[n] = init;
    }
    fn item(&mut self, r: ItemRef, o: Origin) -> ItemType<'a> {
        match r {
            ItemRef::Own(id) => {
                require((id.0 as usize) < self.ir.items.len(), "V1", o);
                match &self.ir.items[id.0 as usize].kind {
                    ItemKind::Fn(f) | ItemKind::Derived(Derived { func: f, .. }) => ItemType::Fn(f),
                    ItemKind::State(s) => ItemType::State(s.ty),
                    _ => {
                        require(false, "V3", o);
                        unreachable!()
                    }
                }
            }
            ItemRef::Other(id) => {
                require((id.0 as usize) < self.ir.others.len(), "V1", o);
                if id.0 as usize >= self.others.len() {
                    require(id.0 as usize == self.others.len(), "V1", o);
                    self.others.push(id);
                }
                match &self.ir.others[id].kind {
                    OtherKind::Fn(f) | OtherKind::Derived(Derived { func: f, .. }) => {
                        ItemType::Fn(f)
                    }
                    OtherKind::State { ty, .. } => ItemType::State(*ty),
                }
            }
        }
    }
    fn place(&mut self, p: &Place, o: Origin, read: bool) -> TypeId {
        let read = read || !p.steps.is_empty();
        let mut ty = match p.root {
            Root::Local(l) => {
                let ty = self.local(l, o).ty;
                let n = l.0 as usize;
                // A mutable element write uses the initialized element address.
                let read = read || self.mutable_elements[n];
                require(self.available[n] && (!read || self.initialized[n]), "V4", o);
                if read {
                    self.reads[n] = true;
                }
                ty
            }
            Root::State(r) => match self.item(r, o) {
                ItemType::State(t) => t,
                _ => {
                    require(false, "V3", o);
                    unreachable!()
                }
            },
        };
        for step in &p.steps {
            ty = match step {
                Step::Field(index) => {
                    let field = self.ir.record_field(ty, *index as usize);
                    require(field.is_some(), "V3", o);
                    field.expect("record field").ty
                }
                Step::Payload { variant, field } => {
                    let variants = self.ir.enum_variants(ty);
                    require(variants.is_some(), "V3", o);
                    let fields = variants
                        .expect("enum")
                        .get(*variant as usize)
                        .map(|variant| &variant.fields);
                    require(fields.is_some(), "V1", o);
                    let payload = fields.expect("variant").get(*field as usize);
                    require(payload.is_some(), "V1", o);
                    self.ir
                        .enum_variant_field(ty, *variant as usize, *field as usize)
                        .expect("applied enum payload")
                }
                Step::Elem(index) => match self.ty(ty, o) {
                    Type::Tuple(parts) if (*index as usize) < parts.len() => parts[*index as usize],
                    _ => {
                        require(false, "V3", o);
                        unreachable!()
                    }
                },
                Step::Index { index, check } => {
                    let element = match *self.ty(ty, o) {
                        Type::Array(element) => element,
                        Type::Bytes => self.ir.byte_type(),
                        _ => {
                            require(false, "V3", o);
                            unreachable!()
                        }
                    };
                    self.expr(index);
                    self.is(index.ty, Type::Int, index.origin);
                    require(
                        check.elem_may_be_null
                            == matches!(self.ty(element, o), Type::Optional(_) | Type::Param(_)),
                        "V3",
                        o,
                    );
                    element
                }
                Step::Entry { key } => match *self.ty(ty, o) {
                    Type::Map(want, value) => {
                        self.expr(key);
                        require(key.ty == want, "V3", key.origin);
                        value
                    }
                    _ => {
                        require(false, "V3", o);
                        unreachable!()
                    }
                },
                Step::Unwrap { .. } => match self.ty(ty, o) {
                    Type::Optional(inner) => *inner,
                    _ => {
                        require(false, "V3", o);
                        unreachable!()
                    }
                },
                Step::Cell => match self.ty(ty, o) {
                    Type::Cell(inner) => *inner,
                    _ => {
                        require(false, "V3", o);
                        unreachable!()
                    }
                },
            };
        }
        require(self.ir.types[ty] != Type::Void, "V3", o);
        ty
    }
    fn require_writable(&self, place: &Place, origin: Origin) {
        if let Root::Local(local) = place.root {
            self.local(local, origin);
            require(!self.element_views[local.0 as usize], "V8", origin);
        }
    }
    fn scratch(&mut self, s: Scratch, o: Origin) {
        if self.ir.legal_for.is_none() {
            require(s == Scratch::default(), "V8", o);
        }
        for id in [s.t, s.p, s.x, s.y, s.s, s.i]
            .into_iter()
            .filter_map(ScratchLocal::get)
        {
            require(self.local(id, o).kind == LocalKind::Scratch, "V15", o);
            require(self.scratch.insert(id), "V15", o);
        }
    }
    fn hidden_argument(&mut self, argument: &HiddenArg, origin: Origin) {
        self.ty(argument.of, origin);
        for argument in &argument.type_args {
            self.ty(*argument, origin);
        }
        let HiddenKind::Derived(kind) = argument.kind;
        if let Some(reference) = argument.item {
            self.item(reference, origin);
            let derived = match reference {
                ItemRef::Own(id) => match &self.ir.items[id.0 as usize].kind {
                    ItemKind::Derived(value) => Some(value),
                    _ => None,
                },
                ItemRef::Other(id) => match &self.ir.others[id].kind {
                    OtherKind::Derived(value) => Some(value),
                    _ => None,
                },
            };
            require(
                derived.is_some_and(|value| {
                    value.kind == kind
                        && self.ir.substitute_type(value.of, &argument.type_args)
                            == Some(argument.of)
                }),
                "V3",
                origin,
            );
            let head = &derived.expect("validated dictionary").func;
            require(
                argument.type_args.len() == head.type_params.len(),
                "V3",
                origin,
            );
            require(
                head.params.len()
                    == if matches!(kind, DerivedKind::Eq | DerivedKind::Cmp) {
                        2
                    } else {
                        1
                    },
                "V3",
                origin,
            );
            require(
                head.params.iter().all(|param| {
                    param.mode == ParamMode::Read
                        && self
                            .ir
                            .substitute_type(head.locals[param.local].ty, &argument.type_args)
                            == Some(argument.of)
                }),
                "V3",
                origin,
            );
            require(
                if kind == DerivedKind::Copy {
                    self.ir.substitute_type(head.result, &argument.type_args) == Some(argument.of)
                } else {
                    self.ir.types[head.result]
                        == match kind {
                            DerivedKind::Eq => Type::Bool,
                            DerivedKind::Cmp => Type::Int,
                            _ => Type::String,
                        }
                },
                "V3",
                origin,
            );
            let needs: Vec<_> = hidden_params(&head.type_params)
                .map(|(index, need)| (index, need.kind))
                .collect();
            require(needs.len() == argument.hidden.len(), "V3", origin);
            for ((index, kind), nested) in needs.into_iter().zip(&argument.hidden) {
                require(
                    nested.kind == kind && argument.type_args.get(index) == Some(&nested.of),
                    "V3",
                    origin,
                );
                self.hidden_argument(nested, origin);
            }
        } else {
            require(
                argument.hidden.is_empty() && argument.type_args.is_empty(),
                "V3",
                origin,
            );
            if let Type::Param(index) = self.ir.types[argument.of] {
                require(
                    self.type_params.get(index as usize).is_some_and(|param| {
                        param.needs.iter().any(|need| need.kind == argument.kind)
                    }),
                    "V3",
                    origin,
                );
            } else {
                require(
                    kind == DerivedKind::Copy && self.ir.classes[argument.of] != TypeClass::Owned
                        || matches!(
                            kind,
                            DerivedKind::Eq | DerivedKind::Show | DerivedKind::Inner
                        ) && self.ir.is_error(argument.of)
                        || matches!(
                            self.ir.types[argument.of],
                            Type::Never
                                | Type::Void
                                | Type::Bool
                                | Type::Int
                                | Type::Float
                                | Type::Fixed(_)
                                | Type::String
                                | Type::Char
                        )
                        || kind == DerivedKind::Eq && self.ir.types[argument.of] == Type::Bytes,
                    "V3",
                    origin,
                );
                require(
                    kind != DerivedKind::Cmp
                        || matches!(self.ir.types[argument.of], Type::Never | Type::Void),
                    "V3",
                    origin,
                );
            }
        }
    }

    fn expr(&mut self, e: &Expr) {
        require(!matches!(e.kind, ExprKind::Exit(_)), "V6", e.origin);
        self.expr_inner(e, false);
    }
    fn whole_expr(&mut self, e: &Expr) {
        require(!matches!(e.kind, ExprKind::Exit(_)), "V6", e.origin);
        self.expr_inner(e, true);
    }
    fn arm_bindings(
        &mut self,
        pattern: &Pattern,
        ty: TypeId,
        consumed: bool,
        origin: Origin,
    ) -> FxHashSet<Name> {
        let bindings = validate_pattern(self.ir, self.locals, pattern, ty, consumed, origin);
        let mut names = FxHashSet::default();
        for local in bindings {
            require(names.insert(self.locals[local].name.clone()), "V4", origin);
            self.declare(local, true, origin);
            self.element_views[local.0 as usize] = true;
        }
        self.pattern_copies(pattern);
        names
    }
    fn pattern_copies(&mut self, pattern: &Pattern) {
        match pattern {
            Pattern::Bind {
                local,
                mark: BindMark::Copied(reason),
            } => {
                let local = &self.locals[*local];
                require(
                    matches!(
                        self.ir.classes[local.ty],
                        TypeClass::SharedHeap | TypeClass::Owned
                    ),
                    "V3",
                    local.origin,
                );
                if self.ir.classes[local.ty] == TypeClass::Owned {
                    require(
                        self.ir
                            .copy_fns
                            .binary_search_by_key(&local.ty, |copy| copy.of)
                            .is_ok()
                            || matches!(self.ir.types[local.ty], Type::Param(index) if
                                self.type_params.get(index as usize).is_some_and(|param|
                                    param.needs.iter().any(|need| need.kind == HiddenKind::Derived(DerivedKind::Copy)))),
                        "V11",
                        local.origin,
                    );
                }
                if *reason != CopyReason::Unproved {
                    self.copies.push((local.origin, local.ty, Some(*reason)));
                }
            }
            Pattern::Tuple(parts)
            | Pattern::Or(parts)
            | Pattern::Variant {
                payload: Some(parts),
                ..
            } => {
                for part in parts {
                    self.pattern_copies(part);
                }
            }
            Pattern::Record(fields) => {
                for (_, part) in fields {
                    self.pattern_copies(part);
                }
            }
            _ => {}
        }
    }
    fn join_initialization(joined: &mut Option<Vec<bool>>, incoming: &[bool]) {
        if let Some(joined) = joined {
            for (left, right) in joined.iter_mut().zip(incoming) {
                *left &= right;
            }
        } else {
            *joined = Some(incoming.to_vec());
        }
    }
    fn expr_inner(&mut self, e: &Expr, whole: bool) {
        check_origin(e.origin);
        self.ty(e.ty, e.origin);
        match &e.kind {
            ExprKind::FnRef(r, captures) => {
                let ItemType::Fn(f) = self.item(*r, e.origin) else {
                    require(false, "V3", e.origin);
                    unreachable!()
                };
                let Type::Fn {
                    params,
                    result,
                    is_async,
                } = self.ty(e.ty, e.origin).clone()
                else {
                    require(false, "V3", e.origin);
                    unreachable!()
                };
                require(f.is_async == is_async, "V3", e.origin);
                let taken = f.params.len().checked_sub(captures.len());
                require(
                    // A generic function value is a lambda of this body, with its type parameters.
                    (f.type_params.is_empty() || f.type_params.len() == self.type_params.len())
                        && taken.is_some_and(|taken| taken <= params.len()),
                    "V3",
                    e.origin,
                );
                let wanted = params
                    .into_iter()
                    .take(taken.unwrap_or_default())
                    .chain(captures.iter().map(|value| value.ty));
                for (param, want) in f.params.iter().zip(wanted) {
                    self.same(f.locals[param.local].ty, want, e.origin);
                }
                for value in captures {
                    require(
                        matches!(&value.kind, ExprKind::Use { place, .. } if place.steps.is_empty() && matches!(place.root, Root::Local(_))),
                        "V3",
                        e.origin,
                    );
                    self.expr(value);
                }
                self.same(f.result, result, e.origin);
            }
            ExprKind::Await(operand) => {
                let foreign = self.ir.types[operand.ty] == Type::Foreign;
                require(
                    foreign || matches!(operand.kind, ExprKind::Call(_)),
                    "V3",
                    e.origin,
                );
                self.expr(operand);
                self.same(operand.ty, e.ty, e.origin);
            }
            ExprKind::Spawn(operand) => {
                let ExprKind::Call(call) = &operand.kind else {
                    require(false, "V3", e.origin);
                    return;
                };
                for value in &call.args {
                    require(
                        matches!(
                            value.as_value().map(|value| &value.kind),
                            Some(ExprKind::Lit(_) | ExprKind::Use { .. })
                        ),
                        "V3",
                        e.origin,
                    );
                }
                self.expr(operand);
                require(
                    self.ir.is_task(e.ty)
                        && matches!(&self.ir.types[e.ty], Type::Named { args, .. } if args[..] == [operand.ty]),
                    "V3",
                    e.origin,
                );
            }
            ExprKind::Try(operand) => {
                let statement = std::mem::replace(&mut self.void_try_statement, false);
                require(
                    self.ir.types[e.ty] != Type::Void || statement,
                    "V3",
                    e.origin,
                );
                require(
                    self.ir.legal_for.is_none()
                        || self.ir.legal_for == Some(canoa_base::Target::Rust),
                    "V3",
                    e.origin,
                );
                let Type::Named { decl, args } = &self.ir.types[operand.ty] else {
                    panic!("V3: try operand")
                };
                require(
                    self.ir.decls[*decl].name == Name::Made(MadeName::Result)
                        && args.len() == 2
                        && args[0] == e.ty,
                    "V3",
                    e.origin,
                );
                let Some(Type::Named {
                    decl: output,
                    args: result,
                }) = self.result.map(|ty| &self.ir.types[ty])
                else {
                    panic!("V3: try result")
                };
                require(
                    self.ir.decls[*output].name == Name::Made(MadeName::Result)
                        && result.len() == 2
                        && result[1] == args[1],
                    "V3",
                    e.origin,
                );
                self.expr(operand);
            }
            ExprKind::Lit(Lit::Null) => require(
                matches!(self.ty(e.ty, e.origin), Type::Optional(_) | Type::Foreign),
                "V3",
                e.origin,
            ),
            // A literal of a fixed width is inside its range (NUM4).
            ExprKind::Lit(Lit::Int(value))
                if let Type::Fixed(fixed) = *self.ty(e.ty, e.origin)
                    && fixed.is_whole() =>
            {
                require(
                    (fixed.range().0..=fixed.range().1).contains(value),
                    "V3",
                    e.origin,
                );
            }
            ExprKind::Lit(Lit::Float(_))
                if *self.ty(e.ty, e.origin) == Type::Fixed(canoa_base::Fixed::F32) => {}
            ExprKind::Lit(l) => self.is(
                e.ty,
                match l {
                    Lit::Null => unreachable!("null checked separately"),
                    Lit::Bool(_) => Type::Bool,
                    Lit::Int(_) => Type::Int,
                    Lit::Float(_) => Type::Float,
                    Lit::Str(_) => Type::String,
                    Lit::Char(_) => Type::Char,
                },
                e.origin,
            ),
            ExprKind::Use { place, how } => {
                let ty = self.place(place, e.origin, true);
                self.same(ty, e.ty, e.origin);
                if let Use::Store(mark) = how {
                    let class = self.ir.classes[ty];
                    require(
                        match mark {
                            StoreMark::Plain => class == TypeClass::Plain,
                            StoreMark::Share => class == TypeClass::Handle,
                            StoreMark::Move => class != TypeClass::Plain,
                            StoreMark::Alias | StoreMark::Copy(_) => {
                                matches!(class, TypeClass::SharedHeap | TypeClass::Owned)
                            }
                        },
                        "V3",
                        e.origin,
                    );
                    if let StoreMark::Copy(r) = mark {
                        if class == TypeClass::Owned {
                            require(
                                self.ir
                                    .copy_fns
                                    .binary_search_by_key(&ty, |copy| copy.of)
                                    .is_ok(),
                                "V3",
                                e.origin,
                            );
                        }
                        if *r == CopyReason::Unproved {
                            require(!self.ir.options.ownership, "V8", e.origin);
                        } else {
                            self.copies.push((e.origin, e.ty, Some(*r)));
                        }
                    }
                }
            }
            ExprKind::Call(c) => {
                self.scratch(c.scratch, e.origin);
                // A copy that resolution made a call of a copy function, of a type parameter or of a generic
                // type, keeps its entry. Lowering also calls these functions where no store copies, so such a
                // call matches an entry that no copy node takes, and needs none (`None`).
                let copy = match c.callee {
                    Callee::Hidden { kind, .. } => kind == DerivedKind::Copy,
                    Callee::Fn(ItemRef::Own(id)) => (self.ir.items.get(id.0 as usize)).is_some_and(|item| {
                        matches!(&item.kind, ItemKind::Derived(d) if d.kind == DerivedKind::Copy)
                    }),
                    Callee::Fn(ItemRef::Other(id)) => {
                        (id.0 as usize) < self.ir.others.len()
                            && matches!(&self.ir.others[id].kind, OtherKind::Derived(d) if d.kind == DerivedKind::Copy)
                    }
                    _ => false,
                };
                if copy && self.ir.options.ownership {
                    self.copies.push((e.origin, e.ty, None));
                }
                for t in &c.type_args {
                    self.ty(*t, e.origin);
                }
                if let Callee::Fn(r) = c.callee {
                    self.item(r, e.origin);
                }
                let search = matches!(
                    c.callee,
                    Callee::Intrinsic(
                        Intrinsic::ArrayIncludes
                            | Intrinsic::ArrayIndexOf
                            | Intrinsic::ArrayLastIndexOf
                    )
                );
                let ordering = matches!(
                    c.callee,
                    Callee::Intrinsic(
                        Intrinsic::ArraySort
                            | Intrinsic::ArrayToSorted
                            | Intrinsic::ArrayMin
                            | Intrinsic::ArrayMax
                    )
                );
                let filled = matches!(c.callee, Callee::Intrinsic(Intrinsic::ArrayFilled));
                let expected_kind = if filled {
                    DerivedKind::Copy
                } else if ordering {
                    DerivedKind::Cmp
                } else {
                    DerivedKind::Eq
                };
                require(
                    matches!(c.callee, Callee::Fn(_))
                        || filled && c.hidden.len() <= 1
                        || c.hidden.len() == usize::from(search || ordering),
                    "V3",
                    e.origin,
                );
                for arg in &c.args {
                    match arg {
                        Arg::Value(value) => self.expr(value),
                        Arg::Mut(place, pass) => {
                            require(
                                *pass == MutPass::InPlace
                                    && match c.callee {
                                        Callee::Intrinsic(key) => info(key).changes_receiver,
                                        Callee::Fn(_) => true,
                                        _ => false,
                                    },
                                "V3",
                                e.origin,
                            );
                            self.require_writable(place, e.origin);
                            self.place(place, e.origin, true);
                            // A change through a cell leaves the local, which holds the cell.
                            if let Root::Local(local) = place.root
                                && !matches!(place.steps.first(), Some(Step::Cell))
                            {
                                self.writes[local.0 as usize] += 1;
                            }
                        }
                    }
                }
                for argument in c
                    .hidden
                    .iter()
                    .filter(|_| !matches!(c.callee, Callee::Fn(_)))
                {
                    require(
                        argument.kind == HiddenKind::Derived(expected_kind),
                        "V3",
                        e.origin,
                    );
                    self.hidden_argument(argument, e.origin);
                }
                match c.callee {
                    Callee::Fn(r) => {
                        let ItemType::Fn(f) = self.item(r, e.origin) else {
                            require(false, "V3", e.origin);
                            unreachable!()
                        };
                        require(
                            c.args.len() == f.params.len()
                                && c.type_args.len() == f.type_params.len(),
                            "V3",
                            e.origin,
                        );
                        let needs: Vec<_> = hidden_params(&f.type_params)
                            .map(|(index, need)| (index, need.kind))
                            .collect();
                        require(needs.len() == c.hidden.len(), "V3", e.origin);
                        for ((index, kind), argument) in needs.into_iter().zip(&c.hidden) {
                            require(argument.kind == kind, "V3", e.origin);
                            self.same(argument.of, c.type_args[index], e.origin);
                            self.hidden_argument(argument, e.origin);
                        }
                        for (arg, p) in c.args.iter().zip(&f.params) {
                            require((p.local.0 as usize) < f.locals.len(), "V1", e.origin);
                            require(
                                matches!(arg, Arg::Mut(..)) == (p.mode == ParamMode::Mut),
                                "V3",
                                e.origin,
                            );
                            let (ty, origin) = match arg {
                                Arg::Value(value) => (value.ty, value.origin),
                                Arg::Mut(place, _) => {
                                    let root = match place.root {
                                        Root::Local(local) => self.locals[local].ty,
                                        Root::State(item) => self.ir.state_type(item),
                                    };
                                    (self.ir.projected_type(root, &place.steps), e.origin)
                                }
                            };
                            self.same_bound(ty, f.locals[p.local].ty, &c.type_args, origin);
                        }
                        self.same_bound(e.ty, f.result, &c.type_args, e.origin);
                    }
                    Callee::Hidden { kind, param } => {
                        require((param as usize) < self.type_params.len(), "V3", e.origin);
                        require(
                            self.type_params[param as usize]
                                .needs
                                .iter()
                                .any(|need| need.kind == HiddenKind::Derived(kind)),
                            "V3",
                            e.origin,
                        );
                        require(
                            c.type_args.is_empty()
                                && c.hidden.is_empty()
                                && c.args.len()
                                    == if matches!(kind, DerivedKind::Eq | DerivedKind::Cmp) {
                                        2
                                    } else {
                                        1
                                    },
                            "V3",
                            e.origin,
                        );
                        for argument in &c.args {
                            let argument = argument.as_value().expect("hidden value argument");
                            self.is(argument.ty, Type::Param(param), argument.origin);
                        }
                        if kind == DerivedKind::Copy {
                            self.is(e.ty, Type::Param(param), e.origin)
                        } else {
                            self.is(
                                e.ty,
                                match kind {
                                    DerivedKind::Eq => Type::Bool,
                                    DerivedKind::Cmp => Type::Int,
                                    _ => Type::String,
                                },
                                e.origin,
                            )
                        }
                    }
                    Callee::Local(local) => {
                        require((local.0 as usize) < self.locals.len(), "V1", e.origin);
                        self.reads[local.0 as usize] = true;
                        let Type::Fn { params, result, .. } =
                            self.ty(self.locals[local].ty, e.origin).clone()
                        else {
                            require(false, "V3", e.origin);
                            unreachable!()
                        };
                        require(
                            c.type_args.is_empty()
                                && c.hidden.is_empty()
                                && c.args.len() == params.len(),
                            "V3",
                            e.origin,
                        );
                        for (arg, want) in c.args.iter().zip(params) {
                            let a = arg.as_value().expect("function value argument");
                            self.same(a.ty, want, a.origin);
                        }
                        self.same(e.ty, result, e.origin);
                    }
                    Callee::Intrinsic(key) => self.intrinsic(key, c, e),
                }
            }
            ExprKind::Array(parts) => {
                let Type::Array(element) = *self.ty(e.ty, e.origin) else {
                    require(false, "V3", e.origin);
                    unreachable!()
                };
                for part in parts {
                    let value = part.value();
                    self.expr(value);
                    self.same(
                        value.ty,
                        if matches!(part, ArrayPart::Spread(_)) {
                            e.ty
                        } else {
                            element
                        },
                        value.origin,
                    );
                }
            }
            ExprKind::Tuple(values) => {
                let Type::Tuple(parts) = self.ty(e.ty, e.origin).clone() else {
                    require(false, "V3", e.origin);
                    unreachable!()
                };
                require(values.len() == parts.len(), "V3", e.origin);
                for (value, ty) in values.iter().zip(parts) {
                    self.expr(value);
                    self.same(value.ty, ty, value.origin);
                }
            }
            ExprKind::Variant {
                ty,
                variant,
                payload,
            } => {
                self.same(e.ty, *ty, e.origin);
                let variants = self.ir.enum_variants(*ty).unwrap_or_else(|| {
                    panic!("V3: enum variant type {ty:?}: {:?}", self.ir.types[*ty])
                });
                require((*variant as usize) < variants.len(), "V3", e.origin);
                let fields = &variants[*variant as usize].fields;
                require(
                    payload.len() == fields.len() && !self.ir.is_void_result_ok(*ty, *variant)
                        || payload.is_empty() && self.ir.is_void_result_ok(*ty, *variant),
                    "V3",
                    e.origin,
                );
                for (index, value) in payload.iter().enumerate() {
                    self.expr(value);
                    self.same(
                        value.ty,
                        self.ir
                            .enum_variant_field(*ty, *variant as usize, index)
                            .expect("applied enum payload"),
                        value.origin,
                    );
                }
            }
            ExprKind::Record { ty, fields } => {
                self.same(*ty, e.ty, e.origin);
                let declarations = self.ir.record_fields(*ty);
                require(declarations.is_some(), "V3", e.origin);
                let declarations = declarations.expect("record constructor");
                if matches!(
                    self.ir.legal_for,
                    Some(canoa_base::Target::Ts | canoa_base::Target::Swift)
                ) {
                    require(
                        fields
                            .iter()
                            .enumerate()
                            .all(|(index, field)| field.field as usize == index),
                        "V9",
                        e.origin,
                    );
                }
                require(fields.len() == declarations.len(), "V3", e.origin);
                let mut seen = FxHashSet::default();
                for field in fields {
                    require(
                        (field.field as usize) < declarations.len() && seen.insert(field.field),
                        "V3",
                        e.origin,
                    );
                    self.expr(&field.value);
                    self.same(
                        field.value.ty,
                        declarations[field.field as usize].ty,
                        field.value.origin,
                    );
                }
            }
            ExprKind::Unary {
                op,
                operand,
                mark: _,
                scratch,
            } => {
                self.scratch(*scratch, e.origin);
                self.expr(operand);
                match op {
                    UnOp::Not => {
                        self.is(operand.ty, Type::Bool, e.origin);
                        self.is(e.ty, Type::Bool, e.origin);
                    }
                    UnOp::Neg => {
                        require(
                            matches!(
                                self.ty(operand.ty, e.origin),
                                Type::Int | Type::Float | Type::Fixed(_)
                            ),
                            "V3",
                            e.origin,
                        );
                        self.same(e.ty, operand.ty, e.origin);
                    }
                    UnOp::BitNot => {
                        require(is_whole(self.ty(operand.ty, e.origin)), "V3", e.origin);
                        self.same(e.ty, operand.ty, e.origin);
                    }
                }
            }
            ExprKind::Binary {
                op,
                lhs,
                rhs,
                mark: _,
                scratch,
            } => {
                self.scratch(*scratch, e.origin);
                self.expr(lhs);
                self.expr(rhs);
                let operand = self.ty(lhs.ty, e.origin);
                if matches!(op, BinOp::Shl | BinOp::Shr) {
                    let count = self.ty(rhs.ty, e.origin);
                    require(*count == Type::Int || is_whole(count), "V3", e.origin);
                } else {
                    self.same(lhs.ty, rhs.ty, e.origin);
                }
                let comparison = matches!(
                    op,
                    BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge
                );
                require(
                    if comparison {
                        if matches!(op, BinOp::Eq | BinOp::Ne) {
                            matches!(
                                operand,
                                Type::Bool
                                    | Type::Int
                                    | Type::Float
                                    | Type::Fixed(_)
                                    | Type::String
                                    | Type::Char
                                    | Type::Bytes
                            ) || self.ir.is_plain_enum(lhs.ty)
                                || matches!(operand, Type::Optional(_))
                                    && (matches!(lhs.kind, ExprKind::Lit(Lit::Null))
                                        || matches!(rhs.kind, ExprKind::Lit(Lit::Null)))
                        } else {
                            matches!(
                                operand,
                                Type::Bool
                                    | Type::Int
                                    | Type::Float
                                    | Type::Fixed(_)
                                    | Type::String
                                    | Type::Char
                            )
                        }
                    } else if matches!(
                        op,
                        BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor | BinOp::Shl | BinOp::Shr
                    ) {
                        is_whole(operand)
                    } else {
                        matches!(operand, Type::Int | Type::Float)
                            || matches!(operand, Type::Fixed(fixed)
                                if *op != BinOp::Pow && (*op != BinOp::Div || !fixed.is_whole()))
                            || (*op == BinOp::Add && *operand == Type::String)
                    },
                    "V3",
                    e.origin,
                );
                if comparison {
                    self.is(e.ty, Type::Bool, e.origin)
                } else {
                    self.same(e.ty, lhs.ty, e.origin)
                }
            }
            ExprKind::And(a, b) | ExprKind::Or(a, b) => {
                self.expr(a);
                self.expr(b);
                self.is(a.ty, Type::Bool, a.origin);
                self.is(b.ty, Type::Bool, b.origin);
                self.is(e.ty, Type::Bool, e.origin);
            }
            ExprKind::Coalesce(left, right) => {
                self.expr(left);
                // Only this immediate operand may be an Exit. Its children are
                // checked through expr, including a return payload.
                self.expr_inner(right, false);
                let Type::Optional(inner) = *self.ty(left.ty, left.origin) else {
                    panic!("V3: coalesce needs an optional")
                };
                self.same(inner, e.ty, e.origin);
                self.same(right.ty, e.ty, e.origin);
            }
            ExprKind::Is { operand, variant } => {
                self.expr(operand);
                self.is(e.ty, Type::Bool, e.origin);
                let variants = self.ir.enum_variants(operand.ty);
                require(variants.is_some(), "V3", e.origin);
                require(
                    (*variant as usize) < variants.expect("enum").len(),
                    "V1",
                    e.origin,
                );
            }
            ExprKind::Unwrap { operand, .. } => {
                self.expr(operand);
                let Type::Optional(inner) = *self.ty(operand.ty, operand.origin) else {
                    panic!("V3: unwrap needs an optional")
                };
                self.same(inner, e.ty, e.origin);
            }
            ExprKind::Cond { cond, then, els } => {
                self.expr(cond);
                self.expr(then);
                self.expr(els);
                self.is(cond.ty, Type::Bool, cond.origin);
                self.same(then.ty, e.ty, then.origin);
                self.same(els.ty, e.ty, els.origin);
            }
            ExprKind::Match {
                subject,
                arms,
                consumed,
            } => {
                require(
                    self.ir.legal_for.is_none()
                        || arms.iter().all(|arm| arm.pattern.is_scalar())
                            && self.ir.legal_for != Some(canoa_base::Target::Ts)
                            && (self.ir.legal_for != Some(canoa_base::Target::Swift)
                                || whole
                                    && arms
                                        .iter()
                                        .all(|arm| matches!(&arm.value, ArmValue::Expr(value) if self.ir.types[value.ty] != Type::Never))),
                    "V14 match legalization pending",
                    e.origin,
                );
                require(
                    !arms.is_empty() && self.ir.types[e.ty] != Type::Void,
                    "V3",
                    e.origin,
                );
                self.expr(subject);
                let outside = self.available.clone();
                let before = self.initialized.clone();
                let mut joined = None;
                for arm in arms {
                    self.available.clone_from(&outside);
                    self.initialized.clone_from(&before);
                    let names = self.arm_bindings(&arm.pattern, subject.ty, *consumed, e.origin);
                    if let Some(guard) = &arm.guard {
                        self.expr(guard);
                        self.is(guard.ty, Type::Bool, guard.origin);
                    }
                    match &arm.value {
                        ArmValue::Expr(value) => {
                            self.whole_expr(value);
                            self.same(value.ty, e.ty, value.origin);
                            if self.ir.types[value.ty] != Type::Never {
                                Self::join_initialization(&mut joined, &self.initialized);
                            }
                        }
                        ArmValue::Leave(body) => {
                            require(
                                !self.block_names(body, names),
                                "V3 match block arm must leave",
                                e.origin,
                            );
                        }
                    }
                }
                self.available = outside;
                self.initialized = joined.unwrap_or(before);
            }
            ExprKind::ToCanoa(value) => {
                self.foreign_code(e.origin);
                self.expr(value);
                self.is(value.ty, Type::Foreign, value.origin);
                require(self.ir.types[e.ty] != Type::Foreign, "V3", e.origin);
                if self.ir.converted_what(e.ty).is_some() {
                    let copy = (value.origin, e.ty, Some(CopyReason::Boundary));
                    self.copies.push(copy);
                }
            }
            ExprKind::Foreign(op) => {
                self.foreign_code(e.origin);
                for operand in op.operands() {
                    self.expr(operand);
                }
                let result = match **op {
                    ForeignOp::Test { .. } | ForeignOp::Absent { .. } => Type::Bool,
                    ForeignOp::Assign { .. } => Type::Void,
                    _ => Type::Foreign,
                };
                self.is(e.ty, result, e.origin);
            }
            ExprKind::Template(t) => {
                self.scratch(t.scratch, e.origin);
                for part in &t.parts {
                    if let TemplatePart::Hole(e) = part {
                        self.expr(e);
                        require(
                            !matches!(self.ty(e.ty, e.origin), Type::Void),
                            "V3",
                            e.origin,
                        );
                    }
                }
                self.is(e.ty, Type::String, e.origin);
            }
            ExprKind::Exit(exit) => {
                self.is(e.ty, Type::Never, e.origin);
                match exit {
                    Exit::Return(value) => {
                        require(self.result.is_some(), "V6", e.origin);
                        let result = self.result.expect("checked exit result");
                        if let Some(value) = value {
                            self.expr(value);
                            self.same(value.ty, result, value.origin);
                        } else if self.ir.types[result] != Type::Foreign {
                            self.is(result, Type::Void, e.origin);
                        }
                    }
                    Exit::Break(label) | Exit::Continue(label) => {
                        require(
                            self.valid_jump(*label, matches!(exit, Exit::Continue(_))),
                            "V6",
                            e.origin,
                        );
                        if matches!(exit, Exit::Break(_)) {
                            self.block_break(*label);
                        }
                    }
                }
                if let Some(target) = self.ir.legal_for {
                    require(
                        matches!(
                            target,
                            canoa_base::Target::Rust | canoa_base::Target::Kotlin
                        ),
                        "V9",
                        e.origin,
                    );
                }
            }
        }
    }
    /// A foreign value exists only on TypeScript.
    fn foreign_code(&self, origin: Origin) {
        let target = self.ir.legal_for;
        require(
            target.is_none_or(|target| target == canoa_base::Target::Ts),
            "V9",
            origin,
        );
    }
    fn intrinsic(&mut self, key: Intrinsic, c: &Call, e: &Expr) {
        if let Some(target) = self.ir.legal_for {
            require(info(key).targets.contains(target), "V7", e.origin);
        }
        self.prelude_copy(key, c.args.first().and_then(Arg::as_value), e);
        if matches!(
            key,
            Intrinsic::ErrorFrom
                | Intrinsic::ErrorName
                | Intrinsic::ErrorMessage
                | Intrinsic::ErrorEq
                | Intrinsic::ErrorShow
        ) {
            let count = if matches!(key, Intrinsic::ErrorFrom | Intrinsic::ErrorEq) {
                2
            } else {
                1
            };
            require(
                c.args.len() == count && c.type_args.is_empty() && c.hidden.is_empty(),
                "V3",
                e.origin,
            );
            for argument in &c.args {
                let Some(value) = argument.as_value() else {
                    panic!("V3: error intrinsic value")
                };
                require(
                    if key == Intrinsic::ErrorFrom {
                        self.ir.types[value.ty] == Type::String
                    } else {
                        self.ir.is_error(value.ty)
                    },
                    "V3",
                    value.origin,
                );
            }
            require(
                match key {
                    Intrinsic::ErrorFrom => self.ir.is_error(e.ty),
                    Intrinsic::ErrorEq => self.ir.types[e.ty] == Type::Bool,
                    _ => self.ir.types[e.ty] == Type::String,
                },
                "V3",
                e.origin,
            );
            return;
        }
        if key == Intrinsic::ArrayJoin {
            require(c.args.len() == 2 && c.type_args.is_empty(), "V3", e.origin);
            let Some(receiver) = c.args[0].as_value() else {
                require(false, "V3", e.origin);
                unreachable!()
            };
            let Some(separator) = c.args[1].as_value() else {
                require(false, "V3", e.origin);
                unreachable!()
            };
            require(
                matches!(self.ty(receiver.ty, e.origin), Type::Array(element) if matches!(self.ir.types[*element], Type::Never | Type::Bool | Type::Int | Type::Float | Type::Fixed(_) | Type::String | Type::Char)),
                "V3",
                e.origin,
            );
            self.is(separator.ty, Type::String, separator.origin);
            self.is(e.ty, Type::String, e.origin);
            return;
        }
        if matches!(
            key,
            Intrinsic::ArraySort
                | Intrinsic::ArrayToSorted
                | Intrinsic::ArrayMin
                | Intrinsic::ArrayMax
        ) {
            require(c.args.len() == 1 && c.type_args.len() == 1, "V3", e.origin);
            let element = c.type_args[0];
            let array = match &c.args[0] {
                Arg::Mut(place, MutPass::InPlace) if key == Intrinsic::ArraySort => {
                    self.ir.projected_type(
                        match place.root {
                            Root::Local(local) => self.local(local, e.origin).ty,
                            Root::State(item) => match self.item(item, e.origin) {
                                ItemType::State(ty) => ty,
                                _ => {
                                    require(false, "V3", e.origin);
                                    unreachable!()
                                }
                            },
                        },
                        &place.steps,
                    )
                }
                Arg::Value(value) if key != Intrinsic::ArraySort => value.ty,
                _ => {
                    require(false, "V3", e.origin);
                    unreachable!()
                }
            };
            require(
                matches!(self.ty(array, e.origin), Type::Array(inner) if *inner == element),
                "V3",
                e.origin,
            );
            self.same(c.hidden[0].of, element, e.origin);
            require(self.comparable[element.0 as usize], "V3", e.origin);
            if key == Intrinsic::ArraySort {
                self.is(e.ty, Type::Void, e.origin);
            } else if key == Intrinsic::ArrayToSorted {
                self.same(e.ty, array, e.origin);
            } else {
                require(
                    matches!(self.ty(e.ty, e.origin), Type::Optional(inner) if *inner == element),
                    "V3",
                    e.origin,
                );
            }
            return;
        }
        if matches!(
            key,
            Intrinsic::ArrayIncludes | Intrinsic::ArrayIndexOf | Intrinsic::ArrayLastIndexOf
        ) {
            require(c.args.len() == 2 && c.type_args.len() == 1, "V3", e.origin);
            let element = c.type_args[0];
            require(
                c.args.iter().all(|arg| matches!(arg, Arg::Value(_))),
                "V3",
                e.origin,
            );
            let receiver = c.args[0].as_value().expect("search receiver");
            require(
                matches!(self.ty(receiver.ty, e.origin), Type::Array(inner) if *inner == element),
                "V3",
                e.origin,
            );
            self.same(c.args[1].as_value().expect("query").ty, element, e.origin);
            self.same(c.hidden[0].of, element, e.origin);
            if key == Intrinsic::ArrayIncludes {
                self.is(e.ty, Type::Bool, e.origin);
            } else {
                require(
                    matches!(self.ty(e.ty, e.origin), Type::Optional(inner) if self.ir.types[*inner] == Type::Int),
                    "V3",
                    e.origin,
                );
            }
            return;
        }
        if let Intrinsic::RangeNew | Intrinsic::RangeReversed | Intrinsic::RangeStep = key {
            let params: &[Type] = match key {
                Intrinsic::RangeNew => &[Type::Int, Type::Int, Type::Bool],
                Intrinsic::RangeStep => &[Type::Range, Type::Int],
                _ => &[Type::Range],
            };
            require(c.args.len() == params.len(), "V3", e.origin);
            for (arg, param) in c.args.iter().zip(params) {
                let value = arg.as_value();
                require(value.is_some(), "V3", e.origin);
                let value = value.expect("range argument");
                self.is(value.ty, param.clone(), value.origin);
            }
            self.is(e.ty, Type::Range, e.origin);
            return;
        }
        if key == Intrinsic::ArrayFilled {
            require(c.args.len() == 2 && c.type_args.len() == 1, "V3", e.origin);
            require(
                c.args.iter().all(|arg| matches!(arg, Arg::Value(_))),
                "V3",
                e.origin,
            );
            let element = c.type_args[0];
            self.is(
                c.args[0].as_value().expect("filled count").ty,
                Type::Int,
                e.origin,
            );
            self.same(
                c.args[1].as_value().expect("filled value").ty,
                element,
                e.origin,
            );
            require(
                matches!(self.ty(e.ty, e.origin), Type::Array(inner) if *inner == element),
                "V3",
                e.origin,
            );
            return;
        }
        if matches!(
            key,
            Intrinsic::ArrayLength
                | Intrinsic::ArrayAt
                | Intrinsic::ArrayPush
                | Intrinsic::ArrayFirst
                | Intrinsic::ArrayLast
                | Intrinsic::ArrayPop
                | Intrinsic::ArrayShift
                | Intrinsic::ArrayUnshift
                | Intrinsic::ArrayClear
                | Intrinsic::ArraySwap
                | Intrinsic::ArraySortCmp
                | Intrinsic::ArrayReverse
                | Intrinsic::ArraySlice
                | Intrinsic::ArraySplice
                | Intrinsic::ArrayConcat
                | Intrinsic::ArrayToReversed
                | Intrinsic::ArrayEntries
        ) {
            let count = match key {
                Intrinsic::ArrayAt
                | Intrinsic::ArrayPush
                | Intrinsic::ArrayUnshift
                | Intrinsic::ArraySortCmp
                | Intrinsic::ArrayConcat => 2,
                Intrinsic::ArraySwap | Intrinsic::ArraySlice => 3,
                Intrinsic::ArraySplice => 4,
                _ => 1,
            };
            require(c.args.len() == count, "V3", e.origin);
            let array = if info(key).changes_receiver {
                let Arg::Mut(place, MutPass::InPlace) = &c.args[0] else {
                    require(false, "V3", e.origin);
                    unreachable!()
                };
                let root = match place.root {
                    Root::Local(local) => self.local(local, e.origin).ty,
                    Root::State(reference) => match self.item(reference, e.origin) {
                        ItemType::State(ty) => ty,
                        _ => unreachable!(),
                    },
                };
                self.ir.projected_type(root, &place.steps)
            } else {
                let receiver = c.args[0].as_value();
                require(receiver.is_some(), "V3", e.origin);
                receiver.expect("array receiver").ty
            };
            let Type::Array(element) = *self.ty(array, e.origin) else {
                require(false, "V3", e.origin);
                unreachable!()
            };
            for (index, arg) in c.args[1..].iter().enumerate() {
                let value = arg.as_value();
                require(value.is_some(), "V3", e.origin);
                let value = value.expect("array argument");
                if matches!(key, Intrinsic::ArrayPush | Intrinsic::ArrayUnshift)
                    || key == Intrinsic::ArraySplice && index == 2
                {
                    self.same(value.ty, array, value.origin);
                } else if key == Intrinsic::ArrayConcat {
                    require(
                        matches!(self.ty(value.ty, value.origin), Type::Array(inner) if *inner == array),
                        "V3",
                        value.origin,
                    );
                } else if key == Intrinsic::ArraySlice && index == 1 {
                    let ty = match *self.ty(value.ty, value.origin) {
                        Type::Optional(inner) => inner,
                        _ => value.ty,
                    };
                    self.is(ty, Type::Int, value.origin);
                } else if key == Intrinsic::ArraySortCmp {
                    require(
                        matches!(self.ty(value.ty, value.origin), Type::Fn { params, is_async: false, .. }
                            if **params == [element, element]),
                        "V3",
                        value.origin,
                    );
                } else {
                    self.is(value.ty, Type::Int, value.origin);
                }
            }
            if matches!(
                key,
                Intrinsic::ArrayAt
                    | Intrinsic::ArrayFirst
                    | Intrinsic::ArrayLast
                    | Intrinsic::ArrayPop
                    | Intrinsic::ArrayShift
            ) {
                require(
                    match self.ty(element, e.origin) {
                        Type::Optional(_) => e.ty == element,
                        _ => {
                            matches!(self.ty(e.ty, e.origin), Type::Optional(inner) if *inner == element)
                        }
                    },
                    "V3",
                    e.origin,
                );
            } else if key == Intrinsic::ArrayEntries {
                let Type::Array(pair) = self.ty(e.ty, e.origin) else {
                    require(false, "V3", e.origin);
                    unreachable!()
                };
                require(
                    matches!(self.ty(*pair, e.origin), Type::Tuple(parts)
                    if parts.len() == 2 && matches!(self.ty(parts[0], e.origin), Type::Int)
                        && parts[1] == element),
                    "V3",
                    e.origin,
                );
            } else if matches!(
                key,
                Intrinsic::ArraySlice
                    | Intrinsic::ArraySplice
                    | Intrinsic::ArrayConcat
                    | Intrinsic::ArrayToReversed
            ) {
                self.same(e.ty, array, e.origin);
            } else {
                self.is(
                    e.ty,
                    if key == Intrinsic::ArrayLength {
                        Type::Int
                    } else {
                        Type::Void
                    },
                    e.origin,
                );
            }
            return;
        }
        if matches!(
            key,
            Intrinsic::MapConstruct
                | Intrinsic::MapConstructEntries
                | Intrinsic::MapSize
                | Intrinsic::MapGet
                | Intrinsic::MapSet
                | Intrinsic::MapHas
                | Intrinsic::MapDelete
                | Intrinsic::MapClear
                | Intrinsic::MapKeys
                | Intrinsic::MapValues
                | Intrinsic::MapEntries
        ) {
            if key == Intrinsic::MapConstruct {
                require(c.args.is_empty(), "V3", e.origin);
                require(
                    matches!(self.ty(e.ty, e.origin), Type::Map(_, _)),
                    "V3",
                    e.origin,
                );
                return;
            }
            if key == Intrinsic::MapConstructEntries {
                require(c.args.len() == 1, "V3", e.origin);
                let Type::Map(key_ty, val_ty) = *self.ty(e.ty, e.origin) else {
                    require(false, "V3", e.origin);
                    unreachable!()
                };
                let arg = c.args[0].as_value();
                require(arg.is_some(), "V3", e.origin);
                let arg = arg.expect("map entries argument");
                let Type::Array(pair) = *self.ty(arg.ty, arg.origin) else {
                    require(false, "V3", arg.origin);
                    unreachable!()
                };
                require(
                    matches!(self.ty(pair, arg.origin), Type::Tuple(parts) if parts.len() == 2 && parts[0] == key_ty && parts[1] == val_ty),
                    "V3",
                    arg.origin,
                );
                return;
            }
            let count = match key {
                Intrinsic::MapGet | Intrinsic::MapHas | Intrinsic::MapDelete => 2,
                Intrinsic::MapSet => 3,
                _ => 1,
            };
            require(c.args.len() == count, "V3", e.origin);
            let map_ty = if info(key).changes_receiver {
                let Arg::Mut(place, MutPass::InPlace) = &c.args[0] else {
                    require(false, "V3", e.origin);
                    unreachable!()
                };
                let root = match place.root {
                    Root::Local(local) => self.local(local, e.origin).ty,
                    Root::State(reference) => match self.item(reference, e.origin) {
                        ItemType::State(ty) => ty,
                        _ => unreachable!(),
                    },
                };
                self.ir.projected_type(root, &place.steps)
            } else {
                let receiver = c.args[0].as_value();
                require(receiver.is_some(), "V3", e.origin);
                receiver.expect("map receiver").ty
            };
            let Type::Map(key_ty, val_ty) = *self.ty(map_ty, e.origin) else {
                require(false, "V3", e.origin);
                unreachable!()
            };
            if count >= 2 {
                let k = c.args[1].as_value();
                require(k.is_some(), "V3", e.origin);
                let k = k.expect("map key");
                self.same(k.ty, key_ty, k.origin);
            }
            if count == 3 {
                let v = c.args[2].as_value();
                require(v.is_some(), "V3", e.origin);
                let v = v.expect("map value");
                self.same(v.ty, val_ty, v.origin);
            }
            match key {
                Intrinsic::MapSize => self.is(e.ty, Type::Int, e.origin),
                Intrinsic::MapHas | Intrinsic::MapDelete => self.is(e.ty, Type::Bool, e.origin),
                Intrinsic::MapSet | Intrinsic::MapClear => self.is(e.ty, Type::Void, e.origin),
                Intrinsic::MapGet => {
                    let ok = match self.ty(val_ty, e.origin) {
                        Type::Optional(_) => e.ty == val_ty,
                        _ => {
                            matches!(self.ty(e.ty, e.origin), Type::Optional(inner) if *inner == val_ty)
                        }
                    };
                    require(ok, "V3", e.origin);
                }
                Intrinsic::MapKeys => {
                    require(
                        matches!(self.ty(e.ty, e.origin), Type::Array(inner) if *inner == key_ty),
                        "V3",
                        e.origin,
                    );
                }
                Intrinsic::MapValues => {
                    require(
                        matches!(self.ty(e.ty, e.origin), Type::Array(inner) if *inner == val_ty),
                        "V3",
                        e.origin,
                    );
                }
                Intrinsic::MapEntries => {
                    let Type::Array(pair) = *self.ty(e.ty, e.origin) else {
                        require(false, "V3", e.origin);
                        unreachable!()
                    };
                    require(
                        matches!(self.ty(pair, e.origin), Type::Tuple(parts) if parts.len() == 2 && parts[0] == key_ty && parts[1] == val_ty),
                        "V3",
                        e.origin,
                    );
                }
                _ => unreachable!(),
            }
            return;
        }
        if matches!(
            key,
            Intrinsic::TextwriterConstruct
                | Intrinsic::TextwriterWrite
                | Intrinsic::TextwriterToString
        ) {
            let writes = key == Intrinsic::TextwriterWrite;
            let count = match key {
                Intrinsic::TextwriterConstruct => c.args.len().min(1),
                Intrinsic::TextwriterWrite => 2,
                _ => 1,
            };
            require(c.args.len() == count, "V3", e.origin);
            let receiver = c.args.first().map(|receiver| match receiver {
                Arg::Mut(place, MutPass::InPlace) if writes => {
                    let root = match place.root {
                        Root::Local(local) => self.local(local, e.origin).ty,
                        Root::State(reference) => match self.item(reference, e.origin) {
                            ItemType::State(ty) => ty,
                            _ => unreachable!(),
                        },
                    };
                    self.ir.projected_type(root, &place.steps)
                }
                Arg::Value(value) if !writes => value.ty,
                _ => {
                    require(false, "V3", e.origin);
                    unreachable!()
                }
            });
            if let Some(receiver) = receiver {
                // Rust writes into a string that grows in place as into a writer, and so does Kotlin into one of
                // module state (numbers-and-text, 11.2).
                let state = matches!(c.args[0], Arg::Mut(ref place, _) if matches!(place.root, Root::State(_)));
                let grows = writes
                    && match self.ir.legal_for {
                        Some(canoa_base::Target::Rust) => true,
                        Some(canoa_base::Target::Kotlin) => state,
                        _ => false,
                    }
                    && *self.ty(receiver, e.origin) == Type::String;
                if !grows {
                    self.is(receiver, Type::TextWriter, e.origin);
                }
            }
            if writes {
                let text = c.args[1].as_value();
                require(text.is_some(), "V3", e.origin);
                let text = text.expect("written text");
                self.is(text.ty, Type::String, text.origin);
            }
            let result = match key {
                Intrinsic::TextwriterConstruct => Type::TextWriter,
                Intrinsic::TextwriterWrite => Type::Void,
                _ => Type::String,
            };
            self.is(e.ty, result, e.origin);
            return;
        }
        if matches!(
            key,
            Intrinsic::SetConstruct
                | Intrinsic::SetConstructValues
                | Intrinsic::SetSize
                | Intrinsic::SetHas
                | Intrinsic::SetAdd
                | Intrinsic::SetDelete
                | Intrinsic::SetClear
                | Intrinsic::SetValues
        ) {
            if key == Intrinsic::SetConstruct {
                require(c.args.is_empty(), "V3", e.origin);
                require(
                    matches!(self.ty(e.ty, e.origin), Type::Set(_)),
                    "V3",
                    e.origin,
                );
                return;
            }
            if key == Intrinsic::SetConstructValues {
                require(c.args.len() == 1, "V3", e.origin);
                let Type::Set(elem_ty) = *self.ty(e.ty, e.origin) else {
                    require(false, "V3", e.origin);
                    unreachable!()
                };
                let arg = c.args[0].as_value();
                require(arg.is_some(), "V3", e.origin);
                let arg = arg.expect("set values argument");
                require(
                    matches!(self.ty(arg.ty, arg.origin), Type::Array(inner) if *inner == elem_ty),
                    "V3",
                    arg.origin,
                );
                return;
            }
            let count = match key {
                Intrinsic::SetHas | Intrinsic::SetAdd | Intrinsic::SetDelete => 2,
                _ => 1,
            };
            require(c.args.len() == count, "V3", e.origin);
            let set_ty = if info(key).changes_receiver {
                let Arg::Mut(place, MutPass::InPlace) = &c.args[0] else {
                    require(false, "V3", e.origin);
                    unreachable!()
                };
                let root = match place.root {
                    Root::Local(local) => self.local(local, e.origin).ty,
                    Root::State(reference) => match self.item(reference, e.origin) {
                        ItemType::State(ty) => ty,
                        _ => unreachable!(),
                    },
                };
                self.ir.projected_type(root, &place.steps)
            } else {
                let receiver = c.args[0].as_value();
                require(receiver.is_some(), "V3", e.origin);
                receiver.expect("set receiver").ty
            };
            let Type::Set(elem_ty) = *self.ty(set_ty, e.origin) else {
                require(false, "V3", e.origin);
                unreachable!()
            };
            if count == 2 {
                let v = c.args[1].as_value();
                require(v.is_some(), "V3", e.origin);
                let v = v.expect("set element");
                self.same(v.ty, elem_ty, v.origin);
            }
            match key {
                Intrinsic::SetSize => self.is(e.ty, Type::Int, e.origin),
                Intrinsic::SetHas | Intrinsic::SetDelete => self.is(e.ty, Type::Bool, e.origin),
                Intrinsic::SetAdd | Intrinsic::SetClear => self.is(e.ty, Type::Void, e.origin),
                Intrinsic::SetValues => {
                    require(
                        matches!(self.ty(e.ty, e.origin), Type::Array(inner) if *inner == elem_ty),
                        "V3",
                        e.origin,
                    );
                }
                _ => unreachable!(),
            }
            return;
        }
        if matches!(key, crate::http_intrinsics!()) {
            let http = |ty: TypeId, name: HttpType| matches!(self.ir.types[ty], Type::Named { decl, .. } if self.ir.decls[decl].name == Name::Made(MadeName::Http(name)));
            let string = |ty: TypeId| self.ir.types[ty] == Type::String;
            let types: Vec<TypeId> = c
                .args
                .iter()
                .map(|arg| match arg {
                    Arg::Value(value) => value.ty,
                    Arg::Mut(place, _) => {
                        let root = match place.root {
                            Root::Local(local) => self.local(local, e.origin).ty,
                            Root::State(reference) => self.ir.state_type(reference),
                        };
                        self.ir.projected_type(root, &place.steps)
                    }
                })
                .collect();
            let headers = |ty: TypeId| self.ir.is_headers(ty);
            let valid = match (key, types.as_slice()) {
                (Intrinsic::HttpHeadersConstruct, [entries]) => {
                    matches!(self.ir.types[*entries], Type::Array(_)) && headers(e.ty)
                }
                (Intrinsic::HttpHeadersGet, [of, name]) => {
                    headers(*of)
                        && string(*name)
                        && matches!(self.ir.types[e.ty], Type::Optional(inner) if string(inner))
                }
                (Intrinsic::HttpHeadersSet, [of, name, value]) => {
                    headers(*of)
                        && string(*name)
                        && string(*value)
                        && self.ir.types[e.ty] == Type::Void
                }
                (Intrinsic::HttpHeadersEq, [left, right]) => {
                    headers(*left) && headers(*right) && self.ir.types[e.ty] == Type::Bool
                }
                (Intrinsic::HttpHeadersShow, [of]) => headers(*of) && string(e.ty),
                (Intrinsic::HttpFetch, [options]) => http(*options, HttpType::FetchOptions),
                (Intrinsic::HttpServe, [options, handler]) => {
                    http(*options, HttpType::ServeOptions)
                        && matches!(self.ir.types[*handler], Type::Fn { is_async: true, .. })
                }
                _ => false,
            };
            require(valid && c.type_args.is_empty(), "V3", e.origin);
            return;
        }
        let args = c
            .args
            .iter()
            .map(|arg| arg.as_value().expect("validated value argument"))
            .collect::<Vec<_>>();
        let signature = crate::intrinsic::text_signature(key)
            .map(|(parameters, result)| {
                (
                    [&[crate::intrinsic::text_receiver(key)], parameters].concat(),
                    result,
                )
            })
            .or_else(|| crate::intrinsic::number_signature(key, self.ty(e.ty, e.origin)));
        if let Some((parameters, result)) = signature {
            require(
                args.len() == parameters.len() && c.type_args.is_empty(),
                "V3",
                e.origin,
            );
            for (argument, want) in args.iter().zip(parameters) {
                require(
                    matches!(
                        want,
                        Type::Int
                            | Type::Float
                            | Type::Fixed(_)
                            | Type::String
                            | Type::Char
                            | Type::Bytes
                    ),
                    "V3",
                    e.origin,
                );
                self.is(argument.ty, want, argument.origin);
            }
            let of = |id: TypeId, want: &Type| self.ir.types[id] == *want;
            require(
                match (self.ty(e.ty, e.origin), result) {
                    (found, TextResult::Plain(want)) => *found == want,
                    (Type::Optional(inner), TextResult::Optional(want)) => of(*inner, &want),
                    (Type::Array(inner), TextResult::Array(want)) => of(*inner, &want),
                    (Type::Optional(inner), TextResult::Pair) => {
                        matches!(&self.ir.types[*inner], Type::Tuple(parts)
                            if parts.len() == 2 && parts.iter().all(|part| of(*part, &Type::String)))
                    }
                    _ => false,
                },
                "V3",
                e.origin,
            );
            return;
        }
        if key == Intrinsic::BytesFrom {
            require(args.len() == 1 && c.type_args.is_empty(), "V3", e.origin);
            require(
                matches!(self.ty(args[0].ty, args[0].origin), Type::Array(element)
                    if self.ir.types[*element] == Type::Fixed(canoa_base::Fixed::U8)),
                "V3",
                e.origin,
            );
            self.is(e.ty, Type::Bytes, e.origin);
            return;
        }
        if key == Intrinsic::JsonStringify {
            let text = self.ir.types[e.ty] == Type::String;
            let legal = self.ir.legal_for == Some(canoa_base::Target::Ts);
            require(text && legal && args.len() == 1, "V3", e.origin);
            return;
        }
        if matches!(key, crate::json_intrinsics!()) {
            let runtime = |ty: TypeId, name: MadeName| matches!(self.ir.types[ty], Type::Named { decl, .. } if self.ir.decls[decl].name == Name::Made(name));
            let mut args = args.as_slice();
            if !matches!(
                key,
                Intrinsic::JsonParse | Intrinsic::JsonQuote | Intrinsic::JsonBase64
            ) {
                let reader = args
                    .first()
                    .is_some_and(|arg| runtime(arg.ty, MadeName::JsonReader));
                require(reader, "V3", e.origin);
                args = &args[1..];
            }
            let params: &[Type] = match key {
                Intrinsic::JsonParse | Intrinsic::JsonQuote => &[Type::String],
                Intrinsic::JsonBase64 => &[Type::Bytes],
                Intrinsic::JsonError => &[],
                Intrinsic::JsonKind | Intrinsic::JsonRead | Intrinsic::JsonUnknown => &[Type::Int],
                Intrinsic::JsonField | Intrinsic::JsonMissing => &[Type::Int, Type::String],
                _ => &[Type::Int, Type::Int],
            };
            require(
                args.len() == params.len()
                    && c.type_args.is_empty()
                    && args
                        .iter()
                        .zip(params)
                        .all(|(arg, want)| self.ir.types[arg.ty] == *want),
                "V3",
                e.origin,
            );
            let result = match key {
                Intrinsic::JsonParse => runtime(e.ty, MadeName::JsonReader),
                Intrinsic::JsonError | Intrinsic::JsonMissing | Intrinsic::JsonUnknown => {
                    runtime(e.ty, MadeName::JsonError)
                }
                Intrinsic::JsonRead => matches!(self.ir.types[e.ty], Type::Optional(_)),
                Intrinsic::JsonKey | Intrinsic::JsonQuote | Intrinsic::JsonBase64 => {
                    self.ir.types[e.ty] == Type::String
                }
                _ => self.ir.types[e.ty] == Type::Int,
            };
            require(result, "V3", e.origin);
            return;
        }
        let function = match key {
            Intrinsic::TimeNow => Some((None, Type::Int)),
            Intrinsic::TimeMonotonic => Some((None, Type::Float)),
            Intrinsic::TimeSleep => Some((Some(Type::Int), Type::Void)),
            Intrinsic::ProcessExit => Some((Some(Type::Int), Type::Never)),
            Intrinsic::HtmlEscape => Some((Some(Type::String), Type::String)),
            Intrinsic::EnvGet | Intrinsic::ProcessArgs => {
                let (param, inner) = match self.ty(e.ty, e.origin) {
                    Type::Optional(inner) if key == Intrinsic::EnvGet => {
                        (Some(Type::String), *inner)
                    }
                    Type::Array(inner) if key == Intrinsic::ProcessArgs => (None, *inner),
                    _ => return require(false, "V3", e.origin),
                };
                self.is(inner, Type::String, e.origin);
                Some((param, self.ir.types[e.ty].clone()))
            }
            _ => None,
        };
        if let Some((param, result)) = function {
            require(
                args.len() == usize::from(param.is_some()) && c.type_args.is_empty(),
                "V3",
                e.origin,
            );
            if let Some(param) = param {
                self.is(args[0].ty, param, args[0].origin);
            }
            self.is(e.ty, result, e.origin);
            return;
        }
        if key == Intrinsic::IntParse {
            require(args.len() == 1 && c.type_args.is_empty(), "V3", e.origin);
            self.is(args[0].ty, Type::String, args[0].origin);
            require(
                matches!(self.ty(e.ty, e.origin), Type::Optional(inner) if self.ir.types[*inner] == Type::Int),
                "V3",
                e.origin,
            );
            return;
        }
        if matches!(key, Intrinsic::TaskWait | Intrinsic::TaskAll) {
            require(args.len() == 1 && c.type_args.is_empty(), "V3", e.origin);
            let (task, result) = if key == Intrinsic::TaskAll {
                let (Type::Array(task), Type::Array(result)) =
                    (&self.ir.types[args[0].ty], &self.ir.types[e.ty])
                else {
                    require(false, "V3", e.origin);
                    return;
                };
                (*task, *result)
            } else {
                (args[0].ty, e.ty)
            };
            require(
                self.ir.is_task(task)
                    && matches!(&self.ir.types[task], Type::Named { args, .. } if args[..] == [result]),
                "V3",
                e.origin,
            );
            // The call stores the result that the task holds: one copy for the call, with its entry
            // (values-and-ownership, section 4.5, point 11).
            // Its source is the operand of `await`, inside the call, which legalization may name again.
            if self.ir.options.ownership
                && !matches!(
                    self.ir.classes[result],
                    TypeClass::Plain | TypeClass::Handle
                )
            {
                self.copies
                    .push((e.origin, result, Some(CopyReason::CannotMove)));
            }
            return;
        }
        if matches!(key, Intrinsic::ResultOk | Intrinsic::ResultErr) {
            require(args.len() == 1 && c.type_args.is_empty(), "V3", e.origin);
            let Type::Named {
                decl,
                args: type_args,
            } = self.ty(args[0].ty, args[0].origin).clone()
            else {
                require(false, "V3", e.origin);
                return;
            };
            require(
                self.ir.decls[decl].name == Name::Made(MadeName::Result) && type_args.len() == 2,
                "V3",
                e.origin,
            );
            let picked = type_args[usize::from(key == Intrinsic::ResultErr)];
            if key == Intrinsic::ResultOk {
                require(*self.ty(picked, e.origin) != Type::Void, "V3", e.origin);
            }
            require(
                !matches!(self.ty(picked, e.origin), Type::Optional(_)),
                "V3",
                e.origin,
            );
            let Type::Optional(inner) = *self.ty(e.ty, e.origin) else {
                require(false, "V3", e.origin);
                return;
            };
            self.same(picked, inner, e.origin);
            return;
        }
        if key == Intrinsic::CellNew {
            let (&[value], &Type::Cell(inner)) = (args.as_slice(), self.ty(e.ty, e.origin)) else {
                require(false, "V3", e.origin);
                return;
            };
            self.same(value.ty, inner, e.origin);
            return;
        }
        let count = match key {
            Intrinsic::CorePrint
            | Intrinsic::IntConstruct
            | Intrinsic::FloatConstruct
            | Intrinsic::StringConstruct
            | Intrinsic::MathFloor
            | Intrinsic::MathCeil
            | Intrinsic::MathTrunc
            | Intrinsic::MathRound
            | Intrinsic::MathSqrt
            | Intrinsic::StringCount
            | Intrinsic::CoreTestQuote
            | Intrinsic::CoreTestCheck
            | Intrinsic::CoreNativeIn => 1,
            Intrinsic::CoreAssert => {
                if args.len() == 1 {
                    1
                } else {
                    2
                }
            }
            Intrinsic::IntDiv | Intrinsic::FixedDiv | Intrinsic::CoreTestFail => 2,
            Intrinsic::FixedConstruct | Intrinsic::FixedWrap => 1,
            Intrinsic::CoreTestFailEqual => 3,
            Intrinsic::CoreProbe => 4,
            Intrinsic::CoreTrap => {
                if args.is_empty() {
                    0
                } else {
                    1
                }
            }
            _ => 0,
        };
        require(args.len() == count, "V3", e.origin);
        let result = match key {
            Intrinsic::CorePrint
            | Intrinsic::CoreAssert
            | Intrinsic::CoreTestFail
            | Intrinsic::CoreTestFailEqual
            | Intrinsic::CoreProbe => Type::Void,
            Intrinsic::ErrorFrom
            | Intrinsic::ErrorName
            | Intrinsic::ErrorMessage
            | Intrinsic::ErrorEq
            | Intrinsic::ErrorShow => unreachable!("error intrinsic handled above"),
            Intrinsic::CellNew => unreachable!("a cell is handled above"),
            Intrinsic::CoreTestCheck | Intrinsic::CoreProbeOn => Type::Bool,
            Intrinsic::CoreNativeIn => self.ir.types[e.ty].clone(),
            Intrinsic::CoreTrap => Type::Never,
            crate::text_intrinsics!() | crate::number_intrinsics!() => {
                unreachable!("signature handled above")
            }
            Intrinsic::IntParse
            | Intrinsic::ResultOk
            | Intrinsic::ResultErr
            | Intrinsic::TaskWait
            | Intrinsic::TaskAll
            | Intrinsic::TimeNow
            | Intrinsic::TimeMonotonic
            | Intrinsic::TimeSleep
            | Intrinsic::EnvGet
            | Intrinsic::ProcessExit
            | Intrinsic::ProcessArgs
            | Intrinsic::HtmlEscape
            | crate::json_intrinsics!()
            | crate::http_intrinsics!() => {
                unreachable!("optional result handled above")
            }
            Intrinsic::IntConstruct
            | Intrinsic::IntMIN
            | Intrinsic::IntMAX
            | Intrinsic::IntDiv
            | Intrinsic::MathFloor
            | Intrinsic::MathCeil
            | Intrinsic::MathTrunc
            | Intrinsic::MathRound
            | Intrinsic::StringCount => Type::Int,
            Intrinsic::FloatConstruct
            | Intrinsic::FloatNaN
            | Intrinsic::FloatInfinity
            | Intrinsic::MathSqrt => Type::Float,
            Intrinsic::FixedConstruct | Intrinsic::FixedWrap | Intrinsic::FixedDiv => {
                let ty = self.ty(e.ty, e.origin);
                require(
                    is_whole(ty)
                        || key == Intrinsic::FixedConstruct
                            && *ty == Type::Fixed(canoa_base::Fixed::F32),
                    "V3",
                    e.origin,
                );
                ty.clone()
            }
            Intrinsic::StringConstruct | Intrinsic::CoreTestQuote => Type::String,
            Intrinsic::ArrayLength
            | Intrinsic::ArrayPush
            | Intrinsic::ArrayAt
            | Intrinsic::ArrayFirst
            | Intrinsic::ArrayLast
            | Intrinsic::ArrayPop
            | Intrinsic::ArrayShift
            | Intrinsic::ArrayUnshift
            | Intrinsic::ArrayClear
            | Intrinsic::ArraySwap
            | Intrinsic::ArrayReverse
            | Intrinsic::ArraySlice
            | Intrinsic::ArraySplice
            | Intrinsic::ArrayConcat
            | Intrinsic::ArrayFilled
            | Intrinsic::ArrayToReversed
            | Intrinsic::ArrayEntries
            | Intrinsic::ArrayIncludes
            | Intrinsic::ArrayIndexOf
            | Intrinsic::ArrayLastIndexOf
            | Intrinsic::ArraySort
            | Intrinsic::ArraySortCmp
            | Intrinsic::ArrayToSorted
            | Intrinsic::ArrayMin
            | Intrinsic::ArrayMax
            | Intrinsic::ArrayJoin
            | Intrinsic::MapConstruct
            | Intrinsic::MapConstructEntries
            | Intrinsic::MapSize
            | Intrinsic::MapGet
            | Intrinsic::MapSet
            | Intrinsic::MapHas
            | Intrinsic::MapDelete
            | Intrinsic::MapClear
            | Intrinsic::MapKeys
            | Intrinsic::MapValues
            | Intrinsic::MapEntries
            | Intrinsic::SetConstruct
            | Intrinsic::SetConstructValues
            | Intrinsic::SetSize
            | Intrinsic::SetHas
            | Intrinsic::SetAdd
            | Intrinsic::SetDelete
            | Intrinsic::SetClear
            | Intrinsic::SetValues
            | Intrinsic::TextwriterConstruct
            | Intrinsic::TextwriterWrite
            | Intrinsic::TextwriterToString
            | Intrinsic::RangeNew
            | Intrinsic::RangeReversed
            | Intrinsic::RangeStep => {
                unreachable!("array/map/set/writer intrinsic handled above")
            }
        };
        self.is(e.ty, result, e.origin);
        for (n, a) in args.iter().enumerate() {
            let t = self.ty(a.ty, a.origin);
            let ok = match key {
                Intrinsic::CorePrint | Intrinsic::StringConstruct => {
                    let display = match t {
                        Type::Optional(inner) => self.ty(*inner, a.origin),
                        _ => t,
                    };
                    matches!(
                        display,
                        Type::Bool
                            | Type::Int
                            | Type::Float
                            | Type::Fixed(_)
                            | Type::String
                            | Type::Char
                            | Type::Never
                    )
                }
                Intrinsic::CoreTestCheck => *t == Type::Bool,
                // The checker admits only the types with work at their top.
                Intrinsic::CoreNativeIn => {
                    matches!(
                        t,
                        Type::Int | Type::Fixed(_) | Type::Char | Type::Optional(_)
                    ) && *t == self.ir.types[e.ty]
                }
                Intrinsic::CoreTestFail => {
                    if n == 0 {
                        *t == Type::String
                    } else {
                        *t == Type::Int
                    }
                }
                Intrinsic::CoreProbe => {
                    if n == 1 {
                        *t == Type::Int
                    } else {
                        *t == Type::String
                    }
                }
                Intrinsic::CoreTestFailEqual => {
                    if n == 2 {
                        *t == Type::Int
                    } else {
                        *t == Type::String
                    }
                }
                Intrinsic::CoreAssert => {
                    if n == 0 {
                        *t == Type::Bool
                    } else {
                        *t == Type::String
                    }
                }
                Intrinsic::CoreTrap | Intrinsic::StringCount | Intrinsic::CoreTestQuote => {
                    *t == Type::String
                }
                Intrinsic::IntDiv => *t == Type::Int,
                Intrinsic::FixedDiv => a.ty == e.ty,
                Intrinsic::FixedWrap => *t == Type::Int || is_whole(t),
                Intrinsic::IntConstruct | Intrinsic::FloatConstruct | Intrinsic::FixedConstruct => {
                    matches!(t, Type::Int | Type::Float | Type::Fixed(_))
                }
                _ => *t == Type::Float,
            };
            require(ok, "V3", a.origin);
        }
    }
    fn valid_jump(&self, label: Option<LabelId>, continuing: bool) -> bool {
        match label {
            Some(label) => {
                self.loops.contains(&Some(label))
                    && (!continuing || !self.block_exits.contains_key(&label))
            }
            None => self
                .loops
                .iter()
                .any(|label| label.is_none_or(|label| !self.block_exits.contains_key(&label))),
        }
    }
    fn block_break(&mut self, label: Option<LabelId>) {
        if self.reachable
            && let Some(label) = label
            && let Some(exits) = self.block_exits.get_mut(&label)
        {
            exits.push(self.initialized.clone());
        }
    }
    fn label(&mut self, label: Option<LabelId>, o: Origin) {
        if let Some(l) = label {
            require((l.0 as usize) < self.labels.len(), "V1", o);
            if let Name::Label(n) = self.labels[l] {
                require(n == self.next_label, "V12", o);
                self.next_label += 1;
            }
        }
        self.loops.push(label);
    }
    fn block(&mut self, b: &Block) -> bool {
        self.block_names(b, FxHashSet::default())
    }
    fn block_names(&mut self, b: &Block, mut names: FxHashSet<Name>) -> bool {
        let outside = self.available.clone();
        let reachable = self.reachable;
        let mut completes = true;
        for st in &b.stmts {
            self.reachable = reachable && completes;
            check_origin(st.origin);
            require(!st.split, "V8", st.origin);
            if matches!(
                self.ir.legal_for,
                Some(canoa_base::Target::Rust | canoa_base::Target::Swift)
            ) {
                require(completes, "V9", st.origin);
                if let StmtKind::Return(Some(value)) = &st.kind {
                    require(
                        self.ty(value.ty, value.origin) != &Type::Never,
                        "V9",
                        st.origin,
                    );
                }
            }
            match &st.kind {
                StmtKind::Let { local, init } => {
                    if let Some(e) = init {
                        self.whole_expr(e);
                        let want = self.local(*local, st.origin).ty;
                        self.same(e.ty, want, e.origin);
                    }
                    require(
                        names.insert(self.local(*local, st.origin).name.clone()),
                        "V4",
                        st.origin,
                    );
                    self.declare(*local, init.is_some(), st.origin);
                }
                StmtKind::Assign {
                    place,
                    op,
                    value,
                    mark: _,
                    scratch,
                } => {
                    self.scratch(*scratch, st.origin);
                    self.whole_expr(value);
                    self.require_writable(place, st.origin);
                    let t = self.place(place, st.origin, op.is_some());
                    self.same(value.ty, t, value.origin);
                    if let Root::Local(l) = place.root
                        && !matches!(place.steps.first(), Some(Step::Cell))
                    {
                        self.writes[l.0 as usize] += usize::from(self.initialized[l.0 as usize]);
                        self.initialized[l.0 as usize] = true;
                    }
                }
                StmtKind::Expr(e) | StmtKind::Drop(e) => {
                    self.void_try_statement =
                        matches!(st.kind, StmtKind::Expr(_)) && matches!(e.kind, ExprKind::Try(_));
                    self.whole_expr(e);
                    self.void_try_statement = false;
                    if self.ty(e.ty, e.origin) == &Type::Never {
                        completes = false;
                    }
                }
                StmtKind::Labeled { label, body } => {
                    require(matches!(st.origin, Origin::Made(_)), "V6", st.origin);
                    self.label(Some(*label), st.origin);
                    require(
                        self.block_exits.insert(*label, Vec::new()).is_none(),
                        "V6",
                        st.origin,
                    );
                    let before = self.initialized.clone();
                    let normal = self.block(body);
                    let mut exits = self.block_exits.remove(label).expect("active block");
                    if normal {
                        exits.push(self.initialized.clone());
                    }
                    let mut joined = None;
                    for exit in exits {
                        Self::join_initialization(&mut joined, &exit);
                    }
                    completes &= joined.is_some();
                    self.initialized = joined.unwrap_or(before);
                    self.loops.pop();
                }
                StmtKind::Scope(inner) => {
                    completes &= self.block(inner);
                }
                StmtKind::If { then, els, .. } | StmtKind::NativeIf { then, els, .. } => {
                    match &st.kind {
                        StmtKind::If { cond, .. } => {
                            self.expr(cond);
                            self.is(cond.ty, Type::Bool, cond.origin);
                        }
                        _ => require(
                            !matches!(
                                self.ir.legal_for,
                                Some(canoa_base::Target::Ts | canoa_base::Target::Kotlin)
                            ),
                            "V10",
                            st.origin,
                        ),
                    }
                    let before = self.initialized.clone();
                    let a = self.block(then);
                    let after_then = self.initialized.clone();
                    self.initialized = before;
                    let z = self.block(els);
                    if a && z {
                        for (init, t) in self.initialized.iter_mut().zip(after_then) {
                            *init &= t;
                        }
                    } else if a {
                        self.initialized = after_then;
                    }
                    completes &= a || z;
                }
                StmtKind::Match {
                    subject,
                    arms,
                    consumed,
                } => {
                    // Swift prints a consumed `match` as `switch consume s`, and its arms bind the payload.
                    let taken = *consumed && self.ir.legal_for == Some(canoa_base::Target::Swift);
                    require(
                        self.ir.legal_for.is_none()
                            || arms.iter().all(|arm| {
                                arm.pattern.is_scalar()
                                    || taken && arm.guard.is_none() && arm.pattern.is_flat()
                            }),
                        "V14 match legalization pending",
                        st.origin,
                    );
                    require(!arms.is_empty(), "V3", st.origin);
                    self.expr(subject);
                    let outside = self.available.clone();
                    let before = self.initialized.clone();
                    let mut joined = None;
                    for arm in arms {
                        self.available.clone_from(&outside);
                        self.initialized.clone_from(&before);
                        let names =
                            self.arm_bindings(&arm.pattern, subject.ty, *consumed, st.origin);
                        if let Some(guard) = &arm.guard {
                            self.expr(guard);
                            self.is(guard.ty, Type::Bool, guard.origin);
                        }
                        if self.block_names(&arm.body, names) {
                            Self::join_initialization(&mut joined, &self.initialized);
                        }
                    }
                    completes &= joined.is_some();
                    self.available = outside;
                    self.initialized = joined.unwrap_or(before);
                }
                StmtKind::While { label, cond, body } => {
                    self.expr(cond);
                    self.is(cond.ty, Type::Bool, cond.origin);
                    self.label(*label, st.origin);
                    let before = self.initialized.clone();
                    self.block(body);
                    self.initialized = before;
                    self.loops.pop();
                }
                StmtKind::ForRange {
                    label,
                    counter,
                    range,
                    body,
                } => {
                    self.expr(&range.from);
                    self.expr(&range.to);
                    self.is(range.from.ty, Type::Int, range.from.origin);
                    self.is(range.to.ty, Type::Int, range.to.origin);
                    self.is(self.local(*counter, st.origin).ty, Type::Int, st.origin);
                    self.declare(*counter, true, st.origin);
                    self.label(*label, st.origin);
                    let before = self.initialized.clone();
                    self.block(body);
                    self.initialized = before;
                    self.loops.pop();
                    self.available[counter.0 as usize] = false;
                }
                StmtKind::ForEach {
                    label,
                    binding: LoopBinding::One(local),
                    over,
                    kind,
                    body,
                    scratch,
                } => {
                    self.expr(over);
                    self.scratch(*scratch, st.origin);
                    let mutable_object = match self.ty(self.local(*local, st.origin).ty, st.origin)
                    {
                        Type::Array(_) | Type::Shape { .. } => true,
                        Type::Named { decl, .. } => {
                            matches!(self.ir.decls[*decl].kind, DeclKind::Record { .. })
                        }
                        _ => false,
                    };
                    // These loops read the string in each step (row 20).
                    let decodes = self.ty(over.ty, over.origin) == &Type::String
                        && matches!(
                            self.ir.legal_for,
                            Some(canoa_base::Target::Ts | canoa_base::Target::Kotlin)
                        );
                    require(!decodes || over.whole_local().is_some(), "V15", st.origin);
                    let index_loop = decodes
                        || matches!(kind, LoopKind::Mut(MutPass::InPlace))
                            && (self.ir.legal_for == Some(canoa_base::Target::Swift)
                                || self.ir.legal_for == Some(canoa_base::Target::Ts)
                                    && !mutable_object
                                || self.ir.legal_for == Some(canoa_base::Target::Ts)
                                    && self.ir.classes[self.local(*local, st.origin).ty]
                                        == TypeClass::Plain);
                    if index_loop {
                        let index = scratch.i.get().expect("V15: loop index");
                        require(
                            *scratch
                                == Scratch {
                                    i: index.into(),
                                    ..Scratch::default()
                                },
                            "V15",
                            st.origin,
                        );
                        require(
                            matches!(
                                self.locals[index].name,
                                Name::Temp {
                                    prefix: TempPrefix::I,
                                    ..
                                }
                            ),
                            "V15",
                            st.origin,
                        );
                        self.is(self.locals[index].ty, Type::Int, st.origin);
                        self.declare(index, true, st.origin);
                    } else {
                        require(*scratch == Scratch::default(), "V8", st.origin);
                    }
                    let variable = self.local(*local, st.origin).ty;
                    let fits = match *self.ty(over.ty, over.origin) {
                        Type::Array(element) => variable == element,
                        Type::Range => self.ir.types[variable] == Type::Int,
                        Type::String => self.ir.types[variable] == Type::Char,
                        _ => false,
                    };
                    require(fits, "V3", st.origin);
                    require(
                        self.locals[*local].kind == LocalKind::LoopVar
                            && self.locals[*local].counter.is_none(),
                        "V3",
                        st.origin,
                    );
                    if *kind == LoopKind::View {
                        require(
                            over.is_walk()
                                || matches!(
                                    over.kind,
                                    ExprKind::Use {
                                        how: Use::Read | Use::Store(StoreMark::Alias),
                                        ..
                                    }
                                ),
                            "V8",
                            st.origin,
                        );
                        self.element_views[local.0 as usize] = true;
                    } else if let LoopKind::Mut(pass) = kind {
                        require(*pass == MutPass::InPlace, "V8", st.origin);
                        let ExprKind::Use {
                            place,
                            how: Use::Read,
                        } = &over.kind
                        else {
                            require(false, "V8", st.origin);
                            unreachable!()
                        };
                        self.require_writable(place, st.origin);
                        if let Root::Local(root) = place.root {
                            // An `&` parameter that the function gives back is a variable there (row 7).
                            let given_back = self.locals[root].kind == LocalKind::Param
                                && self.locals[root].changed
                                && matches!(
                                    self.ir.legal_for,
                                    Some(canoa_base::Target::Ts | canoa_base::Target::Kotlin)
                                );
                            require(
                                matches!(self.locals[root].kind, LocalKind::Let | LocalKind::Temp)
                                    || given_back
                                    || matches!(place.steps.first(), Some(Step::Cell))
                                    || self.mutable_elements[root.0 as usize],
                                "V8",
                                st.origin,
                            );
                        }
                        self.mutable_elements[local.0 as usize] = true;
                    } else if self.ty(over.ty, over.origin) != &Type::Range {
                        // A consuming read takes its owner before the body begins. No part of a range can
                        // change, so a loop reads it in place.
                        if let ExprKind::Use {
                            place,
                            how: Use::Read | Use::Store(StoreMark::Move),
                        } = &over.kind
                        {
                            let Root::Local(owner) = place.root else {
                                require(false, "V8", st.origin);
                                unreachable!()
                            };
                            require(
                                place.steps.is_empty()
                                    && self.locals[owner].kind != LocalKind::Param,
                                "V8",
                                st.origin,
                            );
                            self.available[owner.0 as usize] = false;
                            self.initialized[owner.0 as usize] = false;
                        } else if let ExprKind::Use { how, .. } = &over.kind {
                            require(
                                matches!(how, Use::Store(StoreMark::Copy(_))),
                                "V8",
                                st.origin,
                            );
                        }
                    }
                    self.declare(*local, true, st.origin);
                    self.label(*label, st.origin);
                    let before = self.initialized.clone();
                    self.block(body);
                    self.initialized = before;
                    self.loops.pop();
                    if matches!(kind, LoopKind::Mut(_))
                        && (self.ir.legal_for != Some(canoa_base::Target::Swift)
                            || self.writes[local.0 as usize] > 0)
                        && let ExprKind::Use {
                            place:
                                Place {
                                    root: Root::Local(root),
                                    steps,
                                },
                            ..
                        } = &over.kind
                        && !matches!(steps.first(), Some(Step::Cell))
                    {
                        self.writes[root.0 as usize] += 1;
                    }
                    self.available[local.0 as usize] = false;
                    if let Some(index) = scratch.i.get() {
                        self.available[index.0 as usize] = false;
                    }
                }
                StmtKind::Return(value) => {
                    let result = self.result.expect("item has a result");
                    if let Some(e) = value {
                        self.whole_expr(e);
                        self.same(e.ty, result, e.origin);
                    } else {
                        self.is(result, Type::Void, st.origin);
                    }
                    completes = false;
                }
                StmtKind::Break(label) | StmtKind::Continue(label) => {
                    require(
                        self.valid_jump(*label, matches!(st.kind, StmtKind::Continue(_))),
                        "V6",
                        st.origin,
                    );
                    if matches!(st.kind, StmtKind::Break(_)) {
                        self.block_break(*label);
                    }
                    completes = false;
                }
                StmtKind::Unreachable => completes = false,
            }
        }
        self.available = outside;
        self.reachable = reachable;
        completes
    }
    /// A prelude call that stores the parts of its receiver has one copy mark for the call when the receiver does
    /// not move (values-and-ownership, section 7.7). The IR keeps no mark on a call, so its entry has the type of
    /// the parts and a source inside the call; `Unproved` stands for the reason that the pass chose.
    fn prelude_copy(&mut self, key: Intrinsic, receiver: Option<&Expr>, e: &Expr) {
        if !self.ir.options.ownership || !info(key).consuming {
            return;
        }
        let Some(receiver) = receiver else {
            return;
        };
        if !matches!(&receiver.kind, ExprKind::Use { how, .. } if *how != Use::Store(StoreMark::Move))
        {
            return;
        }
        let element = |ty: TypeId| match &self.ir.types[ty] {
            Type::Array(element) | Type::Optional(element) => Some(*element),
            _ => None,
        };
        let stored = match key {
            Intrinsic::TextwriterToString => None,
            Intrinsic::ArrayEntries => element(receiver.ty),
            _ => element(e.ty),
        };
        if let Some(stored) = stored
            && !matches!(
                self.ir.classes[stored],
                TypeClass::Plain | TypeClass::Handle
            )
            // The listing of a loop copies its parts only where the pass recorded it (section 9.8).
            && (!made_listing(key, e.origin)
                || (self.ir.copies.iter())
                    .any(|site| (site.origin, site.ty) == (receiver.origin, stored)))
        {
            self.copies
                .push((e.origin, stored, Some(CopyReason::Unproved)));
        }
    }

    fn finish(&self) {
        for (id, l) in self.locals.iter() {
            let n = id.0 as usize;
            if !self.declared[n] {
                // Legalization leaves removed bindings in the local table (IR 11.3, step 12), and
                // lowering those of a dropped `#if` branch.
                require(
                    (self.ir.legal_for.is_some() || l.unused) && l.kind != LocalKind::Param,
                    "V4",
                    l.origin,
                );
                continue;
            }
            if self.ir.legal_for.is_some() && l.kind != LocalKind::Scratch {
                require(l.unused == !self.reads[n], "V16", l.origin);
                require(l.changed == (self.writes[n] > 0), "V16", l.origin);
            }
        }
    }
}
enum ItemType<'a> {
    Fn(&'a Func),
    State(TypeId),
}

/// A whole number of a fixed width (NUM3).
fn is_whole(ty: &Type) -> bool {
    matches!(ty, Type::Fixed(fixed) if fixed.is_whole())
}
