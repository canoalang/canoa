//! Code action conversion; safe-fix rounds reuse the CLI's pure planner.
use crate::{Server, build, offset, range};
use canoa_base::{FileId, Span};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;
impl Server {
    pub(crate) fn code_actions(&mut self, path: &str, file: FileId, params: &Value) -> Value {
        let snapshot = self.workspace.snapshot();
        if self.loose || !snapshot.source_files().contains(&file) {
            return json!([]);
        }
        let text = snapshot.text(file);
        let Some(start) = offset(&text, &params["range"]["start"], self.encoding) else {
            return json!([]);
        };
        let Some(end) = offset(&text, &params["range"]["end"], self.encoding) else {
            return json!([]);
        };
        if start > end {
            return json!([]);
        }
        let built = build(&snapshot);
        let mut actions = Vec::new();
        let passes = |kind: &str| {
            params["context"]["only"].as_array().is_none_or(|only| {
                only.iter().filter_map(Value::as_str).any(|entry| {
                    kind == entry
                        || kind
                            .strip_prefix(entry)
                            .is_some_and(|tail| tail.starts_with('.'))
                })
            })
        };
        if passes("quickfix") {
            let converted = self.file_diagnostics(&snapshot, &built, file);
            let selected = Span::new(start, end);
            let mut fixes: Vec<_> = canoa_ide::code_actions(&built.diagnostics, file, selected)
                .into_iter()
                .map(|(diagnostic, fix)| (diagnostic, fix.clone(), fix.safe))
                .collect();
            if let Some(result) = built.files.iter().find(|result| result.file == file) {
                for (_, diagnostic) in built.diagnostics.iter().filter(|(id, diagnostic)| {
                    *id == file && diagnostic.span.start <= end && start <= diagnostic.span.end
                }) {
                    let found =
                        canoa_ide::missing_name_fixes(&snapshot, &built, result, diagnostic);
                    let only = found.len() == 1;
                    fixes.extend(found.into_iter().map(|fix| (diagnostic, fix, only)));
                }
            }
            for (diagnostic, fix, preferred) in fixes {
                let mut changes: BTreeMap<String, Vec<Value>> = BTreeMap::new();
                for edit in &fix.edits {
                    changes.entry(self.uri(snapshot.path(edit.file))).or_default().push(json!({"range":range(&snapshot.text(edit.file),edit.span,self.encoding),"newText":edit.text}));
                }
                let diagnostics: Vec<_> = converted
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|value| {
                        value["code"] == diagnostic.code.to_string()
                            && value["range"] == range(&text, diagnostic.span, self.encoding)
                    })
                    .cloned()
                    .collect();
                actions.push(json!({"title":fix.title,"kind":"quickfix","diagnostics":diagnostics,"isPreferred":preferred,"edit":{"changes":changes}}));
            }
        }
        if passes("source.fixAll.canoa")
            && built
                .diagnostics
                .iter()
                .filter(|(id, _)| *id == file)
                .flat_map(|(_, d)| &d.fixes)
                .any(|fix| fix.safe)
        {
            let mut fork = self.workspace.fork();
            let selected = HashSet::from([file]);
            for _ in 0..16 {
                let current = fork.snapshot();
                let mut diagnostics = build(&current).diagnostics;
                for (_, d) in &mut diagnostics {
                    d.fixes
                        .retain(|fix| fix.edits.iter().all(|edit| edit.file == file));
                }
                let Ok(plans) = canoa_ide::fix_plans(&current, &diagnostics, &selected) else {
                    break;
                };
                if plans.is_empty() {
                    break;
                }
                for (file, text, _) in plans {
                    fork.set_text(current.path(file), Arc::from(text));
                }
            }
            let final_text = fork.snapshot().text(file);
            if let Some((span, new_text)) = canoa_ide::minimal_edit(&text, &final_text) {
                let mut changes = BTreeMap::new();
                changes.insert(
                    self.uri(path),
                    vec![json!({"range":range(&text,span,self.encoding),"newText":new_text})],
                );
                actions.push(json!({"title":"Apply all safe fixes","kind":"source.fixAll.canoa","edit":{"changes":changes}}));
            }
        }
        json!(actions)
    }
}
