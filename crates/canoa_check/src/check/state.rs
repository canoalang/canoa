use super::*;

pub(super) fn scalar_literal_initializer(body: &Body, expression: ExprId) -> bool {
    match &body.exprs[expression] {
        Expr::Lit(Lit::Bool(_) | Lit::Int(_) | Lit::Float(_) | Lit::Str(_)) => true,
        Expr::Unary(UnOp::Neg, value) => {
            matches!(body.exprs[*value], Expr::Lit(Lit::Int(_) | Lit::Float(_)))
        }
        Expr::Template(parts) => parts
            .iter()
            .all(|part| matches!(part, TemplatePart::Text(_))),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use crate::check::tests::checked;

    #[test]
    fn private_scalar_state_supports_reads_and_updates() {
        let (hir, sigs, typed) = checked(
            r#"
            let count: int = 0
            let ratio: float = -1.0
            let enabled: bool = true
            let label: string = "start"
            export fn run(): int {
                count = 2; count += 3; count++
                ratio = 2.0; enabled = false; label = "end"
                print(ratio); print(enabled); print(label)
                return count
            }
        "#,
        );
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
    }

    #[test]
    fn mutable_state_is_not_constant_and_plain_store_has_only_a_write_cause() {
        let (_, _, typed) =
            checked("let counter: int = 0; public fn current(): int { counter = 2; return 1 }");
        assert!(typed.diagnostics.is_empty(), "{:?}", typed.diagnostics);
        let facts = crate::solve_facts(
            &[(canoa_base::FileId(10), &typed.local_facts)],
            crate::FactsMode::Inferred,
        );
        assert!(
            facts.constants.is_empty(),
            "mutable state is not a constant"
        );
        let function = typed
            .local_facts
            .fns
            .iter()
            .find(|body| !body.writes.is_empty())
            .expect("state writer");
        assert!(function.reads.is_empty(), "{:?}", function.reads);
        assert!(matches!(
            facts.free_witness(function.key).unwrap().cause.kind,
            crate::FreeCauseKind::Write(_)
        ));
        let (_, _, typed) =
            checked("let counter: int = 0; public fn current(): int { counter += 2; return 1 }");
        let function = typed
            .local_facts
            .fns
            .iter()
            .find(|body| !body.writes.is_empty())
            .expect("state updater");
        assert!(
            !function.reads.is_empty(),
            "compound update reads the old value"
        );
    }

    #[test]
    fn unsupported_state_remains_gated() {
        for source in [
            "export let count: int = 0",
            "fn init(): int { return 1 }; let count: int = init()",
            "let count: int = 1 + 2",
            "let values: int[] = [1]",
            "let value: int? = null",
        ] {
            let (hir, _, typed) = checked(source);
            assert!(
                hir.diagnostics
                    .iter()
                    .chain(&typed.diagnostics)
                    .any(|d| d.code.0 == 2699),
                "{source}: {:?}",
                typed.diagnostics
            );
        }
    }
}
