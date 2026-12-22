//! Texts of diagnostics that `tests/check` does not hold: a case there names the error, not its message.
use canoa_project::{BuildOptions, FactsMode, Files, Goal, Request, Workspace};

#[test]
fn a_message_names_what_the_source_names() {
    for (config, source, expected) in [
        (
            r#"{"src":"src","targets":{"ts":{"platform":"node"}}}"#,
            "export fn has<T extends Equatable>(xs: T[], x: T): bool { return xs.contains(x) }\n",
            &["`T[]` has no member `contains`."][..],
        ),
        (
            r#"{"src":"src","targets":{"ts":{"platform":"node"}}}"#,
            "export fn both(names: string[], open: bool): bool { return names.length && open }\n",
            &["`names.length` is an `int`, not a `bool`. Write `names.length != 0`."],
        ),
        // A value without a name.
        (
            r#"{"src":"src","targets":{"ts":{"platform":"node"}}}"#,
            "export fn next(numbers: int[]): int { return numbers.at(0) + 1 }\n",
            &["This expression can be `null`. Test for `null` first."],
        ),
        // A noun agrees with its count.
        (
            r#"{"src":"src","targets":{"ts":{"platform":"node"}}}"#,
            "export type Job = { task: Task }\n",
            &["`Task` takes 1 type argument; 0 are given."],
        ),
        // One mistake, one message: the record has a field with an error, so its type has none of its own.
        (
            r#"{"src":"src","targets":{"ts":{"platform":"node"}}}"#,
            "export type User = { name: string, email: string? }\nexport fn known(user: User?): string { const one = user ?? { name: \"guest\", email: null }; return one.name }\n",
            &["Cannot tell the type of `null`. Write the type: `let name: string? = null`."],
        ),
        // The command reads no source file after an error in `canoa.json`, so `main` names no missing file.
        (
            r#"{"src":"src","main":"main.cn","extra":1,"targets":{"ts":{"platform":"node"}}}"#,
            "",
            &[
                "`canoa.json` has no key `extra`. Its keys are `name`, `src`, `main`, `dependencies`, `targets`.",
            ],
        ),
    ] {
        let mut workspace = Workspace::new(1);
        workspace.set_text("canoa.json", config.into());
        if !source.is_empty() {
            workspace.set_text("src/main.cn", source.into());
        }
        let built = workspace.snapshot().build(&Request {
            files: Files::All,
            goal: Goal::Check,
            options: BuildOptions {
                debug: true,
                ownership: true,
                facts: FactsMode::Inferred,
                probe: false,
            },
        });
        let messages: Vec<_> = (built.diagnostics.iter())
            .map(|(_, diagnostic)| &*diagnostic.message)
            .collect();
        assert_eq!(messages, expected, "{source}");
    }
}
