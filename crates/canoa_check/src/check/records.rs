//! Regressions for applied nominal record fields and contracts.
#[cfg(test)]
mod tests {
    use crate::check::tests::checked;

    #[test]
    fn applied_fields_contextual_literals_and_forwarded_parameters_keep_types() {
        let (hir, sigs, typed) = checked(
            r#"
            type User = { name: string }
            type Box<T> = { value: T }
            type Batch<T> = { values: T[] }
            fn box<T>(value: T): Box<T> { return { value: value } }
            fn forward<A, B>(unused: A, value: Box<B>): Box<B> { _ = unused; return value }
            fn same<T extends Equatable>(a: Box<T>, b: Box<T>): bool { return a == b }
            export fn main() {
                const user: User = { name: "Ada" }
                const wrapped: Box<User> = box(user)
                let copied = forward(1, wrapped)
                copied.value.name = "Grace"
                _ = copied
                const { value } = wrapped
                const name: string = value.name
                print(name)
                const spread: Box<User> = { ...wrapped }
                assert(same(spread, wrapped))
                const optional: Box<int?> = { value: null }
                assert(same(optional, optional))
                const grouped: Batch<Box<User>> = { values: [wrapped] }
                print(grouped.values[0].value.name)
            }
        "#,
        );
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
    }

    #[test]
    fn generic_records_do_not_require_equality_until_the_operation() {
        let (_, sigs, typed) = checked(
            "export type Box<T> = { value: T }; export fn construct<T>(value: T): Box<T> { return { value: value } }",
        );
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        let (_, _, typed) = checked(
            "export type Box<T> = { value: T }; export fn same<T>(a: Box<T>, b: Box<T>): bool { return a == b }",
        );
        assert!(
            typed.diagnostics.iter().any(|d| d.code.0 == 2323),
            "{:?}",
            typed.diagnostics
        );
    }

    #[test]
    fn nominal_arguments_check_arity_bounds_and_optional_contracts() {
        for (source, code) in [
            (
                "export type Box<T> = { value: T }; export fn f(value: Box) { _ = value }",
                2101,
            ),
            (
                "export type Box<T> = { value: T }; export fn f(value: Box<int, string>) { _ = value }",
                2102,
            ),
            (
                "export type Box<T> = { value: T }; export fn f() { const value: Box<int, string> = { value: 1 }; _ = value }",
                2102,
            ),
            (
                "export type Maybe<T> = { value: T? }; export fn f(value: Maybe<int?>) { _ = value }",
                2111,
            ),
            (
                "export type Maybe<T> = { value: T? }; export type Outer<U> = { inner: Maybe<U> }; export fn f(value: Outer<int?>) { _ = value }",
                2111,
            ),
            ("export fn f(value: int<string>) { _ = value }", 2102),
            ("export fn f<T>(value: T<int>) { _ = value }", 2102),
            (
                "export fn f() { const value: int<string> = 1; print(value) }",
                2102,
            ),
            (
                "export type Box<T> = { value: T }; export fn f(value: Box<int>): string { return value.value }",
                2121,
            ),
            (
                "export type Box<T> = { value: T }; export fn f(value: Box<int>): Box<float> { return value }",
                2121,
            ),
            (
                "export type Eq<T extends Equatable> = { value: T }; export fn f<T>(value: Eq<T>) { _ = value }",
                2501,
            ),
        ] {
            let (_, sigs, typed) = checked(source);
            assert!(
                sigs.errors
                    .iter()
                    .map(|e| &e.diagnostic)
                    .chain(&typed.diagnostics)
                    .any(|d| d.code.0 == code),
                "{source}: {:?} {:?}",
                sigs.errors,
                typed.diagnostics
            );
        }
        let (_, sigs, typed) = checked(
            "export type Maybe<T> = { value: T? }; export fn f<U>(value: Maybe<U>): U? { return value.value }",
        );
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
    }
    #[test]
    fn unsupported_record_features_are_rejected_explicitly() {
        for (source, reason) in [
            (
                "type Spiral<T> = { value: T, next: Spiral<T[]>? }",
                "type arguments that grow",
            ),
            (
                "type Left<T> = { value: T, next: Right<T[]>? }; type Right<T> = { value: T, next: Left<T>? }",
                "type arguments that grow",
            ),
        ] {
            let (hir, sigs, _) = checked(source);
            assert!(
                hir.diagnostics
                    .iter()
                    .chain(sigs.errors.iter().map(|e| &e.diagnostic))
                    .any(|d| d.code.0 == 2699 && d.message.contains(reason)),
                "{source}: {:?} {:?}",
                hir.diagnostics,
                sigs.errors
            );
        }
        // A type parameter that no field names is accepted (conflict C13, rust.md, section 5.1).
        let (hir, sigs, typed) = checked(
            "type Tag<T> = { name: string }; fn same<T>(a: Tag<T>, b: Tag<T>): bool { return a == b }; export fn main() { const t: Tag<int> = { name: \"a\" }; print(same(t, t)) }",
        );
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        let (hir, sigs, typed) = checked(
            "export type Box<T extends Comparable> = { value: T }; export fn ordered(left: Box<int>, right: Box<int>): bool { return left < right }",
        );
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
    }

    #[test]
    fn void_is_rejected_in_written_and_inferred_generic_arguments() {
        for source in [
            "export type Box<T> = { value: T }; export fn f(value: Box<void>) { _ = value }",
            "export type Box<T> = { value: T }; export fn f(): Box<void[]> { trap(\"unused\") }",
            "export type Box<T> = { value: T }; export fn f(): Box<[int, void]> { trap(\"unused\") }",
            "export type Box<T> = { value: T }; export fn f() { const x: Box<void> = trap(\"unused\"); _ = x }",
            "fn produce<T>(): int { return 1 }; export fn main() { print(produce<void>()) }",
        ] {
            let (_, sigs, typed) = checked(source);
            assert!(
                sigs.errors
                    .iter()
                    .map(|e| &e.diagnostic)
                    .chain(&typed.diagnostics)
                    .any(|d| d.code.0 == 2120),
                "{source}: {:?} {:?}",
                sigs.errors,
                typed.diagnostics
            );
        }
        let (_, _, typed) = checked(
            "export type Box<T> = { value: T }; fn create<T>(): Box<T> { trap(\"unused\") }; export fn infer(): Box<void> { return create() }",
        );
        assert!(
            typed.diagnostics.iter().any(|d| d.code.0 == 2120),
            "{:?}",
            typed.diagnostics
        );
        let (_, sigs, typed) = checked(
            "export type Box<T> = { value: T }; export fn valid(value: Box<never>): void { _ = value }",
        );
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
    }

    #[test]
    fn applied_enum_fields_keep_variant_narrowing_and_record_pattern_types() {
        let (_, sigs, typed) = checked(
            r#"
            export enum Event { Data(value: int), Empty }
            export type Box<T> = { value: T }
            export fn read(box: Box<Event>): int {
                if (box.value is .Data) { return box.value.value }
                return 0
            }
            export fn choose(box: Box<bool>): int {
                return match (box) { { value: true } => 1, { value: false } => 2 }
            }
        "#,
        );
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
    }
}
