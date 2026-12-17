//! Canonical Result propagation regressions independent of source admission.
#[cfg(test)]
mod tests {
    use super::super::*;

    #[test]
    fn try_validates_canonical_identity_and_legalizes_only_without_native_support() {
        let mut ir = crate::source_tests::from_source(
            r#"
            enum Outcome<T, E> { Ok(value: T), Err(error: E) }
            fn forward(value: Outcome<int, int>): Outcome<string, int> {
                const number = 0
                return .Ok("done")
            }
            export fn main() { print(forward(.Ok(1)) is .Ok) }
        "#,
        );
        let (decl, _) = ir
            .decls
            .iter()
            .find(|(_, decl)| decl.name == i::Name::User("Outcome".into()))
            .unwrap();
        ir.decls[decl].name = i::Name::Made(i::MadeName::Result);
        let i::ItemKind::Fn(func) = &mut ir.items.iter_mut().find(|item| matches!(&item.kind, i::ItemKind::Fn(func) if func.name == i::Name::User("forward".into()))).unwrap().kind else { unreachable!() };
        let local = func.params[0].local;
        let input = equality::read(
            local,
            func.locals[local].ty,
            i::Origin::Made(Span::default()),
        );
        let i::StmtKind::Let {
            init: Some(value), ..
        } = &mut func.body.stmts[0].kind
        else {
            unreachable!()
        };
        value.kind = i::ExprKind::Try(Box::new(input));
        i::validate(&ir);
        for target in canoa_base::Target::ALL {
            let legal = crate::legalize(&ir, crate::caps(target));
            i::validate(&legal);
            assert_eq!(
                format!("{legal:?}").contains("Try("),
                target == canoa_base::Target::Rust
            );
        }
        let mut wrong = ir.clone();
        wrong.decls[decl].name = i::Name::User("Result".into());
        assert!(std::panic::catch_unwind(|| i::validate(&wrong)).is_err());
    }
    #[test]
    fn late_payload_stores_retain_nested_caller_dictionaries() {
        let mut ir = crate::source_tests::from_source(
            r#"
            export type Box<T> = { value:T }
            export fn forward<T>(value:Box<T>):Box<T> { return value }
            export fn main() { print(1) }
        "#,
        );
        let i::ItemKind::Fn(func) = &mut ir.items.iter_mut().find(|item| matches!(&item.kind, i::ItemKind::Fn(func) if func.name == i::Name::User("forward".into()))).unwrap().kind else { unreachable!() };
        let parameter = func.locals[func.params[0].local].clone();
        func.locals = IdVec::new();
        let local = func.locals.push(parameter);
        func.params[0].local = local;
        let origin = i::Origin::Made(Span::default());
        let mut payload = equality::read(local, func.result, origin);
        let i::ExprKind::Use { how, .. } = &mut payload.kind else {
            unreachable!()
        };
        *how = i::Use::Store(i::StoreMark::Copy(i::CopyReason::Unproved));
        func.body.stmts = vec![equality::returned(payload, origin)];
        i::validate(&ir);
        for target in [canoa_base::Target::Ts, canoa_base::Target::Kotlin] {
            let legal = crate::legalize(&ir, crate::caps(target));
            i::validate(&legal);
            let func = legal
                .items
                .iter()
                .find_map(|item| match &item.kind {
                    i::ItemKind::Fn(func) if func.name == i::Name::User("forward".into()) => {
                        Some(func)
                    }
                    _ => None,
                })
                .unwrap();
            assert!(func.type_params[0].needs.iter().any(|need| need.kind
                == i::HiddenKind::Derived(i::DerivedKind::Copy)
                && !need.unused));
        }
    }
    #[test]
    fn void_success_is_erased_only_in_canonical_construction_and_try_statements() {
        let mut ir = crate::source_tests::from_source(
            r#"
            export enum Outcome<T,E> { Ok(value:T), Err(error:E) }
            export fn forward(value:Outcome<int,string>):Outcome<int,string> { return .Err("stop") }
            export fn main() { print(1) }
        "#,
        );
        let void = ir
            .types
            .iter()
            .find_map(|(id, ty)| (*ty == i::Type::Void).then_some(id))
            .unwrap();
        let int = ir
            .types
            .iter()
            .find_map(|(id, ty)| (*ty == i::Type::Int).then_some(id))
            .unwrap();
        let (decl, _) = ir
            .decls
            .iter()
            .find(|(_, decl)| decl.name == i::Name::User("Outcome".into()))
            .unwrap();
        ir.decls[decl].name = i::Name::Made(i::MadeName::Result);
        for index in 0..ir.types.len() {
            let ty = &mut ir.types[i::TypeId(index as u32)];
            if let i::Type::Named { decl: owner, args } = ty
                && *owner == decl
                && args.first() == Some(&int)
            {
                args[0] = void;
            }
        }
        for copy in &mut ir.copy_fns {
            if matches!(&ir.types[copy.of],i::Type::Named{decl:owner,args} if *owner==decl&&args[0]==void)
            {
                copy.type_args[0] = void;
                for argument in &mut copy.hidden {
                    if argument.of == int {
                        argument.of = void;
                    }
                }
            }
        }
        let i::ItemKind::Fn(func)=&mut ir.items.iter_mut().find(|item|matches!(&item.kind,i::ItemKind::Fn(func) if func.name==i::Name::User("forward".into()))).unwrap().kind else{unreachable!()};
        let parameter = func.locals[func.params[0].local].clone();
        func.locals = IdVec::new();
        let local = func.locals.push(parameter);
        func.params[0].local = local;
        let origin = i::Origin::Made(Span::default());
        let mut operand = equality::read(local, func.result, origin);
        let i::ExprKind::Use { how, .. } = &mut operand.kind else {
            unreachable!()
        };
        *how = i::Use::Store(i::StoreMark::Copy(i::CopyReason::Unproved));
        func.body.stmts = vec![
            stmt(
                i::StmtKind::Expr(equality::expr(
                    i::ExprKind::Try(Box::new(operand)),
                    void,
                    origin,
                )),
                origin,
            ),
            equality::returned(
                equality::expr(
                    i::ExprKind::Variant {
                        ty: func.result,
                        variant: 0,
                        payload: vec![],
                    },
                    func.result,
                    origin,
                ),
                origin,
            ),
        ];
        i::validate(&ir);
        for target in canoa_base::Target::ALL {
            let legal = crate::legalize(&ir, crate::caps(target));
            i::validate(&legal);
            assert!(legal.items.iter().all(|item| {
                match &item.kind {
                    i::ItemKind::Fn(func) | i::ItemKind::Derived(i::Derived { func, .. }) => func
                        .locals
                        .iter()
                        .all(|(_, local)| legal.types[local.ty] != i::Type::Void),
                    _ => true,
                }
            }));
        }
        let mut wrong = ir.clone();
        wrong.decls[decl].name = i::Name::User("Result".into());
        assert!(std::panic::catch_unwind(|| i::validate(&wrong)).is_err());
    }

    #[test]
    fn result_ok_and_err_validate_and_retain_copy_helpers() {
        let ir = crate::source_tests::from_source(
            r#"
            type Box = { items: int[] }
            fn forward<T>(r: Result<T, string>): T? { return r.ok() }
            fn forwardErr<E>(r: Result<int, E>): E? { return r.err() }
            export fn main() {
                const ok: Result<Box, string> = .Ok({ items: [1] })
                const err: Result<int, Box> = .Err({ items: [2] })
                const scalar_ok: Result<int, string> = .Ok(1)
                const scalar_err: Result<int, int> = .Err(2)
                print(forward(scalar_ok) ?? 0)
                print(forwardErr(scalar_err) ?? 0)
                print(ok.ok()?.items.length ?? 0)
                print(err.err()?.items.length ?? 0)
            }
        "#,
        );
        canoa_ir::validate(&ir);
        for target in canoa_base::Target::ALL {
            let legal = crate::legalize(&ir, crate::caps(target));
            canoa_ir::validate(&legal);
            if matches!(target, canoa_base::Target::Ts | canoa_base::Target::Kotlin) {
                assert!(
                    legal
                        .copy_fns
                        .iter()
                        .any(|copy| matches!(legal.types[copy.of], i::Type::Optional(_))),
                    "target {target:?} must keep Optional copy helpers for Result.ok/err"
                );
            }
        }
    }
}
