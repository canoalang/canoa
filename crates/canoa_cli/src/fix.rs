//! Safe-fix rounds of CD-tsforms-8. All disk operations stay in the host layer.

use super::*;
use canoa_base::TextEdit;
use std::collections::{BTreeMap, HashSet};

pub(super) fn execute(
    workspace: &mut Workspace,
    root: &Path,
    cwd: &Path,
    operands: &[PathBuf],
    report: &mut Report,
) -> Result<(), Failure> {
    let mut selected = None;
    let mut changed = HashSet::new();
    for round in 0..=16 {
        let clock = Stopwatch::start();
        let snapshot = workspace.snapshot();
        let built = snapshot.build(&Request {
            files: Files::All,
            goal: Goal::Check,
            options: BuildOptions {
                debug: true,
                ownership: true,
                facts: canoa_project::FactsMode::Inferred,
                probe: false,
            },
        });
        report.timings.push(("check".into(), clock.elapsed()));
        report.snapshot = Some(snapshot.clone());
        report.diagnostics = built.diagnostics;
        if selected.is_none() {
            let source = normalize(&root.join(&*snapshot.project().packages[0].source));
            let eligible: HashSet<_> = built
                .files
                .iter()
                .filter_map(|result| {
                    let path = snapshot.path(result.file);
                    normalize(&root.join(path))
                        .starts_with(&source)
                        .then_some(result.file)
                })
                .collect();
            let mut files = HashSet::new();
            for operand in operands {
                let path = normalize(&cwd.join(operand));
                let file = snapshot
                    .file(&workspace_path(root, &path))
                    .filter(|id| eligible.contains(id));
                let Some(file) = file else {
                    return Err(Failure {
                        kind: "usage",
                        message: format!(
                            "`{}` must be a .cn or .canoa source file of the root package.",
                            operand.display()
                        ),
                    });
                };
                files.insert(file);
            }
            selected = Some(if operands.is_empty() { eligible } else { files });
        }
        if round == 16 {
            break;
        }
        snapshot.sort_diagnostics(&mut report.diagnostics);
        let plans = plan(
            &snapshot,
            &report.diagnostics,
            selected.as_ref().expect("selected files"),
        )
        .map_err(|message| Failure {
            kind: "internal",
            message,
        })?;
        if plans.is_empty() {
            break;
        }
        let clock = Stopwatch::start();
        for (file, text, count) in plans {
            let path = snapshot.path(file);
            if canoa_host::replace_source(&root.join(path), &snapshot.text(file), &text)
                .map_err(|error| error.to_string())?
            {
                changed.insert(file);
                report.fixed += count;
                report.written = changed.len();
            }
            workspace.set_text(path, Arc::from(text));
        }
        report.timings.push(("fix".into(), clock.elapsed()));
    }
    Ok(())
}

/// Diagnostics arrive in TOOL12 order; stable sorting preserves that order on ties.
fn plan(
    snapshot: &Snapshot,
    diagnostics: &[(FileId, Diagnostic)],
    selected: &HashSet<FileId>,
) -> Result<Vec<(FileId, String, usize)>, String> {
    let mut fixes: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for (file, diagnostic) in diagnostics {
        if selected.contains(file) {
            for fix in diagnostic
                .fixes
                .iter()
                .filter(|fix| fix.safe && !fix.edits.is_empty())
            {
                fixes.entry(*file).or_default().push(fix);
            }
        }
    }
    let mut plans = Vec::new();
    for (file, mut fixes) in fixes {
        let original = snapshot.text(file);
        fixes.sort_by_key(|fix| fix.edits.iter().map(|edit| edit.span.start).min());
        let mut edits: Vec<&TextEdit> = Vec::new();
        let mut count = 0;
        for fix in fixes {
            for (index, edit) in fix.edits.iter().enumerate() {
                let start = edit.span.start as usize;
                let end = edit.span.end as usize;
                if edit.file != file
                    || start > end
                    || end > original.len()
                    || !original.is_char_boundary(start)
                    || !original.is_char_boundary(end)
                    || fix.edits[..index].iter().any(|other| edit.conflicts(other))
                {
                    return Err(format!("Invalid safe fix in `{}`.", snapshot.path(file)));
                }
            }
            if fix
                .edits
                .iter()
                .any(|edit| edits.iter().any(|taken| edit.conflicts(taken)))
            {
                continue;
            }
            edits.extend(&fix.edits);
            count += 1;
        }
        edits.sort_by_key(|edit| std::cmp::Reverse(edit.span.start));
        let mut text = original.to_string();
        for edit in edits {
            text.replace_range(edit.span.start as usize..edit.span.end as usize, &edit.text);
        }
        if text != *original {
            plans.push((file, text, count));
        }
    }
    plans.sort_by(|a, b| snapshot.path(a.0).cmp(snapshot.path(b.0)));
    Ok(plans)
}

#[cfg(test)]
mod tests {
    use super::*;
    use canoa_base::{Fix, Span};

    fn diagnostic(file: FileId, spans: &[(u32, u32, &str)], safe: bool) -> Diagnostic {
        let mut diagnostic = Diagnostic::new(Code(1504), Span::new(0, 0), "test fix");
        diagnostic.fixes.push(Fix {
            title: "test fix".into(),
            safe,
            edits: spans
                .iter()
                .map(|&(start, end, text)| TextEdit {
                    file,
                    span: Span { start, end },
                    text: text.into(),
                })
                .collect(),
        });
        diagnostic
    }

    #[test]
    fn selection_orders_fixes_by_first_edit_and_skips_whole_conflicting_fixes() {
        let mut workspace = Workspace::new(1);
        let file = workspace.set_text("src/main.cn", Arc::from("abcdef"));
        let snapshot = workspace.snapshot();
        let diagnostics = vec![
            (
                file,
                diagnostic(file, &[(2, 4, "later"), (5, 6, "must not apply")], true),
            ),
            (file, diagnostic(file, &[(1, 3, "B")], true)),
            (file, diagnostic(file, &[(1, 1, "same start")], true)),
            (file, diagnostic(file, &[(3, 3, "!")], true)),
            (file, diagnostic(file, &[(4, 5, "unsafe")], false)),
        ];
        let plans = plan(&snapshot, &diagnostics, &HashSet::from([file])).unwrap();
        assert_eq!(plans, [(file, "aB!def".into(), 2)]);
        assert!(
            plan(&snapshot, &diagnostics, &HashSet::new())
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn invalid_or_cross_file_safe_edits_are_rejected_before_writing() {
        let mut workspace = Workspace::new(1);
        let file = workspace.set_text("src/main.cn", Arc::from("éabc"));
        let snapshot = workspace.snapshot();
        for spans in [
            vec![(1, 2, "x")],
            vec![(3, 2, "x")],
            vec![(0, 99, "x")],
            vec![(0, 2, "x"), (0, 0, "y")],
        ] {
            assert!(
                plan(
                    &snapshot,
                    &[(file, diagnostic(file, &spans, true))],
                    &HashSet::from([file])
                )
                .is_err()
            );
        }
        let other = diagnostic(FileId(file.0 + 1), &[(0, 2, "x")], true);
        assert!(plan(&snapshot, &[(file, other)], &HashSet::from([file])).is_err());
        let valid = diagnostic(file, &[(0, 2, "😀"), (5, 5, "!")], true);
        assert_eq!(
            plan(&snapshot, &[(file, valid)], &HashSet::from([file])).unwrap(),
            [(file, "😀abc!".into(), 1)]
        );
    }
}
