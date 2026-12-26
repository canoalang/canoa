//! The fixes of a name that the compiler does not find: its import, or the name that was meant (editors and LSP,
//! section 3.9, rule 1).
use super::*;
use canoa_base::Fix;

/// The fixes of `diagnostic`: they come from the names that completion offers at its place.
pub fn missing_name_fixes(
    snapshot: &Snapshot,
    built: &Built,
    file: &FileResult,
    diagnostic: &Diagnostic,
) -> Vec<Fix> {
    let unknown = [
        "unknown-name",
        "unknown-type",
        "unknown-member",
        "unknown-variant",
        "unknown-field",
    ];
    // A TypeScript form has the code of the unknown name and fixes of its own.
    if !unknown.contains(&canoa_base::code_info(diagnostic.code).name)
        || !diagnostic.fixes.is_empty()
    {
        return Vec::new();
    }
    let word = word_range(&file.parse, diagnostic.span.end);
    if word.is_empty() {
        return Vec::new();
    }
    let edit = |span: Span, text: String| TextEdit {
        file: file.file,
        span,
        text,
    };
    let text = &file.hir.text;
    let items = completion(snapshot, built, file, word.end).items;
    let mut fixes = Vec::new();
    let mut near = Vec::new();
    for item in &items {
        let Some(written) = text.get(item.edit.start as usize..item.edit.end as usize) else {
            continue;
        };
        if let Some(import) = &item.import {
            if item.label == written {
                fixes.push(Fix {
                    title: format!("Import `{written}` from \"{}\"", import.from),
                    edits: vec![edit(Span::new(import.at, import.at), import.text.clone())],
                    safe: false,
                });
            }
        } else if item.kind != CompletionKind::Keyword && item.label != written {
            let (from, to) = (written.trim_matches('.'), item.label.trim_matches('.'));
            if let Some(distance) = canoa_check::name_distance(from, to) {
                near.push((distance, item));
            }
        }
    }
    if fixes.is_empty() {
        near.sort_by_key(|(distance, _)| *distance);
        fixes.extend(near.into_iter().take(3).map(|(_, item)| Fix {
            title: format!("Change to `{}`", item.label),
            edits: vec![edit(item.edit, item.label.clone())],
            safe: false,
        }));
    }
    fixes
}
