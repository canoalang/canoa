//! The answers about a whole project: its symbols, its diagnostics and the imports of a file that moves (editors and
//! LSP, sections 3.2, 3.17 and 3.18).
use super::*;
use std::collections::{HashMap, HashSet};

/// The most symbols that one answer has.
const SYMBOLS: usize = 1000;

impl Server {
    /// The symbols whose names have the letters of `query` in their order.
    pub(crate) fn workspace_symbols(&mut self, query: &str) -> Vec<Value> {
        let snapshot = self.workspace.snapshot();
        let query = query.to_lowercase();
        let mut found = Vec::new();
        for result in &build(&snapshot).files {
            let path = snapshot.path(result.file);
            let lines = &result.hir.lines;
            let text = &result.hir.text;
            let module = path.rsplit_once('.').map_or(path, |(module, _)| module);
            let mut stack: Vec<_> = canoa_ide::symbols(result)
                .into_iter()
                .map(|symbol| (symbol, module.to_owned()))
                .collect();
            while let Some((symbol, container)) = stack.pop() {
                if canoa_ide::matches_word(&symbol.name, &query) {
                    let place = |at| {
                        let at = lines.line_col(text, at, self.encoding);
                        json!({"line":at.line,"character":at.col})
                    };
                    let start = symbol.name.to_lowercase().starts_with(&query);
                    let range = json!({"start":place(symbol.selection.start),"end":place(symbol.selection.end)});
                    let value = json!({"name":symbol.name,"kind":symbol.kind,"containerName":container,"location":{"uri":self.uri(path),"range":range}});
                    found.push(((!start, symbol.name.clone(), path.to_owned()), value));
                }
                let name = symbol.name;
                stack.extend(
                    symbol
                        .children
                        .into_iter()
                        .map(|child| (child, name.clone())),
                );
            }
        }
        found.sort_by(|a, b| a.0.cmp(&b.0));
        // The tests of a project are a whole list for the Test Explorer (section 6.11).
        if !query.starts_with("test \"") {
            found.truncate(SYMBOLS);
        }
        found.into_iter().map(|(_, value)| value).collect()
    }

    /// The report of one file for a client that has the report `previous`.
    pub(crate) fn diagnostic_report(
        &mut self,
        snapshot: &Snapshot,
        built: &Built,
        file: canoa_base::FileId,
        previous: &Value,
    ) -> Value {
        let items = self.file_diagnostics(snapshot, built, file);
        let state = self
            .diagnostic_results
            .entry(snapshot.path(file).to_owned())
            .or_insert((0, Value::Null));
        if state.1 != items {
            state.0 += 1;
            state.1 = items.clone();
        }
        let result_id = format!("{}{}", self.result_prefix, state.0);
        if *previous == result_id {
            json!({"kind":"unchanged","resultId":result_id})
        } else {
            json!({"kind":"full","resultId":result_id,"items":items})
        }
    }

    /// The reports of the files that have a diagnostic or had one in `previous`, without those of `seen`. With `own` only
    /// the files of the root package.
    pub(crate) fn workspace_diagnostics(
        &mut self,
        previous: &HashMap<String, Value>,
        seen: &mut HashSet<String>,
        own: bool,
    ) -> Vec<Value> {
        let snapshot = self.workspace.snapshot();
        let built = build(&snapshot);
        let tiers = self.tier2.iter().chain(self.stage_b.iter());
        let current = tiers.filter(|(tier, _)| Arc::ptr_eq(tier, &snapshot));
        let mut files: BTreeSet<_> = (current.flat_map(|(_, found)| found))
            .chain(&built.diagnostics)
            .map(|(file, _)| *file)
            .filter(|file| !file.is_declaration())
            .collect();
        let had = previous.keys().filter_map(|uri| self.path(uri));
        files.extend(had.filter_map(|path| snapshot.file(&path)));
        let mut reports = Vec::new();
        for file in files {
            if own && snapshot.package_index(file).is_some_and(|index| index > 0) {
                continue;
            }
            let path = snapshot.path(file).to_owned();
            let uri = self.uri(&path);
            if !seen.insert(uri.clone()) {
                continue;
            }
            let previous = previous.get(&uri).unwrap_or(&Value::Null);
            let mut report = self.diagnostic_report(&snapshot, &built, file, previous);
            report["uri"] = json!(uri);
            report["version"] = json!(self.open.get(&path));
            reports.push(report);
        }
        reports
    }

    /// The path of a URI that this project may not know: a folder, or a file that comes.
    fn moved_path(&self, uri: &str) -> Option<String> {
        let root = session::file_path(&self.root)?;
        Some(session::relative(&root, &session::file_path(uri)?))
    }

    /// The `WorkspaceEdit` that keeps the imports when the client moves `files`, pairs of the old and the new URI.
    pub(crate) fn move_files(&mut self, files: &[(String, String)]) -> Value {
        let snapshot = self.workspace.snapshot();
        let moves: Vec<_> = (files.iter())
            .filter_map(|(old, new)| Some((self.moved_path(old)?, self.moved_path(new)?)))
            .collect();
        let edits = canoa_ide::move_imports(&snapshot, &|path| {
            moves.iter().find_map(|(old, new)| {
                let rest = path.strip_prefix(old.as_str())?;
                (rest.is_empty() || rest.starts_with('/')).then(|| format!("{new}{rest}"))
            })
        });
        let mut files: BTreeMap<_, Vec<Value>> = BTreeMap::new();
        for edit in edits {
            let range = range(&snapshot.text(edit.file), edit.span, self.encoding);
            files
                .entry(snapshot.path(edit.file).to_owned())
                .or_default()
                .push(json!({"range":range,"newText":edit.text}));
        }
        self.workspace_edit(files.into_iter())
    }
}
