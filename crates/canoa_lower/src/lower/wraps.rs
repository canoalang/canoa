//! The wrap of a function value that stands where a function type with more parameters is expected (TYP6;
//! `toolchain/ir.md`, section 10.2.8): a made function that takes the parameters of the value, then the value. The
//! `FnRef` of it holds the value, and its own type drops the other arguments.
use super::*;

/// The items of the wraps have these ids until `finish_wraps`.
const FIRST: u32 = u32::MAX - (2 << 24);

pub(super) struct Wrap {
    /// The function type of the value.
    of: i::TypeId,
    /// The type parameters of the function around it, when `of` names one.
    type_params: Vec<i::TypeParam>,
    cfg: Option<i::NativeCond>,
    origin: i::Origin,
}

impl Function<'_, '_> {
    /// Whether the value of an expression gets the wrap: a lambda and a named function take the longer type as it is.
    pub(super) fn wrapped(&self, id: h::ExprId) -> bool {
        let named = match self.typed.res[id] {
            Some(h::Res::Def(def)) => {
                matches!(self.ctx.sigs.defs[&def].kind, h::DefKind::Fn { .. })
                    && !matches!(self.body.exprs[id], h::Expr::Call { .. })
            }
            _ => false,
        };
        let types = &self.ctx.types.types;
        let own = &types[self.typed.uncoerced[id]];
        let want = match &types[self.typed.exprs[id]] {
            h::TypeData::Optional(inner) => &types[*inner],
            want => want,
        };
        !named
            && !matches!(self.body.exprs[id], h::Expr::Lambda { .. })
            && matches!((own, want),
                (h::TypeData::Fn { params: own, .. }, h::TypeData::Fn { params: want, .. }) if own.len() < want.len())
    }

    /// The value with its own type, before the place converts it.
    pub(super) fn own_value(&mut self, id: h::ExprId, out: &mut Vec<i::Stmt>) -> i::Expr {
        if self.typed.chains[id].is_some() {
            return self.chain_expr(id, out).expect("a value chain");
        }
        let ty = self.ctx.type_ids[self.typed.uncoerced[id].index()];
        let target = ExprTarget {
            original: ty,
            ty,
            origin: i::Origin::Source(self.spans.exprs[id]),
            store: true,
        };
        self.target_expr(id, target, out)
    }

    /// The wrap of the value of `id`, which is evaluated one time, where it stands (VAL12).
    pub(super) fn wrap(
        &mut self,
        value: i::Expr,
        id: h::ExprId,
        out: &mut Vec<i::Stmt>,
    ) -> i::Expr {
        if self.ctx.out.types[value.ty] == i::Type::Never {
            return value;
        }
        let want = self.ctx.type_ids[self.typed.exprs[id].index()];
        let (of, origin) = (value.ty, value.origin);
        let value = self.temp(value, out);
        let mut params = Vec::new();
        generics::collect_parameters(&self.ctx.out.types, of, &mut params);
        let type_params = match params.is_empty() {
            true => Vec::new(),
            false => self.scope.type_params.clone(),
        };
        let cfg = self.ctx.native_place(self.body_id, origin_span(origin));
        let wraps = &mut self.ctx.wraps;
        let found = (wraps.iter())
            .position(|wrap| wrap.of == of && wrap.type_params == type_params && wrap.cfg == cfg);
        let index = found.unwrap_or_else(|| {
            wraps.push(Wrap {
                of,
                type_params,
                cfg,
                origin,
            });
            wraps.len() - 1
        });
        let item = i::ItemRef::Own(i::ItemId(FIRST + index as u32));
        self.function_value(item, vec![value], want, origin)
    }
}

impl Module<'_> {
    pub(super) fn finish_wraps(&mut self) {
        let first = self.out.items.len() as u32;
        let wraps = std::mem::take(&mut self.wraps);
        for wrap in &wraps {
            let item = self.wrap_function(wrap);
            self.out.items.push(item);
        }
        if wraps.is_empty() {
            return;
        }
        crate::cleanup::remap_references(&mut self.out, &mut |reference| {
            if let i::ItemRef::Own(id) = reference
                && (FIRST..FIRST + wraps.len() as u32).contains(&id.0)
            {
                id.0 = id.0 - FIRST + first;
            }
        });
    }

    /// `fn wrap(a: A, f: (a: A) => R): R { return f(a) }`.
    fn wrap_function(&self, wrap: &Wrap) -> i::Item {
        let i::Type::Fn {
            params,
            result,
            is_async,
        } = self.out.types[wrap.of].clone()
        else {
            unreachable!("the wrap of a function value")
        };
        let origin = i::Origin::Made(origin_span(wrap.origin));
        let mut locals = IdVec::new();
        let mut args = Vec::new();
        for (index, &ty) in params.iter().chain([&wrap.of]).enumerate() {
            let local = locals.push(i::Local {
                name: i::Name::Made(i::MadeName::DerivedArg(index as u8)),
                ty,
                kind: i::LocalKind::Param,
                repr: i::LocalRepr::Plain,
                changed: false,
                unused: false,
                counter: None,
                origin,
            });
            let place = i::Place {
                root: i::Root::Local(local),
                steps: Vec::new(),
            };
            let how = i::Use::Read;
            args.push(i::Arg::Value(equality::expr(
                i::ExprKind::Use { place, how },
                ty,
                origin,
            )));
        }
        args.pop();
        let function = i::LocalId::new(params.len());
        let invocation = call(i::Callee::Local(function), args, false, false);
        let mut value = equality::expr(i::ExprKind::call(invocation), result, origin);
        if is_async {
            value.kind = i::ExprKind::Await(Box::new(value.clone()));
        }
        let kind = match self.out.types[result] {
            i::Type::Void | i::Type::Never => i::StmtKind::Expr(value),
            _ => i::StmtKind::Return(Some(value)),
        };
        let func = i::Func {
            name: i::Name::Made(i::MadeName::Adapter(self.out.items.len() as u32)),
            vis: i::Vis::Private,
            params: (locals.iter())
                .map(|(local, _)| i::Param {
                    local,
                    mode: i::ParamMode::Read,
                })
                .collect(),
            result,
            is_async,
            isolation: i::Isolation::MainActor,
            kotlin_inline: false,
            recursive: false,
            entry: Default::default(),
            native: None,
            owner: None,
            method: false,
            type_params: wrap.type_params.clone(),
            locals,
            labels: IdVec::new(),
            body: i::Block {
                stmts: vec![stmt(kind, origin)],
            },
        };
        i::Item {
            attrs: Vec::new(),
            cfg: wrap.cfg.clone(),
            kind: i::ItemKind::Fn(func),
            origin,
        }
    }
}
