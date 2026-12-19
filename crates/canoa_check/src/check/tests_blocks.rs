//! Test blocks use ordinary checked bodies and their own call-graph identities.
#[cfg(test)]
mod tests {
    use super::super::tests::checked;
    use crate::{FnKey, ItemKind, check_test_names};
    use canoa_base::FileId;

    #[test]
    fn test_blocks_resolve_private_declarations_and_have_facts() {
        let (hir, sigs, typed) = checked(
            r#"
            let counter: int = 0
            fn increment(): int { counter += 1; return counter }
            test "count" { assertEqual(increment(), 1); return }
            test "read" { assert(counter == 1) }
        "#,
        );
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        for index in 0..2 {
            let fact = typed
                .local_facts
                .fns
                .iter()
                .find(|fact| fact.key == FnKey::Test(FileId(10), index))
                .unwrap();
            assert!(!fact.conservative);
            if index == 0 {
                assert_eq!(fact.calls.len(), 1);
            } else {
                assert_eq!(fact.reads.len(), 1);
            }
        }
        for (_, item) in hir.items.iter() {
            if let ItemKind::Test { body, .. } = item.kind {
                assert!(!typed.bodies[body].exprs.is_empty());
            }
        }
    }

    #[test]
    fn tests_are_checked_even_without_execution() {
        for source in [
            r#"test "bad argument" { assertEqual(1, "one") }"#,
            r#"test "bad return" { return 1 }"#,
            r#"test "unknown" { missing() }"#,
        ] {
            let (_, _, typed) = checked(source);
            assert!(
                typed
                    .diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.severity == canoa_base::Severity::Error),
                "{source}"
            );
        }
    }

    #[test]
    fn equality_assertions_require_display_in_nested_generic_values() {
        let (_, _, typed) = checked(
            "type Box<T> = { value: T }; fn compare<T extends Equatable>(left: Box<T>, right: Box<T>) { assertEqual(left, right) }",
        );
        assert!(
            typed
                .diagnostics
                .iter()
                .any(|d| d.code.0 == 2501 && d.message.contains("Display")),
            "{:?}",
            typed.diagnostics
        );
        let (_, sigs, typed) = checked(
            r#"type User = { name: string }; test "aggregate" { const a: User = { name: "Ada" }; assertEqual([a], [a]); const value: string? = null; assertEqual(value, value) }"#,
        );
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
    }

    #[test]
    fn assertion_message_accepts_null_and_optional_strings() {
        let (_, sigs, typed) = checked(
            r#"fn helper(message: string?) { assert(true, message); assert(true, null) }; test "optional message" { const message: string? = null; assert(true, message); assert(true, null); helper(null) }"#,
        );
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
    }

    #[test]
    fn gated_extern_signatures_remain_callable_for_host_source_checking() {
        let (hir, sigs, typed) = checked(
            r#"extern fn hosted(value: string): int
            test "hosted" { const result: int = hosted("value"); assertEqual(result, 7) }"#,
        );
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(
            sigs.errors.iter().all(|e| e.diagnostic.code.0 == 2699),
            "{:?}",
            sigs.errors
        );
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        let signature = sigs
            .defs
            .values()
            .find(|d| d.name.as_ref() == "hosted")
            .unwrap();
        assert!(
            matches!(&signature.kind, crate::DefKind::Fn { params, result: crate::Ty::Int, is_async: false, native: true, .. } if params.len() == 1 && params[0].ty == crate::Ty::String)
        );
        for source in [
            r#"extern fn hosted(value: string): int; test "argument" { hosted(1) }"#,
            r#"extern fn hosted(value: string): int; test "result" { const value: string = hosted("value"); print(value) }"#,
        ] {
            let (_, _, typed) = checked(source);
            assert!(
                typed.diagnostics.iter().any(|d| d.code.0 == 2121),
                "{source}: {:?}",
                typed.diagnostics
            );
            assert!(
                !typed.diagnostics.iter().any(|d| d.code.0 == 2002),
                "{:?}",
                typed.diagnostics
            );
        }
    }

    #[test]
    fn names_are_plain_nonempty_unique_strings_without_controls() {
        for source in [
            r#"test `hole ${missing}` {}"#,
            "test name {}",
            "test 42 {}",
            r#"test "" {}"#,
            r#"test "line\nfeed" {}"#,
            r#"test "delete\u{7f}" {}"#,
        ] {
            let (hir, _, _) = checked(source);
            assert!(
                hir.diagnostics.iter().any(|d| d.code.0 == 2624),
                "{source}: {:?}",
                hir.diagnostics
            );
        }
        let (plain, _, _) = checked("fn test() {}; test(); test `plain` {}");
        assert!(plain.diagnostics.iter().all(|d| d.code.0 != 2624));
        assert_eq!(plain.summary.tests, [Box::<str>::from("plain")]);
        let (first, _, _) = checked(r#"test "same" {}"#);
        let (second, _, _) = checked(r#"test "same" {}"#);
        let errors =
            check_test_names(&[(FileId(10), &first.summary), (FileId(11), &second.summary)]);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].diagnostic.code.0, 2624);
        assert_eq!(errors[0].label_at, [crate::SigPlace::Test(FileId(10), 0)]);
        assert!(check_test_names(&[(FileId(10), &first.summary)]).is_empty());
        assert!(check_test_names(&[(FileId(11), &second.summary)]).is_empty());
    }
}
