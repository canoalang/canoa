//! Lambdas without a runtime closure value: most become private functions that take their
//! captures as parameters. One that names a variable that can change is inlined where it is
//! called, so that it reads and changes the variable itself (VAL7).
use super::*;
use canoa_base::FxHashSet;

/// What the functions of one body share: the function itself and one for each lambda read the parts of the body at
/// their own places here, so that the work does not grow with the square of the number of lambdas.
pub(super) struct Places {
    /// The expressions in the order of their places.
    exprs: Vec<h::ExprId>,
    /// The locals of each function, in the order of their declarations: those that no lambda inside it declares,
    /// without the names of local lambdas. `None` is the function of the body.
    owned: FxHashMap<Option<h::ExprId>, Vec<h::LocalId>>,
    /// The lambda that each `const` names.
    pub(super) bound: FxHashMap<h::LocalId, h::ExprId>,
    /// The lambdas that are the first value of a variable or a pattern.
    declared: FxHashSet<h::ExprId>,
    /// The function values that the body calls or passes to a call.
    called_values: FxHashSet<h::ExprId>,
    /// The locals that an expression names, and those that a statement changes.
    pub(super) named: FxHashSet<h::LocalId>,
    pub(super) changed: FxHashSet<h::LocalId>,
    names: FxHashMap<Symbol, Vec<h::LocalId>>,
}

impl Places {
    pub(super) fn new(body: &h::Body, typed: &h::BodyTypes, spans: &h::BodySpans) -> Self {
        let mut exprs: Vec<_> = body.exprs.iter().map(|(id, _)| id).collect();
        exprs.sort_by_key(|&id| spans.exprs[id].start);
        let mut names: FxHashMap<Symbol, Vec<h::LocalId>> = FxHashMap::default();
        for (id, local) in body.locals.iter() {
            names.entry(local.name).or_default().push(id);
        }
        let mut bound = FxHashMap::default();
        let mut declared = FxHashSet::default();
        for (_, statement) in body.stmts.iter() {
            if let h::Stmt::Bind { pat, init, .. } = statement
                && matches!(body.exprs[*init], h::Expr::Lambda { .. })
            {
                declared.insert(*init);
                if let h::Pat::Bind(local) = body.pats[*pat] {
                    bound.insert(local, *init);
                }
            }
        }
        Self {
            exprs,
            owned: owned(body, typed, spans, &bound),
            bound,
            declared,
            called_values: typed.called_values.iter().map(|(id, _)| *id).collect(),
            named: (typed.res.iter())
                .filter_map(|(_, res)| match res {
                    Some(h::Res::Local(id)) => Some(*id),
                    _ => None,
                })
                .collect(),
            changed: changed(body, typed),
            names,
        }
    }

    /// The expressions of a lambda in the order of their places, itself included.
    fn inside(&self, spans: &h::BodySpans, lambda: h::ExprId) -> impl Iterator<Item = h::ExprId> {
        let range = spans.exprs[lambda];
        let first = (self.exprs).partition_point(|&id| spans.exprs[id].start < range.start);
        (self.exprs[first..].iter().copied())
            .take_while(move |&id| spans.exprs[id].start <= range.end)
            .filter(move |&id| within(range, spans.exprs[id]))
    }

    /// The locals of one function, and the captures when the function is a lambda itself.
    pub(super) fn scope(
        &self,
        body: &h::Body,
        typed: &h::BodyTypes,
        spans: &h::BodySpans,
        lifted: Option<h::ExprId>,
    ) -> Vec<h::LocalId> {
        let mut included = self.owned(lifted).to_vec();
        if let Some(lambda) = lifted {
            included.extend(captures(self, body, typed, spans, lambda));
            included.sort_unstable();
        }
        included
    }

    fn owned(&self, lifted: Option<h::ExprId>) -> &[h::LocalId] {
        self.owned.get(&lifted).map_or(&[], Vec::as_slice)
    }
}

fn owned(
    body: &h::Body,
    typed: &h::BodyTypes,
    spans: &h::BodySpans,
    bound: &FxHashMap<h::LocalId, h::ExprId>,
) -> FxHashMap<Option<h::ExprId>, Vec<h::LocalId>> {
    let mut locals: Vec<_> = body.locals.iter().map(|(id, _)| id).collect();
    locals.sort_by_key(|&id| spans.locals[id].start);
    // An inner lambda comes after the one around it.
    let mut lambdas: Vec<_> = (body.exprs.iter())
        .filter(|(_, value)| matches!(value, h::Expr::Lambda { .. }))
        .map(|(id, _)| (spans.exprs[id], id))
        .collect();
    lambdas.sort_by_key(|&(span, id)| std::cmp::Reverse((span.end - span.start, id)));
    let mut owners = FxHashMap::default();
    for (range, lambda) in lambdas {
        let first = locals.partition_point(|&id| spans.locals[id].start < range.start);
        let inside = (locals[first..].iter())
            .take_while(|&&id| spans.locals[id].start <= range.end)
            .filter(|&&id| within(range, spans.locals[id]));
        owners.extend(inside.map(|&local| (local, lambda)));
    }
    let mut found: FxHashMap<_, Vec<_>> = FxHashMap::default();
    for (id, _) in body.locals.iter() {
        // The names of a top-level pattern are bindings of the module.
        let of_module = (body.pattern).is_some_and(|pat| within(spans.pats[pat], spans.locals[id]));
        let called = (bound.get(&id)).is_some_and(|lambda| !typed.lambda_values.contains(lambda));
        if !of_module && !called {
            found.entry(owners.get(&id).copied()).or_default().push(id);
        }
    }
    found
}

/// The locals that a statement changes, whole or in a part.
fn changed(body: &h::Body, typed: &h::BodyTypes) -> FxHashSet<h::LocalId> {
    (body.stmts.iter())
        .filter_map(|(_, stmt)| match stmt {
            h::Stmt::Assign { place, .. } | h::Stmt::Step { place, .. } => {
                let mut root = *place;
                loop {
                    match body.exprs[root] {
                        h::Expr::Member { receiver, .. }
                            if matches!(
                                typed.res[root],
                                Some(
                                    h::Res::Field(..) | h::Res::ShapeField(_) | h::Res::Payload(..)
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
        .collect()
}

type Slots = FxHashMap<(h::BodyId, h::ExprId), i::ItemId>;

pub(super) fn slots(
    hir: &h::FileHir,
    types: &h::FileTypes,
    branches: &super::BranchMap,
    tests: bool,
    places: &mut FxHashMap<h::BodyId, Rc<Places>>,
    next: &mut u32,
) -> (Slots, Vec<(h::BodyId, h::ExprId)>) {
    let mut slots = Slots::default();
    let mut order = Vec::new();
    let generic = generic_bodies(hir);
    let test_bodies: FxHashSet<h::BodyId> = (hir.items.iter())
        .filter_map(|(_, item)| match item.kind {
            h::ItemKind::Test { body, .. } => Some(body),
            _ => None,
        })
        .collect();
    for (body_id, body) in hir.bodies.iter() {
        if !tests && test_bodies.contains(&body_id) {
            continue;
        }
        let spans = &hir.index.bodies[body_id];
        if !(body.exprs.iter()).any(|(_, value)| matches!(value, h::Expr::Lambda { .. })) {
            continue;
        }
        let own = Rc::new(Places::new(body, &types.bodies[body_id], spans));
        places.insert(body_id, own.clone());
        for (expr, value) in body.exprs.iter() {
            // In a generic function only a lambda value is lifted, with the type parameters.
            if matches!(value, h::Expr::Lambda { .. })
                && (!generic.contains(&body_id)
                    || types.bodies[body_id].lambda_values.contains(&expr))
                && !inlined(body, types, &types.bodies[body_id], spans, &own, expr)
                && branches.at(hir, spans.exprs[expr]) != Branch::Second
            {
                slots.insert((body_id, expr), i::ItemId(*next));
                order.push((body_id, expr));
                *next += 1;
            }
        }
    }
    (slots, order)
}

fn generic_bodies(hir: &h::FileHir) -> FxHashSet<h::BodyId> {
    let mut found = FxHashSet::default();
    let mut add = |item: h::ItemId, outer: bool| {
        if let h::ItemKind::Fn { sig, body } = &hir.items[item].kind
            && (outer || !sig.type_params.is_empty())
        {
            found.insert(*body);
        }
    };
    for (id, item) in hir.items.iter() {
        if let h::ItemKind::Impl {
            type_params,
            members,
        } = &item.kind
        {
            for &member in members {
                add(member, !type_params.is_empty());
            }
        } else {
            add(id, false);
        }
    }
    found
}

/// Locals a lambda reads from its enclosing body, in first-use order.
pub(super) fn captures(
    places: &Places,
    body: &h::Body,
    typed: &h::BodyTypes,
    spans: &h::BodySpans,
    lambda: h::ExprId,
) -> Vec<h::LocalId> {
    let range = spans.exprs[lambda];
    let mut seen = FxHashSet::default();
    (places.inside(spans, lambda))
        .filter(|&id| matches!(body.exprs[id], h::Expr::Name(_)))
        .filter_map(|id| match typed.res[id] {
            Some(h::Res::Local(local)) if !within(range, spans.locals[local]) => Some(local),
            _ => None,
        })
        .filter(|&local| seen.insert(local))
        .collect()
}

/// Whether the body of the lambda stands at its calls: it has no name, so one operation calls it, or it names
/// a variable that can change or a function value.
fn inlined(
    body: &h::Body,
    types: &h::FileTypes,
    typed: &h::BodyTypes,
    spans: &h::BodySpans,
    places: &Places,
    lambda: h::ExprId,
) -> bool {
    !typed.lambda_values.contains(&lambda)
        && (!places.declared.contains(&lambda)
            || captures(places, body, typed, spans, lambda)
                .into_iter()
                .any(|local| {
                    changes(body, local)
                        || matches!(
                            types.types[typed.locals[local]],
                            h::TypeData::Fn { .. } | h::TypeData::Foreign
                        )
                        || places.bound.contains_key(&local)
                }))
}

/// Whether a lambda that names the local sees, or makes, later changes of it.
fn changes(body: &h::Body, local: h::LocalId) -> bool {
    matches!(
        body.locals[local].kind,
        h::LocalKind::Let
            | h::LocalKind::Param(h::Written::Mut)
            | h::LocalKind::LoopVar { in_place: true }
    )
}

/// The shared variables that a lambda value captures: each lives in a cell (VAL7).
pub(super) fn cells(
    places: &Places,
    body: &h::Body,
    typed: &h::BodyTypes,
    spans: &h::BodySpans,
) -> FxHashSet<h::LocalId> {
    typed
        .lambda_values
        .iter()
        .flat_map(|&lambda| captures(places, body, typed, spans, lambda))
        .filter(|local| typed.shared.contains(local) && !in_place(body, *local))
        .collect()
}

/// The `&` places that a comparator changes. The native sort takes it as a value, so each place has a cell while
/// the array is sorted; the function of the comparator sees only the cell (values-and-ownership 8.6).
pub(super) fn lent_cells(
    places: &Places,
    body: &h::Body,
    typed: &h::BodyTypes,
    spans: &h::BodySpans,
    lambda: h::ExprId,
) -> Vec<h::LocalId> {
    if !typed.lambda_values.contains(&lambda) {
        return Vec::new();
    }
    (captures(places, body, typed, spans, lambda).into_iter())
        .filter(|local| in_place(body, *local) && changes(body, *local))
        .collect()
}

fn in_place(body: &h::Body, local: h::LocalId) -> bool {
    matches!(
        body.locals[local].kind,
        h::LocalKind::Param(h::Written::Mut) | h::LocalKind::LoopVar { in_place: true }
    )
}

pub(super) fn within(range: canoa_base::Span, span: canoa_base::Span) -> bool {
    range.start <= span.start && span.end <= range.end
}

/// Whether the value comes from `void_marker`.
pub(super) fn is_void_marker(value: &i::Expr) -> bool {
    matches!(&value.kind,
        i::ExprKind::Call(invocation) if matches!(invocation.callee, i::Callee::Intrinsic(i::Intrinsic::CoreTestCheck))
            && matches!(invocation.args.as_slice(), [i::Arg::Value(i::Expr { kind: i::ExprKind::Lit(i::Lit::Bool(true)), .. })]))
}

pub(super) fn temp_local(value: &i::Expr) -> i::LocalId {
    let i::ExprKind::Use { place, .. } = &value.kind else {
        unreachable!("a variable")
    };
    let i::Root::Local(local) = place.root else {
        unreachable!("a local variable")
    };
    local
}

/// A function value that a prelude operation only calls.
pub(super) struct Callback {
    target: Target,
    arity: usize,
    captured: Vec<i::Expr>,
}

enum Target {
    Call(i::Callee),
    Inline(h::ExprId),
}

/// The exit of an inlined lambda body.
#[derive(Clone, Copy)]
pub(super) struct InlineExit {
    label: i::LabelId,
    result: Option<i::LocalId>,
    used: bool,
}

impl Callback {
    pub(super) fn inlined(&self) -> bool {
        matches!(self.target, Target::Inline(_))
    }

    /// How many values the function takes.
    pub(super) fn takes(&self) -> usize {
        self.arity
    }

    /// Passes as many of `values` as the function takes (TYP6), then its captures.
    pub(super) fn call(&self, values: Vec<i::Expr>, ty: i::TypeId, origin: i::Origin) -> i::Expr {
        let Target::Call(callee) = &self.target else {
            unreachable!("an inlined callback has no call")
        };
        let args = values
            .into_iter()
            .take(self.arity)
            .chain(self.captured.iter().cloned())
            .map(i::Arg::Value)
            .collect();
        equality::expr(
            i::ExprKind::call(call(callee.clone(), args, false, false)),
            ty,
            origin,
        )
    }
}

impl Module<'_> {
    /// Whether the body touches no module state, itself or through a function that it names, calls
    /// no function value, and neither waits nor starts a task.
    fn lambda_free(&self, body: h::BodyId, lambda: h::ExprId) -> bool {
        let typed = &self.types.bodies[body];
        let places = &self.places[&body];
        (places.inside(&self.hir.index.bodies[body], lambda)).all(|id| {
            let waits = matches!(
                self.hir.bodies[body].exprs[id],
                h::Expr::Await(_) | h::Expr::Spawn(_)
            );
            let free = match typed.res[id] {
                Some(h::Res::Def(def)) => match self.sigs.defs.get(&def).map(|sig| &sig.kind) {
                    Some(h::DefKind::Fn {
                        intrinsic: None, ..
                    }) => self.facts.free.contains(&h::FnKey::Def(def)),
                    // The sort calls its comparator, a function value.
                    Some(h::DefKind::Fn {
                        intrinsic: Some(key),
                        ..
                    }) => !key.ends_with(".cmp"),
                    Some(h::DefKind::Const(_)) => self.facts.constants.contains(&def),
                    Some(h::DefKind::Let(_)) => false,
                    _ => true,
                },
                _ => true,
            };
            free && !waits && !places.called_values.contains(&id)
        })
    }

    /// The type parameters of the function around a lambda; the lifted function repeats them.
    fn body_type_params(&self, body_id: h::BodyId) -> Vec<i::TypeParam> {
        self.hir
            .items
            .iter()
            .find_map(|(_, item)| match item.kind {
                h::ItemKind::Fn { body, .. } if body == body_id => item.decl,
                _ => None,
            })
            .and_then(|decl| {
                let def = h::DefId {
                    file: self.hir.file,
                    decl,
                };
                match &self.sigs.defs[&def].kind {
                    h::DefKind::Fn { type_params, .. } => Some(generic_parameters(type_params)),
                    _ => None,
                }
            })
            .unwrap_or_default()
    }

    /// What the native build decides about a made function of an expression.
    pub(super) fn native_place(
        &self,
        body: h::BodyId,
        span: canoa_base::Span,
    ) -> Option<i::NativeCond> {
        let own = match self.branches.at(self.hir, span) {
            Branch::Native(cond) => Some(cond),
            _ => None,
        };
        super::joined(own, self.branches.bodies.get(&body))
    }

    pub(super) fn finish_lambdas(&mut self) {
        for (body_id, expr) in self.lambda_order.clone() {
            assert_eq!(
                self.out.items.len(),
                self.lambda_items[&(body_id, expr)].index()
            );
            let h::Expr::Lambda {
                params,
                body,
                is_async,
                ..
            } = self.hir.bodies[body_id].exprs[expr].clone()
            else {
                unreachable!()
            };
            let typed = &self.types.bodies[body_id];
            let h::TypeData::Fn { result, .. } = self.types.types[typed.uncoerced[expr]] else {
                unreachable!("typed scalar lambda")
            };
            let result = self.type_ids[result.index()];
            let origin = i::Origin::Source(self.hir.index.bodies[body_id].exprs[expr]);
            let type_params = self.body_type_params(body_id);
            let free = type_params.is_empty() && self.lambda_free(body_id, expr);
            let mut function = Function::new_scoped(self, body_id, Some(expr));
            let captured = function.captures(expr);
            let mut patterns = Vec::new();
            let mut locals: Vec<_> = (params.into_iter().enumerate())
                .map(|(index, pat)| {
                    let ty = typed.pats[pat];
                    let converted =
                        function.callback && function.ctx.types.types[ty] != h::TypeData::Foreign;
                    match function.body.pats[pat] {
                        h::Pat::Bind(local) if !converted => function.local(local),
                        _ => {
                            let local = function.pattern_parameter(pat, origin);
                            if converted {
                                let foreign = function.primitive(i::Type::Foreign);
                                let name = i::MadeName::PatternParam {
                                    index: index as u32,
                                };
                                function.locals[local].name = i::Name::Made(name);
                                function.locals[local].ty = foreign;
                            }
                            patterns.push((pat, local));
                            local
                        }
                    }
                })
                .collect();
            let mut outer: Vec<i::LocalId> = (captured.iter())
                .map(|local| function.local(*local))
                .collect();
            locals.extend(outer.iter().copied());
            let mut params: Vec<_> = locals
                .into_iter()
                .map(|local| {
                    function.locals[local].kind = i::LocalKind::Param;
                    i::Param {
                        local,
                        mode: i::ParamMode::Read,
                    }
                })
                .collect();
            params.extend(function.codec_params(&type_params));
            function.result = Some(result);
            let mut stmts = Vec::new();
            for (pat, local) in patterns {
                let mut value = function.read(local, origin);
                let mut origin = origin;
                if function.callback {
                    origin = i::Origin::Source(function.spans.pats[pat]);
                    let ty = function.ctx.type_ids[typed.pats[pat].index()];
                    value.origin = origin;
                    value = function.converted(value, ty, origin);
                }
                function.bind_pattern(pat, value, &mut stmts, origin);
            }
            if let h::Expr::Block(statements) = &function.body.exprs[body] {
                function.block(statements, &mut stmts);
            } else if function.ctx.out.types[result] == i::Type::Void {
                function.expression_statement(body, &mut stmts, origin);
            } else {
                let mut value = function.expr(body, &mut stmts, true);
                if function.callback {
                    value = function.given(value);
                }
                stmts.push(stmt(i::StmtKind::Return(Some(value)), origin));
            }
            let again = (function.snapshots.iter()).filter(|(source, _)| captured.contains(source));
            outer.extend(again.map(|(_, snapshot)| *snapshot));
            unprove(&mut stmts, &outer);
            let result = if function.callback {
                function.primitive(i::Type::Foreign)
            } else {
                result
            };
            let func = i::Func {
                type_params,
                name: i::Name::Made(i::MadeName::Lambda {
                    body: body_id.0,
                    expr: expr.0,
                }),
                vis: i::Vis::Private,
                params,
                result,
                is_async,
                isolation: if free {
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
                locals: function.locals,
                labels: function.labels,
                body: i::Block { stmts },
            };
            self.out.items.push(i::Item {
                attrs: Vec::new(),
                cfg: self.native_place(body_id, self.hir.index.bodies[body_id].exprs[expr]),
                kind: i::ItemKind::Fn(func),
                origin,
            });
        }
    }
}

impl Function<'_, '_> {
    fn captures(&self, lambda: h::ExprId) -> Vec<h::LocalId> {
        captures(&self.places, self.body, self.typed, self.spans, lambda)
    }

    /// The parameter that a pattern takes apart.
    fn pattern_parameter(&mut self, pat: h::PatId, origin: i::Origin) -> i::LocalId {
        self.temps += 1;
        self.locals.push(i::Local {
            name: i::Name::Temp {
                prefix: i::TempPrefix::T,
                n: self.temps,
            },
            ty: self.ctx.type_ids[self.typed.pats[pat].index()],
            kind: i::LocalKind::Param,
            repr: i::LocalRepr::Plain,
            changed: false,
            unused: false,
            counter: None,
            origin: i::Origin::Made(origin_span(origin)),
        })
    }

    /// Copies each captured `const` into a fresh temporary at the declaration, so a
    /// shadowing binding at a call site cannot change what the lambda reads.
    pub(super) fn snapshot_captures(
        &mut self,
        lambda: h::ExprId,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) {
        let mut values = Vec::new();
        for source in self.captures(lambda) {
            if self.places.bound.contains_key(&source) {
                continue;
            }
            let local = self.local(source);
            if self.names_variable(source) {
                self.unshadow(source);
                continue;
            }
            let value = self.read(local, origin);
            let snapshot = self.temp(value, out);
            self.snapshots.push((source, temp_local(&snapshot)));
            values.push(snapshot);
        }
        self.lambda_captures.insert(lambda, values);
    }

    /// A capture without a snapshot: a variable that can change, or a function value.
    pub(super) fn names_variable(&self, source: h::LocalId) -> bool {
        changes(self.body, source)
            || matches!(
                self.ctx.types.types[self.typed.locals[source]],
                h::TypeData::Fn { .. } | h::TypeData::Foreign
            )
    }

    /// An inlined body names the variable itself, also where another local has its name.
    fn unshadow(&mut self, source: h::LocalId) {
        let name = self.body.locals[source].name;
        let places = self.places.clone();
        let same = &places.names[&name];
        if same.len() > 1 {
            let local = self.local(source);
            if self.locals[local].kind == i::LocalKind::Param {
                // Native code can name a parameter, so the other locals change their names.
                self.taken_names.push(name);
                for id in same {
                    if let Some(other_id) = self.local_ids[id.index()]
                        && other_id != local
                    {
                        self.rename(other_id);
                    }
                }
            } else {
                self.rename(local);
            }
        }
    }

    /// The body of a loop names the local that the loop walks, also where it declares another local with that name.
    pub(super) fn unshadow_source(&mut self, source: &i::Expr) {
        if let i::ExprKind::Use { place, .. } = &source.kind
            && let i::Root::Local(local) = place.root
            && let Some(source) = (self.local_ids.iter()).position(|id| *id == Some(local))
        {
            self.unshadow(h::LocalId::new(source));
        }
    }

    pub(super) fn rename(&mut self, local: i::LocalId) {
        self.temps += 1;
        self.locals[local].name = i::Name::Temp {
            prefix: i::TempPrefix::T,
            n: self.temps,
        };
    }

    pub(super) fn lambda_callee(&self, callee: h::ExprId) -> Option<h::ExprId> {
        if matches!(self.body.exprs[callee], h::Expr::Lambda { .. }) {
            return Some(callee).filter(|lambda| !self.typed.lambda_values.contains(lambda));
        }
        let Some(h::Res::Local(local)) = self.typed.res[callee] else {
            return None;
        };
        self.places
            .bound
            .get(&local)
            .copied()
            .filter(|lambda| !self.typed.lambda_values.contains(lambda))
    }

    /// A lambda as a value: its function with the captures (VAL7). A shared variable gives its cell.
    pub(super) fn lambda_value(
        &mut self,
        lambda: h::ExprId,
        ty: i::TypeId,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) -> i::Expr {
        let mut ty = ty;
        let callback = self.is_foreign(lambda);
        if callback {
            let i::Type::Fn {
                params, is_async, ..
            } = &self.ctx.out.types[ty]
            else {
                unreachable!("the type of a lambda")
            };
            let (count, is_async) = (params.len(), *is_async);
            let foreign = self.primitive(i::Type::Foreign);
            ty = self.primitive(i::Type::Fn {
                params: vec![foreign; count],
                result: foreign,
                is_async,
            });
        }
        let mut values = Vec::new();
        for source in self.captures(lambda) {
            let value = self.read(self.local(source), origin);
            // The caller may change a parameter that the lambda outlives.
            let given = matches!(&value.kind,
                i::ExprKind::Use { place: i::Place { root: i::Root::Local(local), .. }, .. }
                    if self.locals[*local].kind == i::LocalKind::Param)
                && !matches!(
                    self.ctx.out.classes[value.ty],
                    i::TypeClass::Plain | i::TypeClass::Handle
                );
            let stays = !given
                && matches!(&value.kind,
                    i::ExprKind::Use { place, .. } if callback && self.constant(place));
            values.push(if stays || self.cells.contains(&source) {
                value
            } else {
                self.temp(value, out)
            });
        }
        values.extend(self.scope.codecs(origin));
        let item = self.ctx.lambda_items[&(self.body_id, lambda)];
        self.function_value(i::ItemRef::Own(item), values, ty, origin)
    }

    /// A function as a value of `ty`, a function type or an optional one.
    pub(super) fn function_value(
        &mut self,
        item: i::ItemRef,
        captures: Vec<i::Expr>,
        ty: i::TypeId,
        origin: i::Origin,
    ) -> i::Expr {
        let function = match self.ctx.out.types[ty] {
            i::Type::Optional(inner) => inner,
            _ => ty,
        };
        let value = equality::expr(i::ExprKind::FnRef(item, captures), function, origin);
        self.convert_and_store(value, ty, false)
    }

    /// The target of a `@called` argument (VAL7). Its value and the captures of a lambda
    /// written there are read once, before the operation calls it. The error is an argument that never
    /// completes: the operation does not start.
    pub(super) fn callback(
        &mut self,
        expr: h::ExprId,
        out: &mut Vec<i::Stmt>,
    ) -> Result<Callback, i::Expr> {
        let mut own = &self.ctx.types.types[self.typed.uncoerced[expr]];
        let foreign = *own == h::TypeData::Foreign;
        // The branches of a choice take the type of the place.
        if !matches!(own, h::TypeData::Fn { .. }) {
            own = &self.ctx.types.types[self.typed.exprs[expr]];
        }
        let params = match own {
            h::TypeData::Fn { params, .. } => params,
            h::TypeData::Never => return Err(self.expr(expr, out, false)),
            _ => unreachable!("checked callback"),
        };
        let arity = params.len();
        if foreign || self.typed.lambda_values.contains(&expr) {
            return Ok(self.callback_value(expr, arity, out));
        }
        if let Some(lambda) = self.lambda_callee(expr) {
            if lambda == expr {
                let origin = i::Origin::Source(self.spans.exprs[expr]);
                self.snapshot_captures(lambda, out, origin);
            }
            let h::Expr::Lambda { params, .. } = &self.body.exprs[lambda] else {
                unreachable!("lambda declaration")
            };
            return Ok(Callback {
                target: self.lambda_target(lambda),
                arity: params.len(),
                captured: self.lambda_captures[&lambda].clone(),
            });
        }
        let callee = match (&self.body.exprs[expr], self.typed.res[expr]) {
            (h::Expr::Name(_), Some(h::Res::Local(local))) => i::Callee::Local(self.local(local)),
            (_, Some(h::Res::Def(def)))
                if matches!(self.ctx.sigs.defs[&def].kind, h::DefKind::Fn { .. }) =>
            {
                i::Callee::Fn(self.ctx.item(def))
            }
            // A field, an element, a call or a choice gives the function.
            _ => return Ok(self.callback_value(expr, arity, out)),
        };
        Ok(Callback {
            target: Target::Call(callee),
            arity,
            captured: Vec::new(),
        })
    }

    /// The target of a `@called` argument that is computed: a name for its value.
    fn callback_value(
        &mut self,
        expr: h::ExprId,
        arity: usize,
        out: &mut Vec<i::Stmt>,
    ) -> Callback {
        let value = if self.wrapped(expr) {
            self.own_value(expr, out)
        } else {
            self.expr(expr, out, true)
        };
        let value = self.temp(value, out);
        Callback {
            target: Target::Call(i::Callee::Local(temp_local(&value))),
            arity,
            captured: Vec::new(),
        }
    }

    fn lambda_target(&self, lambda: h::ExprId) -> Target {
        match self.ctx.lambda_items.get(&(self.body_id, lambda)) {
            Some(item) => Target::Call(i::Callee::Fn(i::ItemRef::Own(*item))),
            None => Target::Inline(lambda),
        }
    }

    /// The collection that an operation walks. An inlined callback may change it, so the
    /// operation then walks its own value.
    pub(super) fn callback_receiver(
        &mut self,
        callback: &Callback,
        receiver: i::Expr,
        out: &mut Vec<i::Stmt>,
    ) -> i::Expr {
        if callback.inlined() && matches!(receiver.kind, i::ExprKind::Use { .. }) {
            self.temp(receiver, out)
        } else {
            receiver
        }
    }

    /// Calls a callback, or writes its body to `out`. The result is absent when the body was
    /// written and gives no value.
    pub(super) fn invoke(
        &mut self,
        callback: &Callback,
        values: Vec<i::Expr>,
        ty: i::TypeId,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) -> Option<i::Expr> {
        match callback.target {
            Target::Call(_) => Some(callback.call(values, ty, origin)),
            Target::Inline(lambda) => self.inline_lambda(lambda, values, ty, out, origin),
        }
    }

    fn inline_lambda(
        &mut self,
        lambda: h::ExprId,
        values: Vec<i::Expr>,
        ty: i::TypeId,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) -> Option<i::Expr> {
        let h::Expr::Lambda { params, body, .. } = self.body.exprs[lambda].clone() else {
            unreachable!("lambda declaration")
        };
        let captured = self.captures(lambda);
        let places = self.places.clone();
        let own = places.owned(Some(lambda));
        // Each expansion has its own locals; a `const` capture is the value at the lambda.
        let outer_ids: Vec<_> = (own.iter().chain(&captured))
            .map(|local| (*local, self.local_ids[local.index()]))
            .collect();
        self.declare_locals(own);
        let snapshots = self
            .lambda_captures
            .get(&lambda)
            .cloned()
            .unwrap_or_default();
        let constants: Vec<_> = captured
            .into_iter()
            .filter(|local| !self.names_variable(*local) && !self.places.bound.contains_key(local))
            .collect();
        for (source, value) in constants.into_iter().zip(snapshots) {
            let i::ExprKind::Use { place, .. } = value.kind else {
                unreachable!("a captured value is a temporary")
            };
            let i::Root::Local(local) = place.root else {
                unreachable!("a captured value is a local")
            };
            self.local_ids[source.index()] = Some(local);
        }
        let void = matches!(self.ctx.out.types[ty], i::Type::Void | i::Type::Never);
        let result = (!void).then(|| {
            self.temps += 1;
            self.locals.push(i::Local {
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
            })
        });
        let label = self.condition_label();
        let outer_exit = self.inline.replace(InlineExit {
            label,
            result,
            used: false,
        });
        let outer_result = self.result.replace(ty);
        let outer_loops = std::mem::take(&mut self.loop_labels);
        let outer_copies = std::mem::take(&mut self.copied_loops);
        let mut stmts = Vec::new();
        for (&param, value) in params.iter().zip(values) {
            // A value that nothing changes needs no second name.
            if let (h::Pat::Bind(name), i::ExprKind::Use { place, .. }) =
                (&self.body.pats[param], &value.kind)
                && let i::Root::Local(local) = place.root
                && place.steps.is_empty()
                && !self.locals[local].changed
                && self.locals[local].ty == self.ctx.type_ids[self.typed.locals[*name].index()]
            {
                // The local declared for the parameter stays in the table with no declaration.
                if let Some(declared) = self.local_ids[name.index()].replace(local) {
                    self.locals[declared].unused = true;
                }
                continue;
            }
            self.bind_pattern(param, value, &mut stmts, origin);
        }
        // The value of a block comes from its `return`.
        let mut completes = !matches!(self.body.exprs[body], h::Expr::Block(_));
        let mut direct = None;
        if let h::Expr::Block(statements) = &self.body.exprs[body] {
            self.block(statements, &mut stmts);
        } else if void {
            self.expression_statement(body, &mut stmts, origin);
        } else {
            let value = self.expr(body, &mut stmts, true);
            if self.ctx.out.types[value.ty] == i::Type::Never {
                stmts.push(stmt(i::StmtKind::Expr(value), origin));
                completes = false;
            } else if stmts.is_empty() {
                direct = Some(value);
            } else {
                stmts.push(self.assign_result(result.expect("a value result"), value, origin));
            }
        }
        self.result = outer_result;
        self.loop_labels = outer_loops;
        self.copied_loops = outer_copies;
        for (local, id) in outer_ids {
            self.local_ids[local.index()] = id;
        }
        let exit = std::mem::replace(&mut self.inline, outer_exit).expect("the inline exit");
        if direct.is_some() {
            // The value needs no local of its own.
            if let Some(local) = result {
                self.locals[local].unused = true;
            }
            return direct;
        }
        if let Some(local) = result {
            out.push(stmt(i::StmtKind::Let { local, init: None }, origin));
        }
        let block = i::Block { stmts };
        out.push(if exit.used {
            let made = i::Origin::Made(origin_span(origin));
            stmt(i::StmtKind::Labeled { label, body: block }, made)
        } else {
            stmt(i::StmtKind::Scope(block), origin)
        });
        result
            .filter(|_| completes || exit.used)
            .map(|local| self.read(local, origin))
    }

    /// The value of an operation that its statements did already; nothing is printed for it.
    pub(super) fn void_marker(&mut self, ty: i::TypeId, origin: i::Origin) -> i::Expr {
        let boolean = self.primitive(i::Type::Bool);
        let done = equality::expr(i::ExprKind::Lit(i::Lit::Bool(true)), boolean, origin);
        equality::expr(
            i::ExprKind::call(call(
                i::Callee::Intrinsic(i::Intrinsic::CoreTestCheck),
                vec![i::Arg::Value(done)],
                false,
                false,
            )),
            ty,
            origin,
        )
    }

    pub(super) fn assign_result(
        &self,
        local: i::LocalId,
        value: i::Expr,
        origin: i::Origin,
    ) -> i::Stmt {
        stmt(
            i::StmtKind::Assign {
                place: i::Place {
                    root: i::Root::Local(local),
                    steps: Vec::new(),
                },
                op: None,
                value,
                mark: mark(false, false),
                scratch: i::Scratch::default(),
            },
            origin,
        )
    }

    /// Stores the value of a `return` in an inlined body, and gives the label to leave.
    pub(super) fn inline_return(
        &mut self,
        value: Option<i::Expr>,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) -> i::LabelId {
        let exit = self.inline.as_mut().expect("an inlined lambda body");
        exit.used = true;
        let InlineExit { label, result, .. } = *exit;
        match (value, result) {
            (Some(value), Some(local)) => out.push(self.assign_result(local, value, origin)),
            (Some(value), None) => out.push(stmt(i::StmtKind::Expr(value), origin)),
            (None, _) => {}
        }
        label
    }

    /// A call of a local or parameter that holds a function value.
    pub(super) fn function_value_call(
        &mut self,
        id: h::ExprId,
        callee: h::ExprId,
        args: Vec<h::Arg>,
        target: ExprTarget,
        out: &mut Vec<i::Stmt>,
    ) -> i::Expr {
        let ExprTarget {
            ty, origin, store, ..
        } = target;
        let function = self.expr(callee, out, false);
        if self.ctx.out.types[function.ty] == i::Type::Never {
            return function;
        }
        let function = match &function.kind {
            i::ExprKind::Use { place, .. }
                if place.steps.is_empty()
                    && matches!(place.root, i::Root::Local(local) if self.locals[local].kind != i::LocalKind::Let) =>
            {
                function
            }
            _ => self.temp(function, out),
        };
        let mut values = Vec::new();
        for argument in args {
            let h::Arg::Value(id) = argument else {
                unreachable!("function value argument")
            };
            let value = self.expr(id, out, false);
            if self.ctx.out.types[value.ty] == i::Type::Never {
                return value;
            }
            let value = if simple(&value) {
                value
            } else {
                self.temp(value, out)
            };
            values.push(i::Arg::Value(value));
        }
        let i::Type::Fn {
            result, is_async, ..
        } = self.ctx.out.types[function.ty]
        else {
            unreachable!("a function value")
        };
        let mut value = i::Expr {
            kind: i::ExprKind::call(call(
                i::Callee::Local(temp_local(&function)),
                values,
                false,
                false,
            )),
            ty: result,
            origin,
        };
        if self.spawned.remove(&id) {
            self.spawned_call(&mut value, out);
            return value;
        }
        if is_async {
            return self.waited_value(value, ty, store, out);
        }
        self.convert_and_store(value, ty, store)
    }

    pub(super) fn lambda_call(
        &mut self,
        lambda: h::ExprId,
        args: Vec<h::Arg>,
        target: ExprTarget,
        out: &mut Vec<i::Stmt>,
    ) -> i::Expr {
        // The body gives its own type; the place of the call converts it.
        let ExprTarget {
            original,
            ty,
            origin,
            store,
        } = target;
        let mut values = Vec::new();
        for argument in args {
            let h::Arg::Value(id) = argument else {
                unreachable!("scalar lambda argument")
            };
            let value = self.expr(id, out, false);
            if self.ctx.out.types[value.ty] == i::Type::Never {
                return value;
            }
            let value = if simple(&value) {
                value
            } else {
                self.temp(value, out)
            };
            values.push(value);
        }
        let callback = Callback {
            target: self.lambda_target(lambda),
            arity: values.len(),
            captured: self
                .lambda_captures
                .get(&lambda)
                .cloned()
                .unwrap_or_default(),
        };
        let Some(value) = self.invoke(&callback, values, original, out, origin) else {
            return if self.ctx.out.types[original] == i::Type::Never {
                self.left(original, out, origin)
            } else {
                self.void_marker(original, origin)
            };
        };
        self.convert_and_store(value, ty, store)
    }

    /// The value of a lambda whose body stands at the call and never returns: the call that leaves. After a longer
    /// body it is a trap that never runs, because the targets do not see that the body leaves.
    fn left(&mut self, ty: i::TypeId, out: &mut Vec<i::Stmt>, origin: i::Origin) -> i::Expr {
        if let Some(i::StmtKind::Scope(body)) = out.last().map(|last| &last.kind)
            && let [
                i::Stmt {
                    kind: i::StmtKind::Expr(value),
                    ..
                },
            ] = &body.stmts[..]
            && value.ty == ty
        {
            let value = value.clone();
            out.pop();
            return value;
        }
        let string = self.primitive(i::Type::String);
        let text = i::ExprKind::Lit(i::Lit::Str("unreachable".into()));
        let text = i::Arg::Value(equality::expr(text, string, origin));
        let trap = i::Callee::Intrinsic(i::Intrinsic::CoreTrap);
        let trap = i::ExprKind::call(call(trap, vec![text], false, false));
        equality::expr(trap, ty, origin)
    }
}

/// A test outside a lambda proves no place of its body (V5): there a captured value is a parameter, so its
/// unwraps are checked, and so are those of a snapshot of it.
fn unprove(stmts: &mut Vec<i::Stmt>, captured: &[i::LocalId]) {
    let place = |place: &mut i::Place| {
        if matches!(place.root, i::Root::Local(local) if captured.contains(&local)) {
            for step in &mut place.steps {
                if let i::Step::Unwrap { proved } = step {
                    *proved = false;
                }
            }
        }
    };
    let mut block = i::Block {
        stmts: std::mem::take(stmts),
    };
    super::generics::walk_block(&mut block, &mut |value| match &mut value.kind {
        i::ExprKind::Use { place: at, .. } => place(at),
        i::ExprKind::Call(call) => {
            for argument in &mut call.args {
                if let i::Arg::Mut(at, _) = argument {
                    place(at);
                }
            }
        }
        _ => {}
    });
    fn assigned(stmts: &mut [i::Stmt], place: &impl Fn(&mut i::Place)) {
        for statement in stmts {
            match &mut statement.kind {
                i::StmtKind::Assign { place: at, .. } => place(at),
                i::StmtKind::Scope(body)
                | i::StmtKind::Labeled { body, .. }
                | i::StmtKind::While { body, .. }
                | i::StmtKind::ForRange { body, .. }
                | i::StmtKind::ForEach { body, .. } => assigned(&mut body.stmts, place),
                i::StmtKind::If { then, els, .. } | i::StmtKind::NativeIf { then, els, .. } => {
                    assigned(&mut then.stmts, place);
                    assigned(&mut els.stmts, place);
                }
                i::StmtKind::Match { arms, .. } => {
                    for arm in arms {
                        assigned(&mut arm.body.stmts, place);
                    }
                }
                _ => {}
            }
        }
    }
    assigned(&mut block.stmts, &place);
    *stmts = block.stmts;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifted_item_slots_coexist_with_records_generics_and_raw_enum_helpers() {
        let ir = crate::source_tests::from_source(
            r#"enum Phase: string { Start = "start", Stop = "stop" }
            type User = { value: int }
            fn identity<T>(value: T): T { return value }
            export fn main() {
                const next = (value: int) => value + 1
                const user: User = { value: identity(next(1)) }
                assert(user == user)
                const phase = Phase.from("start")!
                print(phase.raw)
            }"#,
        );
        i::validate(&ir);
        for target in canoa_base::Target::ALL {
            i::validate(&crate::legalize(&ir, crate::caps(target)));
        }
    }

    #[test]
    fn operands_that_never_complete_validate_on_four_targets() {
        for statement in [
            "_ = -trap(\"\")",
            "_ = trap(\"\")[0]",
            "_ = [0.5].map((x) => Math.max(trap(\"\"), x))",
            "_ = xs.filter(same(trap(\"\")))",
            "_ = number(trap(\"\")) ?? xs.at(number(trap(\"\")))",
            "const { n } = record(trap(\"\"))",
            "_ = match (record(trap(\"\"))) { { n } => n }",
            "for (const _ of xs.concat(trap(\"\"))) {}",
            "if (on) { _ = spawn later(trap(\"\")) }; const t = spawn later(2); print(await t)",
            "let o: int[]? = xs; const f = () => print(`${o}`); if (on) { o?.sort(trap(\"\")) }; o?.push(1); f()",
        ] {
            let ir = crate::source_tests::from_source(&format!(
                "export type R = {{ n: int }}; export fn same<T>(f: T): T {{ return f }}; \
                 export fn number(x: int): int {{ return x }}; export fn record(n: int): R {{ return {{ n }} }}; \
                 export async fn later(x: int): int {{ return x }}; export async fn work(xs: int[], on: bool) {{ {statement} }}; \
                 export async fn main() {{ await work([1], true) }}"
            ));
            i::validate(&ir);
            for target in canoa_base::Target::ALL {
                i::validate(&crate::legalize(&ir, crate::caps(target)));
            }
        }
    }

    #[test]
    fn inlined_lambdas_validate_on_four_targets() {
        for source in [
            include_str!("../../../../tests/conformance/run/functions/lambda-shared/main.cn"),
            include_str!("../../../../tests/conformance/run/functions/lambda-state/main.cn"),
        ] {
            let ir = crate::source_tests::from_source(source);
            i::validate(&ir);
            for target in canoa_base::Target::ALL {
                i::validate(&crate::legalize(&ir, crate::caps(target)));
            }
        }
    }

    #[test]
    fn scalar_local_lambdas_lift_to_independent_typed_functions_on_four_targets() {
        let ir = crate::source_tests::from_source(include_str!(
            "../../../../tests/conformance/run/functions/local-lambdas/main.cn"
        ));
        let helpers: Vec<_> = ir
            .items
            .iter()
            .filter_map(|item| match &item.kind {
                i::ItemKind::Fn(func)
                    if matches!(func.name, i::Name::Made(i::MadeName::Lambda { .. })) =>
                {
                    Some(func)
                }
                _ => None,
            })
            .collect();
        assert_eq!(helpers.len(), 6);
        for func in helpers {
            assert_eq!(func.vis, i::Vis::Private);
            assert_eq!(func.isolation, i::Isolation::Nonisolated);
            assert!(func.type_params.is_empty());
            assert!(func.params.iter().all(|param| matches!(
                ir.types[func.locals[param.local].ty],
                i::Type::Int | i::Type::Float | i::Type::String | i::Type::Bool
            )));
        }
        let main = ir
            .items
            .iter()
            .find_map(|item| match &item.kind {
                i::ItemKind::Fn(func) if func.name == i::Name::User("main".into()) => Some(func),
                _ => None,
            })
            .unwrap();
        assert!(
            main.locals
                .iter()
                .all(|(_, local)| ir.types[local.ty] != i::Type::Void)
        );
        i::validate(&ir);
        for target in canoa_base::Target::ALL {
            i::validate(&crate::legalize(&ir, crate::caps(target)));
        }
    }
}
