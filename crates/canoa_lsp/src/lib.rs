//! Protocol conversion and the language-server lifecycle.
mod actions;
mod engine;
mod foreign;
mod jobs;
mod names;
mod project;
mod service;
mod session;
pub use service::run as run_service;
mod transport;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use canoa_base::{Encoding, LineCol, LineIndex, Severity, Span};
use serde_json::{Value, json};

use canoa_project::{
    BuildOptions, Built, FactsMode, Files, Goal, Request, Snapshot, Target, Workspace,
};
use engine::Ask;

type TierDiagnostics = (
    Arc<Snapshot>,
    Vec<(canoa_base::FileId, canoa_base::Diagnostic)>,
);

pub struct Server {
    pub workspace: Workspace,
    root: String,
    open: BTreeMap<String, i64>,
    disk: BTreeMap<String, Arc<str>>,
    invalid_disk: BTreeSet<String>,
    loose: bool,
    encoding: Encoding,
    initialized: bool,
    shutdown: bool,
    pull_diagnostics: bool,
    refresh_support: bool,
    /// The client shows `labelDetails` of a completion item.
    label_details: bool,
    client: names::Client,
    /// The request is about a file of a package that this one uses: a rename can then change that file (section
    /// 3.10, rule 9).
    dependent: bool,
    refresh_id: u64,
    tier2: Option<TierDiagnostics>,
    /// The copies of the files of `tier2`.
    copies: Vec<canoa_project::CopyEntry>,
    stage_b: Option<TierDiagnostics>,
    diagnostic_results: BTreeMap<String, (u64, Value)>,
    /// What the result ids of this root start with, so that no two roots give the same id.
    pub(crate) result_prefix: String,
    project_message: Option<String>,
    /// The foreign place of the last request, until the session takes it (section 4.6).
    place: Option<foreign::Place>,
    packages: canoa_host::Packages,
    pub exit: Option<u8>,
}
impl Default for Server {
    fn default() -> Self {
        Self {
            workspace: Workspace::new(1),
            root: String::new(),
            open: BTreeMap::new(),
            disk: BTreeMap::new(),
            invalid_disk: BTreeSet::new(),
            loose: false,
            encoding: Encoding::Utf16,
            initialized: false,
            shutdown: false,
            pull_diagnostics: false,
            refresh_support: false,
            label_details: false,
            client: names::Client::default(),
            dependent: false,
            refresh_id: 0,
            tier2: None,
            copies: Vec::new(),
            stage_b: None,
            diagnostic_results: BTreeMap::new(),
            result_prefix: String::new(),
            project_message: None,
            place: None,
            packages: Default::default(),
            exit: None,
        }
    }
}
impl Server {
    pub fn root_uri(&self) -> &str {
        &self.root
    }
    pub fn is_open(&self, path: &str) -> bool {
        self.open.contains_key(path)
    }
    /// Synchronizes saved files without replacing editor-owned buffers.
    pub fn sync_disk(&mut self, files: BTreeMap<String, Arc<str>>) {
        for path in self.disk.keys() {
            if !files.contains_key(path) && !self.is_open(path) {
                self.workspace.remove(path);
            }
        }
        for (path, text) in &files {
            if !self.is_open(path) {
                self.workspace.set_text(path, text.clone());
            }
        }
        self.disk = files;
        self.invalid_disk.clear();
    }
    fn mark_invalid_disk(&mut self, paths: BTreeSet<String>) {
        for path in &paths {
            if !self.is_open(path)
                && let Some(text) = self.disk.get(path)
            {
                self.workspace.set_not_utf8(path, text.clone());
            }
        }
        self.invalid_disk = paths;
    }
    pub fn path(&self, uri: &str) -> Option<String> {
        if self.loose && uri == self.root {
            return Some("loose.cn".into());
        }
        if let Some(tail) = uri
            .strip_prefix(&self.root)
            .and_then(|tail| tail.strip_prefix('/'))
        {
            let path = decode_uri(tail);
            if !path.split('/').any(|part| matches!(part, "." | ".."))
                && !path.contains(['\\', '\0'])
            {
                return Some(path);
            }
        }
        let root = session::file_path(&self.root)?;
        let target = session::file_path(uri)?;
        let relative = session::relative(&root, &target);
        self.disk.contains_key(&relative).then_some(relative)
    }
    /// The current text of an open file.
    fn text(&self, path: &str) -> Arc<str> {
        let mut fork = self.workspace.fork();
        let snapshot = fork.snapshot();
        let file = snapshot.file(path);
        file.map_or_else(|| Arc::from(""), |file| snapshot.text(file))
    }
    fn uri(&self, path: &str) -> String {
        if self.loose && path == "loose.cn" {
            return self.root.clone();
        }
        if let Some(root) = session::file_path(&self.root) {
            session::file_uri(&session::normalize(&root.join(path)))
        } else {
            format!("{}/{}", self.root, encode_path(path))
        }
    }
    pub fn handle_json(&mut self, input: &str) -> Vec<String> {
        match serde_json::from_str::<Value>(input) {
            Ok(message) if message["jsonrpc"] == "2.0" && message["method"].is_string() && (message.get("id").is_none_or(|id| id.is_string() || id.is_number() || id.is_null())) && message.get("params").is_none_or(|p| p.is_object() || p.is_array()) => self.handle(message).into_iter().map(|v| v.to_string()).collect(),
            Ok(_) => vec![json!({"jsonrpc":"2.0","id":null,"error":{"code":-32600,"message":"Invalid Request"}}).to_string()],
            Err(_) => vec![json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}}).to_string()],
        }
    }
    fn handle(&mut self, message: Value) -> Vec<Value> {
        let id = message.get("id").cloned();
        let Some(method) = message["method"].as_str() else {
            return vec![];
        };
        let p = &message["params"];
        let response = |result| json!({"jsonrpc":"2.0","id":id,"result":result});
        let error =
            |code, text| json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":text}});
        if method == "exit" {
            self.exit = Some(if self.shutdown { 0 } else { 1 });
            return vec![];
        }
        if method == "initialize" && !self.initialized {
            self.root = p["rootUri"]
                .as_str()
                .or_else(|| p["workspaceFolders"][0]["uri"].as_str())
                .unwrap_or("")
                .trim_end_matches('/')
                .to_string();
            self.encoding = if p["capabilities"]["general"]["positionEncodings"]
                .as_array()
                .is_some_and(|encodings| encodings.iter().any(|e| e == "utf-8"))
            {
                Encoding::Utf8
            } else {
                Encoding::Utf16
            };
            self.pull_diagnostics = p["capabilities"]["textDocument"]
                .get("diagnostic")
                .is_some();
            self.refresh_support = p["capabilities"]["workspace"]["diagnostics"]["refreshSupport"]
                .as_bool()
                .unwrap_or(false);
            self.label_details = p["capabilities"]["textDocument"]["completion"]["completionItem"]
                ["labelDetailsSupport"]
                == true;
            self.initialized = true;
            self.client = names::Client::new(&p["capabilities"]);
            let mut capabilities = json!({"positionEncoding":if self.encoding==Encoding::Utf8 {"utf-8"} else {"utf-16"},"textDocumentSync":{"openClose":true,"change":1,"save":{"includeText":false}},"completionProvider":{"triggerCharacters":[".","\"",":","/"],"resolveProvider":true},"diagnosticProvider":{"identifier":"canoa","interFileDependencies":true,"workspaceDiagnostics":true},"signatureHelpProvider":{"triggerCharacters":["(",","],"retriggerCharacters":[")"]},"documentSymbolProvider":true,"codeActionProvider":{"codeActionKinds":["quickfix","source.fixAll.canoa"]},"hoverProvider":true,"definitionProvider":true,"documentFormattingProvider":true});
            self.client.provide(&mut capabilities);
            return vec![response(
                json!({"capabilities":capabilities,"serverInfo":{"name":"canoa","version":env!("CARGO_PKG_VERSION")}}),
            )];
        }
        if method == "initialize" {
            return vec![error(-32600, "Already initialized")];
        }
        if !self.initialized {
            return if id.is_some() {
                vec![error(-32002, "Server not initialized")]
            } else {
                vec![]
            };
        }
        if self.shutdown {
            return if id.is_some() {
                vec![error(-32600, "Server has shut down")]
            } else {
                vec![]
            };
        }
        if method == "shutdown" {
            self.shutdown = true;
            return vec![response(Value::Null)];
        }
        if matches!(method, "initialized" | "$/cancelRequest" | "$/setTrace") {
            return vec![];
        }
        if self.root.is_empty()
            && method == "textDocument/didOpen"
            && let Some(uri) = p["textDocument"]["uri"].as_str()
            && let Some((root, _)) = uri.rsplit_once('/')
        {
            self.root = root.to_string();
            self.workspace
                .set_text("canoa.json", Arc::from(r#"{"src":""}"#));
        }
        let path = p["textDocument"]["uri"]
            .as_str()
            .and_then(|uri| self.path(uri));
        if matches!(
            method,
            "textDocument/didOpen"
                | "textDocument/didChange"
                | "textDocument/didSave"
                | "textDocument/didClose"
        ) {
            let Some(path) = path else {
                return vec![];
            };
            if !path.ends_with(".cn") && !path.ends_with(".canoa") && !path.ends_with("canoa.json")
            {
                return vec![];
            }
            if method == "textDocument/didClose" {
                self.open.remove(&path);
                if let Some(text) = self.disk.get(&path) {
                    if self.invalid_disk.contains(&path) {
                        self.workspace.set_not_utf8(&path, text.clone());
                    } else {
                        self.workspace.set_text(&path, text.clone());
                    }
                } else {
                    self.workspace.remove(&path);
                }
                return if self.pull_diagnostics {
                    vec![]
                } else {
                    vec![
                        json!({"jsonrpc":"2.0","method":"textDocument/publishDiagnostics","params":{"uri":self.uri(&path),"diagnostics":[]}}),
                    ]
                };
            }
            let version = p["textDocument"]["version"].as_i64();
            if method == "textDocument/didChange"
                && version
                    .zip(self.open.get(&path))
                    .is_some_and(|(new, old)| new <= *old)
            {
                return vec![];
            }
            let changed;
            let text = if method == "textDocument/didChange" {
                if !self.is_open(&path) {
                    return vec![];
                }
                canoa_base::fault("didChange");
                let snapshot = self.workspace.snapshot();
                let Some(file) = snapshot.file(&path) else {
                    return vec![];
                };
                let Some(source) =
                    apply_changes(&snapshot.text(file), &p["contentChanges"], self.encoding)
                else {
                    return vec![];
                };
                changed = source;
                Some(changed.as_str())
            } else {
                p["textDocument"]["text"]
                    .as_str()
                    .or_else(|| p["text"].as_str())
            };
            if let Some(text) = text {
                if text.len() > u32::MAX as usize {
                    canoa_host::lsp_log(
                        &canoa_host::HostError::TooLarge {
                            path: std::path::PathBuf::from(&path),
                        }
                        .to_string(),
                    );
                    return Vec::new();
                }
                let before = self.workspace.snapshot().native_paths();
                self.workspace.set_text(&path, Arc::from(text));
                // The edit can import a native file that no module imported before.
                if self.workspace.snapshot().native_paths() != before
                    && let Some(root) = session::file_path(&self.root)
                    && let Err(error) = canoa_host::load_natives(&mut self.workspace, &root)
                {
                    canoa_host::lsp_log(&error.to_string());
                }
            }
            if let Some(version) = version {
                self.open.insert(path, version);
            }
            return self.diagnostic_refresh(false);
        }
        if method == "completionItem/resolve" {
            if id.is_none() {
                return Vec::new();
            }
            let mut item = p.clone();
            let data = &p["data"];
            if let Some(path) = data["uri"].as_str().and_then(|uri| self.path(uri))
                && data["version"].as_i64() == self.open.get(&path).copied()
                && let (Some(offset), Some(index)) =
                    (data["offset"].as_u64(), data["index"].as_u64())
            {
                let snapshot = self.workspace.snapshot();
                if let Some(file) = snapshot.file(&path)
                    && let Some((built, items)) =
                        self.completions(&snapshot, &path, file, offset as u32)
                    && let Some(found) = items.items.get(index as usize)
                    && p["label"] == found.label
                {
                    if let Some(text) = canoa_ide::resolve_completion(&snapshot, &built, found) {
                        item["documentation"] = json!({"kind":"markdown","value":text});
                    }
                    if let Some(import) = &found.import
                        && let Some(head) = canoa_ide::import_head(&snapshot, &built, found)
                    {
                        item["detail"] = json!(format!("from \"{}\"\n{head}", import.from));
                    }
                }
            }
            return vec![response(item)];
        }
        if !matches!(
            method,
            "textDocument/diagnostic"
                | "textDocument/completion"
                | "textDocument/hover"
                | "textDocument/definition"
                | "textDocument/signatureHelp"
                | "textDocument/documentSymbol"
                | "textDocument/formatting"
                | "textDocument/codeAction"
                | "textDocument/references"
                | "textDocument/documentHighlight"
                | "textDocument/prepareRename"
                | "textDocument/rename"
                | "textDocument/semanticTokens/full"
                | "textDocument/inlayHint"
                | "textDocument/typeDefinition"
                | "textDocument/foldingRange"
                | "textDocument/selectionRange"
        ) {
            return if id.is_some() {
                vec![error(-32601, "Method not found")]
            } else {
                Vec::new()
            };
        }
        if id.is_none() {
            return Vec::new();
        }
        let Some(path) = path else {
            return vec![error(-32602, "Document is outside the workspace")];
        };
        let snapshot = self.workspace.snapshot();
        canoa_base::fault("request");
        let Some(file) = snapshot.file(&path) else {
            return vec![response(empty_result(method))];
        };
        let text = snapshot.text(file);
        if method == "textDocument/diagnostic" {
            let built = build(&snapshot);
            let report = self.diagnostic_report(&snapshot, &built, file, &p["previousResultId"]);
            return vec![response(report)];
        }
        if method == "textDocument/codeAction" {
            return vec![response(self.code_actions(&path, file, p))];
        }
        if method == "textDocument/formatting" {
            let result = snapshot.parse(file).filter(|parse| !parse.has_errors()).map(|parse| {
                let formatted = canoa_ide::format(&text, &parse).unwrap_or_else(|| text.to_string());
                canoa_ide::minimal_edit(&text,&formatted).map(|(span,new_text)|json!([{"range":range(&text,span,self.encoding),"newText":new_text}])).unwrap_or_else(||json!([]))
            }).unwrap_or(Value::Null);
            return vec![response(result)];
        }
        if method == "textDocument/documentSymbol" {
            let built = build(&snapshot);
            return vec![response(
                built
                    .files
                    .iter()
                    .find(|result| result.file == file)
                    .map(|result| {
                        json!(
                            canoa_ide::symbols(result)
                                .into_iter()
                                .map(|symbol| document_symbol(symbol, &text, self.encoding))
                                .collect::<Vec<_>>()
                        )
                    })
                    .unwrap_or_else(|| json!([])),
            )];
        }
        if method == "textDocument/foldingRange" {
            let folds = (snapshot.parse(file)).map(|parse| canoa_ide::folds(&parse, &text));
            let folds = folds.unwrap_or_default().into_iter().map(|fold| {
                let mut value = json!({"startLine":fold.first,"endLine":fold.last});
                if let Some(kind) = fold.kind {
                    value["kind"] = json!(match kind {
                        canoa_ide::FoldKind::Comment => "comment",
                        canoa_ide::FoldKind::Imports => "imports",
                        canoa_ide::FoldKind::Region => "region",
                    });
                }
                value
            });
            return vec![response(folds.collect())];
        }
        if method == "textDocument/selectionRange" {
            let Some(parse) = snapshot.parse(file) else {
                return vec![response(Value::Null)];
            };
            let mut answer = Vec::new();
            for position in p["positions"].as_array().into_iter().flatten() {
                let Some(at) = offset(&text, position, self.encoding) else {
                    return vec![error(-32602, "Invalid document position")];
                };
                let mut spans = canoa_ide::selections(&parse, at);
                if spans.is_empty() {
                    spans.push(Span::new(at, at));
                }
                let outer = spans.into_iter().rev().fold(Value::Null, |outer, span| {
                    let mut value = json!({"range":range(&text,span,self.encoding)});
                    if !outer.is_null() {
                        value["parent"] = outer;
                    }
                    value
                });
                answer.push(outer);
            }
            return vec![response(json!(answer))];
        }
        if matches!(
            method,
            "textDocument/semanticTokens/full" | "textDocument/inlayHint"
        ) {
            let whole = method == "textDocument/semanticTokens/full";
            let start = offset(&text, &p["range"]["start"], self.encoding);
            let end = offset(&text, &p["range"]["end"], self.encoding);
            if !whole && (start.is_none() || end < start) {
                return vec![error(-32602, "Invalid range")];
            }
            let built = build(&snapshot);
            let result = (built.files.iter())
                .find(|result| result.file == file)
                .filter(|_| !self.loose);
            return vec![response(match (result, start.zip(end)) {
                (Some(result), _) if whole => self.semantic_tokens(&snapshot, &built, result),
                (Some(result), Some((start, end))) => {
                    self.inlay_hints(&snapshot, &built, result, Span::new(start, end))
                }
                _ => Value::Null,
            })];
        }
        let Some(offset) = offset(&text, &p["position"], self.encoding) else {
            return vec![error(-32602, "Invalid document position")];
        };
        if self.loose || !snapshot.source_files().contains(&file) {
            return vec![response(if method == "textDocument/completion" {
                json!({"isIncomplete":false,"items":[]})
            } else {
                Value::Null
            })];
        }
        let place = |ask, word: Span, at, argument| foreign::Place {
            snapshot: snapshot.clone(),
            file,
            ask,
            at,
            word,
            argument,
            probe: None,
        };
        if method == "textDocument/completion" {
            let found = self.completions(&snapshot, &path, file, offset);
            let names = found.as_ref().and_then(|(_, found)| found.foreign.clone());
            // `:` and `/` start a list in a module specifier, and `::` in a raw text; elsewhere they are code.
            let typed = p["context"]["triggerCharacter"]
                .as_str()
                .unwrap_or_default();
            let wanted = match names.as_ref().map(|place| &place.names) {
                Some(
                    canoa_ide::ForeignNames::Modules { .. } | canoa_ide::ForeignNames::Files { .. },
                ) => true,
                Some(canoa_ide::ForeignNames::Members { .. }) => typed != "/",
                _ => !matches!(typed, ":" | "/"),
            };
            if !wanted {
                return vec![response(json!({"isIncomplete":false,"items":[]}))];
            }
            self.place = snapshot.parse(file).and_then(|parse| {
                if let Some(names) = &names {
                    return Some(foreign::Place {
                        probe: Some(probe(names)?),
                        ..place(
                            Ask::Completion {
                                member: !matches!(
                                    names.names,
                                    canoa_ide::ForeignNames::Module { .. }
                                ),
                            },
                            names.edit,
                            offset,
                            0,
                        )
                    });
                }
                if let Some(word) = canoa_ide::raw_word(&parse, &text, offset) {
                    return Some(place(Ask::Completion { member: false }, word, offset, 0));
                }
                let (built, _) = found.as_ref()?;
                let result = built.files.iter().find(|result| result.file == file)?;
                canoa_ide::foreign_member(result, offset).then(|| {
                    let word = canoa_ide::word_range(&parse, offset);
                    place(Ask::Completion { member: true }, word, offset, 0)
                })
            });
            let incomplete = found.as_ref().is_some_and(|(_, found)| found.incomplete);
            let foreign = names.map(|place| {
                (
                    range(&text, place.edit, self.encoding),
                    self.foreign_names(&path, &place),
                )
            });
            let mut items = found.map(|(_, canoa_ide::Completions { items, .. })| {
                let width = items.len().saturating_sub(1).to_string().len().max(4);
                // Each range reads the text from its start, and the items have few ranges.
                let mut ranges = std::collections::HashMap::new();
                let mut range_of = |span: Span| {
                    let known = ranges.entry((span.start, span.end));
                    known.or_insert_with(|| range(&text, span, self.encoding)).clone()
                };
                let item = |(index, item): (usize, canoa_ide::Completion)| {
                    let mut value = json!({"label":item.label,"kind":completion_kind(item.kind),"sortText":format!("{index:0width$}"),"textEdit":{"range":range_of(item.edit),"newText":item.label},"insertTextFormat":1,"data":{"uri":self.uri(&path),"version":self.open.get(&path),"offset":offset,"index":index}});
                    if let Some(detail) = item.detail {
                        value["detail"] = json!(detail);
                    }
                    if let Some(ty) = item.ty.filter(|_| self.label_details) {
                        value["labelDetails"] = json!({"description":ty});
                    }
                    // The module shows beside the name, in place of the type.
                    if let Some(import) = item.import {
                        value["detail"] = json!(format!("from \"{}\"", import.from));
                        if self.label_details {
                            value["labelDetails"] = json!({"description":import.from});
                        }
                        value["additionalTextEdits"] = json!([{"range":range_of(Span::new(import.at,import.at)),"newText":import.text}]);
                    }
                    if let Some(filter) = item.filter {
                        value["filterText"] = json!(filter);
                    }
                    value
                };
                items.into_iter().enumerate().map(item).collect::<Vec<_>>()
            });
            if let (Some(items), Some((range, names))) = (&mut items, foreign) {
                let own: BTreeSet<_> = items
                    .iter()
                    .filter_map(|item| Some(item["label"].as_str()?.to_string()))
                    .collect();
                let names = names.into_iter().filter(|name| !own.contains(&name.name));
                items.extend(names.map(|name| {
                    let mut value = json!({"label":name.name,"kind":native_kind(name.kind),"sortText":format!("~{}",name.name),"textEdit":{"range":range,"newText":name.name},"insertTextFormat":1});
                    if let Some(detail) = name.detail {
                        value["detail"] = json!(detail);
                    }
                    value
                }));
            }
            return vec![response(
                json!({"isIncomplete":incomplete,"items":items.unwrap_or_default()}),
            )];
        }
        let built = build(&snapshot);
        let Some(result) = built.files.iter().find(|result| result.file == file) else {
            return vec![response(Value::Null)];
        };
        if method == "textDocument/definition"
            && let Some(own) = canoa_ide::extern_file(result, offset)
            && let Some(places) = self.extern_places(&path, &own)
        {
            return vec![response(places)];
        }
        let named = matches!(method, "textDocument/hover" | "textDocument/definition")
            .then(|| canoa_ide::foreign_name(&snapshot, &built, result, offset))
            .flatten();
        let ask = if method == "textDocument/definition" {
            Ask::Definition
        } else {
            Ask::Hover
        };
        self.place = match method {
            "textDocument/hover" | "textDocument/definition"
                if let Some(probe) = named.as_ref().and_then(|name| self.name_probe(name, ask)) =>
            {
                let word = named
                    .as_ref()
                    .map_or(Span::new(offset, offset), |name| name.word);
                Some(foreign::Place {
                    probe: Some(probe),
                    ..place(ask, word, offset, 0)
                })
            }
            "textDocument/signatureHelp" => canoa_ide::foreign_call(result, offset).map(|call| {
                let last = text[..call.callee.end as usize].chars().next_back();
                let at = call.callee.end - last.map_or(0, char::len_utf8) as u32;
                place(Ask::Signature, call.callee, at, call.argument)
            }),
            "textDocument/hover" | "textDocument/definition" => {
                canoa_ide::foreign_hover(&snapshot, &built, result, offset)
                    .map(|word| place(ask, word, offset, 0))
            }
            _ => None,
        };
        // For TypeScript the engine answers first, and this is the answer when it does not run.
        let native = named.and_then(|name| self.native(method, &path, &name, &text));
        if let Some(native) = native {
            return vec![response(native)];
        }
        let result = match method {
            "textDocument/signatureHelp"=>canoa_ide::signature_help(&snapshot,&built,result,offset).map(|help| {
                let mut signature = json!({"label":help.label,"parameters":help.params.iter().map(|span|json!({"label":[position(&help.label,span.start,self.encoding)["character"],position(&help.label,span.end,self.encoding)["character"]]})).collect::<Vec<_>>()});
                if let Some(documentation) = help.documentation {
                    signature["documentation"] = json!({"kind":"markdown","value":documentation});
                }
                json!({"signatures":[signature],"activeSignature":0,"activeParameter":help.active})
            }).unwrap_or(Value::Null),
            "textDocument/hover" => canoa_ide::hover(&snapshot, &built, result, offset).map(|hover|json!({"contents":{"kind":"markdown","value":hover.markdown},"range":range(&text,hover.span,self.encoding)})).unwrap_or(Value::Null),
            "textDocument/definition" | "textDocument/typeDefinition" => {
                let found = if method == "textDocument/definition" {
                    canoa_ide::definition(&snapshot, &built, result, offset)
                } else {
                    canoa_ide::type_definition(&snapshot, &built, result, offset)
                };
                let locations: Vec<_> = found.into_iter().map(|(file, span)| json!({"uri":self.uri(snapshot.path(file)),"range":range(&snapshot.text(file),span,self.encoding)})).collect();
                if locations.is_empty() { Value::Null } else { json!(locations) }
            }
            "textDocument/references" => self.references(&snapshot, &built, result, offset, p["context"]["includeDeclaration"] != false),
            "textDocument/documentHighlight" => self.highlights(&snapshot, &built, result, offset),
            _ => {
                let answer = if method == "textDocument/prepareRename" {
                    self.prepare_rename(&snapshot, &built, result, offset)
                } else {
                    let new = p["newName"].as_str().unwrap_or_default();
                    self.rename(&snapshot, &built, result, offset, new)
                };
                match answer {
                    Ok(answer) => answer,
                    Err(message) => return vec![json!({"jsonrpc":"2.0","id":id,"error":{"code":names::REQUEST_FAILED,"message":message}})],
                }
            }
        };
        vec![response(result)]
    }
    /// The functions that an `extern fn` takes from its files, one for each target that has the file; the start of a file
    /// that does not declare it.
    fn extern_places(&mut self, path: &str, own: &canoa_ide::ExternFile) -> Option<Value> {
        let root = session::file_path(&self.root)?;
        // `changedAt` is `changed_at` in Rust.
        let plain = |name: &str| name.replace('_', "").to_lowercase();
        let mut found = Vec::new();
        for target in &own.targets {
            let spec = canoa_base::extern_file_name(&own.path, *target);
            let Some(wanted) = canoa_project::relative_specifier(path, &spec) else {
                continue;
            };
            let real = canoa_host::extern_file(&root, &wanted);
            let name = real.rsplit('/').next().unwrap_or_default();
            let spec = format!("{}{name}", &spec[..spec.rfind('/').map_or(0, |at| at + 1)]);
            let module = canoa_host::native_module(path, *target, &spec);
            let Some(file) = self.packages.module_file(&root, *target, &module) else {
                continue;
            };
            let mut names = self.packages.names(&root, *target, &module).into_iter();
            let name = names.find(|one| plain(&one.name) == plain(&own.name));
            let place = name.and_then(|name| name.place);
            let span = place.map_or((0, 0), |place| place.name);
            let Some(text) = canoa_host::read_text(&file).ok().flatten() else {
                continue;
            };
            let span = Span::new(span.0, span.1);
            if text.get(span.start as usize..span.end as usize).is_some() {
                found.push(json!({"uri":session::file_uri(&file),"range":range(&text, span, self.encoding)}));
            }
        }
        (!found.is_empty()).then(|| json!(found))
    }
    /// The hover or the definition of a name of another language (section 3.18).
    fn native(
        &mut self,
        method: &str,
        path: &str,
        name: &canoa_ide::ForeignName,
        text: &str,
    ) -> Option<Value> {
        use canoa_ide::ForeignNames as N;
        let target = name.place.target;
        let module = matches!(name.place.names, N::Modules { .. });
        let found = (!module)
            .then(|| self.foreign_names(path, &name.place).into_iter())
            .and_then(|mut names| names.find(|one| one.name == name.name));
        if method == "textDocument/hover" {
            let found = found?;
            let doc = self.packages.source(&found).map(|place| place.doc());
            let doc = doc.unwrap_or_default();
            let mut heads = vec![found.detail?];
            heads.extend(found.more);
            let mut markdown = format!("```{}\n{}\n```", target.word(), heads.join("\n"));
            if let N::Module { name, .. } = &name.place.names {
                markdown.push_str(&format!("\n\n`{}:{name}`", target.word()));
            }
            if !doc.is_empty() {
                markdown.push_str(&format!("\n\n{doc}"));
            }
            let range = range(text, name.word, self.encoding);
            return Some(json!({"contents":{"kind":"markdown","value":markdown},"range":range}));
        }
        let place = found.as_ref();
        let place = place.and_then(|found| {
            let source = self.packages.source(found);
            source.or_else(|| {
                let root = session::file_path(&self.root)?;
                self.packages.outline(&root, found)
            })
        });
        let place = place.map(|place| {
            (
                place.file.to_path_buf(),
                Span::new(place.name.0, place.name.1),
            )
        });
        let (file, span) = place.or_else(|| {
            let module = match &name.place.names {
                N::Modules { typed } => typed.clone(),
                N::Module { name: module, .. } if found.is_some() => {
                    format!("{module}::{}", name.name)
                }
                _ => return None,
            };
            let root = session::file_path(&self.root)?;
            let module = canoa_host::native_module(path, target, &module);
            let file = self.packages.module_file(&root, target, &module)?;
            Some((file, Span::new(0, 0)))
        })?;
        // The file can be another one since the packages read it.
        let text = canoa_host::read_text(&file).ok().flatten()?;
        text.get(span.start as usize..span.end as usize)?;
        Some(json!([{"uri":session::file_uri(&file),"range":range(&text, span, self.encoding)}]))
    }
    /// The text that asks the TypeScript engine about one imported name or one module (section 4.4).
    fn name_probe(&mut self, name: &canoa_ide::ForeignName, ask: Ask) -> Option<foreign::Probe> {
        use canoa_ide::ForeignNames as N;
        if name.place.target != Target::Ts {
            return None;
        }
        let word = &name.name;
        let (before, after) = match &name.place.names {
            N::Modules { typed } if typed == "global" || ask == Ask::Hover => return None,
            N::Modules { typed } => ("import \"".to_string(), format!("{typed}\";")),
            // An interface of the `lib` files is no value.
            N::Module { name, .. } if name == "global" => {
                let root = session::file_path(&self.root)?;
                let mut types = self.packages.prelude(&root, Target::Ts).into_iter();
                let is_type = types.any(|one| one.name == *word);
                let before = if is_type { "type T = " } else { "" };
                (before.into(), format!("{word};"))
            }
            N::Module { name: module, .. } => {
                let module = json!(module);
                match word.as_str() {
                    "*" => ("import * as ".into(), format!("names from {module};")),
                    "default" => ("import ".into(), format!("name from {module};")),
                    _ => ("import { ".into(), format!("{word} }} from {module};")),
                }
            }
            N::Files { .. } | N::Global { .. } | N::Types { .. } | N::Members { .. } => {
                return None;
            }
        };
        let after = format!("{after}\nexport {{}};");
        Some(foreign::Probe::new(&before, &after, Vec::new()))
    }
    /// The names of the packages on the disk for a place of another language (section 3.18).
    fn foreign_names(
        &mut self,
        path: &str,
        place: &canoa_ide::ForeignPlace,
    ) -> Vec<canoa_host::NativeName> {
        use canoa_ide::ForeignNames as N;
        let Some(root) = session::file_path(&self.root) else {
            return Vec::new();
        };
        let target = place.target;
        // A relative path is one from the Canoa file.
        let named = |text: &str| canoa_host::native_module(path, target, text);
        let place = place.clone().with_modules(named);
        let packages = &mut self.packages;
        match &place.names {
            N::Modules { typed } => packages.specifiers(&root, &root.join(path), target, typed),
            N::Files { typed } => packages.extern_files(&root.join(path), typed),
            // The engine gives the values of `ts:global`, and these are its types.
            N::Module { name, listed } if target == Target::Ts && name == "global" => {
                let mut names = packages.prelude(&root, target);
                names.retain(|name| !listed.contains(&name.name));
                names
            }
            N::Module { name, listed } => {
                let mut names = packages.names(&root, target, name);
                names.retain(|name| !listed.contains(&name.name));
                names
            }
            N::Types { .. } => Vec::new(),
            N::Global { modules } => {
                // The names of an import hide those that every file has.
                let modules = modules.iter();
                let imported = modules.flat_map(|module| packages.names(&root, target, module));
                let mut names: Vec<_> = imported.collect();
                let own: BTreeSet<_> = names.iter().map(|name| name.name.clone()).collect();
                let prelude = packages.prelude(&root, target).into_iter();
                names.extend(prelude.filter(|name| !own.contains(&name.name)));
                names
            }
            N::Members {
                modules,
                name,
                value,
                arguments,
                imports,
                steps,
                with,
            } => {
                let access = |value| match value {
                    true => canoa_host::Access::Value,
                    false => canoa_host::Access::Type,
                };
                let with = with.iter().map(|one| canoa_host::Operand {
                    modules: one.modules.clone(),
                    name: one.name.clone(),
                    arguments: one.arguments.clone(),
                    steps: one.steps.clone(),
                    access: access(one.value),
                });
                let written = canoa_host::Written {
                    name,
                    arguments,
                    imports,
                    steps,
                    with: &with.collect::<Vec<_>>(),
                };
                let found = packages.members(&root, target, modules, written, access(*value));
                if found.is_empty() && steps.is_empty() {
                    // The path can also name a crate or a package: `std::`.
                    return packages.names(&root, target, name);
                }
                found
            }
        }
    }
    /// The list of `canoa_ide::completion` at `offset` (section 3.3) and the build it reads. A place
    /// with no name yet is a normal editing state: a copy of the workspace gets a temporary name there,
    /// so that the checker gives the place its types; the document stays untouched.
    fn completions(
        &self,
        snapshot: &Snapshot,
        path: &str,
        file: canoa_base::FileId,
        offset: u32,
    ) -> Option<(Built, canoa_ide::Completions)> {
        let text = snapshot.text(file);
        if self.loose
            || !snapshot.source_files().contains(&file)
            || !text.is_char_boundary(offset as usize)
        {
            return None;
        }
        let parse = snapshot.parse(file)?;
        let repaired = canoa_ide::repair(&parse, &text, offset).map(|(place, missing)| {
            let mut source = text.to_string();
            source.insert_str(place as usize, missing);
            let mut fork = self.workspace.fork();
            fork.set_text(path, Arc::from(source));
            fork.snapshot()
        });
        let built = build(repaired.as_deref().unwrap_or(snapshot));
        let result = built.files.iter().find(|result| result.file == file)?;
        let items = canoa_ide::completion(snapshot, &built, result, offset);
        Some((built, items))
    }
    fn file_diagnostics(
        &self,
        snapshot: &Snapshot,
        built: &Built,
        file: canoa_base::FileId,
    ) -> Value {
        let text = snapshot.text(file);
        let mut diagnostics = if self.loose
            || (!snapshot.source_files().contains(&file) && snapshot.path(file) != "canoa.json")
        {
            snapshot
                .syntax_diagnostics(file)
                .into_iter()
                .map(|d| (file, d))
                .collect::<Vec<_>>()
        } else {
            built.diagnostics.clone()
        };
        for (tier_snapshot, tier_diagnostics) in self.tier2.iter().chain(self.stage_b.iter()) {
            if std::ptr::eq(tier_snapshot.as_ref(), snapshot) {
                for diagnostic in tier_diagnostics {
                    if !diagnostics.contains(diagnostic) {
                        diagnostics.push(diagnostic.clone());
                    }
                }
            }
        }
        snapshot.sort_diagnostics(&mut diagnostics);
        json!(diagnostics.iter().filter(|(f,_)|*f==file).map(|(_,d)| {
            let mut value=json!({"range":range(&text,d.span,self.encoding),"severity":match d.severity {Severity::Error=>1,Severity::Warning=>2,Severity::Hint=>4},"code":d.code.to_string(),"source":d.source(),"message":if d.notes.is_empty(){d.message.clone()}else{format!("{}\n\n{}",d.message,d.notes.join("\n"))}});
            if d.code.0>=1000 {value["codeDescription"]=json!({"href":format!("https://canoalang.org/errors/{}",d.code)});}
            if d.unnecessary {value["tags"]=json!([1]);}
            let labels:Vec<_>=d.labels.iter().filter(|label|!label.file.is_declaration()).map(|label|json!({"location":{"uri":self.uri(snapshot.path(label.file)),"range":range(&snapshot.text(label.file),label.span,self.encoding)},"message":label.message})).collect();
            if !labels.is_empty(){value["relatedInformation"]=json!(labels);}
            value
        }).collect::<Vec<_>>())
    }

    fn refresh_name(&self) -> String {
        let root = canoa_project::fnv1a64(self.root.as_bytes());
        format!("canoa/refresh/{}/{root:016x}", self.refresh_id)
    }

    /// The messages after a change of the diagnostics. Only the end of a job sends
    /// `workspace/diagnostic/refresh` (section 2.6, rule 7); a sync event sends none.
    fn diagnostic_refresh(&mut self, refresh: bool) -> Vec<Value> {
        let mut messages = if self.pull_diagnostics {
            if self.refresh_support && refresh {
                self.refresh_id += 1;
                vec![
                    json!({"jsonrpc":"2.0","id":self.refresh_name(),"method":"workspace/diagnostic/refresh"}),
                ]
            } else {
                Vec::new()
            }
        } else {
            self.diagnostics()
        };
        messages.extend(self.project_error_message());
        messages
    }
    /// The `window/showMessage` of section 2.6, rule 8 when the first project error changes while
    /// no `canoa.json` is open. A CN0001 of a project step (2, 4 or 7) is on the root `canoa.json`:
    /// step 2 runs with the snapshot, steps 4 and 7 in the jobs of tier 2 and stage B.
    pub(crate) fn project_error_message(&mut self) -> Option<Value> {
        if self.loose {
            return None;
        }
        let snapshot = self.workspace.snapshot();
        let mut diagnostics = snapshot.project_diagnostics();
        diagnostics.extend(snapshot.resolve_panic());
        for (tier_snapshot, tier_diagnostics) in self.tier2.iter().chain(self.stage_b.iter()) {
            if Arc::ptr_eq(tier_snapshot, &snapshot) {
                diagnostics.extend(
                    tier_diagnostics
                        .iter()
                        .filter(|(file, d)| *file == canoa_project::ROOT && d.code.0 == 1)
                        .cloned(),
                );
            }
        }
        snapshot.sort_diagnostics(&mut diagnostics);
        let message = diagnostics
            .iter()
            .find(|(_, d)| d.severity == Severity::Error)
            .map(|(file, d)| format!("`{}`: {}", snapshot.path(*file), d.message));
        if message.is_none() {
            self.project_message = None;
        }
        if self.open.keys().any(|path| path.ends_with("canoa.json"))
            || message == self.project_message
        {
            return None;
        }
        self.project_message = message.clone();
        message.map(|message| json!({"jsonrpc":"2.0","method":"window/showMessage","params":{"type":1,"message":message}}))
    }
    pub fn diagnostics(&mut self) -> Vec<Value> {
        let snapshot = self.workspace.snapshot();
        let built = build(&snapshot);
        self.open.iter().filter_map(|(path, version)| {
            let file = snapshot.file(path)?;
            let diagnostics=self.file_diagnostics(&snapshot,&built,file);
            Some(json!({"jsonrpc":"2.0","method":"textDocument/publishDiagnostics","params":{"uri":self.uri(path),"version":version,"diagnostics":diagnostics}}))
        }).collect()
    }
}
fn empty_result(method: &str) -> Value {
    match method {
        "textDocument/completion"
        | "textDocument/documentSymbol"
        | "textDocument/formatting"
        | "textDocument/codeAction"
        | "textDocument/references"
        | "textDocument/documentHighlight"
        | "textDocument/foldingRange"
        | "textDocument/selectionRange"
        | "textDocument/inlayHint" => json!([]),
        "textDocument/semanticTokens/full" => json!({"data":[]}),
        "textDocument/diagnostic" => json!({"kind":"full","items":[]}),
        _ => Value::Null,
    }
}
/// The text that asks the TypeScript engine for the names of a place (section 4.4).
fn probe(place: &canoa_ide::ForeignPlace) -> Option<foreign::Probe> {
    use canoa_ide::ForeignNames as N;
    if place.target != Target::Ts {
        return None;
    }
    let text = |module: &str| json!(module).to_string();
    // The engine gives the global names only as members of `globalThis`.
    let globals = |listed| foreign::Probe::new("globalThis.", ";", listed);
    Some(match &place.names {
        N::Module { name, listed } if name == "global" => globals(listed.clone()),
        N::Module { name, listed } => {
            let after = format!(" }} from {};\nexport {{}};", text(name));
            foreign::Probe::new("import { ", &after, listed.clone())
        }
        N::Types { module } => {
            let before = format!(
                "import type * as names from {};\nexport type T = names.",
                text(module)
            );
            foreign::Probe::new(&before, ";", Vec::new())
        }
        N::Global { .. } => globals(Vec::new()),
        N::Modules { .. } | N::Files { .. } | N::Members { .. } => return None,
    })
}
fn native_kind(kind: canoa_host::NativeKind) -> u8 {
    use canoa_host::NativeKind as N;
    completion_kind(match kind {
        N::Module => canoa_ide::CompletionKind::Module,
        N::Type => canoa_ide::CompletionKind::Type,
        N::Function => canoa_ide::CompletionKind::Function,
        N::Value => canoa_ide::CompletionKind::Local,
        N::Field => canoa_ide::CompletionKind::Field,
        N::Variant => canoa_ide::CompletionKind::Variant,
    })
}
/// The LSP `CompletionItemKind` of a completion (section 3.3, "The items").
fn completion_kind(kind: canoa_ide::CompletionKind) -> u8 {
    use canoa_ide::CompletionKind as C;
    match kind {
        C::Local => 6,
        C::Function => 3,
        C::Type => 22,
        C::Field => 5,
        C::Variant => 20,
        C::Module => 9,
        C::Keyword => 14,
    }
}
fn document_symbol(symbol: canoa_ide::DocumentSymbol, text: &str, encoding: Encoding) -> Value {
    json!({"name":symbol.name,"kind":symbol.kind,"range":range(text,symbol.span,encoding),"selectionRange":range(text,symbol.selection,encoding),"children":symbol.children.into_iter().map(|symbol|document_symbol(symbol,text,encoding)).collect::<Vec<_>>()})
}
fn build(snapshot: &Snapshot) -> Built {
    snapshot.build(&Request {
        files: Files::All,
        goal: Goal::Check,
        options: BuildOptions {
            debug: true,
            ownership: true,
            facts: FactsMode::Inferred,
            probe: false,
        },
    })
}
pub fn decode_uri(value: &str) -> String {
    let mut out = Vec::new();
    let bytes = value.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(v) = std::str::from_utf8(&bytes[i + 1..i + 3])
                .ok()
                .and_then(|s| u8::from_str_radix(s, 16).ok())
                .ok_or(())
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
fn encode_path(value: &str) -> String {
    value
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"/-_.~:".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
fn offset(text: &str, position: &Value, encoding: Encoding) -> Option<u32> {
    let position: gen_lsp_types::Position = serde_json::from_value(position.clone()).ok()?;
    let at = LineCol {
        line: position.line,
        col: position.character,
    };
    Some(LineIndex::new(text).offset(text, at, encoding))
}
fn apply_changes(text: &str, changes: &Value, encoding: Encoding) -> Option<String> {
    let mut result = text.to_string();
    for change in changes.as_array()? {
        let replacement = change["text"].as_str()?;
        if let Some(range) = change.get("range") {
            let start = offset(&result, &range["start"], encoding)? as usize;
            let end = offset(&result, &range["end"], encoding)? as usize;
            if start > end {
                return None;
            }
            result.replace_range(start..end, replacement);
        } else {
            result = replacement.to_string();
        }
    }
    Some(result)
}
fn position(text: &str, byte: u32, encoding: Encoding) -> Value {
    let at = LineIndex::new(text).line_col(text, byte, encoding);
    json!({"line":at.line,"character":at.col})
}
fn range(text: &str, span: Span, encoding: Encoding) -> Value {
    json!({"start":position(text,span.start,encoding),"end":position(text,span.end,encoding)})
}

/// Start the native stdio server. Filesystem events invalidate saved inputs; open
/// buffers remain authoritative until the client closes them.
pub fn run() -> u8 {
    std::panic::catch_unwind(transport::stdio).unwrap_or_else(|panic| {
        canoa_host::lsp_log(&panic_message(panic.as_ref()));
        3
    })
}
pub fn run_lsp() -> i32 {
    i32::from(run())
}
pub struct ServeOptions {
    pub idle: Idle,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Idle {
    Timer,
    Manual,
}
/// The same native loop can be driven by in-memory protocol scenes.
pub fn serve(connection: lsp_server::Connection, options: ServeOptions) -> i32 {
    let (sender, events) = std::sync::mpsc::channel();
    transport::forward(&connection, sender.clone());
    let mut session = session::Session::new(sender);
    session.manual_idle = options.idle == Idle::Manual;
    let end = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        transport::serve(
            &connection,
            &events,
            &mut |event| session.event(event),
            options.idle,
        )
    }));
    session.stop_engines();
    match end {
        Ok(Ok(code)) => i32::from(code),
        Ok(Err(error)) => {
            canoa_host::lsp_log(&error);
            1
        }
        Err(panic) => {
            canoa_host::lsp_log(&panic_message(panic.as_ref()));
            3
        }
    }
}
fn panic_message(panic: &(dyn std::any::Any + Send)) -> String {
    let text = panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap_or("no text");
    format!(
        "The compiler failed outside the steps: {text}. This is a bug of Canoa. Report it with the version `{}` of `canoa`.",
        env!("CARGO_PKG_VERSION")
    )
}
use std::path::{Path, PathBuf};
fn load_workspace(server: &mut Server) -> Result<(Vec<PathBuf>, Vec<PathBuf>), String> {
    let Some(encoded) = server.root_uri().strip_prefix("file://") else {
        return Ok((Vec::new(), Vec::new()));
    };
    let mut path = decode_uri(encoded);
    if cfg!(windows) && path.starts_with('/') && path.as_bytes().get(2) == Some(&b':') {
        path.remove(0);
    }
    let root = PathBuf::from(path);
    server
        .workspace
        .set_root_folder(&root.to_string_lossy().replace('\\', "/"));
    let mut files = std::collections::BTreeMap::new();
    let mut invalid = BTreeSet::new();
    read_file(&mut files, &mut invalid, &root, Path::new("canoa.json"))?;
    if !server.is_open("canoa.json")
        && let Some(text) = files.get("canoa.json")
    {
        server.workspace.set_text("canoa.json", text.clone());
    }
    server.workspace.set_build_files(
        "canoa.json",
        canoa_host::build_files(&root.join("canoa.json")),
    );
    let mut loaded = BTreeSet::from(["canoa.json".to_string()]);
    loop {
        let snapshot = server.workspace.snapshot();
        let mut manifests: Vec<String> = snapshot
            .project()
            .packages
            .iter()
            .filter(|package| !package.dir.is_empty())
            .map(|package| format!("{}/canoa.json", package.dir))
            .collect();
        manifests.extend(
            snapshot
                .project()
                .pending_manifests
                .iter()
                .map(ToString::to_string),
        );
        let mut added = false;
        for manifest in manifests {
            if !loaded.insert(manifest.clone()) {
                continue;
            }
            read_file(&mut files, &mut invalid, &root, Path::new(&manifest))?;
            server
                .workspace
                .set_build_files(&manifest, canoa_host::build_files(&root.join(&manifest)));
            if !server.is_open(&manifest)
                && let Some(text) = files.get(&manifest)
            {
                server.workspace.set_text(&manifest, text.clone());
            }
            added = true;
        }
        if !added {
            break;
        }
    }
    let snapshot = server.workspace.snapshot();
    let source_dirs: Vec<_> = snapshot
        .project()
        .packages
        .iter()
        .map(|p| root.join(p.source.as_ref()))
        .collect();
    let sources = match canoa_host::find_sources(&source_dirs) {
        Ok(sources) => sources,
        Err(e) => {
            canoa_host::lsp_log(&e.to_string());
            return Ok((source_dirs, vec![root]));
        }
    };
    server.workspace.set_missing_folders(
        sources
            .missing
            .iter()
            .map(|path| session::relative(&root, path).into_boxed_str())
            .collect(),
    );
    for path in sources.files {
        let relative = session::relative(&root, &path);
        read_file(&mut files, &mut invalid, &root, Path::new(&relative))?;
    }
    server.sync_disk(files);
    server.mark_invalid_disk(invalid);
    if let Err(error) = canoa_host::load_natives(&mut server.workspace, &root) {
        canoa_host::lsp_log(&error.to_string());
    }
    let flat = snapshot
        .project()
        .packages
        .iter()
        .map(|package| root.join(package.dir.as_ref()))
        .collect();
    Ok((source_dirs, flat))
}
fn read_file(
    files: &mut std::collections::BTreeMap<String, Arc<str>>,
    invalid: &mut BTreeSet<String>,
    root: &Path,
    path: &Path,
) -> Result<(), String> {
    match canoa_host::read_text(&root.join(path)) {
        Ok(Some(text)) => {
            files.insert(path.to_string_lossy().replace('\\', "/"), text);
            Ok(())
        }
        Ok(None) => Ok(()),
        Err(canoa_host::HostError::NotUtf8 { prefix, .. }) => {
            invalid.insert(path.to_string_lossy().replace('\\', "/"));
            files.insert(path.to_string_lossy().replace('\\', "/"), prefix);
            Ok(())
        }
        Err(error) => {
            canoa_host::lsp_log(&format!("Cannot read {}: {error}", path.display()));
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn initialized() -> Server {
        let mut server = Server::default();
        server.handle_json(&json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"rootUri":"file:///project"}}).to_string());
        server.workspace.set_text(
            "canoa.json",
            Arc::from(r#"{"name":"test","src":"src","targets":{"ts":{"platform":"node"}}}"#),
        );
        server
    }
    fn open(server: &mut Server, text: &str) -> Vec<Value> {
        server.handle(json!({"method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///project/src/main.cn","version":1,"text":text}}}))
    }
    fn request(server: &mut Server, method: &str, text: &str, needle: &str) -> Value {
        let at = text.find(needle).unwrap() + needle.len();
        server.handle(json!({"id":2,"method":method,"params":{"textDocument":{"uri":"file:///project/src/main.cn"},"position":position(text,at as u32,Encoding::Utf16)}}))[0]["result"].clone()
    }
    #[test]
    fn typed_completion_members_locals_hover_and_definition() {
        let mut server = initialized();
        let text = "type User = { name: string, age: int }; fn greet(user: User): string { const answer = 42; return user.name }; export fn main() {}";
        open(&mut server, text);
        let completion = request(&mut server, "textDocument/completion", text, "return ");
        let items = completion["items"].as_array().unwrap();
        assert!(
            items
                .iter()
                .any(|i| i["label"] == "answer" && i["detail"] == "const answer: int"),
            "{completion}"
        );
        assert!(
            items
                .iter()
                .any(|i| i["label"] == "user" && i["detail"] == "user: User"),
            "{completion}"
        );
        let fields = request(&mut server, "textDocument/completion", text, "user.");
        assert!(
            fields["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|i| i["label"] == "name" && i["detail"] == "User.name: string"),
            "{fields}"
        );
        let hover = request(&mut server, "textDocument/hover", text, "user.nam");
        assert!(hover.to_string().contains("string"), "{hover}");
        let definition = request(&mut server, "textDocument/definition", text, "return us");
        assert_eq!(definition[0]["uri"], "file:///project/src/main.cn");
    }
    #[test]
    fn incomplete_member_and_cross_file_function_completion() {
        let mut server = initialized();
        server.workspace.set_text(
            "src/api.cn",
            Arc::from("export fn greet(name: string): string { return name }"),
        );
        let text = "import { greet } from \"./api\"; type User = { name: string }; export fn main() { const user: User = { name: \"A\" }; user. }";
        open(&mut server, text);
        let fields = request(&mut server, "textDocument/completion", text, "user.");
        assert!(fields.to_string().contains("name: string"), "{fields}");
        let names = request(&mut server, "textDocument/completion", text, "; user");
        assert!(names.to_string().contains("user: User"), "{names}");
    }
    #[test]
    fn builtin_methods_show_their_prelude_heads() {
        let mut server = initialized();
        let text = "export fn main() { const names: string[] = [\"A\"]; const text = \"Hi\"; names.first(); text.count() }";
        open(&mut server, text);
        for (needle, detail) in [
            ("names.", "impl Array\nfn first(self): T?"),
            ("text.", "impl string\nfn count(self): int"),
        ] {
            let value = request(&mut server, "textDocument/completion", text, needle);
            let items = value["items"].as_array().unwrap();
            assert!(
                items.iter().any(|item| item["detail"] == detail),
                "{needle}: {value}"
            );
        }
    }
    #[test]
    fn signatures_symbols_and_safe_code_actions() {
        let mut server = initialized();
        let text = "type User = { name: string }; fn greet(name: string, age: int): string { return name }; export fn main() { print(greet(\"A\", 12)) }";
        open(&mut server, text);
        let help = request(
            &mut server,
            "textDocument/signatureHelp",
            text,
            "greet(\"A\", ",
        );
        assert_eq!(help["activeParameter"], 1);
        assert_eq!(
            help["signatures"][0]["label"],
            "fn greet(name: string, age: int): string"
        );
        let symbols=server.handle(json!({"id":3,"method":"textDocument/documentSymbol","params":{"textDocument":{"uri":"file:///project/src/main.cn"}}}));
        let items = symbols[0]["result"].as_array().unwrap();
        assert!(items.iter().any(|i| i["name"] == "greet"));
        assert!(
            items
                .iter()
                .any(|i| i["name"] == "User" && i["children"][0]["name"] == "name")
        );
        open(
            &mut server,
            "export fn main() { var value = 1; print(value) }",
        );
        let actions=server.handle(json!({"id":4,"method":"textDocument/codeAction","params":{"textDocument":{"uri":"file:///project/src/main.cn"},"range":{"start":{"line":0,"character":0},"end":{"line":0,"character":99}},"context":{}}}));
        let items = actions[0]["result"].as_array().unwrap();
        assert!(items.iter().any(|i| i["kind"] == "quickfix"), "{actions:?}");
        assert!(
            items.iter().any(|i| i["kind"] == "source.fixAll.canoa"),
            "{actions:?}"
        );
        let snapshot = server.workspace.snapshot();
        assert!(
            snapshot
                .text(snapshot.file("src/main.cn").unwrap())
                .contains("var value")
        );
        assert_eq!(
            canoa_ide::minimal_edit("a😀b", "a😀cb"),
            Some((Span::new(5, 5), "c".into()))
        );
    }
    #[test]
    fn enum_variants_raw_members_and_expected_type() {
        let mut server = initialized();
        let text = "enum Color: string { Red = \"red\", Blue = \"blue\" }; fn color(): Color { return .Red }; export fn main() { const value: Color = .Red; print(value.raw); Color.from(\"red\") }";
        open(&mut server, text);
        for (needle, expected) in [("return .", "Red"), ("Color.", "from"), ("value.", "raw")] {
            let response = request(&mut server, "textDocument/completion", text, needle);
            assert!(
                response["items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|item| item["label"] == expected),
                "{needle}: {response}"
            );
        }
    }
    #[test]
    fn documentation_and_identifier_replacement_use_source_tokens() {
        let mut server = initialized();
        let text = "/** Greets a person. */\nfn greet(name: string): string { return name }; export fn main() { const value = 3; print(value) }";
        open(&mut server, text);
        let completion = request(&mut server, "textDocument/completion", text, "print(val");
        let item = completion["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["label"] == "value")
            .unwrap();
        let end = (text.find("print(value)").unwrap() + "print(value".len()) as u32;
        assert_eq!(
            item["textEdit"]["range"]["end"],
            position(text, end, Encoding::Utf16)
        );
        let completion = request(&mut server, "textDocument/completion", text, "; print(");
        let item = completion["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["label"] == "greet")
            .unwrap();
        let resolved =
            server.handle(json!({"id":9,"method":"completionItem/resolve","params":item}));
        assert_eq!(
            resolved[0]["result"]["documentation"]["value"],
            "Greets a person."
        );
        open(&mut server, "export fn main() { 😀 }");
        let value = request(
            &mut server,
            "textDocument/completion",
            "export fn main() { 😀 }",
            "😀",
        );
        assert!(value["items"].is_array());
    }
    #[test]
    fn import_paths_and_exported_names_use_compiler_module_targets() {
        let mut server = initialized();
        server.workspace.set_text("src/api.canoa",Arc::from("export type User = { name: string }; export fn greet(): string { return \"Hi\" }; fn hidden() {}"));
        let text = "import { Us } from \"./api.canoa\"; export fn main() {}";
        open(&mut server, text);
        let names = request(&mut server, "textDocument/completion", text, "import { Us");
        assert!(
            names["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["label"] == "User"),
            "{names}"
        );
        let paths = request(&mut server, "textDocument/completion", text, "from \"./a");
        assert!(
            paths["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["label"] == "./api"),
            "{paths}"
        );
        assert!(!names.to_string().contains("hidden"));
    }
    #[test]
    fn generic_editor_types_keep_source_parameter_names() {
        let mut server = initialized();
        let text = "fn identity<T>(value: T): T { const copy = value; return copy }; export fn main() { print(identity<int>(1)) }";
        open(&mut server, text);
        let completion = request(&mut server, "textDocument/completion", text, "return ");
        assert!(
            completion["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["label"] == "copy" && item["detail"] == "const copy: T"),
            "{completion}"
        );
        assert!(
            completion["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["label"] == "identity"
                    && item["detail"] == "fn identity<T>(value: T): T"),
            "{completion}"
        );
        let hover = request(&mut server, "textDocument/hover", text, "return cop");
        assert!(hover.to_string().contains("const copy: T"), "{hover}");
        let help = request(
            &mut server,
            "textDocument/signatureHelp",
            text,
            "identity<int>(",
        );
        assert!(help.to_string().contains("identity<T>"), "{help}");
        assert!(!help.to_string().contains("T0"), "{help}");
    }
    #[test]
    fn annotation_completion_limits_values_and_includes_generic_parameters() {
        let mut server = initialized();
        let text = "type Person = { name: string }; fn identity<T>(value: T): T { return value }; export fn main() {}";
        open(&mut server, text);
        let result = request(&mut server, "textDocument/completion", text, "value: T");
        let items = result["items"].as_array().unwrap();
        assert!(items.iter().any(|item| item["label"] == "T"), "{result}");
        let result = request(&mut server, "textDocument/completion", text, "name: ");
        let items = result["items"].as_array().unwrap();
        assert!(
            items.iter().any(|item| item["label"] == "Person"),
            "{result}"
        );
        assert!(
            !items
                .iter()
                .any(|item| item["label"] == "identity" || item["label"] == "return"),
            "{result}"
        );
    }
    #[test]
    fn completion_keywords_follow_statement_and_expression_positions() {
        let mut server = initialized();
        let text = "fn value(): int { return 1 }; export fn main() { print(1) }";
        open(&mut server, text);
        let result = request(&mut server, "textDocument/completion", text, "return ");
        let items = result["items"].as_array().unwrap();
        assert!(items.iter().any(|item| item["label"] == "match"));
        assert!(
            !items
                .iter()
                .any(|item| item["label"] == "if" || item["label"] == "const")
        );
        let result = request(&mut server, "textDocument/completion", text, "main() { ");
        assert!(
            result["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["label"] == "if"),
            "{result}"
        );
    }
    #[test]
    fn public_hover_uses_native_printers_and_resolved_documentation() {
        let mut server = initialized();
        server.workspace.set_text("canoa.json", Arc::from(r#"{"src":"src","targets":{"ts":{"platform":"node"},"rust":{},"swift":{"module":"PublicApi"},"kotlin":{"platform":"jvm","package":"example"}}}"#));
        let text =
            "/** Greets the caller. */ public fn greet(name: string): string { return name }";
        open(&mut server, text);
        let result = request(&mut server, "textDocument/hover", text, "fn gree");
        let markdown = result["contents"]["value"].as_str().unwrap();
        assert!(markdown.contains("Greets the caller."), "{markdown}");
        for target in ["ts", "rust", "swift", "kotlin"] {
            assert!(markdown.contains(&format!("**{target}**")), "{markdown}");
        }
        assert!(
            markdown.contains("pub fn greet(name: &str) -> String"),
            "{markdown}"
        );
    }
    #[test]
    fn lexical_shadowing() {
        let mut server = initialized();
        let text = "export fn main() { const outer = 1; if true { const outer = \"shadow\"; print(outer) }; print(outer) }";
        open(&mut server, text);
        let at = text.rfind("print(ou").unwrap() + 8;
        let value=server.handle(json!({"id":2,"method":"textDocument/completion","params":{"textDocument":{"uri":"file:///project/src/main.cn"},"position":position(text,at as u32,Encoding::Utf16)}}));
        assert!(
            value[0]["result"].to_string().contains("outer: int"),
            "{:?}",
            value
        );
    }
    #[test]
    fn utf16_edits_diagnostics_and_versions() {
        let mut server = initialized();
        let text = "// 😀\nexport fn main() { const value: int = \"bad\" }";
        let diagnostics = open(&mut server, text);
        assert!(
            !diagnostics[0]["params"]["diagnostics"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        server.handle(json!({"method":"textDocument/didChange","params":{"textDocument":{"uri":"file:///project/src/main.cn","version":2},"contentChanges":[{"text":"export fn main() {}"}]}}));
        assert!(
            server.diagnostics()[0]["params"]["diagnostics"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        server.handle(json!({"method":"textDocument/didChange","params":{"textDocument":{"uri":"file:///project/src/main.cn","version":1},"contentChanges":[{"text":text}]}}));
        assert!(
            server.diagnostics()[0]["params"]["diagnostics"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            offset("a😀b", &json!({"line":0,"character":3}), Encoding::Utf16),
            Some(5)
        );
        assert_eq!(
            offset("a😀b", &json!({"line":0,"character":2}), Encoding::Utf16),
            Some(5)
        );
        assert_eq!(
            position("a😀b", 5, Encoding::Utf16),
            json!({"line":0,"character":3})
        );
    }
    #[test]
    fn pull_diagnostics_utf8_and_disk_ownership() {
        let mut server = Server::default();
        let initialized=server.handle(json!({"id":1,"method":"initialize","params":{"rootUri":"file:///project","capabilities":{"general":{"positionEncodings":["utf-16","utf-8"]},"textDocument":{"diagnostic":{}}}}}));
        assert_eq!(
            initialized[0]["result"]["capabilities"]["positionEncoding"],
            "utf-8"
        );
        server.workspace.set_text(
            "canoa.json",
            Arc::from(r#"{"name":"test","src":"src","targets":{"ts":{"platform":"node"}}}"#),
        );
        let saved = "export fn main() {}";
        server.sync_disk(BTreeMap::from([("src/main.cn".into(), Arc::from(saved))]));
        assert!(open(&mut server, "export fn main() { const x: int = \"bad\" }").is_empty());
        let request = json!({"id":2,"method":"textDocument/diagnostic","params":{"textDocument":{"uri":"file:///project/src/main.cn"}}});
        let result = server.handle(request.clone())[0]["result"].clone();
        assert_eq!(result["kind"], "full");
        assert!(!result["items"].as_array().unwrap().is_empty());
        let mut unchanged = request.clone();
        unchanged["params"]["previousResultId"] = result["resultId"].clone();
        assert_eq!(server.handle(unchanged)[0]["result"]["kind"], "unchanged");
        server.sync_disk(BTreeMap::from([("src/main.cn".into(), Arc::from(saved))]));
        assert!(
            !server.handle(request.clone())[0]["result"]["items"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        server.handle(json!({"method":"textDocument/didClose","params":{"textDocument":{"uri":"file:///project/src/main.cn"}}}));
        assert!(
            server.handle(request)[0]["result"]["items"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            offset("a😀b", &json!({"line":0,"character":2}), Encoding::Utf8),
            Some(5)
        );
        assert_eq!(
            apply_changes(
                "😀x",
                &json!([{"range":{"start":{"line":0,"character":4},"end":{"line":0,"character":5}},"text":"done"}]),
                Encoding::Utf8
            ),
            Some("😀done".into())
        );
        assert_eq!(decode_uri("%é"), "%é");
        assert!(server.path("file:///project/../secret.cn").is_none());
        assert!(server.path("file:///project/%2E%2E/secret.cn").is_none());
    }
    #[test]
    fn protocol_lifecycle_and_unknown_methods() {
        let mut server = Server::default();
        assert!(server.handle_json("{")[0].contains("-32700"));
        assert_eq!(
            server.handle(json!({"id":1,"method":"textDocument/hover"}))[0]["error"]["code"],
            -32002
        );
        server = initialized();
        assert_eq!(
            server.handle(json!({"id":2,"method":"unknown"}))[0]["error"]["code"],
            -32601
        );
        server.handle(json!({"id":3,"method":"shutdown"}));
        server.handle(json!({"method":"exit"}));
        assert_eq!(server.exit, Some(0));
    }
}
