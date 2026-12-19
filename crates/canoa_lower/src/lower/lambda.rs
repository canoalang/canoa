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

/// Locals a lambda reads from its enclosing body, in first-use order.
pub(super) fn captures(
    body: &h::Body,
    typed: &h::BodyTypes,
    spans: &h::BodySpans,
    lambda: h::ExprId,
) -> Vec<h::LocalId> {
    let range = spans.exprs[lambda];
    let mut found: Vec<(u32, h::LocalId)> = body
        .exprs
        .iter()
        .filter(|(id, value)| matches!(value, h::Expr::Name(_)) && within(range, spans.exprs[*id]))
        .filter_map(|(id, _)| match typed.res[id] {
            Some(h::Res::Local(local)) if !within(range, spans.locals[local]) => {
                Some((spans.exprs[id].start, local))
            }
            _ => None,
        })
        .collect();
    found.sort_by_key(|(start, _)| *start);
    let mut seen = FxHashSet::default();
    found
        .into_iter()
        .filter_map(|(_, local)| seen.insert(local).then_some(local))
        .collect()
}

fn within(range: canoa_base::Span, span: canoa_base::Span) -> bool {
    range.start <= span.start && span.end <= range.end
}

/// The locals of one function: those that no lambda inside it declares, without the names
/// of local lambdas, and the captures when the function is a lambda itself.
pub(super) fn local_scope(
    body: &h::Body,
    typed: &h::BodyTypes,
    spans: &h::BodySpans,
    lifted: Option<h::ExprId>,
) -> FxHashSet<h::LocalId> {
    let lambdas: Vec<_> = body
        .exprs
        .iter()
        .filter(|(_, value)| matches!(value, h::Expr::Lambda { .. }))
        .map(|(id, _)| id)
        .collect();
    let mut included: FxHashSet<_> = body
        .locals
        .iter()
        .map(|(id, _)| id)
        .filter(|id| {
            let owner = lambdas
                .iter()
                .filter(|lambda| within(spans.exprs[**lambda], spans.locals[*id]))
                .min_by_key(|lambda| {
                    let span = spans.exprs[**lambda];
                    span.end - span.start
                });
            owner.copied() == lifted
        })
        .collect();
    for (_, statement) in body.stmts.iter() {
        if let h::Stmt::Bind { pat, init, .. } = statement
            && matches!(body.exprs[*init], h::Expr::Lambda { .. })
            && let h::Pat::Bind(local) = body.pats[*pat]
        {
            included.remove(&local);
        }
    }
    if let Some(lambda) = lifted {
        included.extend(captures(body, typed, spans, lambda));
    }
    included
}

/// A function value that a prelude operation only calls.
pub(super) struct Callback {
    callee: i::Callee,
    arity: usize,
    captured: Vec<i::Expr>,
}

impl Callback {
    /// Passes as many of `values` as the function takes (TYP6), then its captures.
    pub(super) fn call(&self, values: Vec<i::Expr>, ty: i::TypeId, origin: i::Origin) -> i::Expr {
        let args = values
            .into_iter()
            .take(self.arity)
            .chain(self.captured.iter().cloned())
            .map(i::Arg::Value)
            .collect();
        equality::expr(
            i::ExprKind::Call(call(self.callee.clone(), args, false, false)),
            ty,
            origin,
        )
    }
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
            let captured = captures(function.body, function.typed, function.spans, expr);
            let params = params
                .iter()
                .map(|pat| {
                    let h::Pat::Bind(local) = function.body.pats[*pat] else {
                        unreachable!()
                    };
                    local
                })
                .chain(captured)
                .map(|local| {
                    let local = function.local(local);
                    function.locals[local].kind = i::LocalKind::Param;
                    i::Param {
                        local,
                        mode: i::ParamMode::Read,
                    }
                })
                .collect();
            function.result = Some(result);
            let mut stmts = Vec::new();
            if let h::Expr::Block(statements) = &function.body.exprs[body] {
                function.block(statements, &mut stmts);
            } else if function.ctx.out.types[result] == i::Type::Void {
                function.expression_statement(body, &mut stmts, origin);
            } else {
                let value = function.expr(body, &mut stmts, true);
                stmts.push(stmt(i::StmtKind::Return(Some(value)), origin));
            }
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
    /// Copies each captured `const` into a fresh temporary at the declaration, so a
    /// shadowing binding at a call site cannot change what the lambda reads.
    pub(super) fn snapshot_captures(
        &mut self,
        lambda: h::ExprId,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) {
        let mut values = Vec::new();
        for local in captures(self.body, self.typed, self.spans, lambda) {
            let local = self.local(local);
            let value = self.read(local, origin);
            values.push(self.temp(value, out));
        }
        self.lambda_captures.insert(lambda, values);
    }

    pub(super) fn lambda_callee(&self, callee: h::ExprId) -> Option<i::ItemId> {
        if matches!(self.body.exprs[callee], h::Expr::Lambda { .. }) {
            return self.ctx.lambda_items.get(&(self.body_id, callee)).copied();
        }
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

    /// The target of a `@called` argument (VAL7). Its value and the captures of a lambda
    /// written there are read once, before the operation calls it.
    pub(super) fn callback(&mut self, expr: h::ExprId, out: &mut Vec<i::Stmt>) -> Callback {
        let h::TypeData::Fn { params, .. } = &self.ctx.types.types[self.typed.uncoerced[expr]]
        else {
            unreachable!("checked callback")
        };
        let arity = params.len();
        if let Some(item) = self.lambda_callee(expr) {
            let lambda = self.lambda_expression(item);
            if lambda == expr {
                let origin = i::Origin::Source(self.spans.exprs[expr]);
                self.snapshot_captures(lambda, out, origin);
            }
            let h::Expr::Lambda { params, .. } = &self.body.exprs[lambda] else {
                unreachable!("lambda declaration")
            };
            return Callback {
                callee: i::Callee::Fn(i::ItemRef::Own(item)),
                arity: params.len(),
                captured: self.lambda_captures[&lambda].clone(),
            };
        }
        let callee = match self.typed.res[expr] {
            Some(h::Res::Def(def)) => i::Callee::Fn(self.ctx.item(def)),
            Some(h::Res::Local(local)) => i::Callee::Local(self.local(local)),
            _ => unreachable!("checked callback target"),
        };
        Callback {
            callee,
            arity,
            captured: Vec::new(),
        }
    }

    fn lambda_expression(&self, item: i::ItemId) -> h::ExprId {
        let index = self
            .ctx
            .lambda_order
            .binary_search_by_key(&item, |id| self.ctx.lambda_items[id])
            .expect("lambda item");
        self.ctx.lambda_order[index].1
    }

    /// A call of a local or parameter that holds a function value.
    pub(super) fn function_value_call(
        &mut self,
        local: h::LocalId,
        args: Vec<h::Arg>,
        ty: i::TypeId,
        out: &mut Vec<i::Stmt>,
        store: bool,
        origin: i::Origin,
    ) -> i::Expr {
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
        let value = i::Expr {
            kind: i::ExprKind::Call(call(
                i::Callee::Local(self.local(local)),
                values,
                false,
                false,
            )),
            ty,
            origin,
        };
        self.convert_and_store(value, ty, store)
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
        let lambda = self.lambda_expression(item);
        let captured = self
            .lambda_captures
            .get(&lambda)
            .cloned()
            .unwrap_or_default();
        values.extend(captured.into_iter().map(i::Arg::Value));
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
