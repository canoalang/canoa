//! Applied enum constructors, payloads and generic contracts.
#[cfg(test)]
mod tests {
    use crate::check::tests::checked;
    #[test]
    fn generic_constructors_infer_expected_arguments_and_substitute_payloads() {
        let (hir, sigs, typed) = checked(
            r#"
            type User = { name: string }
            enum Choice<T, E> { Left(value: T), Right(error: E), Empty }
            fn make<T, E>(value: T): Choice<T, E> { return .Left(value) }
            fn forward<A, B>(unused: A, value: Choice<B, string>): Choice<B, string> { _ = unused; return value }
            fn same<T extends Equatable>(a: Choice<T, string>, b: Choice<T, string>): bool { return a == b }
            export fn main() {
                const user: User = { name: "Ada" }
                const original: Choice<User, string> = make(user)
                let copied = forward(1, original)
                if (copied is .Left) { copied.value.name = "Grace"; _ = copied }
                const explicit = Choice.Left<User, string>(user)
                const empty: Choice<User, string> = .Empty
                const explicitEmpty = Choice.Empty<User, string>()
                assert(same(original, explicit))
                assert(empty == explicitEmpty)
                const text = match (original) { .Left(value) => value.name, .Right(error) => error, .Empty => "none" }
                print(text)
            }
        "#,
        );
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);

        assert!(
            typed
                .bodies
                .iter()
                .any(|(_, body)| body.type_args.values().any(|args| args.len() == 2))
        );
    }
    #[test]
    fn nominal_never_arguments_are_tight_inference_candidates() {
        let (hir, sigs, typed) = checked(
            r#"enum Box<T> { Value(value:T), Empty }
            fn tag<T>(value:Box<T>):int { return match (value) { .Value(_) => 1, .Empty => 0 } }
            fn same<T extends Equatable>(a:Box<T>,b:Box<T>):bool { return a == b }
            export fn main() { const empty:Box<never> = .Empty; print(tag(empty)); assert(same(empty,empty)) }"#,
        );
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        assert!(typed.bodies.iter().any(|(_, body)| {
            body.type_args.values().any(|args| {
                args.len() == 1 && matches!(typed.types[args[0]], crate::TypeData::Never)
            })
        }));
    }

    #[test]
    fn applied_enum_contracts_report_canonical_errors() {
        for (source, code) in [
            (
                "export enum Box<T> { Value(value: T) }; export fn f(value: Box) { _ = value }",
                2101,
            ),
            (
                "export enum Box<T> { Value(value: T) }; export fn f(value: Box<int, string>) { _ = value }",
                2102,
            ),
            (
                "enum Box<T> { Value(value: T) }; export fn main() { const value: Box<int> = .Value(\"wrong\"); _ = value }",
                2121,
            ),
            (
                "enum Choice<T,E> { Left(value:T), Right(error:E) }; export fn main() { const value = Choice.Left(1); _ = value }",
                2308,
            ),
            (
                "enum Maybe<T> { Some(value: T?), None }; fn invalid(value: Maybe<int?>) { _ = value }",
                2111,
            ),
            (
                "export enum Eq<T extends Equatable> { Value(value:T) }; export fn invalid<U>(value:Eq<U>) { _ = value }",
                2501,
            ),
            (
                "export enum Box<T> { Value(value:T) }; export fn invalid<T>(a:Box<T>,b:Box<T>):bool { return a == b }",
                2323,
            ),
        ] {
            let (_, sigs, typed) = checked(source);
            assert!(
                sigs.errors
                    .iter()
                    .map(|error| &error.diagnostic)
                    .chain(&typed.diagnostics)
                    .any(|d| d.code.0 == code),
                "{source}: {:?} {:?}",
                sigs.errors,
                typed.diagnostics
            );
        }
    }
    #[test]
    fn unsupported_enum_contracts_stay_explicit_without_expanding_recursive_applications() {
        let (hir, sigs, _) = checked(
            "enum Spiral<T> { Next(value: T, next: Spiral<T[]>?) }; fn read(value: Spiral<int>): int { return match (value) { .Next(_, _) => 1 } }",
        );
        assert!(
            hir.diagnostics
                .iter()
                .chain(sigs.errors.iter().map(|error| &error.diagnostic))
                .any(|d| d.code.0 == 2699
                    && d.message
                        .to_ascii_lowercase()
                        .contains("type arguments that grow")),
            "{:?} {:?}",
            hir.diagnostics,
            sigs.errors
        );
        // A type parameter that no payload names is accepted (conflict C13, rust.md, section 5.2).
        let (hir, sigs, typed) = checked(
            "enum Phantom<T> { Empty, Full }; enum Id<T> { Known(value: int), Unknown }; export fn main() { const p: Phantom<string> = .Empty; const id: Id<string> = .Known(1); print(p == .Full); print(id) }",
        );
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        let (hir, sigs, typed) = checked(
            "enum Ordered<T extends Comparable> { Value(value: T) }; fn smaller<T extends Comparable>(a: Ordered<T>, b: Ordered<T>): bool { return a < b }; export fn main() { print(smaller(Ordered.Value(1), Ordered.Value(2))) }",
        );
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        let (hir, sigs, _) = checked("enum Raw<T>: int { Value = 1 }");
        assert!(
            hir.diagnostics
                .iter()
                .any(|d| d.code == crate::diag::row("raw-value-enum").0)
        );
        // Raw enum diagnostics are produced by the builder, not inferred as generic payloads.
        assert!(sigs.defs.values().any(|definition| matches!(
            &definition.kind,
            crate::DefKind::Enum {
                raw: Some(crate::Ty::Int),
                ..
            }
        )));
    }
}
