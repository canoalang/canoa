//! Native package ownership and independent incremental workspaces.
use crate::foreign::Foreign;
use crate::transport::Event;
use crate::{Server, decode_uri, encode_path, load_workspace};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc::Sender};
use std::time::Duration;

struct Root {
    server: Server,
    watch: Option<canoa_host::Watch>,
    job: Option<crate::jobs::Job>,
    edited: canoa_host::Stopwatch,
    dirty: bool,
    foreign: Foreign,
}
pub(crate) struct Session {
    /// The channel of the loop, for the engines.
    events: Sender<Event>,
    control: Server,
    roots: BTreeMap<String, Root>,
    order: Vec<String>,
    loose_announced: BTreeSet<String>,
    documents: BTreeMap<String, String>,
    initialization: Option<Value>,
    /// The workspace folders, until the packages inside them have a root.
    unsearched: Vec<PathBuf>,
    folders: Vec<PathBuf>,
    ready: bool,
    pub manual_idle: bool,
    stage_queue: VecDeque<String>,
    stage_job: Option<(String, crate::jobs::StageJob)>,
}
impl Session {
    pub fn new(events: Sender<Event>) -> Self {
        Self {
            events,
            control: Server::default(),
            roots: BTreeMap::new(),
            order: Vec::new(),
            loose_announced: BTreeSet::new(),
            documents: BTreeMap::new(),
            initialization: None,
            unsearched: Vec::new(),
            folders: Vec::new(),
            ready: false,
            manual_idle: false,
            stage_queue: VecDeque::new(),
            stage_job: None,
        }
    }
    /// One event of the loop (section 2.3).
    pub fn event(&mut self, event: Event) -> Result<(Vec<Value>, Option<u8>), String> {
        let (mut output, exit) = match event {
            Event::Client(input) => self.handle(input)?,
            Event::Engine(key, frame) => {
                let root = self.roots.get_mut(&key).expect("an engine has a root");
                (root.foreign.event(frame), None)
            }
            Event::Idle => self.idle(false)?,
            Event::Closed => (Vec::new(), None),
        };
        // A scene drives the waits itself (section 5.1, point 3).
        if !self.manual_idle {
            output.extend(
                self.roots
                    .values_mut()
                    .flat_map(|root| root.foreign.expired()),
            );
        }
        Ok((output, exit))
    }
    /// The loop has ended: all engines share one wait of 1 second (section 4.2, rule 7).
    pub fn stop_engines(&mut self) {
        let clock = canoa_host::Stopwatch::start();
        for root in self.roots.values_mut() {
            root.foreign
                .stop(Duration::from_secs(1).saturating_sub(clock.elapsed()));
        }
    }
    fn handle(&mut self, input: Value) -> Result<(Vec<Value>, Option<u8>), String> {
        let method = input["method"].as_str().unwrap_or("");
        if method == "$/cancelRequest" {
            let id = &input["params"]["id"];
            let waited = self.roots.values_mut().any(|root| root.foreign.cancel(id));
            let answer = json!({"jsonrpc":"2.0","id":id,"error":{"code":-32800,"message":"Request cancelled"}});
            return Ok((waited.then_some(answer).into_iter().collect(), None));
        }
        if self.manual_idle && method == "canoa/idle" {
            return self.idle(true);
        }
        if method == "initialize" && !self.control.initialized {
            self.initialization = Some(input.clone());
            let result = self.control.handle(input.clone());
            return Ok((result, None));
        }
        if method == "initialized"
            && self.control.initialized
            && !self.control.shutdown
            && !self.ready
        {
            self.ready = true;
            let init = self
                .initialization
                .clone()
                .expect("initialization was received");
            let params = &init["params"];
            let folders: Vec<_> = params["workspaceFolders"]
                .as_array()
                .map(|folders| {
                    folders
                        .iter()
                        .filter_map(|folder| folder["uri"].as_str())
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_else(|| {
                    params["rootUri"]
                        .as_str()
                        .into_iter()
                        .map(str::to_string)
                        .collect()
                });
            for uri in folders {
                if let Some(path) = file_path(&uri) {
                    self.unsearched.push(path.clone());
                    self.folders.push(path.clone());
                    match canoa_host::path_exists(&path.join("canoa.json")) {
                        Ok(true) => self.add_root(uri, false)?,
                        Ok(false) => {}
                        Err(error) => canoa_host::lsp_log(&error.to_string()),
                    }
                }
            }
            let mut messages = self.control.handle(input);
            if params["capabilities"]["workspace"]["didChangeWatchedFiles"]["dynamicRegistration"]
                == true
            {
                messages.push(json!({"jsonrpc":"2.0","id":"canoa/watch","method":"client/registerCapability","params":{"registrations":[{"id":"canoa-source-watch","method":"workspace/didChangeWatchedFiles","registerOptions":{"watchers":[{"globPattern":"**/*.cn"},{"globPattern":"**/*.canoa"},{"globPattern":"**/canoa.json"}]}}]}}));
            }
            return Ok((messages, None));
        }
        if self.control.initialized
            && !self.ready
            && !matches!(method, "initialize" | "shutdown" | "exit")
        {
            return Ok((input.get("id").map(|id|vec![json!({"jsonrpc":"2.0","id":id,"error":{"code":-32002,"message":"Server not initialized"}})]).unwrap_or_default(),None));
        }
        if !self.control.initialized
            || self.control.shutdown
            || matches!(method, "initialize" | "shutdown" | "exit")
        {
            let messages = self.control.handle(input);
            return Ok((messages, self.control.exit));
        }
        if method.starts_with("textDocument/")
            && !matches!(
                method,
                "textDocument/didOpen"
                    | "textDocument/didChange"
                    | "textDocument/didSave"
                    | "textDocument/didClose"
                    | "textDocument/diagnostic"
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
            )
        {
            return Ok((self.control.handle(input), None));
        }
        if method == "workspace/didChangeWatchedFiles" {
            for root in self.roots.values_mut() {
                refresh(root)?;
            }
            // A new package has a root from here on.
            for change in input["params"]["changes"].as_array().into_iter().flatten() {
                let manifest = change["uri"].as_str().and_then(file_path);
                if change["type"] == 1
                    && let Some(folder) = manifest.as_deref().and_then(Path::parent)
                    && manifest
                        .as_ref()
                        .is_some_and(|path| path.ends_with("canoa.json"))
                    && self.folders.iter().any(|root| {
                        folder.strip_prefix(root).is_ok_and(|inner| {
                            !inner.iter().any(|name| skipped(&name.to_string_lossy()))
                        })
                    })
                {
                    self.unsearched.push(folder.to_owned());
                }
            }
            return Ok((Vec::new(), None));
        }
        if let Some(result) = self.project_answer(method, &input["params"])? {
            let answer = json!({"jsonrpc":"2.0","id":input["id"],"result":result});
            return Ok((vec![answer], None));
        }
        let uri = input["params"]["textDocument"]["uri"]
            .as_str()
            .or_else(|| input["params"]["data"]["uri"].as_str());
        if let Some(uri) = uri {
            let normalized = file_path(uri)
                .map(|path| file_uri(&path))
                .unwrap_or_else(|| uri.to_string());
            let uri = normalized.as_str();
            if !self.documents.contains_key(uri) && method != "textDocument/didOpen" {
                return Ok((
                    input
                        .get("id")
                        .map(|id| vec![json!({"jsonrpc":"2.0","id":id,"result":if method=="completionItem/resolve" {input["params"].clone()}else{crate::empty_result(method)}})])
                        .unwrap_or_default(),
                    None,
                ));
            }
            let key = if let Some(key) = self
                .documents
                .get(uri)
                .filter(|_| method != "textDocument/didOpen")
            {
                key.clone()
            } else if let Some(owner) = owner(uri) {
                if !self.roots.contains_key(&owner) {
                    self.add_root(owner.clone(), false)?;
                }
                owner
            } else {
                let parent = uri
                    .rsplit_once('/')
                    .map_or(uri, |(parent, _)| parent)
                    .to_string();
                if !self.roots.contains_key(&parent) {
                    self.add_root(parent.clone(), true)?;
                }
                parent
            };
            self.documents.insert(uri.to_string(), key.clone());
            let root = self.roots.get_mut(&key).expect("root was inserted");
            let previous = root.server.workspace.snapshot();
            if !root.server.loose
                && (matches!(
                    method,
                    "textDocument/didOpen" | "textDocument/didSave" | "textDocument/didClose"
                ) || root.watch.as_mut().is_some_and(|watch| watch.has_changes()))
            {
                refresh(root)?;
            }
            root.server.place = None;
            let mut messages = root.server.handle(input.clone());
            if let Some(place) = root.server.place.take()
                && let Some(folder) = file_path(&root.server.root)
                && has_typescript(&place.snapshot)
                && let Some(fallback) = messages.pop()
            {
                let settled = !self.stage_job.as_ref().is_some_and(|(job, _)| *job == key);
                messages = root.foreign.request(
                    &folder,
                    &root.server.workspace,
                    place,
                    fallback,
                    root.server.encoding,
                    settled,
                );
            }
            if uri.ends_with("/canoa.json")
                && matches!(
                    method,
                    "textDocument/didOpen" | "textDocument/didChange" | "textDocument/didClose"
                )
            {
                refresh(root)?;
                messages = root.server.diagnostic_refresh(false);
            }

            if method == "textDocument/didOpen"
                && let Some(path) = root.server.path(uri)
            {
                let snapshot = root.server.workspace.snapshot();
                let outside_source = snapshot
                    .file(&path)
                    .is_some_and(|file| snapshot.package_index(file).is_none())
                    && path != "canoa.json";
                if (root.server.loose || outside_source)
                    && self.loose_announced.insert(uri.to_string())
                {
                    let text = if root.server.loose {
                        "This file is not inside a Canoa package: no `canoa.json` above it. Only syntax errors and formatting work.".to_string()
                    } else {
                        format!(
                            "This file is outside the source folder of its package `{}/canoa.json`. Only syntax errors and formatting work.",
                            root.server.root
                        )
                    };
                    messages.push(json!({"jsonrpc":"2.0","method":"window/showMessage","params":{"type":3,"message":text}}));
                }
            }
            if method == "textDocument/didOpen"
                || !Arc::ptr_eq(&previous, &root.server.workspace.snapshot())
            {
                root.edited = canoa_host::Stopwatch::start();
                root.dirty = true;
            }
            let exit = root.server.exit;
            if matches!(
                method,
                "textDocument/didOpen"
                    | "textDocument/didChange"
                    | "textDocument/didSave"
                    | "textDocument/didClose"
            ) {
                for (other_key, other) in &mut self.roots {
                    if *other_key != key && other.server.path(uri).is_some() {
                        other.server.handle(input.clone());
                        if uri.ends_with("/canoa.json") {
                            refresh(other)?;
                        }
                        other.edited = canoa_host::Stopwatch::start();
                        other.dirty = true;
                    }
                }
            }
            // A file of a package has references in each open project that uses the package.
            if matches!(method, "textDocument/references" | "textDocument/rename") {
                for (other_key, other) in &mut self.roots {
                    if *other_key != key && !other.server.loose && other.server.path(uri).is_some()
                    {
                        other.server.dependent = true;
                        let answer = other.server.handle(input.clone());
                        other.server.dependent = false;
                        crate::names::merge(&mut messages, answer);
                    }
                }
            }
            // The first open file also starts the engine, so that its answers do not wait for a save (CD-editors-78).
            if matches!(method, "textDocument/didSave" | "textDocument/didOpen") {
                for root_key in &self.order {
                    let root = &self.roots[root_key];
                    let wanted = method == "textDocument/didSave"
                        || root.foreign.can_start()
                            && file_path(&root.server.root)
                                .is_some_and(|folder| crate::engine::find(&folder).is_ok());
                    if wanted
                        && !root.server.loose
                        && root.server.path(uri).is_some()
                        && !self.stage_queue.contains(root_key)
                    {
                        self.stage_queue.push_back(root_key.clone());
                    }
                }
            }
            return Ok((messages, exit));
        }
        if method.is_empty() && input.get("error").is_some() {
            canoa_host::lsp_log(&format!("Client response error: {}", input["error"]));
        }
        let messages = self.control.handle(input);
        Ok((messages, self.control.exit))
    }
    /// The answer of a request about all projects that the client has open.
    fn project_answer(&mut self, method: &str, params: &Value) -> Result<Option<Value>, String> {
        if !matches!(
            method,
            "workspace/symbol" | "workspace/diagnostic" | "workspace/willRenameFiles"
        ) {
            return Ok(None);
        }
        for folder in std::mem::take(&mut self.unsearched) {
            for package in inner_packages(&folder) {
                let uri = file_uri(&package);
                if self.order.len() < PACKAGES && !self.roots.contains_key(&uri) {
                    self.add_root(uri, false)?;
                }
            }
        }
        for root in self.roots.values_mut() {
            if root.watch.as_mut().is_some_and(|watch| watch.has_changes()) {
                refresh(root)?;
                root.edited = canoa_host::Stopwatch::start();
                root.dirty = true;
            }
        }
        let keys = self.order.iter();
        let keys: Vec<_> = keys
            .filter(|key| {
                let server = &self.roots[*key].server;
                // A package that is gone has no diagnostics; its root is used again when it comes back.
                !server.loose
                    && (server.open.contains_key("canoa.json")
                        || file_path(key).is_some_and(|folder| {
                            canoa_host::path_exists(&folder.join("canoa.json")).unwrap_or(true)
                        }))
            })
            .cloned()
            .collect();
        Ok(Some(match method {
            "workspace/symbol" => {
                let query = params["query"].as_str().unwrap_or_default();
                let mut found: Vec<Value> = Vec::new();
                let mut seen = std::collections::HashSet::new();
                for key in keys {
                    let server = &mut self
                        .roots
                        .get_mut(&key)
                        .expect("root order is indexed")
                        .server;
                    let symbols = server.workspace_symbols(query);
                    found.extend(
                        (symbols.into_iter())
                            .filter(|symbol| seen.insert(symbol["location"].to_string())),
                    );
                }
                json!(found)
            }
            "workspace/diagnostic" => {
                let previous: std::collections::HashMap<_, _> = params["previousResultIds"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|id| Some((id["uri"].as_str()?.to_owned(), id["value"].clone())))
                    .collect();
                let mut seen = std::collections::HashSet::new();
                let mut items = Vec::new();
                // A package that several others use has the diagnostics of its own root.
                for own in [true, false] {
                    for key in &keys {
                        let root = self.roots.get_mut(key).expect("root order is indexed");
                        items.extend(root.server.workspace_diagnostics(&previous, &mut seen, own));
                    }
                }
                // A file that is gone has no diagnostics.
                for uri in previous.keys().filter(|uri| !seen.contains(*uri)) {
                    items.push(json!({"kind":"full","uri":uri,"version":null,"items":[]}));
                }
                json!({"items":items})
            }
            _ => {
                let files: Vec<_> = params["files"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|file| {
                        let uri = |key: &str| {
                            let uri = file[key].as_str()?;
                            Some(file_path(uri).map_or(uri.to_owned(), |path| file_uri(&path)))
                        };
                        Some((uri("oldUri")?, uri("newUri")?))
                    })
                    .collect();
                let mut messages = Vec::new();
                for key in keys {
                    let server = &mut self
                        .roots
                        .get_mut(&key)
                        .expect("root order is indexed")
                        .server;
                    let edit = server.move_files(&files);
                    let answer = vec![json!({"result":edit})];
                    if messages.is_empty() {
                        messages = answer;
                    } else {
                        crate::names::merge(&mut messages, answer);
                    }
                }
                messages
                    .pop()
                    .map_or(Value::Null, |message| message["result"].clone())
            }
        }))
    }
    fn idle(&mut self, force: bool) -> Result<(Vec<Value>, Option<u8>), String> {
        if !self.control.initialized || self.control.shutdown {
            return Ok((Vec::new(), None));
        }
        let mut output = Vec::new();
        if let Some((result, folder)) = self.stage_job.as_ref().and_then(|(_, job)| job.poll()) {
            let (key, job) = self.stage_job.take().expect("stage B job was polled");
            if let Some(root) = self.roots.get_mut(&key) {
                if let Some(folder) = folder
                    && let Some(path) = file_path(&root.server.root)
                {
                    let events = self.events.clone();
                    output.extend(root.foreign.checked(&path, folder, move |frame| {
                        let _ = events.send(Event::Engine(key.clone(), frame));
                    }));
                }
                let current = root.server.workspace.snapshot();
                if Arc::ptr_eq(&current, &job.snapshot) {
                    let previous = root.server.diagnostics();
                    root.server.stage_b = Some((current, result));
                    if previous != root.server.diagnostics() {
                        output.extend(root.server.diagnostic_refresh(true));
                    } else {
                        output.extend(root.server.project_error_message());
                    }
                }
            }
        }
        if self.stage_job.is_none() {
            while let Some(key) = self.stage_queue.pop_front() {
                let root = self.roots.get_mut(&key).expect("queued root exists");
                let snapshot = root.server.workspace.snapshot();
                if root.server.loose
                    || !has_typescript(&snapshot)
                    || crate::build(&snapshot)
                        .diagnostics
                        .iter()
                        .any(|(_, diagnostic)| diagnostic.severity == canoa_base::Severity::Error)
                {
                    continue;
                }
                if let Some(path) = file_path(&root.server.root) {
                    self.stage_job = Some((key, crate::jobs::StageJob::start(snapshot, path)));
                    break;
                }
            }
        }

        for key in &self.order {
            let root = self.roots.get_mut(key).expect("root order is indexed");
            if root.server.loose {
                continue;
            }
            if root.watch.as_mut().is_some_and(|watch| watch.has_changes()) {
                refresh(root)?;
                root.edited = canoa_host::Stopwatch::start();
                root.dirty = true;
                output.extend(root.server.diagnostic_refresh(true));
            }
            if let Some((result, copies)) = root.job.as_ref().and_then(|job| job.poll()) {
                let job = root.job.take().expect("job was polled");
                let current = root.server.workspace.snapshot();
                if Arc::ptr_eq(&current, &job.snapshot) {
                    let previous = root.server.diagnostics();
                    root.server.tier2 = Some((current, result));
                    root.server.copies = copies;
                    if previous != root.server.diagnostics() {
                        output.extend(root.server.diagnostic_refresh(true));
                    } else {
                        output.extend(root.server.project_error_message());
                    }
                    output.extend(root.server.view_refresh());
                } else {
                    root.dirty = true;
                }
            }
        }
        if (!self.manual_idle || force) && !self.roots.values().any(|root| root.job.is_some()) {
            for key in &self.order {
                let root = self.roots.get_mut(key).expect("root order is indexed");
                if root.server.loose
                    || !root.dirty
                    || (!force && root.edited.elapsed() < std::time::Duration::from_millis(100))
                {
                    continue;
                }
                let snapshot = root.server.workspace.snapshot();
                let files: Vec<_> = root
                    .server
                    .open
                    .keys()
                    .filter(|path| self.documents.get(&root.server.uri(path)) == Some(key))
                    .filter_map(|path| snapshot.file(path))
                    .collect();
                if files.is_empty() {
                    continue;
                }
                root.job = Some(crate::jobs::Job::start(snapshot, files));
                root.dirty = false;
                break;
            }
        }
        Ok((output, None))
    }
    fn add_root(&mut self, uri: String, loose: bool) -> Result<(), String> {
        let uri = file_path(&uri).map(|path| file_uri(&path)).unwrap_or(uri);
        let mut init = self
            .initialization
            .clone()
            .unwrap_or_else(|| json!({"method":"initialize","params":{}}));
        init["params"]["rootUri"] = json!(uri);
        init["params"]
            .as_object_mut()
            .expect("initialize params is an object")
            .remove("workspaceFolders");
        let mut server = Server::default();
        server.handle(init);
        server.loose = loose;
        if !self.order.is_empty() {
            server.result_prefix = format!("{}:", self.order.len());
        }
        let mut root = Root {
            server,
            watch: None,
            job: None,
            edited: canoa_host::Stopwatch::start(),
            dirty: true,
            foreign: Foreign::default(),
        };
        if loose {
            root.server
                .workspace
                .set_text("canoa.json", Arc::from(r#"{"src":""}"#));
        } else {
            refresh(&mut root)?;
            // The editor already has other files open, with texts that the disk may not have.
            for (uri, key) in &self.documents {
                let owner = &self.roots[key].server;
                if let Some(path) = owner.path(uri)
                    && let Some(version) = owner.open.get(&path)
                    && root.server.path(uri).is_some()
                {
                    let text = owner.text(&path);
                    root.server.handle(json!({"method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"version":version,"text":&*text}}}));
                }
            }
        }
        self.order.push(uri.clone());
        self.roots.insert(uri, root);
        Ok(())
    }
}
fn has_typescript(snapshot: &canoa_project::Snapshot) -> bool {
    let mut targets = snapshot.project().targets.iter();
    targets.any(|target| canoa_project::target_name(target.target) == "ts")
}
fn refresh(root: &mut Root) -> Result<(), String> {
    let (deep, flat) = load_workspace(&mut root.server)?;
    if let Some(watch) = &mut root.watch {
        if let Err(error) = watch.set_roots(&deep, &flat) {
            canoa_host::lsp_log(&error.to_string());
        }
    } else {
        match canoa_host::Watch::new(&deep, &flat) {
            Ok(watch) => root.watch = Some(watch),
            Err(error) => canoa_host::lsp_log(&error.to_string()),
        }
    }
    Ok(())
}
/// The most packages that have a root because they are in a workspace folder.
const PACKAGES: usize = 32;

/// Whether a folder belongs to a tool.
fn skipped(name: &str) -> bool {
    name.starts_with('.') || matches!(name, "node_modules" | "target" | "dist" | "build")
}

/// The folders with a `canoa.json` in `folder`, the nearest first. The search skips the folders of tools and stops after
/// 10,000 folders, for the editor of a person who opens the home folder.
fn inner_packages(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut queue = VecDeque::from([folder.to_owned()]);
    let mut visited = 0;
    while let Some(folder) = queue.pop_front() {
        visited += 1;
        if visited > 10_000 || found.len() >= PACKAGES {
            break;
        }
        for (path, directory) in canoa_host::folder_entries(&folder)
            .ok()
            .flatten()
            .into_iter()
            .flatten()
        {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if !directory && name == "canoa.json" {
                found.push(folder.clone());
            } else if directory && !skipped(&name) {
                queue.push_back(path);
            }
        }
    }
    found
}
fn owner(uri: &str) -> Option<String> {
    let path = file_path(uri)?;
    for folder in path.parent()?.ancestors() {
        if canoa_host::path_exists(&folder.join("canoa.json")).ok()? {
            return Some(file_uri(folder));
        }
    }
    None
}
pub(crate) fn file_path(uri: &str) -> Option<PathBuf> {
    let encoded = uri.strip_prefix("file://")?;
    if !encoded.starts_with('/') && !cfg!(windows) {
        return None;
    }
    let mut path = if !encoded.starts_with('/') {
        format!("//{}", decode_uri(encoded))
    } else {
        decode_uri(encoded)
    };
    if cfg!(windows) && path.starts_with('/') && path.as_bytes().get(2) == Some(&b':') {
        path.remove(0);
    }
    if cfg!(windows) && path.as_bytes().get(1) == Some(&b':') {
        let drive = path[..1].to_ascii_uppercase();
        path.replace_range(..1, &drive);
    }
    Some(normalize(Path::new(&path)))
}
pub(crate) fn file_uri(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let path = if let Some(share) = raw.strip_prefix("//?/UNC/") {
        format!("//{share}")
    } else {
        raw.strip_prefix("//?/").unwrap_or(&raw).to_string()
    };
    if path.starts_with("//") {
        return format!("file:{}", encode_path(&path));
    }
    format!(
        "file://{}{}",
        if path.starts_with('/') { "" } else { "/" },
        encode_path(&path)
    )
}

pub(crate) use canoa_project::{normalize_path as normalize, relative_path as relative};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[allow(clippy::disallowed_methods, clippy::disallowed_types)] // A real disk fixture exercises save jobs.
    fn stage_b_runs_on_save_serializes_and_discards_edited_snapshots() {
        let folder = std::env::temp_dir().join(format!(
            "canoa-lsp-save-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(folder.join("src")).unwrap();
        let manifest = r#"{"name":"save-test","targets":{"ts":{"platform":"node"}}}"#;
        std::fs::write(folder.join("canoa.json"), manifest).unwrap();
        let text = "export fn main() {}";
        std::fs::write(folder.join("src/main.cn"), text).unwrap();
        let root_uri = file_uri(&folder);
        let uri = file_uri(&folder.join("src/main.cn"));
        let (events, _inbox) = std::sync::mpsc::channel();
        let mut session = Session::new(events);
        session.manual_idle = true;
        session.handle(json!({"id":1,"method":"initialize","params":{"rootUri":root_uri,"capabilities":{"textDocument":{"diagnostic":{}}}}})).unwrap();
        session
            .handle(json!({"method":"initialized","params":{}}))
            .unwrap();
        session.handle(json!({"method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"version":1,"text":text}}})).unwrap();
        session.idle(false).unwrap();
        assert!(
            session.stage_job.is_none(),
            "opening never runs the native compiler"
        );
        let save = json!({"method":"textDocument/didSave","params":{"textDocument":{"uri":uri}}});
        session.handle(save.clone()).unwrap();
        session.handle(save.clone()).unwrap();
        assert_eq!(session.stage_queue.len(), 1);
        session.idle(true).unwrap();
        assert!(session.stage_job.is_some());
        session.handle(save.clone()).unwrap();
        assert_eq!(
            session.stage_queue.len(),
            1,
            "a save during the job queues a second run"
        );
        // An edit invalidates the running result and the next queued run takes the new snapshot.
        session.handle(json!({"method":"textDocument/didChange","params":{"textDocument":{"uri":uri,"version":2},"contentChanges":[{"text":"export fn main() { print(1) }"}]}})).unwrap();
        for _ in 0..1000 {
            session.idle(false).unwrap();
            if session.stage_job.is_none() && session.stage_queue.is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(session.stage_job.is_none(), "native check completed");
        let root = session.roots.get_mut(&root_uri).unwrap();
        let (snapshot, diagnostics) = root
            .server
            .stage_b
            .as_ref()
            .expect("second save check was accepted");
        assert!(Arc::ptr_eq(snapshot, &root.server.workspace.snapshot()));
        assert!(
            diagnostics
                .iter()
                .any(|(_, diagnostic)| diagnostic.code.0 == 5202),
            "{diagnostics:?}"
        );
        // With no second save, a stale job must never replace the accepted current result.
        session.handle(save).unwrap();
        session.idle(true).unwrap();
        session.handle(json!({"method":"textDocument/didChange","params":{"textDocument":{"uri":uri,"version":3},"contentChanges":[{"text":"export fn main() { print(2) }"}]}})).unwrap();
        for _ in 0..1000 {
            session.idle(false).unwrap();
            if session.stage_job.is_none() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let root = session.roots.get_mut(&root_uri).unwrap();
        assert!(!Arc::ptr_eq(
            &root.server.stage_b.as_ref().unwrap().0,
            &root.server.workspace.snapshot()
        ));
        drop(session);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
