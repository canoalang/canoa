//! The answers that read the meaning of names: references, rename, semantic tokens and inlay hints (editors and
//! LSP, sections 3.10 to 3.12).
use super::*;
use canoa_base::TextEdit;
use canoa_project::FileResult;

/// `RequestFailed` of LSP 3.17: the request was correct and its message says why it has no result.
pub(crate) const REQUEST_FAILED: i32 = -32803;

/// The parts of `initialize` that these answers read.
#[derive(Clone, Copy, Default)]
pub(crate) struct Client {
    prepare_rename: bool,
    document_changes: bool,
    hint_refresh: bool,
    token_refresh: bool,
}
impl Client {
    pub fn new(capabilities: &Value) -> Client {
        let has = |path: &str| capabilities.pointer(path) == Some(&Value::Bool(true));
        Client {
            prepare_rename: has("/textDocument/rename/prepareSupport"),
            document_changes: has("/workspace/workspaceEdit/documentChanges"),
            hint_refresh: has("/workspace/inlayHint/refreshSupport"),
            token_refresh: has("/workspace/semanticTokens/refreshSupport"),
        }
    }
    /// The entries of the server capabilities.
    pub fn provide(self, capabilities: &mut Value) {
        capabilities["referencesProvider"] = json!(true);
        capabilities["documentHighlightProvider"] = json!(true);
        // `RenameOptions` is only for a client that knows `prepareRename` (LSP 3.17).
        capabilities["renameProvider"] = if self.prepare_rename {
            json!({"prepareProvider":true})
        } else {
            json!(true)
        };
        capabilities["semanticTokensProvider"] = json!({"legend":{"tokenTypes":canoa_ide::TOKEN_TYPES,"tokenModifiers":canoa_ide::TOKEN_MODIFIERS},"full":true});
        capabilities["inlayHintProvider"] = json!(true);
        capabilities["typeDefinitionProvider"] = json!(true);
        capabilities["foldingRangeProvider"] = json!(true);
        capabilities["selectionRangeProvider"] = json!(true);
        capabilities["workspaceSymbolProvider"] = json!(true);
        // A folder that moves takes its modules with it, and a module can import a file of TypeScript.
        capabilities["workspace"] = json!({"fileOperations":{"willRename":{"filters":[
            {"scheme":"file","pattern":{"glob":"**/*.{cn,canoa,ts,tsx,mts,cts,js,jsx,mjs,cjs}","matches":"file"}},
            {"scheme":"file","pattern":{"glob":"**","matches":"folder"}}]}}});
    }
}

// These answers hold many places of one file, so they read the line index that the build has.
fn place(file: &FileResult, byte: u32, encoding: Encoding) -> Value {
    let at = file.hir.lines.line_col(&file.hir.text, byte, encoding);
    json!({"line":at.line,"character":at.col})
}
fn span_range(file: &FileResult, span: Span, encoding: Encoding) -> Value {
    json!({"start":place(file, span.start, encoding),"end":place(file, span.end, encoding)})
}

/// Adds the answer of another root package to `messages`: its places and edits that are not there yet, or its
/// error, because an edit that breaks a project that uses the package is no rename.
pub(crate) fn merge(messages: &mut Vec<Value>, answer: Vec<Value>) {
    let ([mine], [other]) = (&mut messages[..], &answer[..]) else {
        return;
    };
    if mine.get("error").is_some() {
        return;
    }
    if other.get("error").is_some() {
        *messages = answer;
        return;
    }
    let add = |mine: &mut Value, other: &Value| {
        if let (Some(mine), Some(other)) = (mine.as_array_mut(), other.as_array()) {
            for value in other {
                if !mine.contains(value) {
                    mine.push(value.clone());
                }
            }
        }
    };
    let (mine, other) = (&mut mine["result"], &other["result"]);
    if mine.is_array() {
        add(mine, other);
    } else if let Some(changes) = other["changes"].as_object() {
        for (uri, edits) in changes {
            let known = &mut mine["changes"][uri];
            if known.is_null() {
                *known = json!([]);
            }
            add(known, edits);
        }
    } else if let (Some(mine), Some(other)) = (
        mine["documentChanges"].as_array_mut(),
        other["documentChanges"].as_array(),
    ) {
        for change in other {
            match (mine.iter_mut()).find(|mine| mine["textDocument"] == change["textDocument"]) {
                Some(mine) => add(&mut mine["edits"], &change["edits"]),
                None => mine.push(change.clone()),
            }
        }
    }
}

impl Server {
    pub(crate) fn references(
        &self,
        snapshot: &Snapshot,
        built: &Built,
        file: &FileResult,
        offset: u32,
        declarations: bool,
    ) -> Value {
        let found = canoa_ide::references(snapshot, built, file, offset);
        let mut found = found
            .into_iter()
            .filter(|found| declarations || !found.declaration)
            .peekable();
        let mut locations = Vec::new();
        for file in &built.files {
            let uri = self.uri(snapshot.path(file.file));
            while let Some(found) = found.next_if(|found| found.file == file.file) {
                locations
                    .push(json!({"uri":uri,"range":span_range(file, found.span, self.encoding)}));
            }
        }
        json!(locations)
    }

    pub(crate) fn highlights(
        &self,
        snapshot: &Snapshot,
        built: &Built,
        file: &FileResult,
        offset: u32,
    ) -> Value {
        let found = canoa_ide::references(snapshot, built, file, offset);
        json!(
            (found.iter())
                .filter(|found| found.file == file.file)
                .map(|found| json!({"range":span_range(file, found.span, self.encoding)}))
                .collect::<Vec<_>>()
        )
    }

    pub(crate) fn prepare_rename(
        &self,
        snapshot: &Snapshot,
        built: &Built,
        file: &FileResult,
        offset: u32,
    ) -> Result<Value, String> {
        let found = canoa_ide::prepare_rename(snapshot, built, file, offset)?;
        Ok(found.map_or(Value::Null, |(span, text)| {
            json!({"range":span_range(file, span, self.encoding),"placeholder":text})
        }))
    }

    /// The `WorkspaceEdit` with the edits of each path, in the form that the client knows.
    pub(crate) fn workspace_edit(
        &self,
        files: impl Iterator<Item = (String, Vec<Value>)>,
    ) -> Value {
        if self.client.document_changes {
            json!({"documentChanges":files.map(|(path, edits)| json!({"textDocument":{"uri":self.uri(&path),"version":self.open.get(&path)},"edits":edits})).collect::<Vec<_>>()})
        } else {
            json!({"changes":files.map(|(path, edits)| (self.uri(&path), json!(edits))).collect::<serde_json::Map<_, _>>()})
        }
    }

    /// The `WorkspaceEdit` of a rename whose edits keep the meaning of the program.
    pub(crate) fn rename(
        &self,
        snapshot: &Snapshot,
        built: &Built,
        file: &FileResult,
        offset: u32,
        new: &str,
    ) -> Result<Value, String> {
        let edits = canoa_ide::rename(snapshot, built, file, offset, new, self.dependent)?;
        let mut fork = self.workspace.fork();
        let mut files: Vec<(&FileResult, Vec<&TextEdit>)> = Vec::new();
        for file in &built.files {
            let edits: Vec<_> = edits.iter().filter(|edit| edit.file == file.file).collect();
            if edits.is_empty() {
                continue;
            }
            let mut text = file.hir.text.to_string();
            for edit in edits.iter().rev() {
                text.replace_range(edit.span.start as usize..edit.span.end as usize, &edit.text);
            }
            fork.set_text(snapshot.path(file.file), text.into());
            files.push((file, edits));
        }
        let after = fork.snapshot();
        canoa_ide::same_meaning((snapshot, built), (&after, &build(&after)))?;
        let files = files.into_iter().map(|(file, edits)| {
            let path = snapshot.path(file.file);
            let edits: Vec<_> = edits
                .iter()
                .map(|edit| json!({"range":span_range(file, edit.span, self.encoding),"newText":edit.text}))
                .collect();
            (path.to_owned(), edits)
        });
        Ok(self.workspace_edit(files))
    }

    pub(crate) fn semantic_tokens(
        &self,
        snapshot: &Snapshot,
        built: &Built,
        file: &FileResult,
    ) -> Value {
        let mut data = Vec::new();
        let mut last = LineCol { line: 0, col: 0 };
        for token in canoa_ide::semantic_tokens(snapshot, built, file) {
            let at = |byte| (file.hir.lines).line_col(&file.hir.text, byte, self.encoding);
            let (start, end) = (at(token.span.start), at(token.span.end));
            let line = start.line - last.line;
            let col = if line == 0 {
                start.col - last.col
            } else {
                start.col
            };
            data.extend([line, col, end.col - start.col, token.kind, token.modifiers]);
            last = start;
        }
        json!({"data":data})
    }

    pub(crate) fn inlay_hints(
        &self,
        snapshot: &Snapshot,
        built: &Built,
        file: &FileResult,
        range: Span,
    ) -> Value {
        let mut hints: Vec<_> = canoa_ide::hints(snapshot, built, file, range)
            .into_iter()
            .map(|hint| {
                let position = place(file, hint.at, self.encoding);
                if hint.parameter {
                    json!({"position":position,"label":hint.label,"kind":2,"paddingRight":true})
                } else {
                    json!({"position":position,"label":hint.label,"kind":1})
                }
            })
            .collect();
        // The copies come from the tier-2 job, so they appear when it ends.
        let current =
            (self.tier2.as_ref()).is_some_and(|(tier, _)| std::ptr::eq(&**tier, snapshot));
        for copy in self
            .copies
            .iter()
            .filter(|copy| current && copy.file == file.file)
        {
            let start = LineCol {
                line: copy.line - 1,
                col: copy.column_utf16 - 1,
            };
            let text = &file.hir.text;
            let at = file.hir.lines.offset(text, start, Encoding::Utf16);
            if range.start <= at && at <= range.end {
                let mut tooltip = copy.explanation.to_string();
                if !copy.configs.is_empty() {
                    tooltip.push_str(&format!("\n\nOnly in: {}.", copy.configs.join(", ")));
                }
                let position = place(file, at, self.encoding);
                hints.push(json!({"position":position,"label":"copy","paddingRight":true,"tooltip":tooltip}));
            }
        }
        json!(hints)
    }

    /// The requests that make a client ask again for what it shows: the types and the kinds of names of an open
    /// file follow the other files, and the copies come with the end of a tier-2 job.
    pub(crate) fn view_refresh(&mut self) -> Vec<Value> {
        let views = [
            (self.client.hint_refresh, "workspace/inlayHint/refresh"),
            (
                self.client.token_refresh,
                "workspace/semanticTokens/refresh",
            ),
        ];
        (views.into_iter())
            .filter(|(supported, _)| *supported)
            .map(|(_, method)| {
                self.refresh_id += 1;
                json!({"jsonrpc":"2.0","id":self.refresh_name(),"method":method})
            })
            .collect()
    }
}
