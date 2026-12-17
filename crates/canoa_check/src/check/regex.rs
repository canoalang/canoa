//! Regex operands suppress only the diagnostic of the member being called.
use super::*;

pub(super) fn call_callees(
    hir: &FileHir,
    body: &Body,
    spans: &BodySpans,
) -> canoa_base::FxHashSet<ExprId> {
    let literals: canoa_base::FxHashSet<_> = hir
        .syntax_diagnostics
        .iter()
        .filter_map(|(code, span)| (code.0 == 1546).then_some(*span))
        .collect();
    if literals.is_empty() {
        return canoa_base::FxHashSet::default();
    }
    body.exprs
        .iter()
        .filter_map(|(_, expr)| {
            let Expr::Call { callee, args, .. } = expr else {
                return None;
            };
            args.iter()
                .any(|arg| {
                    let expression = arg_expr(arg);
                    matches!(body.exprs[expression], Expr::Missing)
                        && literals.contains(&spans.exprs[expression])
                })
                .then_some(*callee)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ImportTarget, ResolveInput, declaration_files, lower_hir, resolve};

    fn checked(source: &str) -> (Vec<Diagnostic>, FileTypes) {
        let mut files: Vec<_> = declaration_files()
            .iter()
            .enumerate()
            .map(|(index, (_, text))| {
                lower_hir(FileId(index as u32), text, &canoa_syntax::parse(text))
            })
            .collect();
        let parsed = canoa_syntax::parse(source);
        files.push(lower_hir(FileId(10), source, &parsed));
        let inputs: Vec<_> = files
            .iter()
            .map(|hir| ResolveInput {
                file: hir.file,
                path: "main.cn",
                summary: &hir.summary,
                imports: &[] as &[ImportTarget],
                entry: hir.file == FileId(10),
                twin: None,
            })
            .collect();
        let sigs = resolve(&inputs, &Configs::default());
        assert!(sigs.errors.is_empty(), "{:?}", sigs.errors);
        let hir = files.pop().unwrap();
        assert!(hir.diagnostics.is_empty(), "{:?}", hir.diagnostics);
        (
            parsed.errors,
            check(hir.file, &hir, &sigs, &Configs::default()),
        )
    }

    #[test]
    fn regex_member_calls_report_only_the_lexer_diagnostic() {
        for expression in [
            "value.match(/a+/)",
            "value.matchAll(/a+/g)",
            "value.search(/a/)",
            "value.replace(/a/g,\"b\")",
            "value.split(/,\\s*/)",
            "value.match((/a/))",
            "`${value.match(/x/)}`",
        ] {
            let source = format!("export fn expressions(value:string){{_ = {expression}}}");
            let (syntax, typed) = checked(&source);
            assert_eq!(syntax.len(), 1, "{source}: {syntax:?}");
            assert_eq!(syntax[0].code.0, 1546);
            assert!(
                typed.diagnostics.is_empty(),
                "{source}: {:?}",
                typed.diagnostics
            );
        }
    }

    #[test]
    fn regex_suppression_keeps_independent_receiver_and_argument_errors() {
        for (expression, expected) in [
            ("missing.match(/a/)", vec![2003]),
            ("value.replace(/a/,missing)", vec![2003]),
            ("value.noSuchMember.match(/a/)", vec![2007]),
            ("value?.match(/a/)", vec![9003]),
            ("value.match(\"a\")", vec![2007]),
            ("value.match(<int>1)", vec![2007]),
        ] {
            let source = format!("export fn expressions(value:string){{_ = {expression}}}");
            let (_, typed) = checked(&source);
            assert_eq!(
                typed
                    .diagnostics
                    .iter()
                    .map(|d| d.code.0)
                    .collect::<Vec<_>>(),
                expected,
                "{source}: {:?}",
                typed.diagnostics
            );
        }
    }
}
