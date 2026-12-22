//! The scene of the language server (`editors-and-lsp.md`, section 5.1), shared by `scenes.rs`
//! and `faults.rs`: `serve` runs on a thread with one end of `Connection::memory()` and
//! `Idle::Manual`. Each test file uses a part of it.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use canoa_lsp::{Idle, ServeOptions, serve};
use lsp_server::{Connection, Message, Response};
use serde_json::{Value, json};

pub struct Scene {
    folder: PathBuf,
    root: String,
    client: Connection,
    server: Option<JoinHandle<i32>>,
    pub texts: BTreeMap<String, String>,
    versions: BTreeMap<String, i64>,
    messages: Vec<Value>,
    id: i64,
    utf8: bool,
}

impl Scene {
    /// A scene with these files after `initialize` and `initialized`, for a client that pulls
    /// diagnostics and offers only UTF-16.
    pub fn new(files: &[(&str, &str)]) -> Self {
        Self::with(files, json!({"textDocument": {"diagnostic": {}}}))
    }
    pub fn with(files: &[(&str, &str)], capabilities: Value) -> Self {
        let mut scene = Self::bare(files);
        scene.initialize(capabilities);
        scene
    }
    /// A scene with these files and no message sent yet.
    #[allow(clippy::disallowed_methods)] // A scene writes its project to the disk (point 2).
    pub fn bare(files: &[(&str, &str)]) -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let folder = std::env::temp_dir().join(format!(
            "canoa-scene-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.to_string_lossy().replace('\\', "/");
        let root = format!(
            "file://{}{path}",
            if path.starts_with('/') { "" } else { "/" }
        );
        let (server, client) = Connection::memory();
        let server = std::thread::spawn(move || serve(server, ServeOptions { idle: Idle::Manual }));
        let mut scene = Scene {
            folder,
            root,
            client,
            server: Some(server),
            texts: BTreeMap::new(),
            versions: BTreeMap::new(),
            messages: Vec::new(),
            id: 0,
            utf8: false,
        };
        for (path, text) in files {
            scene.write(path, text);
        }
        scene
    }
    pub fn initialize(&mut self, capabilities: Value) -> Value {
        let params = json!({"rootUri": self.root, "capabilities": capabilities});
        let answer = self.request("initialize", params);
        self.utf8 = answer["result"]["capabilities"]["positionEncoding"] == "utf-8";
        self.notify("initialized", json!({}));
        answer
    }
    #[allow(clippy::disallowed_methods)] // A scene writes its project to the disk (point 2).
    pub fn write(&mut self, path: &str, text: &str) {
        let file = self.folder.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
        self.texts.insert(path.into(), text.into());
    }
    /// A link at `path` to a file.
    #[cfg(unix)]
    #[allow(clippy::disallowed_methods)] // A scene writes its project to the disk (point 2).
    pub fn link(&self, target: &str, path: &str) {
        let path = self.folder.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(target, path).unwrap();
    }
    #[cfg(unix)]
    #[allow(clippy::disallowed_methods)] // A scene writes its project to the disk (point 2).
    pub fn executable(&self, path: &str) {
        let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
        std::fs::set_permissions(self.folder.join(path), mode).unwrap();
    }
    pub fn exists(&self, path: &str) -> bool {
        self.folder.join(path).exists()
    }
    #[allow(clippy::disallowed_methods)] // A scene writes its project to the disk (point 2).
    pub fn remove(&self, path: &str) {
        std::fs::remove_file(self.folder.join(path)).unwrap();
    }
    pub fn uri(&self, path: &str) -> String {
        format!("{}/{path}", self.root)
    }
    pub fn doc(&self, path: &str) -> Value {
        json!({"textDocument": {"uri": self.uri(path)}})
    }
    /// The position of `line` and `character` in `path`.
    pub fn at(&self, path: &str, line: u32, character: u32) -> Value {
        json!({"textDocument": {"uri": self.uri(path)}, "position": {"line": line, "character": character}})
    }
    /// The position right after the first `needle` in the text of `path`.
    pub fn after(&self, path: &str, needle: &str) -> Value {
        let text = &self.texts[path];
        let end = text
            .find(needle)
            .unwrap_or_else(|| panic!("{needle:?} in {path}"))
            + needle.len();
        let before = &text[..end];
        let line = before.matches('\n').count() as u32;
        let start = before.rfind('\n').map_or(0, |at| at + 1);
        let character = if self.utf8 {
            end - start
        } else {
            before[start..].encode_utf16().count()
        };
        self.at(path, line, character as u32)
    }

    pub fn open(&mut self, path: &str) {
        let text = self.texts[path].clone();
        self.open_text(path, &text);
    }
    /// Opens `path` with `text`, which the disk need not hold.
    pub fn open_text(&mut self, path: &str, text: &str) {
        self.texts.insert(path.into(), text.into());
        self.versions.insert(path.into(), 1);
        let document =
            json!({"uri": self.uri(path), "languageId": "canoa", "version": 1, "text": text});
        self.notify("textDocument/didOpen", json!({"textDocument": document}));
    }
    /// The `didChange` message that gives `path` the text `text`, for `change` or `batch`.
    pub fn edit(&mut self, path: &str, text: &str) -> Value {
        self.texts.insert(path.into(), text.into());
        let version = self.versions.entry(path.into()).or_default();
        *version += 1;
        let version = *version;
        let document = json!({"uri": self.uri(path), "version": version});
        json!({"method": "textDocument/didChange", "params": {"textDocument": document, "contentChanges": [{"text": text}]}})
    }
    pub fn change(&mut self, path: &str, text: &str) {
        let message = self.edit(path, text);
        self.send(message);
    }
    pub fn close(&mut self, path: &str) {
        self.versions.remove(path);
        self.notify("textDocument/didClose", self.doc(path));
    }

    pub fn send(&self, message: Value) {
        let message: Message = serde_json::from_value(message).unwrap();
        self.client.sender.send(message).unwrap();
    }
    pub fn notify(&self, method: &str, params: Value) {
        self.send(json!({"method": method, "params": params}));
    }
    /// A request message with a new id, for `batch`.
    pub fn call(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        json!({"id": self.id, "method": method, "params": params})
    }
    /// Sends a request and gives its answer without its id.
    pub fn request(&mut self, method: &str, params: Value) -> Value {
        let message = self.call(method, params);
        let id = message["id"].clone();
        self.send(message);
        self.answer(&id)
    }
    /// Gives the loop one queue of messages (`canoa/batch`) and returns the answers of its requests.
    pub fn batch(&mut self, messages: Vec<Value>) -> Vec<Value> {
        let ids: Vec<_> = messages
            .iter()
            .filter_map(|m| m.get("id").cloned())
            .collect();
        self.notify("canoa/batch", Value::Array(messages));
        ids.iter().map(|id| self.answer(id)).collect()
    }
    /// The editor is idle: the loop does what it does after 100 ms (point 3).
    pub fn idle(&self) {
        self.notify("canoa/idle", Value::Null);
    }
    /// Waits for the next message of the server with this method; the messages before it stay.
    pub fn wait(&mut self, method: &str) -> Value {
        loop {
            let message = self.receive();
            if message["method"] == method {
                return message;
            }
            self.messages.push(message);
        }
    }
    /// The messages of the server that are not answers, up to now: the answer of a request that
    /// the loop does not know comes after every message of the events before it.
    pub fn messages(&mut self) -> String {
        self.request("canoa/sync", Value::Null);
        json(&Value::Array(std::mem::take(&mut self.messages)))
    }
    pub fn answer(&mut self, id: &Value) -> Value {
        loop {
            let mut message = self.receive();
            if message.get("method").is_none() && message["id"] == *id {
                message.as_object_mut().unwrap().remove("id");
                return message;
            }
            self.messages.push(message);
        }
    }
    /// The next message of the server. A request of the server is answered with `null`, and its
    /// id is dropped from the record.
    pub fn receive(&mut self) -> Value {
        let message = self
            .client
            .receiver
            .recv_timeout(Duration::from_secs(120))
            .expect("the server sends a message");
        if let Message::Request(request) = &message {
            let answer = Response::new_ok(request.id.clone(), Value::Null);
            self.client.sender.send(answer.into()).unwrap();
        }
        let text = serde_json::to_string(&message).unwrap();
        let text = text
            .replace(&format!("{}/", self.root), "")
            .replace(&self.root, ".");
        let mut value: Value = serde_json::from_str(&text).unwrap();
        if matches!(message, Message::Request(_)) {
            value.as_object_mut().unwrap().remove("id");
        }
        value
    }
    /// Ends the session with `exit` and gives the exit code of `serve`.
    pub fn exit(mut self) -> i32 {
        self.notify("exit", Value::Null);
        self.server.take().unwrap().join().unwrap()
    }
    /// Waits until `serve` ends by itself and gives its exit code.
    pub fn end(mut self) -> i32 {
        self.server.take().unwrap().join().unwrap()
    }
}

impl Drop for Scene {
    #[allow(clippy::disallowed_methods)] // The scene removes its folder.
    fn drop(&mut self) {
        if let Some(server) = self.server.take() {
            self.notify("exit", Value::Null);
            let _ = server.join();
        }
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

pub fn json(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap()
}

/// A client that pulls diagnostics and takes `workspace/diagnostic/refresh`.
pub fn refreshing() -> Value {
    json!({"textDocument": {"diagnostic": {}}, "workspace": {"diagnostics": {"refreshSupport": true}}})
}

pub const PROJECT: &str = r#"{ "src": "src", "targets": { "ts": { "platform": "node" } } }"#;

/// A loop that copies a `State` in each round: the warning W2 of step 5, so tier 2
/// (`values-and-ownership.md`, section 10.2).
pub const COPIES: &str = "type State = { items: int[], version: int }

fn next(s: State): State {
  return { ...s, version: s.version + 1 }
}

export fn main() {
  let history: State[] = []
  let c: State = { items: [1, 2, 3], version: 0 }
  let i = 0
  let rounds = 3
  while (i < rounds) {
    history.push(c)
    c = next(c)
    i += 1
  }
  print(`${history.length} ${c.version}`)
}
";
