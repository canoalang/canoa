//! Owned parameters (VAL5): a function that stores a parameter on every path takes the value, and each call
//! gives it a store. A function value keeps its read-only signature: its adapter copies the owned arguments
//! (`language/values-and-ownership.md`, sections 7.3 and 9.11, point 5).
use super::*;

impl Module<'_> {
    /// Returns the take-over fix of each parameter of a function of the file that is not `public` and stores the
    /// parameter on some paths (section 11.3).
    pub(super) fn own_parameters(&mut self) -> FxHashMap<(i::ItemId, i::LocalId), i::TakeOver> {
        let mut take_overs = FxHashMap::default();
        let mut owned: FxHashMap<i::ItemRef, Vec<bool>> = FxHashMap::default();
        for (key, facts) in &self.facts.fns {
            let h::FnKey::Def(def) = key else { continue };
            let item = match (self.own.get(def), self.other.get(def)) {
                (Some(id), _) => i::ItemRef::Own(*id),
                (None, Some(id)) => i::ItemRef::Other(*id),
                (None, None) => continue,
            };
            let func = match item {
                i::ItemRef::Own(id) => match &mut self.out.items[id.index()].kind {
                    i::ItemKind::Fn(func) => func,
                    _ => continue,
                },
                i::ItemRef::Other(id) => match &mut self.out.others[id].kind {
                    i::OtherKind::Fn(func) => func,
                    _ => continue,
                },
            };
            let public = func.vis == i::Vis::Public
                || func
                    .owner
                    .is_some_and(|owner| self.out.decls[owner].vis == i::Vis::Public);
            let named = self
                .fn_bodies
                .get(def)
                .map(|body| param_locals(&self.hir.bodies[*body]));
            for (index, (param, fact)) in func.params.iter_mut().zip(&facts.params).enumerate() {
                let ty = func.locals[param.local].ty;
                if fact.stored == h::Stored::SomePaths
                    && !public
                    && param.mode == i::ParamMode::Read
                    && let i::ItemRef::Own(id) = item
                    && let Some(Some(local)) = named
                        .as_ref()
                        .map(|named| named.get(index).copied().flatten())
                    && let i::Name::User(function) = &func.name
                {
                    let body = self.fn_bodies[def];
                    take_overs.insert(
                        (id, param.local),
                        take_over(self.hir, self.types, body, local, function),
                    );
                }
                // A value of a type parameter is copied by the function of its caller (TYP13).
                if fact.stored == h::Stored::EveryPath
                    && param.mode == i::ParamMode::Read
                    && !matches!(self.out.types[ty], i::Type::Param(_))
                    && matches!(
                        self.out.classes[ty],
                        i::TypeClass::SharedHeap | i::TypeClass::Owned
                    )
                {
                    param.mode = i::ParamMode::Owned;
                }
            }
            let modes: Vec<_> = (func.params.iter())
                .map(|param| param.mode == i::ParamMode::Owned)
                .collect();
            if modes.contains(&true) {
                owned.insert(item, modes);
            }
        }
        if owned.is_empty() {
            return take_overs;
        }
        let mut adapters = Adapters {
            next: self.out.items.len() as u32,
            made: Vec::new(),
        };
        let classes = &self.out.classes;
        for item in &mut self.out.items {
            let body = match &mut item.kind {
                i::ItemKind::Fn(func) | i::ItemKind::Derived(i::Derived { func, .. }) => {
                    &mut func.body
                }
                i::ItemKind::State(i::StateCell {
                    init: i::StateInit::Lazy(body),
                    ..
                }) => body,
                _ => continue,
            };
            generics::walk_block(body, &mut |value| match &mut value.kind {
                i::ExprKind::Call(invocation) => {
                    if let i::Callee::Fn(callee) = invocation.callee
                        && let Some(modes) = owned.get(&callee)
                    {
                        give(&mut invocation.args, modes, classes);
                    }
                }
                i::ExprKind::FnRef(callee, _) if owned.contains_key(callee) => {
                    *callee = adapters.of(*callee, value.origin);
                }
                _ => {}
            });
        }
        for (of, origin) in adapters.made {
            let item = self.adapter(of, &owned[&of], origin);
            self.out.items.push(item);
        }
        take_overs
    }

    /// `fn adapter(a: A): R { return f(copy a) }`.
    fn adapter(&mut self, of: i::ItemRef, modes: &[bool], origin: i::Origin) -> i::Item {
        let mut cfg = None;
        let head = match of {
            i::ItemRef::Own(id) => {
                let item = &self.out.items[id.index()];
                cfg.clone_from(&item.cfg);
                match &item.kind {
                    i::ItemKind::Fn(func) => func,
                    _ => unreachable!("a function value names a function"),
                }
            }
            i::ItemRef::Other(id) => match &self.out.others[id].kind {
                i::OtherKind::Fn(func) => func,
                _ => unreachable!("a function value names a function"),
            },
        };
        let origin = i::Origin::Made(origin_span(origin));
        let mut func = i::Func {
            name: i::Name::Made(i::MadeName::Adapter(self.out.items.len() as u32)),
            vis: i::Vis::Private,
            params: Vec::new(),
            entry: Default::default(),
            owner: None,
            method: false,
            recursive: false,
            kotlin_inline: false,
            locals: IdVec::new(),
            labels: IdVec::new(),
            body: i::Block { stmts: Vec::new() },
            native: None,
            type_params: head.type_params.clone(),
            ..*head
        };
        let mut args = Vec::new();
        for (index, param) in head.params.iter().enumerate() {
            let ty = head.locals[param.local].ty;
            let local = func.locals.push(i::Local {
                name: i::Name::Made(i::MadeName::DerivedArg(index as u8)),
                ty,
                kind: i::LocalKind::Param,
                repr: i::LocalRepr::Plain,
                changed: false,
                unused: false,
                counter: None,
                origin,
            });
            func.params.push(i::Param {
                local,
                mode: i::ParamMode::Read,
            });
            args.push(i::Arg::Value(equality::expr(
                i::ExprKind::Use {
                    place: i::Place {
                        root: i::Root::Local(local),
                        steps: Vec::new(),
                    },
                    how: i::Use::Read,
                },
                ty,
                origin,
            )));
        }
        give(&mut args, modes, &self.out.classes);
        let invocation = call(i::Callee::Fn(of), args, false, false);
        let mut value = equality::expr(i::ExprKind::Call(invocation), func.result, origin);
        if func.is_async {
            value.kind = i::ExprKind::Await(Box::new(value.clone()));
        }
        let kind = match self.out.types[func.result] {
            i::Type::Void | i::Type::Never => i::StmtKind::Expr(value),
            _ => i::StmtKind::Return(Some(value)),
        };
        func.body.stmts.push(stmt(kind, origin));
        i::Item {
            attrs: Vec::new(),
            cfg,
            kind: i::ItemKind::Fn(func),
            origin,
        }
    }
}

/// Each owned argument is a store.
fn give(args: &mut [i::Arg], modes: &[bool], classes: &IdVec<i::TypeId, i::TypeClass>) {
    for (arg, _) in args.iter_mut().zip(modes).filter(|(_, owned)| **owned) {
        let i::Arg::Value(value) = arg else {
            unreachable!("an owned parameter takes no `&`")
        };
        if let i::ExprKind::Use { how, .. } = &mut value.kind
            && *how == i::Use::Read
        {
            *how = i::Use::Store(i::StoreMark::copy(classes[value.ty]));
        }
    }
}

/// The adapters of a file: one for each function, at its first use as a value.
struct Adapters {
    next: u32,
    made: Vec<(i::ItemRef, i::Origin)>,
}

impl Adapters {
    fn of(&mut self, item: i::ItemRef, origin: i::Origin) -> i::ItemRef {
        let at = (self.made.iter().position(|(of, _)| *of == item)).unwrap_or_else(|| {
            self.made.push((item, origin));
            self.made.len() - 1
        });
        i::ItemRef::Own(i::ItemId(self.next + at as u32))
    }
}

/// The local of each parameter that a name binds, `self` first: `None` for a parameter with a pattern.
fn param_locals(body: &h::Body) -> Vec<Option<h::LocalId>> {
    body.self_local
        .map(Some)
        .into_iter()
        .chain(body.params.iter().map(|&pat| match body.pats[pat] {
            h::Pat::Bind(local) => Some(local),
            _ => None,
        }))
        .collect()
}

/// The take-over fix of the parameter `local` (section 11.3): `const d = p` as the first statement of the body,
/// and `d` for each use of `p` in the body and its lambdas.
fn take_over(
    hir: &h::FileHir,
    types: &h::FileTypes,
    body_id: h::BodyId,
    local: h::LocalId,
    function: &str,
) -> i::TakeOver {
    let body = &hir.bodies[body_id];
    let spans = &hir.index.bodies[body_id];
    let typed = &types.bodies[body_id];
    let param = hir.names.name(body.locals[local].name).to_string();
    let first = if Some(local) == body.self_local {
        "s".to_string()
    } else {
        param.chars().next().map(String::from).unwrap_or_default()
    };
    let taken = |name: &str| {
        body.locals
            .iter()
            .any(|(_, other)| hir.names.name(other.name) == name)
    };
    let name = if taken(&first) {
        (2..)
            .map(|n| format!("{first}{n}"))
            .find(|name| !taken(name))
            .expect("a free name")
    } else {
        first
    };
    let mut edits = Vec::new();
    // The first statement of the body block.
    if let h::Expr::Block(stmts) = &body.exprs[body.root]
        && let Some(&first) = stmts.first()
    {
        let at = spans.stmts[first].start;
        let text = &hir.text;
        let line = text[..at as usize].rfind('\n').map_or(0, |n| n + 1);
        let indent = &text[line..at as usize];
        edits.push((
            canoa_base::Span { start: at, end: at },
            format!("const {name} = {param}\n{indent}").into(),
        ));
    }
    for (id, expr) in body.exprs.iter() {
        if matches!(expr, h::Expr::Name(_)) && typed.res[id] == Some(h::Res::Local(local)) {
            edits.push((spans.exprs[id], name.as_str().into()));
        }
    }
    i::TakeOver {
        title: format!(
            "add `const {name} = {param}` as the first line of `{function}`, and write `{name}` for `{param}` in the body"
        )
        .into(),
        function: function.into(),
        edits,
    }
}
