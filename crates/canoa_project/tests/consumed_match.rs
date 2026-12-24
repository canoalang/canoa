//! Swift: a `match` that takes its subject over (`language/values-and-ownership.md`, section 9.9; TGT4).
use canoa_base::{Severity, Target};
use canoa_ir::{EmitOptions, validate};
use canoa_lower::{caps, legalize};
use canoa_project::{BuildOptions, FactsMode, Files, Goal, Request, Workspace};

/// The Swift text of the module `main` of `source`.
fn swift(source: &str) -> String {
    let mut workspace = Workspace::new(1);
    workspace.set_text(
        "canoa.json",
        r#"{"src":".","targets":{"swift":{"module":"Canoa"}}}"#.into(),
    );
    workspace.set_text("main.cn", source.into());
    let built = workspace.snapshot().build(&Request {
        files: Files::All,
        goal: Goal::Copies,
        options: BuildOptions {
            debug: true,
            ownership: true,
            facts: FactsMode::Inferred,
            probe: false,
        },
    });
    let errors: Vec<_> = (built.diagnostics.iter())
        .filter(|(_, diagnostic)| diagnostic.severity == Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let ir = &built.irs.first().expect("the module").2;
    let prepared = legalize(ir, caps(Target::Swift));
    validate(&prepared);
    let output = canoa_emit_swift::emit(&prepared, &EmitOptions::default());
    output.files[0].text.to_string()
}

const TYPES: &str = "type Draft = { lines: string[] }\n\
     enum Doc { Empty, Editing(draft: Draft, dirty: bool), Saved(draft: Draft) }\n";

fn has(code: &str, text: &str) {
    assert!(code.contains(text), "no `{text}` in:\n{code}");
}

#[test]
fn a_match_that_moves_a_part_takes_its_subject_over() {
    let code = swift(&format!(
        "{TYPES}fn step(input: Doc, save: bool): Doc {{\n  const doc = input\n  match (doc) {{\n    \
         .Editing(draft, _) => {{\n      if (save) {{\n        return .Saved(draft)\n      }}\n      \
         return doc\n    }}\n    _ => {{\n      return .Empty\n    }}\n  }}\n}}\n\
         export fn main() {{\n  print(step(.Empty, true))\n}}\n"
    ));
    has(&code, "switch consume doc {");
    has(&code, "case .editing(draft: let draft, dirty: let cn_t");
    has(&code, "return Doc.saved(draft: ");
    has(&code, "return Doc.editing(draft: ");
}

#[test]
fn a_match_that_only_reads_or_whose_subject_lives_on_keeps_its_tests() {
    let code = swift(&format!(
        "{TYPES}fn size(doc: Doc): int {{\n  match (doc) {{\n    .Editing(draft, _) => {{\n      \
         return draft.lines.length\n    }}\n    _ => {{\n      return 0\n    }}\n  }}\n}}\n\
         fn both(input: Doc): Doc[] {{\n  const doc = input\n  let out: Doc[] = []\n  match (doc) {{\n    \
         .Editing(draft, _) => {{\n      out.push(.Saved(draft))\n    }}\n    _ => {{}}\n  }}\n  \
         out.push(doc)\n  return out\n}}\n\
         export fn main() {{\n  print(size(.Empty))\n  print(both(.Empty))\n}}\n"
    ));
    assert!(!code.contains("switch consume"), "{code}");
}

#[test]
fn a_part_that_only_a_guard_reads_keeps_its_name() {
    let code = swift(
        "enum Shape { Many(parts: string[], k: int), None }\n\
         fn keep(&all: string[][], shape: Shape, n: int) {\n  match (shape) {\n    .Many(parts, k) => {\n      \
         all.push(parts)\n      match (n) {\n        1 if (k > 1) => { print(1) }\n        _ => { print(2) }\n      }\n    \
         }\n    .None => {}\n  }\n}\n\
         export fn main() {\n  let all: string[][] = []\n  keep(&all, .Many([\"a\"], 2), 1)\n  print(all)\n}\n",
    );
    has(&code, "switch consume shape {");
    has(&code, "case .many(parts: let parts, k: let k):");
    has(&code, "where k > 1");
}

const REDUCER: &str = "enum Action { Add(by: int), Name(text: string) }\n\
     type State = { names: string[], total: int }\n\
     fn apply(&state: State, action: Action) {\n  match (action) {\n    .Add(by) => {\n      state.total += by\n    }\n    \
     .Name(text) => {\n      state.names[0] = text\n    }\n  }\n}\n";

#[test]
fn the_new_argument_of_a_lone_call_moves_into_the_match() {
    let code = swift(&format!(
        "{REDUCER}export fn main() {{\n  let state: State = {{ names: [\"\"], total: 0 }}\n  \
         for (const i of 0..<9) {{\n    apply(&state, i == 3 ? .Name(\"a\") : .Add(i))\n  }}\n  print(state)\n}}\n"
    ));
    has(
        &code,
        "@inline(__always)\nnonisolated private func apply(_ state: inout State, _ action: consuming Action) {",
    );
    has(&code, "switch consume action {");
    has(&code, "case .name(text: let text):");
}

#[test]
fn a_second_call_or_a_kept_argument_leaves_the_parameter_read_only() {
    for calls in [
        "apply(&state, .Add(1))\n  apply(&state, .Add(2))",
        "const action = Action.Name(\"a\")\n  apply(&state, action)\n  print(action)",
    ] {
        let code = swift(&format!(
            "{REDUCER}export fn main() {{\n  let state: State = {{ names: [\"\"], total: 0 }}\n  {calls}\n  print(state)\n}}\n"
        ));
        has(&code, "_ action: Action) {");
        assert!(!code.contains("switch consume"), "{code}");
    }
}

/// The fastest of three Swift builds of a `main` with `count` statements that each make a value and pass it on.
// Only a test reads the clock; the compiler does not.
#[allow(clippy::disallowed_methods, clippy::disallowed_types)]
fn build_time(count: usize) -> std::time::Duration {
    let mut functions = String::new();
    let mut calls = String::new();
    for index in 0..count {
        functions.push_str(&format!(
            "fn f{index}(xs: int[], on: bool): int {{\n  return on ? xs.length : 0\n}}\n"
        ));
        calls.push_str(&format!("  print(f{index}([{index}], true))\n"));
    }
    let source = format!("{functions}export fn main() {{\n{calls}}}\n");
    (0..3)
        .map(|_| {
            let start = std::time::Instant::now();
            assert!(!swift(&source).is_empty());
            start.elapsed()
        })
        .min()
        .expect("three runs")
}

#[test]
fn a_long_function_takes_time_in_proportion_to_its_length() {
    let ratio = build_time(800).as_secs_f64() / build_time(200).as_secs_f64();
    assert!(
        ratio < 8.0,
        "four times the text takes {ratio:.1} times the time"
    );
}
