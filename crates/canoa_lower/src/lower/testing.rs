//! Explicit assertion failure control flow; helper calls retain ordinary trap semantics.
use super::*;
impl Function<'_, '_> {
    pub(super) fn test_assertion(
        &mut self,
        args: Vec<h::Arg>,
        equal: bool,
        common: Option<i::TypeId>,
        out: &mut Vec<i::Stmt>,
        origin: i::Origin,
    ) -> i::Expr {
        let mut values = Vec::new();
        for arg in args {
            let h::Arg::Value(id) = arg else {
                unreachable!()
            };
            let value = self.expr(id, out, false);
            if self.ctx.out.types[value.ty] == i::Type::Never {
                return value;
            }
            let captured = if equal && let Some(common) = common {
                let value = self.convert_and_store(value, common, false);
                self.temp_as(value, common, out)
            } else {
                self.temp(value, out)
            };
            values.push(captured);
        }
        let condition = if equal {
            self.ctx.equal(values[0].clone(), values[1].clone(), origin)
        } else {
            values[0].clone()
        };
        if !self.direct_test {
            return equality::expr(
                i::ExprKind::Call(call(
                    i::Callee::Intrinsic(i::Intrinsic::CoreAssert),
                    vec![i::Arg::Value(condition)],
                    false,
                    false,
                )),
                i::TypeId(0),
                origin,
            );
        }
        let line = self
            .ctx
            .hir
            .lines
            .starts()
            .partition_point(|&at| at <= origin_span(origin).start) as i64;
        let line = equality::expr(
            i::ExprKind::Lit(i::Lit::Int(line.into())),
            i::TypeId(3),
            origin,
        );
        let (intrinsic, arguments) = if equal {
            (
                i::Intrinsic::CoreTestFailEqual,
                vec![
                    self.ctx.inner_text(values[0].clone(), origin),
                    self.ctx.inner_text(values[1].clone(), origin),
                    line,
                ],
            )
        } else {
            let message = values.get(1).cloned().unwrap_or_else(|| {
                equality::expr(
                    i::ExprKind::Lit(i::Lit::Str("assertion failed".into())),
                    i::TypeId(5),
                    origin,
                )
            });
            let message = if matches!(self.ctx.out.types[message.ty], i::Type::Optional(_)) {
                equality::expr(
                    i::ExprKind::Coalesce(
                        Box::new(message),
                        Box::new(equality::expr(
                            i::ExprKind::Lit(i::Lit::Str("assertion failed".into())),
                            i::TypeId(5),
                            origin,
                        )),
                    ),
                    i::TypeId(5),
                    origin,
                )
            } else {
                message
            };
            (i::Intrinsic::CoreTestFail, vec![message, line])
        };
        let failure = vec![
            stmt(
                i::StmtKind::Expr(equality::expr(
                    i::ExprKind::Call(call(
                        i::Callee::Intrinsic(intrinsic),
                        arguments.into_iter().map(i::Arg::Value).collect(),
                        false,
                        false,
                    )),
                    i::TypeId(0),
                    origin,
                )),
                origin,
            ),
            stmt(i::StmtKind::Return(None), origin),
        ];
        let condition = equality::expr(
            i::ExprKind::Call(call(
                i::Callee::Intrinsic(i::Intrinsic::CoreTestCheck),
                vec![i::Arg::Value(condition)],
                false,
                false,
            )),
            i::TypeId(2),
            origin,
        );
        let condition = equality::expr(
            i::ExprKind::Unary {
                op: i::UnOp::Not,
                operand: Box::new(condition),
                mark: mark(false, false),
                scratch: i::Scratch::default(),
            },
            i::TypeId(2),
            origin,
        );
        out.push(stmt(
            i::StmtKind::If {
                cond: condition,
                then: i::Block { stmts: failure },
                els: i::Block::default(),
            },
            origin,
        ));
        assertion_marker(origin)
    }
}

fn assertion_marker(origin: i::Origin) -> i::Expr {
    equality::expr(
        i::ExprKind::Call(call(
            i::Callee::Intrinsic(i::Intrinsic::CoreAssert),
            vec![i::Arg::Value(equality::expr(
                i::ExprKind::Lit(i::Lit::Bool(true)),
                i::TypeId(2),
                origin,
            ))],
            false,
            false,
        )),
        i::TypeId(0),
        origin,
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_assertions_are_explicit_and_normal_builds_omit_test_functions() {
        let source = r#"fn checkHelper() { assertEqual(1, 2); assert(false, null) }
  test "first" { if (true) { assert(false, "failure") }; assert(false, null); checkHelper() }
  test "aggregate" { const a: string[] = ["a"]; assertEqual(a, ["b"]) }"#;
        let normal = crate::source_tests::from_source(source);
        assert!(normal.tests.is_empty());
        let ir = crate::source_tests::from_source_tests(source);
        assert_eq!(ir.tests.len(), 2);
        canoa_ir::validate(&ir);
        for target in canoa_base::Target::ALL {
            let legal = crate::legalize(&ir, crate::caps(target));
            canoa_ir::validate(&legal);
            assert!(
                !format!("{legal:?}").contains("StringConstruct"),
                "text conversion must become a legalized template"
            );
            assert_eq!(legal.tests.len(), 2);
        }
    }
}
#[cfg(test)]
mod aggregate_tests {
    #[test]
    fn nested_inner_functions_and_recursive_payloads_validate_on_every_target() {
        let source = r#"type Item={type:string,values:int[]}
  type Box<T>={value:T}
  enum Tree { Leaf(value:string), Node(child:Tree), Impossible(value:never) }
  enum Color:string { Red="red", Blue="blue" }
  test "aggregate" { const none:never?=null;assertEqual(none,none);assertEqual<string?>(null,null); const a:Box<Item>={value:{type:"a",values:[1]}}; assertEqual(a,{value:{type:"b",values:[2]}}); const p:[string,int]=["a",1]; assertEqual(p,["b",2]); const x:string?=null;assertEqual(x,"a");const present:string?="Ada";assertEqual(present,x);assertEqual(Color.Red,Color.Blue);const t:Tree=.Node(.Leaf("a"));assertEqual(t,.Leaf("b")) }"#;
        let ir = crate::source_tests::from_source_tests(source);
        canoa_ir::validate(&ir);
        for target in canoa_base::Target::ALL {
            canoa_ir::validate(&crate::legalize(&ir, crate::caps(target)));
        }
    }
}

#[cfg(test)]
mod boundary_tests {
    use super::*;
    #[test]
    fn every_direct_assertion_uses_a_context_boundary_and_explicit_failure_return() {
        let ir = crate::source_tests::from_source_tests(
            r#"
   fn message():string {print("evaluated");return "message"}
   test "true" {assert(true,message());print("after")}
   test "false" {assert(false,message());print("after")}
   test "local bool" {const condition=true;assert(condition,message())}
   test "literal equality" {assertEqual(1,1)}
   test "unequal equality" {assertEqual(1,2);print("after")}
   test "mutable" {let value=1;value=2;assertEqual(value,2)}
   test "ternary" {assertEqual(true ? 7 : 9,7)}
   test "mixed numbers" {assertEqual(1,1.0)}
   test "signed zero" {assertEqual(-0.0,0.0)}
   test "nan" {assertEqual(float.NaN,float.NaN)}
   test "unicode" {assertEqual("é","e\u{301}")}
  "#,
        );
        for (index, test) in ir.tests.iter().enumerate() {
            let i::ItemKind::Fn(function) = &ir.items[test.item.index()].kind else {
                unreachable!()
            };
            let failures:Vec<_>=function.body.stmts.iter().filter_map(|statement|match &statement.kind{
    i::StmtKind::If{cond:i::Expr{kind:i::ExprKind::Unary{op:i::UnOp::Not,operand,..},..},then,..} if matches!(&operand.kind,i::ExprKind::Call(invocation) if matches!(invocation.callee,i::Callee::Intrinsic(i::Intrinsic::CoreTestCheck)))=>Some(then),_=>None,
   }).collect();
            assert_eq!(failures.len(), 1, "{}", test.name);
            assert!(matches!(
                failures[0].stmts.last().map(|s| &s.kind),
                Some(i::StmtKind::Return(None))
            ));
            if index < 3 {
                assert_eq!(function.body.stmts.iter().filter(|stmt|matches!(&stmt.kind,i::StmtKind::Let{init:Some(i::Expr{kind:i::ExprKind::Call(invocation),..}),..} if matches!(invocation.callee,i::Callee::Fn(_)))).count(),1,"message is evaluated once before the boundary");
            }
        }
        canoa_ir::validate(&ir);
        for target in canoa_base::Target::ALL {
            canoa_ir::validate(&crate::legalize(&ir, crate::caps(target)));
        }
    }
}
