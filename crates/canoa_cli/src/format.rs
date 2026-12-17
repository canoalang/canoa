//! Syntax-only CLI formatting; no compiler checks or generated files.

use super::*;
use std::collections::HashSet;

pub(super) fn execute(
    snapshot: &Snapshot,
    root: &Path,
    cwd: &Path,
    operands: &[PathBuf],
    check: bool,
    report: &mut Report,
) -> Result<(), Failure> {
    let mut selected = HashSet::new();
    for operand in operands {
        let path = normalize(&cwd.join(operand));
        let file = snapshot.file(&workspace_path(root, &path)).filter(|file| {
            snapshot.source_files().contains(file) && snapshot.package_index(*file) == Some(0)
        });
        let Some(file) = file else {
            return Err(Failure {
                kind: "usage",
                message: format!(
                    "`{}` must be a .cn or .canoa source file of the root package.",
                    operand.display()
                ),
            });
        };
        selected.insert(file);
    }
    let clock = Stopwatch::start();
    for &file in snapshot
        .source_files()
        .iter()
        .filter(|&&file| snapshot.package_index(file) == Some(0))
    {
        if !operands.is_empty() && !selected.contains(&file) {
            continue;
        }
        report.diagnostics.extend(
            snapshot
                .syntax_diagnostics(file)
                .into_iter()
                .map(|diagnostic| (file, diagnostic)),
        );
        let Some(parse) = snapshot.parse(file) else {
            continue;
        };
        let text = snapshot.text(file);
        let path = snapshot.path(file);
        let Some(formatted) = canoa_fmt::format(&text, &parse) else {
            continue;
        };
        if formatted == *text {
            continue;
        }
        if check {
            report.notes.push((None, format!("would reformat {path}")));
        } else if canoa_host::replace_source(&root.join(path), &text, &formatted)
            .map_err(|error| error.to_string())?
        {
            report.written += 1;
        }
        report.format_changes += 1;
    }
    report.timings.push(("format".into(), clock.elapsed()));
    Ok(())
}
