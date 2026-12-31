//! Types that no code changes (`toolchain/ir.md`, section 11.3, step 18). On TypeScript and Kotlin a record is a
//! reference, and a copy of it is a new object with new lists. When a file proves that nothing writes into any value
//! of a private type, two names can hold one object, and the copy has no effect that the program can see.
//!
//! The pass starts with each private type as a candidate and takes away each one with
//!
//! - a write to one of its parts, or a part of it as an `&` argument;
//! - a part of an owned type, such as a list, that goes to a place where code could change it later. A local that
//!   holds such a part is watched in the same way.
use canoa_base::{FxHashMap, FxHashSet, IdVec};
use canoa_ir::walk::{child_blocks, children};
use canoa_ir::*;

use crate::lower::generics::{walk_block, walk_captures, walk_expr};

type Decls = FxHashSet<DeclId>;

pub(crate) fn run(ir: &mut FileIr) {
    let mut frozen = candidates(ir, |class| class == TypeClass::Owned);
    while !frozen.is_empty() {
        let found = scan(ir, &frozen);
        if found.is_empty() {
            break;
        }
        frozen.retain(|decl| !found.contains(decl));
    }
    if !frozen.is_empty() {
        share(ir, &frozen);
    }
}

/// The private types of a class that fits. Native code can keep and change what it gets, so a file with
/// native code has none.
pub(crate) fn candidates(ir: &FileIr, fits: impl Fn(TypeClass) -> bool) -> Decls {
    let native = !ir.raw.is_empty()
        || !ir.foreign_imports.is_empty()
        || (ir.items.iter())
            .any(|item| matches!(&item.kind, ItemKind::Fn(func) if func.native.is_some()))
        || (ir.others.iter())
            .any(|(_, item)| matches!(&item.kind, OtherKind::Fn(func) if func.native.is_some()));
    if native {
        return Decls::default();
    }
    let mut seen = Decls::default();
    let mut open = Vec::new();
    let mut own = Vec::new();
    for item in &ir.items {
        match &item.kind {
            ItemKind::Fn(func) if func.vis != Vis::Private => {
                open.push(func.result);
                open.extend(func.params.iter().map(|param| func.locals[param.local].ty));
            }
            ItemKind::State(state) if state.vis != Vis::Private => open.push(state.ty),
            ItemKind::Type(decl) if ir.decls[*decl].vis != Vis::Private => {
                seen.insert(*decl);
                open.extend(ir.decls[*decl].kind.fields().map(|field| field.ty));
            }
            ItemKind::Type(decl) => own.push(*decl),
            _ => {}
        }
    }
    while let Some(ty) = open.pop() {
        open.extend(parts(&ir.types[ty]));
        if let Type::Named { decl, .. } = ir.types[ty]
            && seen.insert(decl)
        {
            open.extend(ir.decls[decl].kind.fields().map(|field| field.ty));
        }
    }
    let fitting: Decls = (ir.types.iter())
        .filter_map(|(ty, kind)| match kind {
            Type::Named { decl, .. } if fits(ir.classes[ty]) => Some(*decl),
            _ => None,
        })
        .collect();
    own.retain(|decl| {
        let kind = &ir.decls[*decl].kind;
        matches!(kind, DeclKind::Record { .. } | DeclKind::Enum { .. })
            && ir.decls[*decl].type_params.is_empty()
            && fitting.contains(decl)
            && !seen.contains(decl)
    });
    own.into_iter().collect()
}

/// The candidates that the file changes, or may change.
fn scan(ir: &FileIr, frozen: &Decls) -> Decls {
    let mut found = Decls::default();
    for item in &ir.items {
        let (locals, params) = match &item.kind {
            ItemKind::Fn(func) | ItemKind::Derived(Derived { func, .. }) => {
                (&func.locals, &func.params[..])
            }
            ItemKind::State(state) => (&state.locals, &[][..]),
            _ => continue,
        };
        let mut body = Body {
            ir,
            frozen,
            locals,
            held: FxHashMap::default(),
            grew: true,
            found: &mut found,
        };
        for param in params.iter().filter(|param| param.mode == ParamMode::Mut) {
            body.found.extend(body.frozen_decl(locals[param.local].ty));
        }
        while std::mem::take(&mut body.grew) {
            match &item.kind {
                ItemKind::Fn(func) | ItemKind::Derived(Derived { func, .. }) => {
                    body.block(&func.body);
                }
                ItemKind::State(state) => match &state.init {
                    StateInit::Constant(value) => body.value(value, Sink::Out),
                    StateInit::Lazy(block) => body.block(block),
                },
                _ => {}
            }
        }
    }
    found
}

/// Where a value goes.
#[derive(Clone, Copy, PartialEq)]
enum Sink {
    /// Code reads it and keeps nothing.
    Read,
    /// An argument: its mark tells whether the function keeps it.
    Arg,
    /// A part of a value of a candidate.
    Frozen,
    Local(LocalId),
    /// Any other place.
    Out,
}

struct Body<'a> {
    ir: &'a FileIr,
    frozen: &'a Decls,
    locals: &'a IdVec<LocalId, Local>,
    /// The locals that can hold a part of a value of a candidate, with these candidates.
    held: FxHashMap<LocalId, Decls>,
    grew: bool,
    found: &'a mut Decls,
}

impl Body<'_> {
    fn frozen_decl(&self, ty: TypeId) -> Option<DeclId> {
        self.ir.among(self.frozen, ty)
    }

    /// Whether code could change a part of a value of the type.
    fn loose(&self, ty: TypeId) -> bool {
        self.ir.classes[ty] == TypeClass::Owned && self.frozen_decl(ty).is_none()
    }

    /// The candidates whose values hold the place.
    fn around(&self, place: &Place) -> Decls {
        let mut around = Decls::default();
        let mut ty = match place.root {
            Root::Local(local) => {
                around.extend(self.held.get(&local).into_iter().flatten());
                self.locals[local].ty
            }
            Root::State(item) => self.ir.state_type(item),
        };
        for step in &place.steps {
            if !matches!(step, Step::Cell | Step::Unwrap { .. }) {
                around.extend(self.frozen_decl(ty));
            }
            ty = self.ir.projected_type(ty, std::slice::from_ref(step));
        }
        around
    }

    fn changed(&mut self, place: &Place) {
        let around = self.around(place);
        self.found.extend(around);
    }

    fn goes(&mut self, parts: Decls, sink: Sink) {
        match sink {
            Sink::Read | Sink::Frozen => {}
            Sink::Local(local) => {
                let held = self.held.entry(local).or_default();
                let before = held.len();
                held.extend(parts);
                self.grew |= held.len() > before;
            }
            Sink::Arg | Sink::Out => self.found.extend(parts),
        }
    }

    fn block(&mut self, block: &Block) {
        for stmt in &block.stmts {
            self.stmt(stmt);
            child_blocks(stmt)
                .into_iter()
                .for_each(|body| self.block(body));
        }
    }

    fn stmt(&mut self, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::Let {
                local,
                init: Some(init),
            } => self.value(init, Sink::Local(*local)),
            StmtKind::Assign { place, value, .. } => {
                let whole = (place.steps.iter())
                    .all(|step| matches!(step, Step::Cell | Step::Unwrap { .. }));
                if !whole {
                    self.changed(place);
                }
                place
                    .indices()
                    .for_each(|index| self.value(index, Sink::Read));
                let sink = match place.root {
                    Root::Local(local) if whole => Sink::Local(local),
                    _ => Sink::Out,
                };
                self.value(value, sink);
            }
            StmtKind::Return(Some(value)) => self.value(value, Sink::Out),
            StmtKind::ForEach {
                binding: LoopBinding::One(local),
                over,
                kind,
                ..
            } => {
                if let (LoopKind::Mut(_), ExprKind::Use { place, .. }) = (kind, &over.kind) {
                    self.changed(place);
                }
                let sink = if self.loose(self.locals[*local].ty) {
                    Sink::Local(*local)
                } else {
                    Sink::Read
                };
                self.value(over, sink);
            }
            StmtKind::Match { subject, arms, .. } => {
                self.value(subject, Sink::Read);
                for arm in arms {
                    self.pattern(subject, &arm.pattern);
                    if let Some(guard) = &arm.guard {
                        self.value(guard, Sink::Read);
                    }
                }
            }
            _ => {
                for value in walk::statement_values(stmt) {
                    self.value(value, Sink::Read);
                }
            }
        }
    }

    /// A pattern that names a part without a copy.
    fn pattern(&mut self, subject: &Expr, pattern: &Pattern) {
        let mut names = Vec::new();
        bindings(pattern, &mut names);
        names.retain(|name| self.loose(self.locals[*name].ty));
        if names.is_empty() {
            return;
        }
        let mut held = inside(self.ir, self.frozen, subject.ty);
        let mut places = Vec::new();
        walk::each_part(subject, &mut |part| {
            if let ExprKind::Use { place, .. } = &part.kind {
                places.push(place.clone());
            }
        });
        for place in places {
            held.extend(self.around(&place));
        }
        for name in names {
            self.goes(held.clone(), Sink::Local(name));
        }
    }

    fn value(&mut self, value: &Expr, sink: Sink) {
        match &value.kind {
            ExprKind::Use { place, how } => {
                place
                    .indices()
                    .for_each(|index| self.value(index, Sink::Read));
                let read = *how == Use::Read && sink == Sink::Arg;
                let copied = matches!(how, Use::Store(StoreMark::Copy(_)));
                if self.loose(value.ty) && !read && !copied {
                    let around = self.around(place);
                    self.goes(around, sink);
                }
            }
            ExprKind::Record { ty, .. } | ExprKind::Variant { ty, .. } => {
                let sink = match self.frozen_decl(*ty) {
                    Some(_) => Sink::Frozen,
                    None => Sink::Out,
                };
                for part in children(value, true) {
                    self.value(part, sink);
                }
            }
            ExprKind::Tuple(parts) => parts.iter().for_each(|part| self.value(part, Sink::Out)),
            ExprKind::Array(parts) => {
                for part in parts {
                    let sink = match part {
                        ArrayPart::Spread(list)
                            if !matches!(
                                list.kind,
                                ExprKind::Use {
                                    how: Use::Store(StoreMark::Move),
                                    ..
                                }
                            ) && !self.loose_inside(list.ty) =>
                        {
                            Sink::Read
                        }
                        _ => Sink::Out,
                    };
                    self.value(part.value(), sink);
                }
            }
            ExprKind::Try(operand)
            | ExprKind::ToCanoa(operand)
            | ExprKind::Await(operand)
            | ExprKind::Unwrap { operand, .. } => self.value(operand, sink),
            ExprKind::Coalesce(lhs, rhs) => {
                self.value(lhs, sink);
                self.value(rhs, sink);
            }
            ExprKind::Cond { cond, then, els } => {
                self.value(cond, Sink::Read);
                self.value(then, sink);
                self.value(els, sink);
            }
            ExprKind::Match { subject, arms, .. } => {
                self.value(subject, Sink::Read);
                for arm in arms {
                    self.pattern(subject, &arm.pattern);
                    if let Some(guard) = &arm.guard {
                        self.value(guard, Sink::Read);
                    }
                    match &arm.value {
                        ArmValue::Expr(value) => self.value(value, sink),
                        ArmValue::Leave(body) => self.block(body),
                    }
                }
            }
            ExprKind::Call(call) => {
                for arg in &call.args {
                    match arg {
                        Arg::Mut(place, _) => {
                            self.changed(place);
                            self.found.extend(self.frozen_decl(place_type(
                                self.ir,
                                self.locals,
                                place,
                            )));
                            place
                                .indices()
                                .for_each(|index| self.value(index, Sink::Read));
                        }
                        Arg::Value(arg) => {
                            self.value(arg, Sink::Arg);
                            // Such as `xs.first()`: the result is a part of the argument.
                            if matches!(call.callee, Callee::Intrinsic(_))
                                && self.lends(arg.ty, value.ty)
                            {
                                self.value_part(arg, sink);
                            }
                        }
                    }
                }
            }
            // A closure can change what it holds at each later time.
            ExprKind::FnRef(_, captures) => {
                for capture in captures {
                    if let ExprKind::Use { place, .. } = &capture.kind
                        && let Root::Local(local) = place.root
                        && self.held.contains_key(&local)
                    {
                        self.changed(place);
                    }
                    self.value(capture, Sink::Out);
                }
            }
            ExprKind::Exit(Exit::Return(Some(value))) => self.value(value, Sink::Out),
            _ => {
                for part in children(value, true) {
                    self.value(part, Sink::Read);
                }
            }
        }
    }

    /// The parts of an argument that a result of a prelude call can name.
    fn value_part(&mut self, arg: &Expr, sink: Sink) {
        let sink = if sink == Sink::Arg { Sink::Out } else { sink };
        let mut places = Vec::new();
        walk::each_part(arg, &mut |part| {
            if let ExprKind::Use { place, .. } = &part.kind {
                places.push(place.clone());
            }
        });
        for place in places {
            let mut around = self.around(&place);
            around.extend(self.frozen_decl(place_type(self.ir, self.locals, &place)));
            self.goes(around, sink);
        }
    }

    /// Whether a prelude call with the argument can give a part of it that code could change.
    fn lends(&self, arg: TypeId, result: TypeId) -> bool {
        let result = match self.ir.types[result] {
            Type::Optional(inner) => inner,
            _ => result,
        };
        self.loose(result) && (self.loose_inside(result) || self.holds(arg, result))
    }

    /// Whether a part of a value of the type is a value that code could change.
    fn loose_inside(&self, ty: TypeId) -> bool {
        (parts(&self.ir.types[ty]).into_iter())
            .any(|part| self.loose(part) || self.loose_inside(part))
    }

    fn holds(&self, ty: TypeId, wanted: TypeId) -> bool {
        (parts(&self.ir.types[ty]).into_iter())
            .any(|part| part == wanted || self.holds(part, wanted))
    }
}

/// The types inside a type, without the fields of a declaration.
pub(crate) fn parts(ty: &Type) -> Vec<TypeId> {
    match ty {
        Type::Optional(inner) | Type::Array(inner) | Type::Set(inner) | Type::Cell(inner) => {
            vec![*inner]
        }
        Type::Map(key, value) => vec![*key, *value],
        Type::Tuple(parts) => parts.clone(),
        Type::Shape { args, .. } | Type::Named { args, .. } => args.clone(),
        Type::Fn { params, result, .. } => params.iter().copied().chain([*result]).collect(),
        _ => Vec::new(),
    }
}

fn place_type(ir: &FileIr, locals: &IdVec<LocalId, Local>, place: &Place) -> TypeId {
    let root = match place.root {
        Root::Local(local) => locals[local].ty,
        Root::State(item) => ir.state_type(item),
    };
    ir.projected_type(root, &place.steps)
}

/// The candidates that a value of the type can hold.
fn inside(ir: &FileIr, frozen: &Decls, ty: TypeId) -> Decls {
    let mut found = Decls::default();
    let mut seen = FxHashSet::default();
    let mut open = vec![ty];
    while let Some(ty) = open.pop() {
        if !seen.insert(ty) {
            continue;
        }
        open.extend(parts(&ir.types[ty]));
        if let Type::Named { decl, .. } = ir.types[ty] {
            found.extend(frozen.contains(&decl).then_some(decl));
            open.extend(ir.decls[decl].kind.fields().map(|field| field.ty));
        }
    }
    found
}

fn bindings(pattern: &Pattern, names: &mut Vec<LocalId>) {
    match pattern {
        Pattern::Bind { local, mark } => {
            if !matches!(mark, BindMark::Copied(_)) {
                names.push(*local);
            }
        }
        Pattern::Variant { payload, .. } => {
            (payload.iter().flatten()).for_each(|part| bindings(part, names));
        }
        Pattern::Tuple(parts) | Pattern::Or(parts) => {
            parts.iter().for_each(|part| bindings(part, names));
        }
        Pattern::Record(fields) => {
            (fields.iter()).for_each(|(_, part)| bindings(part, names));
        }
        Pattern::Wild | Pattern::Lit(_) | Pattern::Null => {}
    }
}

/// Gives the types the class of shared data, so no store of a whole value is a copy, and lets a new value of such a type
/// share the lists of an old one.
fn share(ir: &mut FileIr, frozen: &Decls) {
    let mut items = std::mem::take(&mut ir.items);
    for item in &mut items {
        let (body, locals) = match &mut item.kind {
            ItemKind::Fn(func) | ItemKind::Derived(Derived { func, .. }) => {
                (&mut func.body, &func.locals)
            }
            ItemKind::State(StateCell {
                init: StateInit::Lazy(body),
                locals,
                ..
            }) => (body, &*locals),
            _ => continue,
        };
        let inside = |place: &Place| {
            let mut ty = match place.root {
                Root::Local(local) => locals[local].ty,
                Root::State(_) => return false,
            };
            place.steps.iter().any(|step| {
                let held = ir.among(frozen, ty).is_some();
                ty = ir.projected_type(ty, std::slice::from_ref(step));
                held && !matches!(step, Step::Cell | Step::Unwrap { .. })
            })
        };
        let mut uses: FxHashMap<LocalId, usize> = FxHashMap::default();
        let mut changed = FxHashSet::default();
        assigned(body, &mut changed);
        let mut parts: FxHashSet<LocalId> = FxHashSet::default();
        walk_captures(body, &mut |value| {
            if let ExprKind::Use { place, .. } = &value.kind
                && let Root::Local(local) = place.root
            {
                *uses.entry(local).or_default() += 1;
            }
            if let ExprKind::Call(call) = &value.kind {
                changed.extend(call.args.iter().filter_map(|arg| match arg {
                    Arg::Mut(place, _) => root(place),
                    Arg::Value(_) => None,
                }));
            }
            let (ExprKind::Record { ty, .. } | ExprKind::Variant { ty, .. }) = value.kind else {
                return;
            };
            if ir.among(frozen, ty).is_none() {
                return;
            }
            for part in walk::children_mut(value) {
                if let Some(local) = part.whole_local() {
                    parts.insert(local);
                }
                view(part, &inside);
            }
        });
        parts.retain(|local| {
            uses[local] == 1 && !changed.contains(local) && locals[*local].kind == LocalKind::Temp
        });
        temporaries(body, &parts, &inside);
    }
    ir.items = items;
    ir.unchanged.clone_from(frozen);
    ir.classes = ir.type_classes();
    let mut items = std::mem::take(&mut ir.items);
    for item in &mut items {
        if let ItemKind::Derived(Derived {
            kind: DerivedKind::Copy,
            of,
            func,
            ..
        }) = &mut item.kind
        {
            flat_copy(ir, *of, func);
        }
        let mut visit = |value: &mut Expr| {
            if let ExprKind::Call(call) = &mut value.kind {
                (call.hidden.iter_mut()).for_each(|argument| identity(ir, argument));
            }
        };
        match &mut item.kind {
            ItemKind::Fn(func) | ItemKind::Derived(Derived { func, .. }) => {
                walk_block(&mut func.body, &mut visit);
            }
            ItemKind::State(state) => match &mut state.init {
                StateInit::Lazy(body) => walk_block(body, &mut visit),
                StateInit::Constant(value) => walk_expr(value, &mut visit),
            },
            _ => {}
        }
    }
    ir.items = items;
    let mut copies = std::mem::take(&mut ir.copy_fns);
    copies.retain(|copy| ir.needs_value_copy(copy.of));
    for copy in &mut copies {
        (copy.hidden.iter_mut()).for_each(|argument| identity(ir, argument));
    }
    ir.copy_fns = copies;
}

/// Makes the copy of a part of a shared value a second name of the part.
fn view(value: &mut Expr, inside: &impl Fn(&Place) -> bool) {
    if let ExprKind::Use { place, how } = &mut value.kind
        && matches!(how, Use::Store(StoreMark::Copy(_)))
        && inside(place)
    {
        *how = Use::Store(StoreMark::Alias);
    }
}

fn root(place: &Place) -> Option<LocalId> {
    match place.root {
        Root::Local(local) => Some(local),
        Root::State(_) => None,
    }
}

/// The locals that a statement writes after their `let`.
pub(crate) fn assigned(block: &Block, locals: &mut FxHashSet<LocalId>) {
    for stmt in &block.stmts {
        match &stmt.kind {
            StmtKind::Assign { place, .. } => locals.extend(root(place)),
            StmtKind::ForEach {
                over,
                kind: LoopKind::Mut(_),
                ..
            } => {
                if let ExprKind::Use { place, .. } = &over.kind {
                    locals.extend(root(place));
                }
            }
            _ => {}
        }
        let arms = walk::statement_values(stmt)
            .into_iter()
            .flat_map(walk::expr_blocks);
        for body in child_blocks(stmt).into_iter().chain(arms) {
            assigned(body, locals);
        }
    }
}

fn temporaries(block: &mut Block, parts: &FxHashSet<LocalId>, inside: &impl Fn(&Place) -> bool) {
    for stmt in &mut block.stmts {
        if let StmtKind::Let {
            local,
            init: Some(init),
        } = &mut stmt.kind
            && parts.contains(local)
        {
            view(init, inside);
        }
        for body in crate::legalize::blocks_mut(stmt) {
            temporaries(body, parts, inside);
        }
    }
}

/// The copy of a list whose elements need no copy is one spread.
fn flat_copy(ir: &FileIr, of: TypeId, func: &mut Func) {
    let Type::Array(element) = ir.types[of] else {
        return;
    };
    if ir.classes[element] != TypeClass::SharedHeap || func.body.stmts.len() < 2 {
        return;
    }
    let origin = func.body.stmts[0].origin;
    let list = Expr {
        kind: ExprKind::Use {
            place: Place {
                root: Root::Local(func.params[0].local),
                steps: Vec::new(),
            },
            how: Use::Read,
        },
        ty: of,
        origin,
    };
    func.body.stmts = vec![Stmt {
        kind: StmtKind::Return(Some(Expr {
            kind: ExprKind::Array(vec![ArrayPart::Spread(list)]),
            ty: of,
            origin,
        })),
        split: false,
        origin,
    }];
}

/// A generic function gets no copy function for a type that needs no copy.
fn identity(ir: &FileIr, argument: &mut HiddenArg) {
    if argument.kind == HiddenKind::Derived(DerivedKind::Copy)
        && matches!(
            ir.types[argument.of],
            Type::Named { .. } | Type::Optional(_)
        )
        && ir.classes[argument.of] != TypeClass::Owned
    {
        argument.item = None;
        argument.hidden.clear();
        argument.type_args.clear();
    }
    (argument.hidden.iter_mut()).for_each(|inner| identity(ir, inner));
}
