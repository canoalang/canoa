//! The human form of a diagnostic (TOOL5). The one module that imports `annotate-snippets`
//! (architecture, section 4.3). Columns count the `char`s of the line from 1 (section 5.7).

use std::ops::Range;
use std::sync::Arc;

use annotate_snippets::{AnnotationKind, Level, Renderer, Snippet};
use canoa_base::{Diagnostic, FileId, Severity, Span};
use canoa_project::Snapshot;

/// The diagnostics in the human form. The snapshot gives each file its path and text.
pub(crate) fn human(snapshot: &Snapshot, diagnostics: &[(FileId, Diagnostic)]) -> String {
    human_colored(snapshot, diagnostics, false)
}

pub(crate) fn human_colored(
    snapshot: &Snapshot,
    diagnostics: &[(FileId, Diagnostic)],
    colored: bool,
) -> String {
    let renderer = if colored {
        Renderer::styled()
    } else {
        Renderer::plain()
    };
    let mut out = String::new();
    for (file, diagnostic) in diagnostics {
        out.push_str(&one(&renderer, snapshot, *file, diagnostic));
        out.push_str("\n\n");
    }
    out
}

fn one(renderer: &Renderer, snapshot: &Snapshot, file: FileId, diagnostic: &Diagnostic) -> String {
    let text = snapshot.text(file);
    render_one(
        renderer,
        snapshot,
        Some(file),
        snapshot.path(file),
        &text,
        diagnostic,
    )
}

pub(crate) fn native(
    snapshot: &Snapshot,
    path: &str,
    text: &str,
    d: &Diagnostic,
    colored: bool,
) -> String {
    let renderer = if colored {
        Renderer::styled()
    } else {
        Renderer::plain()
    };
    render_one(&renderer, snapshot, None, path, text, d) + "\n"
}

fn render_one(
    renderer: &Renderer,
    snapshot: &Snapshot,
    file: Option<FileId>,
    path: &str,
    text: &str,
    diagnostic: &Diagnostic,
) -> String {
    let mut files = Vec::new();
    for label in &diagnostic.labels {
        if Some(label.file) != file && !files.contains(&label.file) {
            files.push(label.file);
        }
    }
    let texts: Vec<Arc<str>> = files.iter().map(|&file| snapshot.text(file)).collect();
    let primary = Snippet::source(text)
        .path(path)
        .annotation(AnnotationKind::Primary.span(range(text, diagnostic.span)))
        .annotations(
            diagnostic
                .labels
                .iter()
                .filter(|label| Some(label.file) == file)
                .map(|label| {
                    AnnotationKind::Context
                        .span(range(text, label.span))
                        .label(&*label.message)
                }),
        );
    let snippets = std::iter::once(primary).chain(files.iter().zip(&texts).map(|(&at, text)| {
        let labels = diagnostic
            .labels
            .iter()
            .filter(|label| label.file == at)
            .map(|label| {
                AnnotationKind::Context
                    .span(range(text, label.span))
                    .label(&*label.message)
            });
        Snippet::source(&**text)
            .path(snapshot.path(at))
            .annotations(labels)
    }));
    let level = match diagnostic.severity {
        Severity::Error => Level::ERROR,
        Severity::Warning => Level::WARNING,
        Severity::Hint => Level::HELP.with_name("hint"),
    };
    let notes = diagnostic
        .notes
        .iter()
        .map(|note| Level::NOTE.message(&**note));
    let fix_titles: Vec<_> = diagnostic
        .fixes
        .iter()
        .map(|f| {
            format!(
                "{}{}",
                f.title,
                if f.safe {
                    " (canoa fix applies it)"
                } else {
                    ""
                }
            )
        })
        .collect();
    let fixes = fix_titles.iter().map(|title| Level::HELP.message(&**title));
    let group = level
        .primary_title(&*diagnostic.message)
        .id(diagnostic.code.to_string())
        .elements(snippets)
        .elements(notes.chain(fixes));
    renderer.render(&[group])
}

pub(crate) fn diagnostic(snapshot: &Snapshot, file: FileId, d: &Diagnostic) -> String {
    one(&Renderer::plain(), snapshot, file, d) + "\n"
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
            ..Diagnostic::new(Code(5003), Span::new(21, 24), "Unknown key `x`.")
        };
        let mut unused = Diagnostic::new(Code(9004), Span::new(18, 20), "`é` is never read.");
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
            error[CN5003]: Unknown key `x`.
             --> canoa.json:3:3
              |
            3 |   "x": 1
              |   ^^^
              |
              = note: The keys here are `name`, `src`, `main`, `dependencies` and `targets`.

            warning[CN9004]: `é` is never read.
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
              = help: Remove the variable (canoa fix applies it)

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
            ..Diagnostic::new(Code(3103), Span::new(0, 0), "A hint.")
        };
        expect![[r#"
            hint[CN3103]: A hint.
             --> src/empty.cn:1:1
              |
            1 |
              | ^

        "#]]
        .assert_eq(&human(&snapshot, &[(empty, hint)]));
    }
    #[test]
    fn human_columns_count_scalars_after_an_astral_character() {
        let text = "const s = \"😀\"; missing\n";
        let start = text.find("missing").unwrap();
        let column = text[..start].chars().count() + 1;
        let mut workspace = Workspace::new(1);
        let file = workspace.set_text("src/main.cn", Arc::from(text));
        let snapshot = workspace.snapshot();
        let d = Diagnostic::new(
            Code(2003),
            Span::new(start as u32, start as u32 + 7),
            "Cannot find `missing`.",
        );
        let rendered = diagnostic(&snapshot, file, &d);
        assert!(
            rendered.contains(&format!("src/main.cn:1:{column}")),
            "{rendered}"
        );
        assert!(rendered.ends_with('\n'));
        assert!(!rendered.contains('\u{1b}'));
    }
}
