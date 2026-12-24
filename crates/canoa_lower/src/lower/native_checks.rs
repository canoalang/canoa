//! The checks of a value from native code below its top (`language/interop.md`, section 9.4).
//!
//! The printer converts a number or a `char` at the top of a result. Every other type with a part that needs
//! work gets one private function for the target, which visits its parts and calls the function of each part.
//!
//! A function value at the top of a value gets a wrapper, when a value that crosses it needs work. The
//! `extern fn` then wraps its function values around a call of `cn_n_<name>`, which holds the native text.
use super::equality::{binary, conditional, expr, project, read, returned, variant_test};
use super::*;
use canoa_base::Target;

const VOID: i::TypeId = i::TypeId(0);

/// The direction in which a value crosses the boundary.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Way {
    In,
    Out,
}

impl Way {
    fn back(self) -> Self {
        match self {
            Way::In => Way::Out,
            Way::Out => Way::In,
        }
    }
}

/// A made function for one type.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Made {
    Check,
    /// The body of the wrapper of a function value.
    Wrapper(Way),
    /// The function that gives a function value, or an optional one, its wrapper.
    Present(Way),
}

/// A made function: its type, its work, and the generic `extern fn` whose type parameters it has.
type Key = (i::TypeId, Made, Option<usize>);

struct Checks<'a> {
    ir: &'a mut i::FileIr,
    target: Target,
    functions: FxHashMap<Key, i::ItemId>,
    pending: Vec<Key>,
    /// The `extern fn` whose body, or whose made function, is written.
    owner: Option<usize>,
}

/// Gives each `extern fn` the checks of its result as its body.
pub(crate) fn run(ir: &mut i::FileIr, target: Target) {
    materialize(ir, target);
    let mut checks = Checks {
        ir,
        target,
        functions: FxHashMap::default(),
        pending: Vec::new(),
        owner: None,
    };
    let split = checks.split();
    let sources = checks.ir.items.len();
    for (index, inner) in split {
        checks.wrap_values(index, inner);
    }
    for index in 0..sources {
        let i::ItemKind::Fn(func) = &checks.ir.items[index].kind else {
            continue;
        };
        if func.vis == i::Vis::Public && !func.is_hosted(target) {
            checks.owner = Some(index);
            let origin = checks.ir.items[index].origin;
            let params: Vec<_> = func
                .params
                .iter()
                .map(|param| (param.local, func.locals[param.local].ty))
                .collect();
            let mut entry = i::Entry {
                back: func.entry.back.clone(),
                ..Default::default()
            };
            let result = entry.back.as_ref().map_or(func.result, |back| back.result);
            for (local, ty) in params {
                if checks.wraps(ty, Way::In) {
                    let wrapped = checks.wrapped(read(local, ty, origin), Way::In, origin);
                    entry.params.push((local, wrapped));
                } else if !checks.converted(ty) {
                    entry
                        .checks
                        .stmts
                        .extend(checks.part(read(local, ty, origin), origin));
                }
            }
            let gives = checks.wraps(result, Way::Out);
            let i::ItemKind::Fn(func) = &mut checks.ir.items[index].kind else {
                unreachable!()
            };
            if gives {
                let value = func.locals.push(local(
                    i::Name::Made(i::MadeName::DerivedValue),
                    result,
                    i::LocalKind::Temp,
                    origin,
                ));
                let wrapped = checks.wrapped(read(value, result, origin), Way::Out, origin);
                entry.result = Some((value, Box::new(wrapped)));
            }
            let i::ItemKind::Fn(func) = &mut checks.ir.items[index].kind else {
                unreachable!()
            };
            func.entry = entry;
            continue;
        }
        if !func.calls_native() {
            continue;
        }
        checks.owner = Some(index);
        let (ty, _) = checks.ir.native_result(func);
        let params: Vec<_> = func
            .params
            .iter()
            .filter(|param| param.mode == i::ParamMode::Mut)
            .map(|param| (param.local, func.locals[param.local].ty))
            .collect();
        let origin = checks.ir.items[index].origin;
        // An `&` parameter holds a value of the native code after the call.
        let mut stmts = Vec::new();
        for (local, ty) in params {
            if target_stores(target) || !checks.converted(ty) {
                stmts.extend(checks.part(read(local, ty, origin), origin));
            }
        }
        let result = !checks.converted(ty) && checks.needs(ty);
        let item = result.then(|| checks.function(ty, Made::Check));
        let i::ItemKind::Fn(func) = &mut checks.ir.items[index].kind else {
            unreachable!()
        };
        if let Some(item) = item {
            let value = func.locals.push(local(
                i::Name::Made(i::MadeName::DerivedValue),
                ty,
                i::LocalKind::Temp,
                origin,
            ));
            stmts.push(checks.invoke(item, read(value, ty, origin), origin));
        }
        let i::ItemKind::Fn(func) = &mut checks.ir.items[index].kind else {
            unreachable!()
        };
        func.body.stmts = stmts;
    }
    while let Some(key) = checks.pending.pop() {
        let (ty, made, owner) = key;
        let item = checks.functions[&key];
        checks.owner = owner;
        let mut func = checks.made(ty, made);
        func.type_params = checks.type_params();
        let index = item.0 - sources as u32 + 1;
        func.name = i::Name::Made(match made {
            Made::Check => i::MadeName::NativeIn(index),
            _ => i::MadeName::NativeCall(index),
        });
        checks.ir.items[item.index()].kind = i::ItemKind::Fn(func);
    }
}

/// Adds the types of the parts of every value that crosses: the checks visit them, and the source may name none of them.
fn materialize(ir: &mut i::FileIr, target: Target) {
    let mut types = Vec::new();
    for item in &ir.items {
        if let i::ItemKind::Fn(func) = &item.kind
            && (func.calls_native() || func.vis == i::Vis::Public && !func.is_hosted(target))
        {
            types.extend(func.params.iter().map(|param| func.locals[param.local].ty));
            types.push(func.native_back().map_or(func.result, |back| back.result));
        }
    }
    if !types.is_empty() {
        ir.materialize_conversion(types);
    }
}

/// Whether the native code stores the new value of every `&` parameter itself (VAL6). The printer of the other targets
/// takes such a value back, and converts it as it converts a result.
fn target_stores(target: Target) -> bool {
    matches!(target, Target::Rust | Target::Swift)
}

fn made_origin() -> i::Origin {
    i::Origin::Made(Span::default())
}

fn local(name: i::Name, ty: i::TypeId, kind: i::LocalKind, origin: i::Origin) -> i::Local {
    i::Local {
        name,
        ty,
        kind,
        repr: i::LocalRepr::Plain,
        changed: false,
        unused: false,
        counter: None,
        origin,
    }
}

/// A made function without a body.
fn head(
    params: &[(i::MadeName, i::TypeId)],
    result: i::TypeId,
    isolation: i::Isolation,
) -> i::Func {
    let mut locals = IdVec::new();
    let params = params
        .iter()
        .map(|(name, ty)| i::Param {
            local: locals.push(local(
                i::Name::Made(name.clone()),
                *ty,
                i::LocalKind::Param,
                made_origin(),
            )),
            mode: i::ParamMode::Read,
        })
        .collect();
    i::Func {
        type_params: Vec::new(),
        name: i::Name::Made(i::MadeName::NativeIn(0)),
        vis: i::Vis::Private,
        params,
        result,
        is_async: false,
        isolation,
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

impl Checks<'_> {
    /// The type parameters that a made function shares with its `extern fn`.
    fn type_params(&self) -> Vec<i::TypeParam> {
        self.owner
            .and_then(|index| match &self.ir.items[index].kind {
                i::ItemKind::Fn(func) => Some(func.type_params.clone()),
                _ => None,
            })
            .unwrap_or_default()
    }

    /// A call of a function with the type parameters of the function that is written.
    fn call(&mut self, item: i::ItemId, args: Vec<i::Arg>) -> i::Call {
        let i::ItemKind::Fn(func) = &self.ir.items[item.index()].kind else {
            unreachable!()
        };
        let generic = !func.type_params.is_empty();
        let mut made = call(i::Callee::Fn(i::ItemRef::Own(item)), args, false, false);
        if generic {
            let params = self.type_params();
            made.type_args = (0..params.len() as u32)
                .map(|index| intern(self.ir, i::Type::Param(index)))
                .collect();
            for (index, need) in i::hidden_params(&params) {
                made.hidden.push(i::HiddenArg {
                    type_args: Vec::new(),
                    kind: need.kind,
                    of: made.type_args[index],
                    item: None,
                    hidden: Vec::new(),
                });
            }
        }
        made
    }

    fn invoke(&mut self, item: i::ItemId, value: i::Expr, origin: i::Origin) -> i::Stmt {
        let call = self.call(item, vec![i::Arg::Value(value)]);
        stmt(
            i::StmtKind::Expr(expr(i::ExprKind::call(call), VOID, origin)),
            origin,
        )
    }

    /// Whether the value itself has a check on the target.
    fn leaf(&self, ty: i::TypeId) -> bool {
        match self.ir.types[ty] {
            i::Type::Int => true,
            i::Type::Fixed(fixed) => self.target == Target::Ts && fixed.is_whole(),
            i::Type::Char => matches!(self.target, Target::Ts | Target::Kotlin),
            _ => false,
        }
    }

    /// Whether the conversion at the top of a value checks all of it.
    fn converted(&self, ty: i::TypeId) -> bool {
        self.leaf(match self.ir.types[ty] {
            i::Type::Optional(inner) => inner,
            _ => ty,
        })
    }

    /// Whether a part of the value has a check. A function value below the top has none.
    fn needs(&self, ty: i::TypeId) -> bool {
        self.part_of(ty, false, &|ty| self.leaf(ty))
    }

    /// Whether the type names a type parameter of its function.
    fn generic(&self, ty: i::TypeId) -> bool {
        self.part_of(ty, true, &|ty| {
            matches!(self.ir.types[ty], i::Type::Param(_))
        })
    }

    fn part_of(&self, ty: i::TypeId, functions: bool, found: &dyn Fn(i::TypeId) -> bool) -> bool {
        let mut seen = canoa_base::FxHashSet::default();
        let mut pending = vec![ty];
        while let Some(ty) = pending.pop() {
            if !seen.insert(ty) {
                continue;
            }
            if found(ty) {
                return true;
            }
            match &self.ir.types[ty] {
                i::Type::Optional(inner) | i::Type::Array(inner) | i::Type::Set(inner) => {
                    pending.push(*inner);
                }
                i::Type::Map(key, value) => pending.extend([*key, *value]),
                i::Type::Tuple(parts) => pending.extend(parts),
                i::Type::Fn { params, result, .. } if functions => {
                    pending.extend(params);
                    pending.push(*result);
                }
                _ => {
                    if functions && let i::Type::Named { args, .. } = &self.ir.types[ty] {
                        pending.extend(args);
                    }
                    if let Some(fields) = self.ir.record_fields(ty) {
                        pending.extend(fields.iter().map(|field| field.ty));
                    }
                    for (variant, declaration) in
                        self.ir.enum_variants(ty).into_iter().flatten().enumerate()
                    {
                        pending
                            .extend((0..declaration.fields.len()).filter_map(|field| {
                                self.ir.enum_variant_field(ty, variant, field)
                            }));
                    }
                }
            }
        }
        false
    }

    fn function(&mut self, ty: i::TypeId, made: Made) -> i::ItemId {
        let key = (ty, made, self.owner.filter(|_| self.generic(ty)));
        if let Some(item) = self.functions.get(&key) {
            return *item;
        }
        let mut func = head(&[], VOID, i::Isolation::Nonisolated);
        if key.2.is_some() {
            func.type_params = self.type_params();
        }
        let item = self.item(func, made_origin());
        self.functions.insert(key, item);
        self.pending.push(key);
        item
    }

    fn item(&mut self, func: i::Func, origin: i::Origin) -> i::ItemId {
        let item = i::ItemId(self.ir.items.len() as u32);
        self.ir.items.push(i::Item {
            attrs: Vec::new(),
            cfg: None,
            kind: i::ItemKind::Fn(func),
            origin,
        });
        item
    }

    /// The type without its optional part.
    fn present(&self, ty: i::TypeId) -> i::TypeId {
        match self.ir.types[ty] {
            i::Type::Optional(inner) => inner,
            _ => ty,
        }
    }

    /// Whether the top of a value from native code changes.
    fn top(&self, ty: i::TypeId) -> bool {
        self.converted(ty)
            || self.target == Target::Ts
                && matches!(
                    self.ir.types[ty],
                    i::Type::Optional(_) | i::Type::Fixed(canoa_base::Fixed::F32)
                )
    }

    /// Whether a function value needs a wrapper: a value that crosses it needs work.
    fn wraps(&self, ty: i::TypeId, way: Way) -> bool {
        let i::Type::Fn { params, result, .. } = &self.ir.types[self.present(ty)] else {
            return false;
        };
        params.iter().any(|ty| self.crosses(*ty, way.back())) || self.crosses(*result, way)
    }

    /// Whether the value of a `Result<T, Error>` result is a function value that needs a wrapper (ERR5).
    fn wraps_thrown(&self, func: &i::Func) -> bool {
        let (value, thrown) = self.ir.native_result(func);
        thrown && self.wraps(value, Way::In)
    }

    /// The call that gives a function value its wrapper.
    fn wrapped(&mut self, value: i::Expr, way: Way, origin: i::Origin) -> i::Expr {
        let ty = value.ty;
        let item = self.function(ty, Made::Present(way));
        let called = self.call(item, vec![i::Arg::Value(value)]);
        expr(i::ExprKind::call(called), ty, origin)
    }

    /// Whether a value that crosses the boundary needs work.
    fn crosses(&self, ty: i::TypeId, way: Way) -> bool {
        self.wraps(ty, way) || way == Way::In && (self.top(ty) || self.needs(ty))
    }

    /// The value of a local after it crosses the boundary; its checks go to `out`.
    fn cross(
        &mut self,
        id: i::LocalId,
        ty: i::TypeId,
        way: Way,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) -> i::Expr {
        let value = read(id, ty, origin);
        if self.wraps(ty, way) {
            let present = self.present(ty);
            let kind = if present == ty {
                let item = self.function(ty, Made::Wrapper(way));
                i::ExprKind::FnRef(i::ItemRef::Own(item), vec![value])
            } else {
                return self.wrapped(value, way, origin);
            };
            return expr(kind, ty, origin);
        }
        if way == Way::Out {
            return value;
        }
        if !self.converted(ty) {
            out.extend(self.part(value.clone(), origin));
        }
        if !self.top(ty) {
            return value;
        }
        let converted = call(
            i::Callee::Intrinsic(i::Intrinsic::CoreNativeIn),
            vec![i::Arg::Value(value)],
            false,
            false,
        );
        expr(i::ExprKind::call(converted), ty, origin)
    }

    /// Returns the value of a call after it crosses the boundary.
    fn give(
        &mut self,
        called: i::Expr,
        way: Way,
        locals: &mut IdVec<i::LocalId, i::Local>,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) {
        let ty = called.ty;
        if matches!(self.ir.types[ty], i::Type::Void | i::Type::Never) {
            return out.push(stmt(i::StmtKind::Expr(called), origin));
        }
        if !self.crosses(ty, way) {
            return out.push(returned(called, origin));
        }
        let name = i::Name::Temp {
            prefix: i::TempPrefix::T,
            n: 1,
        };
        let value = locals.push(local(name, ty, i::LocalKind::Temp, origin));
        out.push(stmt(
            i::StmtKind::Let {
                local: value,
                init: Some(called),
            },
            origin,
        ));
        let mut given = self.cross(value, ty, way, out, origin);
        if let i::ExprKind::Use { how, .. } = &mut given.kind {
            *how = i::Use::Store(match self.ir.classes[ty] {
                i::TypeClass::Plain => i::StoreMark::Plain,
                _ => i::StoreMark::Move,
            });
        }
        out.push(returned(given, origin));
    }

    /// Moves the native side of each `extern fn` with a function value to wrap into a function of its own.
    fn split(&mut self) -> Vec<(usize, i::ItemId)> {
        let mut split = Vec::new();
        for index in 0..self.ir.items.len() {
            let i::ItemKind::Fn(func) = &self.ir.items[index].kind else {
                continue;
            };
            let params = func.params.iter().map(|param| func.locals[param.local].ty);
            if !func.calls_native()
                || !params.into_iter().any(|ty| self.wraps(ty, Way::Out))
                    && !self.wraps(func.result, Way::In)
                    && !self.wraps_thrown(func)
            {
                continue;
            }
            let mut inner = func.clone();
            inner.name = i::Name::User(format!("cn_n_{}", func.host_name()).into());
            inner.vis = i::Vis::Private;
            let origin = self.ir.items[index].origin;
            let cfg = self.ir.items[index].cfg.clone();
            let item = self.item(inner, origin);
            self.ir.items[item.index()].cfg = cfg;
            split.push((index, item));
        }
        split
    }

    /// The body of an `extern fn` that wraps its function values.
    fn wrap_values(&mut self, index: usize, inner: i::ItemId) {
        let origin = self.ir.items[index].origin;
        let i::ItemKind::Fn(func) = &self.ir.items[index].kind else {
            unreachable!()
        };
        let mut func = func.clone();
        self.owner = Some(index);
        func.native.as_mut().expect("an `extern fn`").wrapper = true;
        let mut stmts = Vec::new();
        let params: Vec<_> = func
            .params
            .iter()
            .map(|param| (param.local, param.mode, func.locals[param.local].ty))
            .collect();
        let args = params
            .into_iter()
            .map(|(local, mode, ty)| {
                if mode == i::ParamMode::Mut {
                    let place = i::Place {
                        root: i::Root::Local(local),
                        steps: Vec::new(),
                    };
                    i::Arg::Mut(place, i::MutPass::InPlace)
                } else {
                    i::Arg::Value(self.cross(local, ty, Way::Out, &mut stmts, origin))
                }
            })
            .collect();
        let called = self.call(inner, args);
        let mut called = expr(i::ExprKind::call(called), func.result, origin);
        if func.is_async {
            called = expr(i::ExprKind::Await(Box::new(called)), func.result, origin);
        }
        let (value, thrown) = self.ir.native_result(&func);
        if thrown && self.wraps(value, Way::In) {
            // The native function gives the function value itself, or fails: the `Ok` holds its wrapper.
            let name = i::Name::Temp {
                prefix: i::TempPrefix::T,
                n: 1,
            };
            let held = func
                .locals
                .push(local(name, value, i::LocalKind::Temp, origin));
            let tried = expr(i::ExprKind::Try(Box::new(called)), value, origin);
            stmts.push(stmt(
                i::StmtKind::Let {
                    local: held,
                    init: Some(tried),
                },
                origin,
            ));
            let given = self.cross(held, value, Way::In, &mut stmts, origin);
            let ok = i::ExprKind::Variant {
                ty: func.result,
                variant: 0,
                payload: vec![given],
            };
            stmts.push(returned(expr(ok, func.result, origin), origin));
        } else if self.wraps(func.result, Way::In) {
            self.give(called, Way::In, &mut func.locals, &mut stmts, origin);
        } else if func.result == VOID {
            stmts.push(stmt(i::StmtKind::Expr(called), origin));
        } else {
            // The native function converted every other result.
            stmts.push(returned(called, origin));
        }
        func.body.stmts = stmts;
        self.ir.items[index].kind = i::ItemKind::Fn(func);
    }

    fn made(&mut self, ty: i::TypeId, made: Made) -> i::Func {
        let origin = made_origin();
        let value = i::MadeName::DerivedValue;
        let mut stmts = Vec::new();
        let mut func;
        match made {
            Made::Check => {
                func = head(&[(value, ty)], VOID, i::Isolation::Nonisolated);
                stmts = self.parts(&mut func.locals, ty, origin);
            }
            Made::Present(way) => {
                let present = self.present(ty);
                func = head(&[(value, ty)], ty, i::Isolation::Nonisolated);
                let whole = read(i::LocalId(0), ty, origin);
                let mut function = if present == ty {
                    whole
                } else {
                    let null = expr(i::ExprKind::Lit(i::Lit::Null), ty, origin);
                    stmts.push(conditional(
                        binary(i::BinOp::Eq, whole.clone(), null.clone(), origin),
                        null,
                        origin,
                    ));
                    project(whole, i::Step::Unwrap { proved: true }, present)
                };
                if let i::ExprKind::Use { how, .. } = &mut function.kind {
                    *how = i::Use::Store(i::StoreMark::Share);
                }
                self.give(function, way, &mut func.locals, &mut stmts, origin);
            }
            Made::Wrapper(way) => {
                let i::Type::Fn {
                    params,
                    result,
                    is_async,
                } = self.ir.types[ty].clone()
                else {
                    unreachable!("a function value")
                };
                // The wrapped function is the capture, which comes last.
                let mut names: Vec<_> = params
                    .iter()
                    .enumerate()
                    .map(|(index, ty)| {
                        (
                            i::MadeName::PatternParam {
                                index: index as u32,
                            },
                            *ty,
                        )
                    })
                    .collect();
                names.push((value, ty));
                func = head(&names, result, i::Isolation::MainActor);
                func.is_async = is_async;
                let args = params
                    .iter()
                    .enumerate()
                    .map(|(index, ty)| {
                        let local = i::LocalId(index as u32);
                        i::Arg::Value(self.cross(local, *ty, way.back(), &mut stmts, origin))
                    })
                    .collect();
                let callee = i::Callee::Local(i::LocalId(params.len() as u32));
                let mut called = expr(
                    i::ExprKind::call(call(callee, args, false, false)),
                    result,
                    origin,
                );
                if is_async {
                    called = expr(i::ExprKind::Await(Box::new(called)), result, origin);
                }
                self.give(called, way, &mut func.locals, &mut stmts, origin);
            }
        }
        func.body.stmts = stmts;
        func
    }

    /// The check of one part, when it has one.
    fn part(&mut self, value: i::Expr, origin: i::Origin) -> Option<i::Stmt> {
        if self.leaf(value.ty) {
            let ty = value.ty;
            let check = call(
                i::Callee::Intrinsic(i::Intrinsic::CoreNativeIn),
                vec![i::Arg::Value(value)],
                false,
                false,
            );
            return Some(stmt(
                i::StmtKind::Drop(expr(i::ExprKind::call(check), ty, origin)),
                origin,
            ));
        }
        self.needs(value.ty).then(|| {
            let item = self.function(value.ty, Made::Check);
            self.invoke(item, value, origin)
        })
    }

    fn fields(
        &mut self,
        value: &i::Expr,
        fields: Vec<(i::Step, i::TypeId)>,
        origin: i::Origin,
    ) -> Vec<i::Stmt> {
        fields
            .into_iter()
            .filter_map(|(step, ty)| self.part(project(value.clone(), step, ty), origin))
            .collect()
    }

    fn parts(
        &mut self,
        locals: &mut IdVec<i::LocalId, i::Local>,
        ty: i::TypeId,
        origin: i::Origin,
    ) -> Vec<i::Stmt> {
        let value = read(i::LocalId(0), ty, origin);
        match self.ir.types[ty].clone() {
            i::Type::Optional(inner) => {
                let null = expr(i::ExprKind::Lit(i::Lit::Null), ty, origin);
                let present = project(value.clone(), i::Step::Unwrap { proved: true }, inner);
                let stmts = self.part(present, origin).into_iter().collect();
                vec![stmt(
                    i::StmtKind::If {
                        cond: binary(i::BinOp::Ne, value, null, origin),
                        then: i::Block { stmts },
                        els: i::Block::default(),
                    },
                    origin,
                )]
            }
            i::Type::Array(inner) => {
                vec![self.each(locals, value, inner, i::LoopKind::View, origin)]
            }
            i::Type::Set(inner) => {
                let values = self.values(value, i::Intrinsic::SetValues, inner, origin);
                vec![self.each(locals, values, inner, i::LoopKind::Consume, origin)]
            }
            i::Type::Map(key, held) => {
                let mut stmts = Vec::new();
                for (part, list) in [
                    (key, i::Intrinsic::MapKeys),
                    (held, i::Intrinsic::MapValues),
                ] {
                    if self.needs(part) {
                        let values = self.values(value.clone(), list, part, origin);
                        stmts.push(self.each(locals, values, part, i::LoopKind::Consume, origin));
                    }
                }
                stmts
            }
            i::Type::Tuple(parts) => {
                let parts = parts.iter().enumerate();
                let parts = parts
                    .map(|(at, ty)| (i::Step::Elem(at as u32), *ty))
                    .collect();
                self.fields(&value, parts, origin)
            }
            _ => {
                if let Some(fields) = self.ir.record_fields(ty) {
                    let fields = fields.iter().enumerate();
                    let fields = fields
                        .map(|(at, field)| (i::Step::Field(at as u32), field.ty))
                        .collect();
                    return self.fields(&value, fields, origin);
                }
                let counts: Vec<_> = self
                    .ir
                    .enum_variants(ty)
                    .into_iter()
                    .flatten()
                    .map(|variant| variant.fields.len())
                    .collect();
                let mut stmts = Vec::new();
                for (variant, count) in counts.into_iter().enumerate() {
                    let fields = (0..count)
                        .filter_map(|field| {
                            let ty = self.ir.enum_variant_field(ty, variant, field)?;
                            let step = i::Step::Payload {
                                variant: variant as u32,
                                field: field as u32,
                            };
                            Some((step, ty))
                        })
                        .collect();
                    let checks = self.fields(&value, fields, origin);
                    if !checks.is_empty() {
                        stmts.push(stmt(
                            i::StmtKind::If {
                                cond: variant_test(value.clone(), variant as u32, origin),
                                then: i::Block { stmts: checks },
                                els: i::Block::default(),
                            },
                            origin,
                        ));
                    }
                }
                stmts
            }
        }
    }

    fn values(
        &mut self,
        value: i::Expr,
        list: i::Intrinsic,
        element: i::TypeId,
        origin: i::Origin,
    ) -> i::Expr {
        let ty = intern(self.ir, i::Type::Array(element));
        let call = call(
            i::Callee::Intrinsic(list),
            vec![i::Arg::Value(value)],
            false,
            false,
        );
        expr(i::ExprKind::call(call), ty, origin)
    }

    fn each(
        &mut self,
        locals: &mut IdVec<i::LocalId, i::Local>,
        over: i::Expr,
        element: i::TypeId,
        kind: i::LoopKind,
        origin: i::Origin,
    ) -> i::Stmt {
        let name = i::Name::Temp {
            prefix: i::TempPrefix::T,
            n: locals.len() as u32,
        };
        let local = locals.push(local(name, element, i::LocalKind::LoopVar, origin));
        let stmts = self
            .part(read(local, element, origin), origin)
            .into_iter()
            .collect();
        stmt(
            i::StmtKind::ForEach {
                label: None,
                binding: i::LoopBinding::One(local),
                over,
                kind,
                body: i::Block { stmts },
                scratch: i::Scratch::default(),
            },
            origin,
        )
    }
}
