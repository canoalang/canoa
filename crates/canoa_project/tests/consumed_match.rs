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
