mod consumed;
mod matching;

use crate::Caps;
use canoa_base::{FxHashMap, FxHashSet, IdVec, Span, Target};
use canoa_ir::*;
pub(crate) use consumed::{Seen, walk_names};

/// The fields of a `public` type have their native names (MOD5). The text and the codec of a value hold the Canoa
/// names already.
fn native_fields(kind: &mut DeclKind, target: Target) {
    let fields: Vec<_> = match kind {
        DeclKind::Record { fields } => fields.iter_mut().collect(),
        DeclKind::Enum { variants, .. } => variants
            .iter_mut()
            .flat_map(|variant| &mut variant.fields)
            .collect(),
        DeclKind::Opaque | DeclKind::Foreign { .. } | DeclKind::Alias(_) => return,
    };
    for field in fields {
        if let Name::User(name) = &mut field.name {
            *name = canoa_base::native_member_name(name, target).into();
        }
    }
}

/// Inside a Kotlin type the name of a member hides a type of the same name: the variant of `enum Kind { Op(op: Op) }`,
/// the field of `type Step = { state: int }`, `all` of an enum with raw values. So the module calls such a type
/// `cn_t_<Name>`, by an import (kotlin.md, section 5.2, CD-kotlin-35).
fn name_types_beside_members(ir: &mut FileIr) {
    let mut members: FxHashSet<Name> = FxHashSet::default();
    for item in &ir.items {
        match &item.kind {
            ItemKind::Type(id) => match &ir.decls[*id].kind {
                DeclKind::Enum { variants, .. } => {
                    members.extend(variants.iter().map(|variant| variant.name.clone()));
                    members.extend(
                        ["Companion", "all", "entries", "name", "ordinal", "raw"]
                            .map(|name| Name::User(name.into())),
                    );
                }
                DeclKind::Record { fields } => {
                    members.extend(fields.iter().map(|field| field.name.clone()));
                }
                DeclKind::Opaque | DeclKind::Foreign { .. } | DeclKind::Alias(_) => {}
            },
            ItemKind::State(cell) if cell.owner.is_some() => {
                members.insert(cell.name.clone());
            }
            _ => {}
        }
    }
    for index in 0..ir.decls.len() {
        let declaration = &mut ir.decls[DeclId(index as u32)];
        if let Name::User(name) = (declaration.local_name.as_ref()).unwrap_or(&declaration.name)
            && members.contains(&Name::User(name.clone()))
        {
            declaration.local_name = Some(Name::User(format!("cn_t_{name}").into()));
        }
    }
}

/// kotlinc does not find an alias in backticks, so the import of a name that is a keyword of Kotlin has the alias
/// `cn_u_<name>` (kotlin.md, section 3.4, CD-kotlin-39).
fn rename_keyword_imports(ir: &mut FileIr) {
    let rename = |local: &mut Option<Name>| {
        if let Some(Name::User(name)) = local
            && canoa_base::KOTLIN_KEYWORDS.contains(&&**name)
        {
            *name = format!("cn_u_{name}").into();
        }
    };
    for index in 0..ir.decls.len() {
        rename(&mut ir.decls[DeclId(index as u32)].local_name);
    }
    for index in 0..ir.others.len() {
        rename(&mut ir.others[OtherId(index as u32)].local_name);
    }
}

pub(crate) fn legalize(input: &FileIr, caps: &Caps) -> FileIr {
    let mut ir = input.clone();
    crate::builders::run(&mut ir, caps.target);
    crate::lower::native_checks::run(&mut ir, caps.target);
    if caps.target == Target::Ts {
        crate::lower::stringify::run(&mut ir);
    }
    let returned = if matches!(caps.target, Target::Ts | Target::Kotlin) {
        crate::store_back::run(&mut ir)
    } else {
        FxHashMap::default()
    };
    let types = ir.types.clone();
    let classes = ir.classes.clone();
    let state_types: FxHashMap<_, _> = ir
        .items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| {
            let ItemKind::State(state) = &item.kind else {
                return None;
            };
            Some((ItemRef::Own(ItemId(index as u32)), state.ty))
        })
        .chain(ir.others.iter().filter_map(|(id, item)| {
            let OtherKind::State { ty, .. } = item.kind else {
                return None;
            };
            Some((ItemRef::Other(id), ty))
        }))
        .collect();
    if caps.target == Target::Kotlin {
        name_types_beside_members(&mut ir);
        rename_keyword_imports(&mut ir);
    }
    let equatable: Vec<_> = ir
        .decls
        .iter()
        .map(|(decl, _)| !ir.holds_function(decl))
        .collect();
    let rust_copy: Vec<_> = ir
        .decls
        .iter()
        .map(|(decl, _)| ir.rust_enum_copyable(decl))
        .collect();
    for index in 0..ir.decls.len() {
        let declaration = &mut ir.decls[DeclId(index as u32)];
        if declaration.vis == Vis::Public {
            native_fields(&mut declaration.kind, caps.target);
        }
        declaration.native.rust_clone = caps.target == Target::Rust;
        let plain_enum = matches!(&declaration.kind, DeclKind::Enum { variants, .. } if variants.iter().all(|variant| variant.fields.is_empty()));
        let copy_enum = rust_copy[index];
        declaration.native.rust_copy = copy_enum && caps.target == Target::Rust;
        declaration.native.rust_partial_eq = equatable[index] && caps.target == Target::Rust;
        declaration.native.rust_eq_hash = plain_enum && caps.target == Target::Rust;
        declaration.native.swift_equatable = plain_enum && caps.target == Target::Swift;
        declaration.native.swift_hashable = plain_enum && caps.target == Target::Swift;
    }
    let taken = if caps.target == Target::Swift && ir.options.ownership {
        consumed::taken_params(&ir)
    } else {
        FxHashMap::default()
    };
    for (index, item) in ir.items.iter_mut().enumerate() {
        let returned = returned.get(&index);
        if let ItemKind::Derived(derived) = &mut item.kind {
            derived.native = derived.kind == DerivedKind::Copy
                && matches!(caps.target, Target::Rust | Target::Swift);
        }
        match &mut item.kind {
            ItemKind::Fn(func) | ItemKind::Derived(canoa_ir::Derived { func, .. }) => {
                if crate::never::has_exit_match(&func.body, &types) {
                    crate::never::block(
                        &mut func.body,
                        &types,
                        &crate::locals::Quiet::conservative(&types),
                    );
                }
                if caps.target == Target::Swift {
                    let schema = crate::matching::PatternTypes {
                        types: &types,
                        decls: &ir.decls,
                    };
                    let taken = taken.get(&index).map_or(&[][..], Vec::as_slice);
                    consumed::run(func, schema, &classes, taken);
                }
                let mut pass = Pass {
                    target: caps.target,
                    result: Some(returned.map_or(func.result, |returned| returned.result)),
                    returned,
                    ownership: ir.options.ownership,
                    types: &types,
                    decls: &ir.decls,
                    classes: &classes,
                    state_types: &state_types,
                    place_changes: &ir.place_changes,
                    locals: &mut func.locals,
                    labels: Some(&mut func.labels),
                    loops: Vec::new(),
                    block_depth: 0,
                    next: 0,
                };
                pass.next = pass
                    .locals
                    .iter()
                    .filter_map(|(_, l)| {
                        if let Name::Temp { n, .. } = l.name {
                            Some(n)
                        } else {
                            None
                        }
                    })
                    .max()
                    .unwrap_or(0);
                pass.block(&mut func.body);
                pass.finish(&mut func.body);
            }
            ItemKind::State(state) => match &mut state.init {
                StateInit::Constant(expr) => {
                    let mut pass = Pass {
                        target: caps.target,
                        result: None,
                        returned: None,
                        ownership: ir.options.ownership,
                        types: &types,
                        decls: &ir.decls,
                        classes: &classes,
                        state_types: &state_types,
                        place_changes: &ir.place_changes,
                        locals: &mut state.locals,
                        labels: None,
                        loops: Vec::new(),
                        block_depth: 0,
                        next: 0,
                    };
                    let mut prefix = Vec::new();
                    pass.expr(expr, &mut prefix);
                    assert!(
                        prefix.is_empty(),
                        "a plain constant needs no runtime statements"
                    );
                }
                StateInit::Lazy(body) => {
                    let mut pass = Pass {
                        target: caps.target,
                        result: None,
                        returned: None,
                        ownership: ir.options.ownership,
                        types: &types,
                        decls: &ir.decls,
                        classes: &classes,
                        state_types: &state_types,
                        place_changes: &ir.place_changes,
                        locals: &mut state.locals,
                        labels: Some(&mut state.labels),
                        loops: Vec::new(),
                        block_depth: 0,
                        next: 0,
                    };
                    pass.block(body);
                    pass.finish(body);
                }
            },
            ItemKind::Main(_) | ItemKind::Type(_) => {}
        }
    }
    for index in 0..ir.others.len() {
        if let OtherKind::Derived(derived) = &mut ir.others[OtherId(index as u32)].kind {
            derived.native = derived.kind == DerivedKind::Copy
                && matches!(caps.target, Target::Rust | Target::Swift);
        }
    }
    ir.legal_for = Some(caps.target);
    let copies = crate::copy_entries::note(&ir);
    crate::locals::run(&mut ir, !caps.code_after_never || input.options.tests);
    crate::cleanup::run(&mut ir, caps);
    crate::copy_entries::drop_lost(&mut ir, copies);
    crate::lower::generics::mark_hidden_usage(&mut ir);
    if caps.target == Target::Ts {
        crate::hidden::run(&mut ir);
    }
    if matches!(caps.target, Target::Rust | Target::Swift) {
        crate::scopes::run(&mut ir);
    }
    ir
}
struct Pass<'a> {
    target: Target,
    result: Option<TypeId>,
    returned: Option<&'a crate::store_back::Returned>,
    ownership: bool,
    types: &'a IdVec<TypeId, Type>,
    decls: &'a IdVec<DeclId, TypeDecl>,
    classes: &'a IdVec<TypeId, TypeClass>,
    state_types: &'a FxHashMap<ItemRef, TypeId>,
    locals: &'a mut IdVec<LocalId, Local>,
    next: u32,
    labels: Option<&'a mut IdVec<LabelId, Name>>,
    loops: Vec<(Option<LabelId>, usize)>,
    block_depth: usize,
    place_changes: &'a FxHashSet<Span>,
}
// A Rust labeled block or Swift switch requires an explicit loop jump target.
fn block_jump(body: &Block, depth: usize, target: Target) -> bool {
    fn value_jump(value: &Expr, target: Target) -> bool {
        matches!(value.kind, ExprKind::Exit(Exit::Break(None)))
            || target == Target::Rust && matches!(value.kind, ExprKind::Exit(Exit::Continue(None)))
            || crate::never::children(value, true)
                .into_iter()
                .any(|value| value_jump(value, target))
    }
    fn value_blocks(value: &Expr, target: Target) -> bool {
        if let ExprKind::Match { arms, .. } = &value.kind {
            for arm in arms {
                if let ArmValue::Leave(body) = &arm.value
                    && block_jump(body, usize::from(target == Target::Swift), target)
                {
                    return true;
                }
            }
        }
        crate::never::children(value, true)
            .into_iter()
            .any(|value| value_blocks(value, target))
    }
    body.stmts.iter().any(|statement| {
        if crate::never::statement_values(statement)
            .into_iter()
            .any(|value| value_blocks(value, target))
        {
            return true;
        }
        if depth > 0
            && (matches!(statement.kind, StmtKind::Break(None))
                || target == Target::Rust && matches!(statement.kind, StmtKind::Continue(None))
                || crate::never::statement_values(statement)
                    .into_iter()
                    .any(|value| value_jump(value, target)))
        {
            return true;
        }
        match &statement.kind {
            StmtKind::Labeled { body, .. } => {
                block_jump(body, depth + usize::from(target == Target::Rust), target)
            }
            StmtKind::Match { arms, .. } => arms.iter().any(|arm| {
                arm.guard
                    .as_ref()
                    .is_some_and(|guard| value_blocks(guard, target))
                    || block_jump(
                        &arm.body,
                        depth + usize::from(target == Target::Swift),
                        target,
                    )
            }),
            StmtKind::Scope(body) => block_jump(body, depth, target),
            StmtKind::If { then, els, .. } | StmtKind::NativeIf { then, els, .. } => {
                block_jump(then, depth, target) || block_jump(els, depth, target)
            }
            _ => false,
        }
    })
}
/// Whether both are the same place, with no index that runs code.
fn same_place(a: &Place, b: &Place) -> bool {
    a.root == b.root
        && a.steps.len() == b.steps.len()
        && a.steps.iter().zip(&b.steps).all(|steps| match steps {
            (Step::Field(a), Step::Field(b)) => a == b,
            (Step::Index { index: a, .. }, Step::Index { index: b, .. }) => {
                match (&a.kind, &b.kind) {
                    (ExprKind::Lit(Lit::Int(a)), ExprKind::Lit(Lit::Int(b))) => a == b,
                    _ => a.whole_local().is_some() && a.whole_local() == b.whole_local(),
                }
            }
            _ => false,
        })
}
/// Statements that begin with a read of `xs[i].f` and store to the same place, with only operators on locals and
/// literals between: the position of the store, and of the last index in its steps.
fn shared_element(stmts: &[Stmt]) -> Option<(usize, usize)> {
    fn first(value: &Expr) -> &Expr {
        match &value.kind {
            ExprKind::Binary { lhs, .. } => first(lhs),
            _ => value,
        }
    }
    fn operators(value: &Expr, old: &Place) -> bool {
        match &value.kind {
            ExprKind::Lit(_) => true,
            ExprKind::Use { place, .. } => {
                matches!(place.root, Root::Local(_)) && place.steps.is_empty()
                    || same_place(place, old)
            }
            ExprKind::Binary { lhs, rhs, .. } => operators(lhs, old) && operators(rhs, old),
            _ => false,
        }
    }
    let StmtKind::Let {
        init: Some(value), ..
    } = &stmts[0].kind
    else {
        return None;
    };
    let ExprKind::Use { place: old, .. } = &first(value).kind else {
        return None;
    };
    let index = old
        .steps
        .iter()
        .rposition(|step| matches!(step, Step::Index { .. }))
        .filter(|index| index + 1 < old.steps.len())?;
    for (at, statement) in stmts.iter().enumerate() {
        match &statement.kind {
            StmtKind::Let {
                init: Some(value), ..
            } if operators(value, old) => {}
            StmtKind::Assign {
                place,
                op: None,
                value,
                ..
            } if operators(value, old) && same_place(place, old) => return Some((at, index)),
            _ => return None,
        }
    }
    None
}
// A repeated alternative must not retry its guard. Earlier unguarded arms
// also make their scalar cases unreachable, which strict native compilers reject.
fn scalar_arms<'a>(
    patterns: impl IntoIterator<Item = (&'a mut Pattern, bool)>,
    ty: TypeId,
    types: &IdVec<TypeId, Type>,
) -> Vec<bool> {
    let (base, optional) = match types[ty] {
        Type::Optional(inner) => (inner, true),
        _ => (ty, false),
    };
    let mut finite = if types[base] == Type::Bool {
        vec![
            Pattern::Lit(Lit::Bool(false)),
            Pattern::Lit(Lit::Bool(true)),
        ]
    } else {
        Vec::new()
    };
    if !finite.is_empty() && optional {
        finite.push(Pattern::Null);
    }
    let mut covered = Vec::new();
    let mut complete = false;
    patterns
        .into_iter()
        .map(|(pattern, guarded)| {
            if complete {
                return false;
            }
            if let Pattern::Or(parts) = pattern
                && !parts.iter().any(crate::matching::has_bindings)
            {
                let mut unique = Vec::new();
                for part in std::mem::take(parts) {
                    if !covered.contains(&part) && !unique.contains(&part) {
                        unique.push(part);
                    }
                }
                *parts = unique;
                if parts.is_empty() {
                    return false;
                }
            } else if covered.contains(pattern) {
                return false;
            }
            if !guarded {
                match pattern {
                    Pattern::Wild | Pattern::Bind { .. } => complete = true,
                    Pattern::Or(parts) => covered.extend(parts.iter().cloned()),
                    _ => covered.push(pattern.clone()),
                }
                complete |= !finite.is_empty() && finite.iter().all(|case| covered.contains(case));
            }
            true
        })
        .collect()
}
/// Whether the place is a part of a variable that other code can assign: module state, or a cell.
pub(crate) fn in_variable(place: &Place) -> bool {
    match (place.root, place.steps.as_slice()) {
        (Root::State(_), steps) => !steps.is_empty(),
        (Root::Local(_), steps) => matches!(steps, [Step::Cell, _, ..]),
    }
}

/// Whether the value may run a function of the program or an initializer.
fn runs_code(value: &Expr, types: &IdVec<TypeId, Type>) -> bool {
    let mut runs = false;
    canoa_ir::walk::each_part(value, &mut |part| {
        runs |= match &part.kind {
            ExprKind::Call(call) => {
                !matches!(call.callee, Callee::Intrinsic(_))
                    || (call.args.iter())
                        .filter_map(Arg::as_value)
                        .any(|value| matches!(types[value.ty], Type::Fn { .. }))
            }
            ExprKind::Use { place, .. } => matches!(place.root, Root::State(_)),
            ExprKind::Await(_) | ExprKind::Foreign(_) | ExprKind::ToCanoa(_) => true,
            _ => false,
        };
    });
    runs
}

impl Pass<'_> {
    /// The store of a payload of the temporary that holds the operand of `try`: each path reads it once, so after
    /// the ownership pass the payload moves out (section 9.5).
    fn taken(&self, ty: TypeId) -> StoreMark {
        if self.ownership && self.classes[ty] != TypeClass::Plain {
            StoreMark::Move
        } else {
            StoreMark::copy(self.classes[ty])
        }
    }
    fn copy_parameter(&self, value: &mut Expr) {
        if let Type::Param(param) = self.types[value.ty]
            && let ExprKind::Use { how, .. } = &mut value.kind
            && matches!(how, Use::Store(StoreMark::Copy(_)))
        {
            *how = Use::Read;
            value.kind = ExprKind::call(Call {
                callee: Callee::Hidden {
                    kind: DerivedKind::Copy,
                    param,
                },
                type_args: Vec::new(),
                hidden: Vec::new(),
                args: vec![Arg::Value(value.clone())],
                mark: plain(),
                fit_test: false,
                scratch: Scratch::default(),
            });
        }
    }
    fn jump(&self, label: &mut Option<LabelId>, continuing: bool) {
        if (self.target == Target::Rust || self.target == Target::Swift && !continuing)
            && label.is_none()
            && let Some((target, depth)) = self.loops.last()
            && self.block_depth > *depth
        {
            *label = *target;
        }
    }
    fn loop_body(&mut self, label: &mut Option<LabelId>, body: &mut Block) {
        if matches!(self.target, Target::Rust | Target::Swift)
            && label.is_none()
            && block_jump(body, 0, self.target)
        {
            let labels = self.labels.as_mut().expect("function labels");
            *label = Some(labels.push(Name::Label(labels.len() as u32 + 1)));
        }
        self.loops.push((*label, self.block_depth));
        self.block(body);
        *label = self.loops.pop().expect("loop frame").0;
    }

    /// The ownership pass proved that no part of the statement changes the place, and the read cannot trap.
    fn stays(&self, value: &Expr) -> bool {
        self.ownership
            && self.classes[value.ty] != TypeClass::Plain
            && crate::lower::stable_place(value)
            && matches!(
                value.kind,
                ExprKind::Use {
                    how: Use::Read | Use::Store(StoreMark::Alias),
                    ..
                }
            )
    }

    fn capture(&mut self, value: Expr, prefix: &mut Vec<Stmt>) -> Expr {
        if crate::lower::stable_read(&value) {
            return value;
        }
        self.capture_value(value, prefix)
    }
    fn capture_value(&mut self, value: Expr, prefix: &mut Vec<Stmt>) -> Expr {
        if self.stays(&value) {
            return value;
        }
        self.held(value, TempPrefix::T, prefix)
    }
    /// Gives the value a name of its own.
    fn held(&mut self, mut value: Expr, name: TempPrefix, prefix: &mut Vec<Stmt>) -> Expr {
        if self.classes[value.ty] != TypeClass::Plain
            && let ExprKind::Use { how, .. } = &mut value.kind
            && matches!(how, Use::Read | Use::Store(StoreMark::Alias))
        {
            *how = Use::Store(if self.ownership {
                StoreMark::Alias
            } else {
                StoreMark::copy(self.classes[value.ty])
            });
        }
        self.next += 1;
        let ty = value.ty;
        let origin = Origin::Made(span(value.origin));
        let local = self.locals.push(Local {
            name: Name::Temp {
                prefix: name,
                n: self.next,
            },
            ty,
            kind: LocalKind::Temp,
            repr: LocalRepr::Plain,
            changed: false,
            unused: false,
            counter: None,
            origin,
        });
        prefix.push(statement(
            StmtKind::Let {
                local,
                init: Some(value),
            },
            origin,
        ));
        Expr {
            kind: ExprKind::Use {
                place: Place {
                    root: Root::Local(local),
                    steps: Vec::new(),
                },
                how: Use::Read,
            },
            ty,
            origin,
        }
    }
    /// Whether TypeScript holds the type in a `bigint` (NUM3).
    fn is_wide(&self, ty: TypeId) -> bool {
        matches!(self.types[ty], Type::Fixed(fixed) if fixed.width() == 64)
    }
    /// The locals of the operands of a form that reads one of them two times (row 20): none when both are simple.
    fn operands(&mut self, scratch: &mut Scratch, a: &Expr, b: &Expr, origin: Origin) {
        let simple = |e: &Expr| matches!(e.kind, ExprKind::Lit(_)) || e.whole_local().is_some();
        if !(simple(a) && simple(b)) {
            scratch.x = self.scratch(a.ty, TempPrefix::T, origin).into();
            scratch.y = self.scratch(b.ty, TempPrefix::T, origin).into();
        }
    }

    fn scratch(&mut self, ty: TypeId, prefix: TempPrefix, origin: Origin) -> LocalId {
        self.next += 1;
        self.locals.push(Local {
            name: Name::Temp {
                prefix,
                n: self.next,
            },
            ty,
            kind: LocalKind::Scratch,
            repr: LocalRepr::Plain,
            changed: true,
            unused: false,
            counter: None,
            origin: Origin::Made(span(origin)),
        })
    }
    /// `xs[i].f op= v` on TypeScript: the element, which is an object, is read one time for the old value and for the
    /// store (section 11.3, step 14; CD-ir-50). The statements from the read up to the store run no other code, so `xs[i]` stays.
    fn shared_elements(&mut self, block: &mut Block) {
        let mut at = 0;
        while at < block.stmts.len() {
            if let Some((end, step)) = shared_element(&block.stmts[at..]) {
                let StmtKind::Assign { place, .. } = &block.stmts[at + end].kind else {
                    unreachable!("the store of a shared element")
                };
                let place = place.clone();
                let origin = block.stmts[at].origin;
                let element = Place {
                    root: place.root,
                    steps: place.steps[..=step].to_vec(),
                };
                let mut prefix = Vec::new();
                let element = Expr {
                    ty: self.place_type(&element),
                    kind: ExprKind::Use {
                        place: element,
                        how: Use::Read,
                    },
                    origin,
                };
                let held = self.held(element, TempPrefix::T, &mut prefix);
                let field = Place {
                    root: Root::Local(held.whole_local().expect("a held element")),
                    steps: place.steps[step + 1..].to_vec(),
                };
                for statement in &mut block.stmts[at..=at + end] {
                    match &mut statement.kind {
                        StmtKind::Let {
                            init: Some(value), ..
                        } => crate::lower::generics::walk_expr(value, &mut |value| {
                            if let ExprKind::Use { place: read, .. } = &mut value.kind
                                && same_place(read, &place)
                            {
                                *read = field.clone();
                            }
                        }),
                        StmtKind::Assign { place, .. } => *place = field.clone(),
                        _ => unreachable!("the statements of a shared element"),
                    }
                }
                block.stmts.splice(at..at, prefix);
                at += end + 1;
            }
            at += 1;
        }
    }
    fn block(&mut self, block: &mut Block) {
        if self.target == Target::Ts && self.ownership {
            self.shared_elements(block);
        }
        let mut result = Vec::with_capacity(block.stmts.len());
        for mut statement in std::mem::take(&mut block.stmts) {
            let value = match &statement.kind {
                StmtKind::Let {
                    init: Some(value), ..
                }
                | StmtKind::Expr(value)
                | StmtKind::Drop(value)
                | StmtKind::Return(Some(value))
                    if self.types[value.ty] == Type::Never =>
                {
                    Some(value)
                }
                _ => None,
            };
            if let Some(Expr {
                kind:
                    ExprKind::Match {
                        subject,
                        arms,
                        consumed,
                    },
                ..
            }) = value
            {
                statement.kind = StmtKind::Match {
                    subject: (**subject).clone(),
                    consumed: *consumed,
                    arms: arms
                        .iter()
                        .map(|arm| Arm {
                            pattern: arm.pattern.clone(),
                            guard: arm.guard.clone(),
                            body: match &arm.value {
                                ArmValue::Leave(body) => body.clone(),
                                ArmValue::Expr(value) => Block {
                                    stmts: vec![crate::legalize::statement(
                                        StmtKind::Expr(value.clone()),
                                        value.origin,
                                    )],
                                },
                            },
                        })
                        .collect(),
                };
            }
            let mut prefix = Vec::new();
            let mut replacement = None;
            if self.target != Target::Rust
                && let StmtKind::Expr(Expr {
                    kind: ExprKind::Try(operand),
                    ty,
                    origin,
                }) = &mut statement.kind
                && self.types[*ty] == Type::Void
            {
                self.propagate_result(operand, &mut prefix, *origin);
                result.extend(prefix);
                continue;
            }
            match &mut statement.kind {
                StmtKind::Let {
                    init: Some(expr), ..
                }
                | StmtKind::Expr(expr)
                | StmtKind::Drop(expr)
                | StmtKind::Return(Some(expr)) => {
                    self.whole_expr(expr, &mut prefix);
                }
                StmtKind::Assign {
                    place,
                    value,
                    op,
                    mark,
                    ..
                } => {
                    self.indices(place, &mut prefix);
                    self.whole_expr(value, &mut prefix);
                    // Row 26: the object that the store changes is read after the value.
                    if matches!(self.target, Target::Ts | Target::Kotlin)
                        && in_variable(place)
                        && (!self.ownership || self.place_changes.contains(&span(statement.origin)))
                        && runs_code(value, self.types)
                    {
                        *value = self.capture_value(value.clone(), &mut prefix);
                    }
                    if place
                        .steps
                        .iter()
                        .any(|step| matches!(step, Step::Payload { .. }))
                    {
                        // Resolve RHS effects before borrowing/extracting the payload.
                        self.freeze(value, &mut prefix);
                        if matches!(self.target, Target::Ts | Target::Kotlin) {
                            if place
                                .steps
                                .iter()
                                .any(|step| matches!(step, Step::Unwrap { proved: false }))
                            {
                                prefix.push(crate::legalize::statement(
                                    StmtKind::Drop(Expr {
                                        kind: ExprKind::Use {
                                            place: place.clone(),
                                            how: Use::Read,
                                        },
                                        ty: self.place_type(place),
                                        origin: statement.origin,
                                    }),
                                    statement.origin,
                                ));
                            }
                            self.shared_payload_assignment(
                                place,
                                value,
                                op,
                                *mark,
                                statement.origin,
                            );
                        }
                    }
                }
                // The arms bind the payload themselves (`consumed`).
                StmtKind::Match {
                    arms,
                    consumed: true,
                    ..
                } if self.target == Target::Swift => {
                    self.block_depth += 1;
                    for arm in arms {
                        self.block(&mut arm.body);
                    }
                    self.block_depth -= 1;
                }
                StmtKind::Match { subject, arms, .. } => {
                    let mut keep = scalar_arms(
                        arms.iter_mut()
                            .map(|arm| (&mut arm.pattern, arm.guard.is_some())),
                        subject.ty,
                        self.types,
                    )
                    .into_iter();
                    arms.retain(|_| keep.next().expect("arm plan"));
                    self.expr(subject, &mut prefix);
                    if arms
                        .iter()
                        .any(|arm| crate::matching::has_bindings(&arm.pattern))
                    {
                        *subject = self.capture_value(subject.clone(), &mut prefix);
                    }
                    self.block_depth += usize::from(self.target == Target::Swift);
                    let mut guards = Vec::new();
                    for arm in arms.iter_mut() {
                        let mut branch = Vec::new();
                        let mut bindings = self.pattern_bindings(&mut arm.pattern, subject);
                        if arm.guard.is_some() {
                            branch.append(&mut bindings);
                        } else {
                            bindings.append(&mut arm.body.stmts);
                            arm.body.stmts = bindings;
                        }
                        if let Some(guard) = &mut arm.guard {
                            self.guard_expr(guard, &mut branch);
                        }
                        guards.push(branch);
                        self.block(&mut arm.body);
                    }
                    self.block_depth -= usize::from(self.target == Target::Swift);
                    if guards.iter().any(|guard| !guard.is_empty())
                        || arms
                            .iter()
                            .any(|arm| crate::matching::value_test(&arm.pattern))
                    {
                        replacement = Some(self.guarded_match(
                            subject.clone(),
                            std::mem::take(arms),
                            guards,
                            &mut prefix,
                            statement.origin,
                        ));
                    }
                }
                StmtKind::If { cond, then, els } => {
                    self.expr(cond, &mut prefix);
                    self.block(then);
                    self.block(els);
                }
                StmtKind::NativeIf { then, els, .. } => {
                    self.block(then);
                    self.block(els);
                }
                StmtKind::While { label, cond, body } => {
                    self.expr(cond, &mut prefix);
                    prefix.push(crate::legalize::statement(
                        StmtKind::Drop(cond.clone()),
                        cond.origin,
                    ));
                    self.header_jumps(&mut prefix);
                    let StmtKind::Drop(value) = prefix.pop().expect("condition").kind else {
                        unreachable!()
                    };
                    *cond = value;
                    self.loop_body(label, body);
                    if !prefix.is_empty() {
                        let origin = Origin::Made(span(statement.origin));
                        prefix.push(crate::legalize::statement(
                            StmtKind::If {
                                cond: Expr {
                                    kind: ExprKind::Unary {
                                        op: UnOp::Not,
                                        operand: Box::new(cond.clone()),
                                        mark: plain(),
                                        scratch: Scratch::default(),
                                    },
                                    ty: cond.ty,
                                    origin,
                                },
                                then: Block {
                                    stmts: vec![crate::legalize::statement(
                                        StmtKind::Break(None),
                                        origin,
                                    )],
                                },
                                els: Block::default(),
                            },
                            origin,
                        ));
                        prefix.append(&mut body.stmts);
                        body.stmts = std::mem::take(&mut prefix);
                        *cond = Expr {
                            kind: ExprKind::Lit(Lit::Bool(true)),
                            ty: cond.ty,
                            origin,
                        };
                    }
                }
                StmtKind::ForRange {
                    label, range, body, ..
                } => {
                    self.expr(&mut range.from, &mut prefix);
                    self.expr(&mut range.to, &mut prefix);
                    self.loop_body(label, body);
                }
                StmtKind::ForEach {
                    label,
                    binding: LoopBinding::One(local),
                    over,
                    kind,
                    body,
                    scratch,
                    ..
                } => {
                    self.expr(over, &mut prefix);
                    let mutable_object = match self.types[self.locals[*local].ty] {
                        Type::Array(_) | Type::Shape { .. } => true,
                        Type::Named { decl, .. } => {
                            matches!(self.decls[decl].kind, DeclKind::Record { .. })
                        }
                        _ => false,
                    };
                    // TypeScript and Kotlin read the string of a loop over code points in each step.
                    let decodes = self.types[over.ty] == Type::String
                        && matches!(self.target, Target::Ts | Target::Kotlin);
                    if decodes && over.whole_local().is_none() {
                        *over = self.held(over.clone(), TempPrefix::S, &mut prefix);
                    }
                    if decodes
                        || matches!(kind, LoopKind::Mut(MutPass::InPlace))
                            && (self.target == Target::Swift
                                || self.target == Target::Ts && !mutable_object
                                || self.target == Target::Ts
                                    && self.classes[self.locals[*local].ty] == TypeClass::Plain)
                    {
                        let int = self
                            .types
                            .iter()
                            .find_map(|(id, ty)| (*ty == Type::Int).then_some(id))
                            .expect("integer type");
                        scratch.i = self.scratch(int, TempPrefix::I, statement.origin).into();
                    }
                    self.loop_body(label, body);
                }
                StmtKind::Labeled { body, .. } => {
                    self.block_depth += usize::from(self.target == Target::Rust);
                    self.block(body);
                    self.block_depth -= usize::from(self.target == Target::Rust);
                }
                StmtKind::Scope(body) => self.block(body),
                StmtKind::Break(label) => self.jump(label, false),
                StmtKind::Continue(label) => self.jump(label, true),
                _ => {}
            }
            // An unused declaration still evaluates its initializer, in its original order.

            result.extend(prefix);
            result.push(replacement.unwrap_or(statement));
        }
        block.stmts = result;
    }
    fn finish(&mut self, body: &mut Block) {
        let mut declarations: Vec<_> = self
            .locals
            .iter()
            .filter(|(_, l)| {
                l.kind == LocalKind::Scratch
                    && !matches!(
                        l.name,
                        Name::Temp {
                            prefix: TempPrefix::I,
                            ..
                        }
                    )
            })
            .map(|(local, l)| statement(StmtKind::Let { local, init: None }, l.origin))
            .collect();
        declarations.append(&mut body.stmts);
        body.stmts = declarations;
        crate::locals::renumber(body, self.locals);
    }
    fn indices(&mut self, place: &mut Place, prefix: &mut Vec<Stmt>) {
        self.ordered(place.indices_mut().collect(), prefix);
        for step in &mut place.steps {
            // Lowering gives a key that stays as it is up to the change.
            if let Step::Index { index, .. } = step {
                **index = self.capture((**index).clone(), prefix);
            }
        }
    }
    fn match_value(&mut self, value: &mut Expr, prefix: &mut Vec<Stmt>, whole: bool) {
        let ExprKind::Match {
            subject,
            arms,
            consumed,
        } = &mut value.kind
        else {
            unreachable!()
        };
        let mut keep = scalar_arms(
            arms.iter_mut()
                .map(|arm| (&mut arm.pattern, arm.guard.is_some())),
            subject.ty,
            self.types,
        )
        .into_iter();
        arms.retain(|_| keep.next().expect("arm plan"));
        self.expr(subject, prefix);
        if arms
            .iter()
            .any(|arm| crate::matching::has_bindings(&arm.pattern))
        {
            **subject = self.capture_value((**subject).clone(), prefix);
        }
        let mut bodies = Vec::new();
        let mut guards = Vec::new();
        self.block_depth += usize::from(self.target == Target::Swift);
        let mut split = self.target == Target::Ts
            || self.target == Target::Swift && !whole
            || arms
                .iter()
                .any(|arm| crate::matching::value_test(&arm.pattern));
        for arm in arms.iter_mut() {
            let mut branch = Vec::new();
            let mut bindings = self.pattern_bindings(&mut arm.pattern, subject);
            let mut body = Vec::new();
            if arm.guard.is_some() {
                branch.append(&mut bindings);
            } else {
                body.append(&mut bindings);
            }
            if let Some(guard) = &mut arm.guard {
                self.guard_expr(guard, &mut branch);
            }
            split |= !branch.is_empty();
            guards.push(branch);
            match &mut arm.value {
                ArmValue::Expr(expr) => {
                    self.whole_expr(expr, &mut body);
                    split |= self.target == Target::Swift && self.types[expr.ty] == Type::Never;
                }
                ArmValue::Leave(block) => {
                    self.block(block);
                    split |= self.target == Target::Swift;
                }
            }
            split |= !body.is_empty();
            bodies.push(body);
        }
        self.block_depth -= usize::from(self.target == Target::Swift);
        if !split {
            return;
        }
        assert!(
            self.types[value.ty] != Type::Never,
            "V14: splitting a match whose every arm leaves is pending"
        );
        self.next += 1;
        let origin = Origin::Made(span(value.origin));
        let local = self.locals.push(Local {
            name: Name::Temp {
                prefix: TempPrefix::T,
                n: self.next,
            },
            ty: value.ty,
            kind: LocalKind::Temp,
            repr: LocalRepr::Plain,
            changed: false,
            unused: false,
            counter: None,
            origin,
        });
        prefix.push(statement(StmtKind::Let { local, init: None }, origin));
        let lowered = arms
            .iter()
            .zip(bodies)
            .map(|(arm, mut body)| {
                match &arm.value {
                    ArmValue::Expr(expr) => body.push(statement(
                        StmtKind::Assign {
                            place: Place {
                                root: Root::Local(local),
                                steps: Vec::new(),
                            },
                            op: None,
                            value: expr.clone(),
                            mark: plain(),
                            scratch: Scratch::default(),
                        },
                        origin,
                    )),
                    ArmValue::Leave(block) => body.extend(block.stmts.iter().cloned()),
                }
                Arm {
                    pattern: arm.pattern.clone(),
                    guard: arm.guard.clone(),
                    body: Block { stmts: body },
                }
            })
            .collect();
        if guards.iter().any(|guard| !guard.is_empty())
            || arms
                .iter()
                .any(|arm| crate::matching::value_test(&arm.pattern))
        {
            let lowered = self.guarded_match((**subject).clone(), lowered, guards, prefix, origin);
            prefix.push(lowered);
        } else {
            prefix.push(statement(
                StmtKind::Match {
                    subject: (**subject).clone(),
                    arms: lowered,
                    consumed: *consumed,
                },
                origin,
            ));
        }
        value.kind = ExprKind::Use {
            place: Place {
                root: Root::Local(local),
                steps: Vec::new(),
            },
            how: Use::Store(if self.classes[value.ty] == TypeClass::Plain {
                StoreMark::Plain
            } else {
                StoreMark::Move
            }),
        };
    }
    fn place_type(&self, place: &Place) -> TypeId {
        let mut ty = match place.root {
            Root::Local(local) => self.locals[local].ty,
            Root::State(item) => self.state_types[&item],
        };
        for step in &place.steps {
            ty = match (step, &self.types[ty]) {
                (Step::Cell, Type::Cell(inner)) | (Step::Unwrap { .. }, Type::Optional(inner)) => {
                    *inner
                }
                (Step::Index { .. }, Type::Array(inner))
                | (Step::Entry { .. }, Type::Map(_, inner)) => *inner,
                (Step::Index { .. }, Type::Bytes) => canoa_ir::byte_type(self.types),
                (Step::Elem(index), Type::Tuple(parts)) => parts[*index as usize],
                (Step::Field(index), Type::Shape { args, .. }) => args[*index as usize],
                (Step::Field(index), Type::Named { decl, args }) => {
                    let DeclKind::Record { fields } = &self.decls[*decl].kind else {
                        unreachable!()
                    };
                    canoa_ir::substitute_type(self.types, fields[*index as usize].ty, args)
                        .expect("applied record field")
                }
                (Step::Payload { variant, field }, Type::Named { decl, args }) => {
                    let DeclKind::Enum { variants, .. } = &self.decls[*decl].kind else {
                        unreachable!()
                    };
                    canoa_ir::substitute_type(
                        self.types,
                        variants[*variant as usize].fields[*field as usize].ty,
                        args,
                    )
                    .expect("applied enum payload")
                }
                _ => unreachable!("validated mutation place"),
            };
        }
        ty
    }
    fn shared_payload_assignment(
        &self,
        place: &mut Place,
        value: &mut Expr,
        op: &mut Option<AssignOp>,
        mark: OpMark,
        origin: Origin,
    ) {
        let mut boundary = None;
        for (index, step) in place.steps.iter().enumerate() {
            if let Step::Payload { variant, field } = step {
                let prefix = Place {
                    root: place.root,
                    steps: place.steps[..index].to_vec(),
                };
                let ty = self.place_type(&prefix);
                if self.classes[ty] != TypeClass::Owned {
                    boundary = Some((index, ty, *variant, *field));
                }
            }
        }
        let Some((index, ty, variant, field)) = boundary else {
            return;
        };
        if let Some(operation) = op.take() {
            let read = Expr {
                kind: ExprKind::Use {
                    place: place.clone(),
                    how: Use::Read,
                },
                ty: self.place_type(place),
                origin,
            };
            let rhs = value.clone();
            *value = Expr {
                kind: ExprKind::Binary {
                    op: match operation {
                        AssignOp::Add => BinOp::Add,
                        AssignOp::Sub => BinOp::Sub,
                        AssignOp::Mul => BinOp::Mul,
                        AssignOp::Div => BinOp::Div,
                        AssignOp::Rem => BinOp::Rem,
                    },
                    lhs: Box::new(read),
                    rhs: Box::new(rhs),
                    mark,
                    scratch: Scratch::default(),
                },
                ty: value.ty,
                origin,
            };
        }
        // The last shared enum boundary has only optional unwraps after its
        // selected field: shared values contain no mutable record/array part.
        assert!(
            place.steps[index + 1..]
                .iter()
                .all(|step| matches!(step, Step::Unwrap { .. }))
        );
        let mut parent = Place {
            root: place.root,
            steps: place.steps[..index].to_vec(),
        };
        let Type::Named { decl, .. } = self.types[ty] else {
            unreachable!()
        };
        let DeclKind::Enum { variants, .. } = &self.decls[decl].kind else {
            unreachable!()
        };
        let payload = variants[variant as usize]
            .fields
            .iter()
            .enumerate()
            .map(|(at, part)| {
                if at == field as usize {
                    return value.clone();
                }
                let mut projection = parent.clone();
                projection.steps.push(Step::Payload {
                    variant,
                    field: at as u32,
                });
                Expr {
                    kind: ExprKind::Use {
                        place: projection,
                        how: Use::Read,
                    },
                    ty: part.ty,
                    origin,
                }
            })
            .collect();
        *value = Expr {
            kind: ExprKind::Variant {
                ty,
                variant,
                payload,
            },
            ty,
            origin,
        };
        if matches!(parent.steps.last(), Some(Step::Unwrap { .. })) {
            parent.steps.pop();
        }
        *place = parent;
        self.shared_payload_assignment(place, value, op, mark, origin);
    }
    fn whole_expr(&mut self, value: &mut Expr, prefix: &mut Vec<Stmt>) {
        if self.target == Target::Swift && matches!(value.kind, ExprKind::Match { .. }) {
            self.match_value(value, prefix, true);
        } else {
            self.expr(value, prefix);
        }
    }
    fn choice(
        &mut self,
        cond: Expr,
        yes: (Expr, Vec<Stmt>),
        no: (Expr, Vec<Stmt>),
        prefix: &mut Vec<Stmt>,
        ty: TypeId,
        origin: Origin,
    ) -> Expr {
        self.next += 1;
        let origin = Origin::Made(span(origin));
        let local = self.locals.push(Local {
            name: Name::Temp {
                prefix: TempPrefix::T,
                n: self.next,
            },
            ty,
            kind: LocalKind::Temp,
            repr: LocalRepr::Plain,
            changed: false,
            unused: false,
            counter: None,
            origin,
        });
        prefix.push(statement(StmtKind::Let { local, init: None }, origin));
        let arm = |(value, mut stmts): (Expr, Vec<Stmt>)| {
            let kind = if self.types[value.ty] == Type::Never {
                StmtKind::Expr(value)
            } else {
                StmtKind::Assign {
                    place: Place {
                        root: Root::Local(local),
                        steps: Vec::new(),
                    },
                    op: None,
                    value,
                    mark: plain(),
                    scratch: Scratch::default(),
                }
            };
            stmts.push(statement(kind, origin));
            Block { stmts }
        };
        prefix.push(statement(
            StmtKind::If {
                cond,
                then: arm(yes),
                els: arm(no),
            },
            origin,
        ));
        Expr {
            kind: ExprKind::Use {
                place: Place {
                    root: Root::Local(local),
                    steps: Vec::new(),
                },
                how: Use::Store(if self.classes[ty] == TypeClass::Plain {
                    StoreMark::Plain
                } else {
                    StoreMark::Move
                }),
            },
            ty,
            origin,
        }
    }
    fn freeze(&mut self, value: &mut Expr, prefix: &mut Vec<Stmt>) {
        if matches!(value.kind, ExprKind::Lit(_))
            || matches!(&value.kind, ExprKind::Use { place: Place { root: Root::Local(local), steps }, .. }
                if steps.is_empty() && self.locals[*local].kind == LocalKind::Temp && !self.locals[*local].changed)
        {
            return;
        }
        *value = self.capture_value(value.clone(), prefix);
    }
    fn ordered(&mut self, mut values: Vec<&mut Expr>, prefix: &mut Vec<Stmt>) {
        for index in 0..values.len() {
            let mut added = Vec::new();
            self.expr(values[index], &mut added);
            if !added.is_empty() {
                for prior in &mut values[..index] {
                    self.freeze(prior, prefix);
                }
                prefix.extend(added);
            }
        }
    }
    fn propagate_result(
        &mut self,
        operand: &mut Expr,
        prefix: &mut Vec<Stmt>,
        origin: Origin,
    ) -> Expr {
        self.expr(operand, prefix);
        let captured = self.capture_value(operand.clone(), prefix);
        let result = self.result.expect("try inside function");
        let Type::Named { args, .. } = &self.types[captured.ty] else {
            unreachable!()
        };
        let error_ty = args[1];
        let mut error = captured.clone();
        let ExprKind::Use { place, how } = &mut error.kind else {
            unreachable!()
        };
        place.steps.push(Step::Payload {
            variant: 1,
            field: 0,
        });
        error.ty = error_ty;
        *how = Use::Store(self.taken(error_ty));
        self.copy_parameter(&mut error);
        let condition = Expr {
            kind: ExprKind::Is {
                operand: Box::new(captured.clone()),
                variant: 1,
            },
            ty: self
                .types
                .iter()
                .find_map(|(id, ty)| (*ty == Type::Bool).then_some(id))
                .expect("bool type"),
            origin,
        };
        let returned = Expr {
            kind: ExprKind::Variant {
                ty: result,
                variant: 1,
                payload: vec![error],
            },
            ty: result,
            origin,
        };
        let returned = match self.returned {
            Some(all) => all.value(Some(returned), self.classes, origin),
            None => returned,
        };
        prefix.push(statement(
            StmtKind::If {
                cond: condition,
                then: Block {
                    stmts: vec![statement(StmtKind::Return(Some(returned)), origin)],
                },
                els: Block::default(),
            },
            origin,
        ));
        captured
    }
    fn expr(&mut self, expr: &mut Expr, prefix: &mut Vec<Stmt>) {
        if let ExprKind::Try(operand) = &mut expr.kind {
            if self.target == Target::Rust {
                self.expr(operand, prefix);
                return;
            }
            let captured = self.propagate_result(operand, prefix, expr.origin);
            let ExprKind::Use { mut place, .. } = captured.kind else {
                unreachable!()
            };
            place.steps.push(Step::Payload {
                variant: 0,
                field: 0,
            });
            expr.kind = ExprKind::Use {
                place,
                how: Use::Store(self.taken(expr.ty)),
            };
            self.copy_parameter(expr);
            return;
        }
        if let ExprKind::Call(invocation) = &expr.kind
            && matches!(
                invocation.callee,
                Callee::Intrinsic(Intrinsic::StringConstruct)
            )
            && let [Arg::Value(value)] = invocation.args.as_slice()
        {
            expr.kind = ExprKind::template(Template {
                parts: vec![TemplatePart::Hole(value.clone())],
                scratch: Scratch::default(),
            });
        }
        if let ExprKind::Exit(Exit::Break(label)) = &mut expr.kind {
            self.jump(label, false);
        }
        if let ExprKind::Exit(Exit::Continue(label)) = &mut expr.kind {
            self.jump(label, true);
        }
        if self.target == Target::Rust
            && let ExprKind::Binary {
                op: BinOp::Add,
                lhs,
                rhs,
                ..
            } = &expr.kind
            && self.types[lhs.ty] == Type::String
        {
            expr.kind = ExprKind::template(Template {
                parts: vec![
                    TemplatePart::Hole((**lhs).clone()),
                    TemplatePart::Hole((**rhs).clone()),
                ],
                scratch: Scratch::default(),
            });
        }
        if let ExprKind::Use { place, .. } = &mut expr.kind {
            self.indices(place, prefix);
        }
        if matches!(
            expr.kind,
            ExprKind::Array(_)
                | ExprKind::Tuple(_)
                | ExprKind::Variant { .. }
                | ExprKind::Record { .. }
                | ExprKind::Binary { .. }
                | ExprKind::Template(_)
        ) {
            self.ordered(
                crate::never::children_mut(expr).into_iter().collect(),
                prefix,
            );
        }
        let logic_or = matches!(expr.kind, ExprKind::Or(..));
        match &mut expr.kind {
            ExprKind::Array(_) | ExprKind::Tuple(_) | ExprKind::Variant { .. } => {}
            ExprKind::Record { fields, .. } => {
                let reorder = matches!(self.target, Target::Ts | Target::Swift)
                    && fields.windows(2).any(|pair| pair[0].field > pair[1].field);
                for field in fields.iter_mut() {
                    let stable = match &field.value.kind {
                        ExprKind::Lit(_) => true,
                        ExprKind::Use {
                            place:
                                Place {
                                    root: Root::Local(local),
                                    steps,
                                },
                            ..
                        } => steps.is_empty() && self.locals[*local].kind == LocalKind::Temp,
                        _ => false,
                    };
                    if reorder && !stable {
                        let value = field.value.clone();
                        let ty = value.ty;
                        let origin = Origin::Made(span(value.origin));
                        self.next += 1;
                        let local = self.locals.push(Local {
                            name: Name::Temp {
                                prefix: TempPrefix::T,
                                n: self.next,
                            },
                            ty,
                            kind: LocalKind::Temp,
                            repr: LocalRepr::Plain,
                            changed: false,
                            unused: false,
                            counter: None,
                            origin,
                        });
                        prefix.push(statement(
                            StmtKind::Let {
                                local,
                                init: Some(value),
                            },
                            origin,
                        ));
                        field.value = Expr {
                            kind: ExprKind::Use {
                                place: Place {
                                    root: Root::Local(local),
                                    steps: Vec::new(),
                                },
                                how: Use::Store(if self.classes[ty] != TypeClass::Plain {
                                    StoreMark::Move
                                } else {
                                    StoreMark::Plain
                                }),
                            },
                            ty,
                            origin,
                        };
                    }
                }
                if reorder {
                    fields.sort_by_key(|field| field.field);
                }
            }
            ExprKind::Call(call) => {
                let payload_mut = call.args.iter().any(|arg| matches!(arg, Arg::Mut(place, _) if place.steps.iter().any(|step| matches!(step, Step::Payload { .. }))));
                let writes = matches!(call.callee, Callee::Intrinsic(Intrinsic::TextwriterWrite));
                for index in 0..call.args.len() {
                    let mut added = Vec::new();
                    match &mut call.args[index] {
                        // The parts go into the buffer of the writer, with no text in between (STR4).
                        Arg::Value(Expr {
                            kind: ExprKind::Template(template),
                            ..
                        }) if writes && !payload_mut => {
                            for part in &mut template.parts {
                                if let TemplatePart::Hole(hole) = part {
                                    // The text of `string(x)` is the text of `x` as a part.
                                    if let ExprKind::Call(call) = &hole.kind
                                        && matches!(
                                            call.callee,
                                            Callee::Intrinsic(Intrinsic::StringConstruct)
                                        )
                                        && let [Arg::Value(value)] = call.args.as_slice()
                                    {
                                        *hole = value.clone();
                                    }
                                    self.expr(hole, &mut added);
                                }
                            }
                        }
                        Arg::Value(value) => {
                            self.expr(value, &mut added);
                            if payload_mut {
                                self.freeze(value, &mut added);
                            }
                        }
                        Arg::Mut(place, _) => {
                            self.indices(place, &mut added);
                        }
                    }
                    if !added.is_empty() {
                        for prior in &mut call.args[..index] {
                            if let Arg::Value(value) = prior {
                                self.freeze(value, prefix);
                            }
                        }
                        prefix.extend(added);
                    }
                }
                if self.target == Target::Ts
                    && let Callee::Intrinsic(key) = call.callee
                    && (key == Intrinsic::IntDiv
                        || key == Intrinsic::FixedDiv && call.mark.zero_test
                        || matches!(key, Intrinsic::MathMin | Intrinsic::MathMax)
                            && self.is_wide(expr.ty))
                    && let [Arg::Value(a), Arg::Value(b)] = call.args.as_slice()
                {
                    self.operands(&mut call.scratch, a, b, expr.origin);
                }
                if self.target == Target::Ts
                    && matches!(
                        call.callee,
                        Callee::Intrinsic(
                            Intrinsic::MathFloor
                                | Intrinsic::MathCeil
                                | Intrinsic::MathTrunc
                                | Intrinsic::MathRound
                        )
                    )
                {
                    call.scratch.t = self.scratch(expr.ty, TempPrefix::T, expr.origin).into();
                }
                // The test of a conversion, and the sign of a `bigint`, read their operand again.
                if self.target == Target::Ts
                    && let Callee::Intrinsic(key) = call.callee
                    && (call.fit_test
                        || match self.types[expr.ty] {
                            Type::Fixed(fixed) if fixed.width() == 64 => {
                                key == Intrinsic::MathSign
                                    || key == Intrinsic::MathAbs && fixed.is_signed()
                            }
                            _ => false,
                        })
                    && let Some(value) = call.args.first().and_then(Arg::as_value)
                {
                    let ty = value.ty;
                    call.scratch.t = self.scratch(ty, TempPrefix::T, expr.origin).into();
                }
            }
            ExprKind::Foreign(op) => self.ordered(op.operands_mut(), prefix),
            ExprKind::ToCanoa(operand) | ExprKind::Await(operand) | ExprKind::Spawn(operand) => {
                self.expr(operand, prefix)
            }
            ExprKind::Unary { operand, .. } => self.expr(operand, prefix),
            ExprKind::Is { operand, .. } => self.expr(operand, prefix),
            ExprKind::Unwrap { operand, proved } => {
                self.expr(operand, prefix);
                if matches!(&operand.kind, ExprKind::Use { place, .. } if place.indices().next().is_some())
                {
                    *proved = false;
                }
            }
            ExprKind::Binary {
                op,
                lhs,
                rhs,
                mark,
                scratch,
            } => {
                if self.target == Target::Ts
                    && matches!(self.types[lhs.ty], Type::Fixed(_))
                    && mark.zero_test
                {
                    self.operands(scratch, lhs, rhs, expr.origin);
                }
                if self.target == Target::Ts && self.types[lhs.ty] == Type::Int {
                    if mark.proof == Proof::Checked
                        && matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul)
                    {
                        scratch.t = self.scratch(lhs.ty, TempPrefix::T, expr.origin).into();
                    }
                    // A proved `*` reads each operand one time. So does a `*` by a positive literal: its product is
                    // never `-0`.
                    let positive =
                        |factor: &Expr| matches!(factor.kind, ExprKind::Lit(Lit::Int(n)) if n > 0);
                    let twice = *op == BinOp::Mul
                        && mark.proof == Proof::Checked
                        && !positive(lhs)
                        && !positive(rhs);
                    if twice {
                        scratch.p = self.scratch(lhs.ty, TempPrefix::T, expr.origin).into();
                    }
                    if twice || *op == BinOp::Rem && (mark.zero_test || mark.proof == Proof::In53) {
                        self.operands(scratch, lhs, rhs, expr.origin);
                    }
                }
            }
            ExprKind::Coalesce(left, right) => {
                self.expr(left, prefix);
                let mut branch = Vec::new();
                let leave = if !crate::caps(self.target).exit_in_expr
                    && let ExprKind::Exit(exit) = &mut right.kind
                {
                    Some(match exit {
                        Exit::Return(value) => {
                            if let Some(value) = value {
                                self.expr(value, &mut branch);
                            }
                            StmtKind::Return(value.take().map(|value| *value))
                        }
                        Exit::Break(label) => StmtKind::Break(*label),
                        Exit::Continue(label) => StmtKind::Continue(*label),
                    })
                } else {
                    self.expr(right, &mut branch);
                    (self.target == Target::Swift && self.types[right.ty] == Type::Never)
                        .then(|| StmtKind::Expr((**right).clone()))
                };
                let Some(leave) = leave else {
                    if branch.is_empty() {
                        return;
                    }
                    let mut source = (**left).clone();
                    let how = if let ExprKind::Use { how, .. } = &mut source.kind {
                        Some(std::mem::replace(how, Use::Read))
                    } else {
                        None
                    };
                    let captured = self.capture(source, prefix);
                    let boolean = self
                        .types
                        .iter()
                        .find_map(|(id, ty)| (*ty == Type::Bool).then_some(id))
                        .expect("bool type");
                    let origin = Origin::Made(span(expr.origin));
                    let cond = Expr {
                        kind: ExprKind::Binary {
                            op: BinOp::Ne,
                            lhs: Box::new(captured.clone()),
                            rhs: Box::new(Expr {
                                kind: ExprKind::Lit(Lit::Null),
                                ty: captured.ty,
                                origin,
                            }),
                            mark: plain(),
                            scratch: Scratch::default(),
                        },
                        ty: boolean,
                        origin,
                    };
                    let ExprKind::Use {
                        mut place,
                        how: read_how,
                    } = captured.kind
                    else {
                        unreachable!("captured optional")
                    };
                    place.steps.push(Step::Unwrap { proved: true });
                    let present = Expr {
                        kind: ExprKind::Use {
                            place,
                            how: how.unwrap_or(read_how),
                        },
                        ty: expr.ty,
                        origin,
                    };
                    *expr = self.choice(
                        cond,
                        (present, Vec::new()),
                        ((**right).clone(), branch),
                        prefix,
                        expr.ty,
                        origin,
                    );
                    return;
                };
                let mut source = (**left).clone();
                let source_how = if crate::lower::stable_place(&source) {
                    let ExprKind::Use { how, .. } = &mut source.kind else {
                        unreachable!()
                    };
                    Some(std::mem::replace(how, Use::Read))
                } else {
                    None
                };
                let captured = self.capture(source, prefix);
                branch.push(statement(leave, right.origin));
                let boolean = self
                    .types
                    .iter()
                    .find_map(|(id, ty)| (*ty == Type::Bool).then_some(id))
                    .expect("bool type");
                let origin = Origin::Made(span(expr.origin));
                let cond = Expr {
                    kind: ExprKind::Binary {
                        op: BinOp::Eq,
                        lhs: Box::new(captured.clone()),
                        rhs: Box::new(Expr {
                            kind: ExprKind::Lit(Lit::Null),
                            ty: captured.ty,
                            origin,
                        }),
                        mark: plain(),
                        scratch: Scratch::default(),
                    },
                    ty: boolean,
                    origin,
                };
                prefix.push(statement(
                    StmtKind::If {
                        cond,
                        then: Block { stmts: branch },
                        els: Block::default(),
                    },
                    origin,
                ));
                let Type::Optional(inner) = self.types[captured.ty] else {
                    unreachable!("optional exit receiver")
                };
                let ExprKind::Use { mut place, how } = captured.kind else {
                    unreachable!()
                };
                place.steps.push(Step::Unwrap { proved: true });
                expr.kind = ExprKind::Use {
                    place,
                    how: source_how.unwrap_or(how),
                };
                expr.ty = inner;
            }
            ExprKind::Exit(Exit::Return(Some(value))) => self.expr(value, prefix),
            ExprKind::And(left, right) | ExprKind::Or(left, right) => {
                self.expr(left, prefix);
                let mut later = Vec::new();
                self.expr(right, &mut later);
                if self.target == Target::Swift && self.types[right.ty] == Type::Never {
                    if let ExprKind::Lit(Lit::Bool(value)) = left.kind {
                        if value == logic_or {
                            *expr = (**left).clone();
                        } else {
                            prefix.extend(later);
                            *expr = (**right).clone();
                        }
                        return;
                    }
                    let captured = self.capture((**left).clone(), prefix);
                    let origin = Origin::Made(span(expr.origin));
                    let cond = if logic_or {
                        Expr {
                            kind: ExprKind::Unary {
                                op: UnOp::Not,
                                operand: Box::new(captured.clone()),
                                mark: plain(),
                                scratch: Scratch::default(),
                            },
                            ty: captured.ty,
                            origin,
                        }
                    } else {
                        captured.clone()
                    };
                    later.push(statement(StmtKind::Expr((**right).clone()), right.origin));
                    prefix.push(statement(
                        StmtKind::If {
                            cond,
                            then: Block { stmts: later },
                            els: Block::default(),
                        },
                        origin,
                    ));
                    *expr = captured;
                    return;
                }
                if !later.is_empty() {
                    let fixed = Expr {
                        kind: ExprKind::Lit(Lit::Bool(logic_or)),
                        ty: expr.ty,
                        origin: expr.origin,
                    };
                    let (yes, no) = if logic_or {
                        ((fixed, Vec::new()), ((**right).clone(), later))
                    } else {
                        (((**right).clone(), later), (fixed, Vec::new()))
                    };
                    *expr = self.choice((**left).clone(), yes, no, prefix, expr.ty, expr.origin);
                }
            }
            ExprKind::Match { .. } => self.match_value(expr, prefix, false),
            ExprKind::Cond { cond, then, els } => {
                self.expr(cond, prefix);
                let mut a = Vec::new();
                let mut b = Vec::new();
                self.expr(then, &mut a);
                self.expr(els, &mut b);
                if !a.is_empty() || !b.is_empty() {
                    *expr = self.choice(
                        (**cond).clone(),
                        ((**then).clone(), a),
                        ((**els).clone(), b),
                        prefix,
                        expr.ty,
                        expr.origin,
                    );
                }
            }
            ExprKind::Template(template) => {
                if self.target == Target::Rust {
                    template.scratch.s = self.scratch(expr.ty, TempPrefix::S, expr.origin).into();
                }
                // Row 18: only a hole that is not a `string` or an `int` needs the writer; the others have the same
                // text in Swift interpolation (C22).
                if self.target == Target::Swift
                    && template.parts.iter().any(|part| {
                        matches!(part, TemplatePart::Hole(hole)
                            if !matches!(self.types[hole.ty], Type::String | Type::Int))
                    })
                {
                    self.next += 1;
                    let origin = Origin::Made(span(expr.origin));
                    let writer = self.locals.push(Local {
                        name: Name::Temp {
                            prefix: TempPrefix::W,
                            n: self.next,
                        },
                        ty: expr.ty,
                        kind: LocalKind::Temp,
                        repr: LocalRepr::Builder,
                        changed: true,
                        unused: false,
                        counter: None,
                        origin,
                    });
                    prefix.push(statement(
                        StmtKind::Let {
                            local: writer,
                            init: Some(Expr {
                                kind: ExprKind::Lit(Lit::Str("".into())),
                                ty: expr.ty,
                                origin,
                            }),
                        },
                        origin,
                    ));
                    prefix.push(statement(
                        StmtKind::Assign {
                            place: Place {
                                steps: Vec::new(),
                                root: Root::Local(writer),
                            },
                            op: Some(AssignOp::Add),
                            value: expr.clone(),
                            mark: plain(),
                            scratch: Scratch::default(),
                        },
                        origin,
                    ));
                    expr.kind = ExprKind::Use {
                        place: Place {
                            steps: Vec::new(),
                            root: Root::Local(writer),
                        },
                        how: Use::Store(StoreMark::Move),
                    };
                }
            }
            _ => {}
        }
    }
}
pub(crate) fn statement(kind: StmtKind, origin: Origin) -> Stmt {
    Stmt {
        kind,
        origin,
        split: false,
    }
}
pub(crate) fn plain() -> OpMark {
    OpMark {
        proof: Proof::NoCheck,
        zero_test: false,
        non_negative: false,
        in_index: false,
    }
}
pub(crate) fn span(origin: Origin) -> Span {
    match origin {
        Origin::Source(s) | Origin::Made(s) | Origin::Raw(s) | Origin::Host(s) => s,
    }
}
