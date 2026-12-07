//! The human form of a diagnostic (TOOL5). The one module that imports `annotate-snippets`
//! (architecture, section 4.3). Columns count the `char`s of the line from 1 (section 5.7).

use std::ops::Range;
use std::sync::Arc;

use annotate_snippets::{AnnotationKind, Level, Renderer, Snippet};
use canoa_base::{Diagnostic, FileId, Severity, Span};
use canoa_project::Snapshot;

// spec gap: no chapter gives the human form beyond its columns (section 5.7). It is the form of
// `annotate-snippets` without colors: the title with the level and the code, the file with the
// primary span and the labels, a snippet for each other file that a label names, the notes, and
// one `help` line for each fix. An empty line ends each diagnostic.
/// The diagnostics in the human form. The snapshot gives each file its path and text.
pub(crate) fn human(snapshot: &Snapshot, diagnostics: &[(FileId, Diagnostic)]) -> String {
    let renderer = Renderer::plain();
    let mut out = String::new();
    for (file, diagnostic) in diagnostics {
        out.push_str(&one(&renderer, snapshot, *file, diagnostic));
        out.push_str("\n\n");
    }
    out
}

fn one(renderer: &Renderer, snapshot: &Snapshot, file: FileId, diagnostic: &Diagnostic) -> String {
    let mut files = vec![file];
    for label in &diagnostic.labels {
        if !files.contains(&label.file) {
            files.push(label.file);
        }
    }
    let texts: Vec<Arc<str>> = files.iter().map(|&file| snapshot.text(file)).collect();
    let snippets = files.iter().zip(&texts).map(|(&at, text)| {
        let primary =
            (at == file).then(|| AnnotationKind::Primary.span(range(text, diagnostic.span)));
        let labels = diagnostic.labels.iter().filter(|label| label.file == at);
        let labels = labels.map(|label| {
            AnnotationKind::Context
                .span(range(text, label.span))
                .label(&*label.message)
        });
        Snippet::source(&**text)
            .path(snapshot.path(at))
            .annotations(primary.into_iter().chain(labels))
    });
    let level = match diagnostic.severity {
        Severity::Error => Level::ERROR,
        Severity::Warning => Level::WARNING,
        Severity::Hint => Level::HELP.with_name("hint"),
    };
    let notes = diagnostic
        .notes
        .iter()
        .map(|note| Level::NOTE.message(&**note));
    let fixes = diagnostic
        .fixes
        .iter()
        .map(|fix| Level::HELP.message(&*fix.title));
    let group = level
        .primary_title(&*diagnostic.message)
        .id(diagnostic.code.to_string())
        .elements(snippets)
        .elements(notes.chain(fixes));
    renderer.render(&[group])
}

/// The span inside the text and on `char` boundaries, so no span makes the renderer panic.
fn range(text: &str, span: Span) -> Range<usize> {
    let start = text.floor_char_boundary(span.start as usize);
    let end = text.ceil_char_boundary((span.end as usize).max(start));
    start..end
}

#[cfg(test)]
mod tests {
    use canoa_base::{Code, Fix, Label};
    use canoa_project::Workspace;
    use expect_test::expect;

    use super::*;

    #[test]
    fn the_human_form_shows_the_spans_labels_notes_and_fixes() {
        let mut workspace = Workspace::new(1);
        let root = workspace.set_text(
            "canoa.json",
            Arc::from("{\n  \"targets\": {},\n  \"x\": 1\n}\n"),
        );
        let main = workspace.set_text(
            "src/main.cn",
            Arc::from("fn main() {\n  let é = 1\n  é\n}\n"),
        );
        let util = workspace.set_text("src/util.cn", Arc::from("export fn f() {}\n"));
        let snapshot = workspace.snapshot();
        let unknown = Diagnostic {
            notes: vec![
                "The keys here are `name`, `src`, `main`, `dependencies` and `targets`.".into(),
            ],
            ..Diagnostic::new(Code(5002), Span::new(21, 24), "Unknown key `x`.")
        };
        let mut unused = Diagnostic::new(Code(2902), Span::new(18, 20), "`é` is never read.");
        unused.labels.push(Label {
            file: main,
            span: Span::new(27, 29),
            message: "this is no read".into(),
        });
        unused.labels.push(Label {
            file: util,
            span: Span::new(10, 11),
            message: "see `f`".into(),
        });
        unused.fixes.push(Fix {
            title: "Remove the variable".into(),
            edits: Vec::new(),
            safe: true,
        });
        // A span inside a `char` and past the end of the text.
        let panic = Diagnostic::new(
            Code(1),
            Span::new(19, 99),
            "The compiler panicked in `check`: boom",
        );
        let out = human(&snapshot, &[(root, unknown), (main, unused), (main, panic)]);
        expect![[r#"
            error[CN5002]: Unknown key `x`.
             --> canoa.json:3:3
              |
            3 |   "x": 1
              |   ^^^
              |
              = note: The keys here are `name`, `src`, `main`, `dependencies` and `targets`.

            warning[CN2902]: `é` is never read.
             --> src/main.cn:2:7
              |
            2 |   let é = 1
              |       ^
            3 |   é
              |   - this is no read
              |
             ::: src/util.cn:1:11
              |
            1 | export fn f() {}
              |           - see `f`
              |
              = help: Remove the variable

            error[CN0001]: The compiler panicked in `check`: boom
             --> src/main.cn:2:7
              |
            2 |     let é = 1
              |  _______^
            3 | |   é
            4 | | }
              | |__^

        "#]]
        .assert_eq(&out);
    }

    #[test]
    fn a_hint_and_an_empty_file_render() {
        let mut workspace = Workspace::new(1);
        let empty = workspace.set_text("src/empty.cn", Arc::from(""));
        let snapshot = workspace.snapshot();
        let hint = Diagnostic {
            severity: Severity::Hint,
            ..Diagnostic::new(Code(2902), Span::new(0, 0), "A hint.")
        };
        expect![[r#"
            hint[CN2902]: A hint.
             --> src/empty.cn:1:1
              |
            1 |
              | ^

        "#]]
        .assert_eq(&human(&snapshot, &[(empty, hint)]));
    }
}
