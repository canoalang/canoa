//! Generic nominal record regressions: one declaration template, many applications.
#[cfg(test)]
mod tests {
    use super::super::*;

    #[test]
    fn derived_calls_preserve_optional_and_numeric_argument_promotions() {
        let ir = crate::source_tests::from_source(
            r#"
            fn stringValue(value: string): string? { return value }
            fn numberValue(value: float): float? { return value }
            fn same<T extends Equatable>(left: T, right: T?): bool { return left == right }
            export fn main() {
                assert("text" == stringValue("text"))
                assert(3 == numberValue(3))
                assert(same("text", stringValue("text")))
            }
            "#,
        );
        i::validate(&ir);
        for target in canoa_base::Target::ALL {
            i::validate(&crate::legalize(&ir, crate::caps(target)));
        }
    }

    const SOURCE: &str = r#"
        fn discarded(): int { return 0 }
        export type Box<T> = { value: T }
        fn forward<A, B>(unused: A, value: Box<B>): Box<B> { return value }
        fn filledNumbers(): Box<int[]>[] { return Array.filled<Box<int[]>>(2, { value: [1] }) }
        fn copySlice<T>(values: Box<T>[]): Box<T>[] { return values.slice() }
        fn same<T extends Equatable>(left: Box<T>, right: Box<T>): bool { return left == right }
        export fn main() {
            const original: Box<int[]> = { value: [1] }
            let copied = forward("unused", original)
            copied.value.push(2)
            const { value } = copied
            const spread: Box<int[]> = { ...copied }
            const one: Box<int> = { value: 1 }
            assert(same(one, one))
            const filled = filledNumbers()
            assert(filled[0].value[0] == 1)
            const sliced = copySlice([one])
            assert(sliced[0].value == 1)
            print(value.length + spread.value.length)
        }
    "#;

    #[test]
    fn applied_records_use_one_template_and_complete_dictionary_applications() {
        let ir = crate::source_tests::from_source(SOURCE);
        i::validate(&ir);
        let helpers: Vec<_> = ir.items.iter().filter_map(|item| match &item.kind {
            i::ItemKind::Derived(derived) if matches!(derived.kind,i::DerivedKind::Copy|i::DerivedKind::Eq) && matches!(ir.types[derived.of], i::Type::Named { decl, .. } if ir.decls[decl].name == i::Name::User("Box".into())) => Some(derived),
            _ => None,
        }).collect();
        assert_eq!(helpers.len(), 2, "one copy and one equality template");
        let slice = ir
            .items
            .iter()
            .find_map(|item| match &item.kind {
                i::ItemKind::Fn(func) if func.name == i::Name::User("copySlice".into()) => {
                    Some(func)
                }
                _ => None,
            })
            .unwrap();
        assert!(
            slice.type_params[0].needs.iter().any(|need| need.kind
                == i::HiddenKind::Derived(i::DerivedKind::Copy)
                && !need.unused)
        );
        for helper in helpers {
            assert_eq!(helper.func.type_params.len(), 1);
        }
        let forwarded = ir.copy_fns.iter().find(|copy| matches!(&ir.types[copy.of], i::Type::Named { args, .. } if args.len() == 1 && ir.types[args[0]] == i::Type::Param(1))).expect("Box<B> copier");
        assert_eq!(ir.types[forwarded.type_args[0]], i::Type::Param(1));
        assert_eq!(forwarded.hidden[0].of, forwarded.type_args[0]);
        for target in canoa_base::Target::ALL {
            i::validate(&crate::legalize(&ir, crate::caps(target)));
        }
        let mut broken = ir.clone();
        let copy = broken
            .copy_fns
            .iter_mut()
            .find(|copy| copy.of == forwarded.of)
            .unwrap();
        copy.type_args[0] = i::TypeId(3);
        assert!(
            std::panic::catch_unwind(|| i::validate(&broken)).is_err(),
            "wrong helper instantiation accepted"
        );
    }
    #[test]
    fn applied_enum_patterns_keep_copier_dictionaries_after_legalization() {
        let ir = crate::source_tests::from_source(
            r#"
            enum Envelope<T> { Empty, Value(value: T) }
            enum Only<T> { Value(value: T) }
            fn unwrap<T>(value: Envelope<T>, fallback: T): T {
                return match (value) { .Empty => fallback, .Value(item) => item }
            }
            fn same<T extends Equatable>(left: Envelope<T>, right: Envelope<T>): bool {
                return left == right
            }
            export fn main() {
                let original: Envelope<int> = .Value(1)
                let copied = original
                if (copied is .Value) { copied.value = 2; _ = copied }
                assert(unwrap(original, 0) == 1)
                assert(same(original, original))
                const absent: Only<never>? = null
                const present = Only.Value<int>(7)
                assert(same(original, original))
                print(absent == null)
            }
        "#,
        );
        i::validate(&ir);
        for target in canoa_base::Target::ALL {
            let legal = crate::legalize(&ir, crate::caps(target));
            i::validate(&legal);
            let unwrap = legal
                .items
                .iter()
                .find_map(|item| match &item.kind {
                    i::ItemKind::Fn(func) if func.name == i::Name::User("unwrap".into()) => {
                        Some(func)
                    }
                    _ => None,
                })
                .unwrap();
            assert!(unwrap.type_params[0].needs.iter().any(|need| need.kind
                == i::HiddenKind::Derived(i::DerivedKind::Copy)
                && !need.unused));
            assert!(format!("{:?}", unwrap.body).contains("Hidden { kind: Copy"));
        }
    }

    #[test]
    fn phantom_type_parameters_take_no_constraint_functions() {
        let ir = crate::source_tests::from_source(
            r#"
            type Tag<T> = { name: string }
            type Ref<T> = { tag: Tag<T> }
            enum Side<T> { Left, Right }
            fn same<T>(left: Ref<T>, right: Ref<T>): bool { return left == right }
            export fn main() {
                const tag: Tag<(n: int) => int> = { name: "a" }
                const other: Tag<(n: int) => int> = { name: "a" }
                print(tag)
                print(tag == other)
                print(tag < other)
                const side: Side<string> = .Left
                print(side)
                const ref: Ref<int> = { tag: { name: "b" } }
                print(same(ref, ref))
            }
            "#,
        );
        i::validate(&ir);
        for item in &ir.items {
            let func = match &item.kind {
                i::ItemKind::Derived(derived) if derived.kind != i::DerivedKind::Copy => {
                    &derived.func
                }
                i::ItemKind::Fn(func) if func.name == i::Name::User("same".into()) => func,
                _ => continue,
            };
            for param in &func.type_params {
                assert_eq!(param.constraints, i::CapSet::default());
                assert!(
                    param
                        .needs
                        .iter()
                        .all(|need| need.kind == i::HiddenKind::Derived(i::DerivedKind::Copy))
                );
            }
        }
        // `Tag<(n: int) => int>` holds no function, so its equality is its derived function.
        let tag = (ir.decls.iter())
            .find_map(|(id, declaration)| {
                (declaration.name == i::Name::User("Tag".into())).then_some(id)
            })
            .unwrap();
        let mut main = (ir.items.iter())
            .find_map(|item| match &item.kind {
                i::ItemKind::Fn(func) if func.name == i::Name::User("main".into()) => {
                    Some(func.body.clone())
                }
                _ => None,
            })
            .unwrap();
        let mut native = false;
        generics::walk_block(&mut main, &mut |expr| {
            native |= matches!(&expr.kind, i::ExprKind::Binary { op: i::BinOp::Eq, lhs, .. }
                if matches!(ir.types[lhs.ty], i::Type::Named { decl, .. } if decl == tag));
        });
        assert!(!native);
        for target in canoa_base::Target::ALL {
            i::validate(&crate::legalize(&ir, crate::caps(target)));
        }
    }

    #[test]
    fn closed_enum_inner_text_substitutes_payloads_and_skips_impossible_variants() {
        let ir = crate::source_tests::from_source_tests(
            r#"
            enum Only<T> { Value(value: T) }
            enum Choice<T> { Empty, Value(value: T) }
            test "applied payload text" {
                const value: Only<string[]> = .Value(["Ada"])
                assertEqual(value, value)
                const empty: Choice<never> = .Empty
                assertEqual(empty, empty)
                const absent: Only<never>? = null
                assertEqual(absent, absent)
            }
        "#,
        );
        i::validate(&ir);
        for target in canoa_base::Target::ALL {
            i::validate(&crate::legalize(&ir, crate::caps(target)));
        }
    }
}
