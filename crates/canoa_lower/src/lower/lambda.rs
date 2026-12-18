//! Noncapturing scalar lambdas become private functions, without a runtime closure value.
use super::*;
use canoa_base::FxHashSet;

type Slots = FxHashMap<(h::BodyId, h::ExprId), i::ItemId>;

pub(super) fn slots(
    hir: &h::FileHir,
    tests: bool,
    next: &mut u32,
) -> (Slots, Vec<(h::BodyId, h::ExprId)>) {
    let mut slots = Slots::default();
    let mut order = Vec::new();
    for (body_id, body) in hir.bodies.iter() {
        if !tests
            && hir.items.iter().any(
                |(_, item)| matches!(item.kind, h::ItemKind::Test { body, .. } if body == body_id),
            )
        {
            continue;
        }
        for (expr, value) in body.exprs.iter() {
            if matches!(value, h::Expr::Lambda { .. }) {
                slots.insert((body_id, expr), i::ItemId(*next));
                order.push((body_id, expr));
                *next += 1;
            }
        }
    }
    (slots, order)
}

pub(super) fn local_scope(body: &h::Body, lifted: Option<h::ExprId>) -> FxHashSet<h::LocalId> {
    let parameters = |expr| {
        let h::Expr::Lambda { params, .. } = &body.exprs[expr] else {
            unreachable!()
        };
        params
            .iter()
            .map(|pat| {
                let h::Pat::Bind(local) = body.pats[*pat] else {
                    unreachable!("scalar lambda parameter")
                };
                local
            })
            .collect::<FxHashSet<_>>()
    };
    if let Some(expr) = lifted {
        return parameters(expr);
    }
    let mut included: FxHashSet<_> = body.locals.iter().map(|(id, _)| id).collect();
    for (expr, value) in body.exprs.iter() {
        if matches!(value, h::Expr::Lambda { .. }) {
            for local in parameters(expr) {
                included.remove(&local);
            }
        }
    }
    for (_, statement) in body.stmts.iter() {
        if let h::Stmt::Bind { pat, init, .. } = statement
            && matches!(body.exprs[*init], h::Expr::Lambda { .. })
            && let h::Pat::Bind(local) = body.pats[*pat]
        {
            included.remove(&local);
        }
    }
    included
}

impl Module<'_> {
    pub(super) fn finish_lambdas(&mut self) {
        for (body_id, expr) in self.lambda_order.clone() {
            assert_eq!(
                self.out.items.len(),
                self.lambda_items[&(body_id, expr)].index()
            );
            let h::Expr::Lambda { params, body, .. } = self.hir.bodies[body_id].exprs[expr].clone()
            else {
                unreachable!()
            };
            let typed = &self.types.bodies[body_id];
            let h::TypeData::Fn { result, .. } = self.types.types[typed.exprs[expr]] else {
                unreachable!("typed scalar lambda")
            };
            let result = self.type_ids[result.index()];
            let origin = i::Origin::Source(self.hir.index.bodies[body_id].exprs[expr]);
            let mut function = Function::new_scoped(self, body_id, Some(expr));
            let params = params
                .iter()
                .map(|pat| {
                    let h::Pat::Bind(local) = function.body.pats[*pat] else {
                        unreachable!()
                    };
                    let local = function.local(local);
                    function.locals[local].kind = i::LocalKind::Param;
                    i::Param {
                        local,
                        mode: i::ParamMode::Read,
                    }
                })
                .collect();
            let mut stmts = Vec::new();
            let value = function.expr(body, &mut stmts, true);
            stmts.push(stmt(i::StmtKind::Return(Some(value)), origin));
            let func = i::Func {
                type_params: Vec::new(),
                name: i::Name::Made(i::MadeName::Lambda {
                    body: body_id.0,
                    expr: expr.0,
                }),
                vis: i::Vis::Private,
                params,
                result,
                is_async: false,
                isolation: i::Isolation::Nonisolated,
                kotlin_inline: false,
                owner: None,
                method: false,
                locals: function.locals,
                labels: function.labels,
                body: i::Block { stmts },
            };
            self.out.items.push(i::Item {
                kind: i::ItemKind::Fn(func),
                origin,
            });
        }
    }
}

impl Function<'_, '_> {
    pub(super) fn lambda_callee(&self, callee: h::ExprId) -> Option<i::ItemId> {
        let Some(h::Res::Local(local)) = self.typed.res[callee] else {
            return None;
        };
        self.body.stmts.iter().find_map(|(_, statement)| {
            let h::Stmt::Bind { pat, init, .. } = statement else {
                return None;
            };
            if matches!(self.body.pats[*pat], h::Pat::Bind(binding) if binding == local) {
                self.ctx.lambda_items.get(&(self.body_id, *init)).copied()
            } else {
                None
            }
        })
    }

    pub(super) fn lambda_call(
        &mut self,
        item: i::ItemId,
        args: Vec<h::Arg>,
        ty: i::TypeId,
        out: &mut Vec<i::Stmt>,
        store: bool,
        origin: i::Origin,
    ) -> i::Expr {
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
            values.push(i::Arg::Value(value));
        }
        let value = i::Expr {
            kind: i::ExprKind::Call(call(
                i::Callee::Fn(i::ItemRef::Own(item)),
                values,
                false,
                false,
            )),
            ty,
            origin,
        };
        self.convert_and_store(value, ty, store)
    }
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
