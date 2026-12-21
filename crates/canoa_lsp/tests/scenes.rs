//! The scenes of the language server (`editors-and-lsp.md`, section 5.1): `serve` runs on a
//! thread with one end of `Connection::memory()` and `Idle::Manual`, and each answer and each
//! message of the server is compared as JSON with sorted keys and paths relative to the scene.
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use canoa_lsp::{Idle, ServeOptions, serve};
use expect_test::expect;
use lsp_server::{Connection, Message, Response};
use serde_json::{Value, json};

struct Scene {
    folder: PathBuf,
    root: String,
    client: Connection,
    server: Option<JoinHandle<i32>>,
    texts: BTreeMap<String, String>,
    versions: BTreeMap<String, i64>,
    messages: Vec<Value>,
    id: i64,
    utf8: bool,
}

impl Scene {
    /// A scene with these files after `initialize` and `initialized`, for a client that pulls
    /// diagnostics and offers only UTF-16.
    fn new(files: &[(&str, &str)]) -> Self {
        Self::with(files, json!({"textDocument": {"diagnostic": {}}}))
    }
    fn with(files: &[(&str, &str)], capabilities: Value) -> Self {
        let mut scene = Self::bare(files);
        scene.initialize(capabilities);
        scene
    }
    /// A scene with these files and no message sent yet.
    #[allow(clippy::disallowed_methods)] // A scene writes its project to the disk (point 2).
    fn bare(files: &[(&str, &str)]) -> Self {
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
    fn initialize(&mut self, capabilities: Value) -> Value {
        let params = json!({"rootUri": self.root, "capabilities": capabilities});
        let answer = self.request("initialize", params);
        self.utf8 = answer["result"]["capabilities"]["positionEncoding"] == "utf-8";
        self.notify("initialized", json!({}));
        answer
    }
    #[allow(clippy::disallowed_methods)] // A scene writes its project to the disk (point 2).
    fn write(&mut self, path: &str, text: &str) {
        let file = self.folder.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
        self.texts.insert(path.into(), text.into());
    }
    fn uri(&self, path: &str) -> String {
        format!("{}/{path}", self.root)
    }
    fn doc(&self, path: &str) -> Value {
        json!({"textDocument": {"uri": self.uri(path)}})
    }
    /// The position of `line` and `character` in `path`.
    fn at(&self, path: &str, line: u32, character: u32) -> Value {
        json!({"textDocument": {"uri": self.uri(path)}, "position": {"line": line, "character": character}})
    }
    /// The position right after the first `needle` in the text of `path`.
    fn after(&self, path: &str, needle: &str) -> Value {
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

    fn open(&mut self, path: &str) {
        let text = self.texts[path].clone();
        self.open_text(path, &text);
    }
    /// Opens `path` with `text`, which the disk need not hold.
    fn open_text(&mut self, path: &str, text: &str) {
        self.texts.insert(path.into(), text.into());
        self.versions.insert(path.into(), 1);
        let document =
            json!({"uri": self.uri(path), "languageId": "canoa", "version": 1, "text": text});
        self.notify("textDocument/didOpen", json!({"textDocument": document}));
    }
    /// The `didChange` message that gives `path` the text `text`, for `change` or `batch`.
    fn edit(&mut self, path: &str, text: &str) -> Value {
        self.texts.insert(path.into(), text.into());
        let version = self.versions.entry(path.into()).or_default();
        *version += 1;
        let version = *version;
        let document = json!({"uri": self.uri(path), "version": version});
        json!({"method": "textDocument/didChange", "params": {"textDocument": document, "contentChanges": [{"text": text}]}})
    }
    fn change(&mut self, path: &str, text: &str) {
        let message = self.edit(path, text);
        self.send(message);
    }
    fn close(&mut self, path: &str) {
        self.versions.remove(path);
        self.notify("textDocument/didClose", self.doc(path));
    }

    fn send(&self, message: Value) {
        let message: Message = serde_json::from_value(message).unwrap();
        self.client.sender.send(message).unwrap();
    }
    fn notify(&self, method: &str, params: Value) {
        self.send(json!({"method": method, "params": params}));
    }
    /// A request message with a new id, for `batch`.
    fn call(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        json!({"id": self.id, "method": method, "params": params})
    }
    /// Sends a request and gives its answer without its id.
    fn request(&mut self, method: &str, params: Value) -> Value {
        let message = self.call(method, params);
        let id = message["id"].clone();
        self.send(message);
        self.answer(&id)
    }
    /// Gives the loop one queue of messages (`canoa/batch`) and returns the answers of its requests.
    fn batch(&mut self, messages: Vec<Value>) -> Vec<Value> {
        let ids: Vec<_> = messages
            .iter()
            .filter_map(|m| m.get("id").cloned())
            .collect();
        self.notify("canoa/batch", Value::Array(messages));
        ids.iter().map(|id| self.answer(id)).collect()
    }
    /// The editor is idle: the loop does what it does after 100 ms (point 3).
    fn idle(&self) {
        self.notify("canoa/idle", Value::Null);
    }
    /// Waits for the next message of the server with this method; the messages before it stay.
    fn wait(&mut self, method: &str) -> Value {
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
    fn messages(&mut self) -> String {
        self.request("canoa/sync", Value::Null);
        json(&Value::Array(std::mem::take(&mut self.messages)))
    }
    fn answer(&mut self, id: &Value) -> Value {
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
    fn receive(&mut self) -> Value {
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
    fn exit(mut self) -> i32 {
        self.notify("exit", Value::Null);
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

fn json(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap()
}

/// The labels of a completion answer.
fn labels(answer: &Value) -> String {
    let items = answer["result"]["items"]
        .as_array()
        .expect("a completion list");
    let labels: Vec<_> = items
        .iter()
        .map(|item| item["label"].as_str().unwrap())
        .collect();
    format!("{labels:?}")
}

/// Runs a scene once on a `.cn` file and once on a `.canoa` file (`testing.md`, section 3.4,
/// test 6): both give the same record, up to the extension.
fn both(scene: impl Fn(&str) -> String) -> String {
    let cn = scene("cn");
    assert_eq!(scene("canoa").replace(".canoa", ".cn"), cn);
    cn
}

/// A client that pulls diagnostics and takes `workspace/diagnostic/refresh`.
fn refreshing() -> Value {
    json!({"textDocument": {"diagnostic": {}}, "workspace": {"diagnostics": {"refreshSupport": true}}})
}

const PROJECT: &str = r#"{ "src": "src", "targets": { "ts": { "platform": "node" } } }"#;

// process

#[test]
fn initialize_without_utf8_answers_utf16() {
    let mut scene = Scene::bare(&[("canoa.json", PROJECT)]);
    let answer = scene.initialize(json!({"general": {"positionEncodings": ["utf-16"]}}));
    expect![[r#"
        {
          "result": {
            "capabilities": {
              "codeActionProvider": {
                "codeActionKinds": [
                  "quickfix",
                  "source.fixAll.canoa"
                ]
              },
              "completionProvider": {
                "resolveProvider": true,
                "triggerCharacters": [
                  ".",
                  "\""
                ]
              },
              "definitionProvider": true,
              "diagnosticProvider": {
                "identifier": "canoa",
                "interFileDependencies": true,
                "workspaceDiagnostics": false
              },
              "documentFormattingProvider": true,
              "documentSymbolProvider": true,
              "hoverProvider": true,
              "positionEncoding": "utf-16",
              "signatureHelpProvider": {
                "retriggerCharacters": [
                  ")"
                ],
                "triggerCharacters": [
                  "(",
                  ","
                ]
              },
              "textDocumentSync": {
                "change": 1,
                "openClose": true,
                "save": {
                  "includeText": false
                }
              }
            },
            "serverInfo": {
              "name": "canoa",
              "version": "0.1.0"
            }
          }
        }"#]]
    .assert_eq(&json(&answer));
}

#[test]
fn initialize_with_utf8_answers_utf8() {
    let mut scene = Scene::bare(&[("canoa.json", PROJECT)]);
    let answer = scene.initialize(json!({"general": {"positionEncodings": ["utf-16", "utf-8"]}}));
    expect![[r#""utf-8""#]].assert_eq(&json(&answer["result"]["capabilities"]["positionEncoding"]));
}

#[test]
fn shutdown_then_exit_gives_0() {
    let mut scene = Scene::new(&[("canoa.json", PROJECT)]);
    expect![[r#"
        {
          "result": null
        }"#]]
    .assert_eq(&json(&scene.request("shutdown", Value::Null)));
    assert_eq!(scene.exit(), 0);
}

#[test]
fn exit_alone_gives_1() {
    let scene = Scene::new(&[("canoa.json", PROJECT)]);
    assert_eq!(scene.exit(), 1);
}

#[test]
fn a_request_after_shutdown_is_invalid() {
    let mut scene = Scene::new(&[
        ("canoa.json", PROJECT),
        ("src/main.cn", "export fn main() {}\n"),
    ]);
    scene.open("src/main.cn");
    scene.request("shutdown", Value::Null);
    let answer = scene.request("textDocument/hover", scene.at("src/main.cn", 0, 10));
    expect![[r#"
        {
          "error": {
            "code": -32600,
            "message": "Server has shut down"
          }
        }"#]]
    .assert_eq(&json(&answer));
    assert_eq!(scene.exit(), 0);
}

#[test]
fn an_unknown_method() {
    let mut scene = Scene::new(&[("canoa.json", PROJECT)]);
    scene.notify("canoa/unknown", json!({}));
    let answer = scene.request("textDocument/references", json!({}));
    expect![[r#"
        {
          "error": {
            "code": -32601,
            "message": "Method not found"
          }
        }"#]]
    .assert_eq(&json(&answer));
    expect!["[]"].assert_eq(&scene.messages());
}

// sync

/// A module that reads `size` of `./api` and `name` of `./extra`; a hover on `a` or `b` shows
/// the type that each function returns.
const READER: &str = "import { size } from \"./api\"
import { name } from \"./extra\"

export fn main() {
  const a = size()
  const b = name()
  print(a)
  print(b)
}
";

#[test]
fn sync_of_a_file_on_disk_and_of_a_file_that_is_not() {
    let mut scene = Scene::new(&[
        ("canoa.json", PROJECT),
        ("src/api.cn", "export fn size(): int { return 1 }\n"),
        ("src/main.cn", READER),
    ]);
    scene.open("src/main.cn");
    let mut record = Vec::new();
    let mut hover = |scene: &mut Scene, needle| {
        let answer = scene.request("textDocument/hover", scene.after("src/main.cn", needle));
        record.push(answer["result"]["contents"]["value"].clone());
    };
    hover(&mut scene, "print(a");
    scene.open_text("src/api.cn", "export fn size(): string { return \"a\" }\n");
    hover(&mut scene, "print(a");
    scene.change("src/api.cn", "export fn size(): bool { return true }\n");
    hover(&mut scene, "print(a");
    scene.close("src/api.cn");
    hover(&mut scene, "print(a");
    scene.open_text(
        "src/extra.cn",
        "export fn name(): string { return \"x\" }\n",
    );
    hover(&mut scene, "print(b");
    scene.change("src/extra.cn", "export fn name(): int { return 1 }\n");
    hover(&mut scene, "print(b");
    scene.close("src/extra.cn");
    let closed = scene.request("textDocument/diagnostic", scene.doc("src/main.cn"));
    expect![[r#"
        [
          "```canoa\nconst a: int\n```",
          "```canoa\nconst a: string\n```",
          "```canoa\nconst a: bool\n```",
          "```canoa\nconst a: int\n```",
          "```canoa\nconst b: string\n```",
          "```canoa\nconst b: int\n```"
        ]"#]]
    .assert_eq(&json(&json!(record)));
    expect![[r#"
        {
          "result": {
            "items": [
              {
                "code": "CN2201",
                "codeDescription": {
                  "href": "https://canoalang.org/errors/CN2201"
                },
                "message": "Cannot find the module `./extra`.",
                "range": {
                  "end": {
                    "character": 30,
                    "line": 1
                  },
                  "start": {
                    "character": 21,
                    "line": 1
                  }
                },
                "severity": 1,
                "source": "canoa"
              }
            ],
            "kind": "full",
            "resultId": "1"
          }
        }"#]]
    .assert_eq(&json(&closed));
    expect!["[]"].assert_eq(&scene.messages());
}

#[test]
fn a_watched_file_event_for_a_file_that_is_not_open() {
    let mut scene = Scene::new(&[
        ("canoa.json", PROJECT),
        ("src/api.cn", "export fn size(): int { return 1 }\n"),
        ("src/extra.cn", "export fn name(): int { return 1 }\n"),
        ("src/main.cn", READER),
    ]);
    scene.open("src/main.cn");
    scene.write("src/api.cn", "export fn size(): string { return \"a\" }\n");
    let changes = json!({"changes": [{"uri": scene.uri("src/api.cn"), "type": 2}]});
    scene.notify("workspace/didChangeWatchedFiles", changes);
    let answer = scene.request("textDocument/hover", scene.after("src/main.cn", "print(a"));
    expect![[r#"
        {
          "result": {
            "contents": {
              "kind": "markdown",
              "value": "```canoa\nconst a: string\n```"
            },
            "range": {
              "end": {
                "character": 9,
                "line": 6
              },
              "start": {
                "character": 8,
                "line": 6
              }
            }
          }
        }"#]]
    .assert_eq(&json(&answer));
}

#[test]
fn a_change_that_keeps_the_text() {
    let text = "export fn main() {\n  const n: int = \"one\"\n  print(n)\n}\n";
    let mut scene = Scene::new(&[("canoa.json", PROJECT), ("src/main.cn", text)]);
    scene.open("src/main.cn");
    let first = scene.request("textDocument/diagnostic", scene.doc("src/main.cn"));
    scene.change("src/main.cn", text);
    let mut params = scene.doc("src/main.cn");
    params["previousResultId"] = first["result"]["resultId"].clone();
    let second = scene.request("textDocument/diagnostic", params);
    expect![[r#"
        [
          {
            "result": {
              "items": [
                {
                  "code": "CN2121",
                  "codeDescription": {
                    "href": "https://canoalang.org/errors/CN2121"
                  },
                  "message": "Expected `int`, found `string`.",
                  "range": {
                    "end": {
                      "character": 22,
                      "line": 1
                    },
                    "start": {
                      "character": 17,
                      "line": 1
                    }
                  },
                  "severity": 1,
                  "source": "canoa"
                }
              ],
              "kind": "full",
              "resultId": "1"
            }
          },
          {
            "result": {
              "kind": "unchanged",
              "resultId": "1"
            }
          }
        ]"#]]
    .assert_eq(&json(&json!([first, second])));
    expect!["[]"].assert_eq(&scene.messages());
}

// requests in a queue

const LOCAL: &str = "export fn main() {\n  const x = 1\n  print(x)\n}\n";

#[test]
fn a_request_and_its_cancel_in_one_batch() {
    let mut scene = Scene::new(&[("canoa.json", PROJECT), ("src/main.cn", LOCAL)]);
    scene.open("src/main.cn");
    let hover = scene.call("textDocument/hover", scene.after("src/main.cn", "print(x"));
    let cancel = json!({"method": "$/cancelRequest", "params": {"id": hover["id"]}});
    let answers = scene.batch(vec![hover, cancel]);
    expect![[r#"
        [
          {
            "error": {
              "code": -32800,
              "message": "Request cancelled"
            }
          }
        ]"#]]
    .assert_eq(&json(&json!(answers)));
}

#[test]
fn a_request_and_a_later_change_of_its_document_in_one_batch() {
    let mut scene = Scene::new(&[("canoa.json", PROJECT), ("src/main.cn", LOCAL)]);
    scene.open("src/main.cn");
    let first = scene.call("textDocument/hover", scene.after("src/main.cn", "print(x"));
    let change = scene.edit("src/main.cn", &LOCAL.replace("= 1", "= \"one\""));
    let second = scene.call("textDocument/hover", scene.after("src/main.cn", "print(x"));
    let answers = scene.batch(vec![first, change, second]);
    expect![[r#"
        [
          {
            "result": {
              "contents": {
                "kind": "markdown",
                "value": "```canoa\nconst x: int\n```"
              },
              "range": {
                "end": {
                  "character": 9,
                  "line": 2
                },
                "start": {
                  "character": 8,
                  "line": 2
                }
              }
            }
          },
          {
            "result": {
              "contents": {
                "kind": "markdown",
                "value": "```canoa\nconst x: string\n```"
              },
              "range": {
                "end": {
                  "character": 9,
                  "line": 2
                },
                "start": {
                  "character": 8,
                  "line": 2
                }
              }
            }
          }
        ]"#]]
    .assert_eq(&json(&json!(answers)));
}

#[test]
fn a_request_after_shutdown_and_a_later_change_in_one_batch() {
    let mut scene = Scene::new(&[("canoa.json", PROJECT), ("src/main.cn", LOCAL)]);
    scene.open("src/main.cn");
    let shutdown = scene.call("shutdown", Value::Null);
    let hover = scene.call("textDocument/hover", scene.after("src/main.cn", "print(x"));
    let change = scene.edit("src/main.cn", "export fn main() {}\n");
    let answers = scene.batch(vec![shutdown, hover, change]);
    expect![[r#"
        [
          {
            "result": null
          },
          {
            "error": {
              "code": -32600,
              "message": "Server has shut down"
            }
          }
        ]"#]]
    .assert_eq(&json(&json!(answers)));
    assert_eq!(scene.exit(), 0);
}

#[test]
fn a_request_and_a_change_of_another_document_in_one_batch() {
    let mut scene = Scene::new(&[
        ("canoa.json", PROJECT),
        ("src/api.cn", "export fn size(): int { return 1 }\n"),
        ("src/extra.cn", "export fn name(): int { return 1 }\n"),
        ("src/main.cn", READER),
    ]);
    scene.open("src/main.cn");
    scene.open("src/api.cn");
    let first = scene.call("textDocument/hover", scene.after("src/main.cn", "print(a"));
    let change = scene.edit("src/api.cn", "export fn size(): string { return \"a\" }\n");
    let second = scene.call("textDocument/hover", scene.after("src/main.cn", "print(a"));
    let answers = scene.batch(vec![first, change, second]);
    expect![[r#"
        [
          {
            "result": {
              "contents": {
                "kind": "markdown",
                "value": "```canoa\nconst a: int\n```"
              },
              "range": {
                "end": {
                  "character": 9,
                  "line": 6
                },
                "start": {
                  "character": 8,
                  "line": 6
                }
              }
            }
          },
          {
            "result": {
              "contents": {
                "kind": "markdown",
                "value": "```canoa\nconst a: string\n```"
              },
              "range": {
                "end": {
                  "character": 9,
                  "line": 6
                },
                "start": {
                  "character": 8,
                  "line": 6
                }
              }
            }
          }
        ]"#]]
    .assert_eq(&json(&json!(answers)));
}

// tiers

/// A loop that copies a `State` in each round: the warning W2 of step 5, so tier 2
/// (`values-and-ownership.md`, section 10.2).
const COPIES: &str = "type State = { items: int[], version: int }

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

#[test]
fn tier_two_comes_after_idle_and_only_while_current() {
    let record = both(|ext| {
        let path = format!("src/main.{ext}");
        let mut scene = Scene::with(&[("canoa.json", PROJECT), (&path, COPIES)], refreshing());
        scene.open(&path);
        let pull = |scene: &mut Scene, previous: &Value| {
            let mut params = scene.doc(&path);
            if !previous.is_null() {
                params["previousResultId"] = previous["result"]["resultId"].clone();
            }
            scene.request("textDocument/diagnostic", params)
        };
        let before = pull(&mut scene, &Value::Null);
        let opened = scene.messages();
        scene.idle();
        let refresh = scene.wait("workspace/diagnostic/refresh");
        let after = pull(&mut scene, &before);
        let unchanged = pull(&mut scene, &after);
        scene.change(&path, &COPIES.replace("rounds = 3", "rounds = 4"));
        let old = pull(&mut scene, &after);
        format!(
            "{}\n{opened}\n{}\n{}\n{}\n{}\n{}",
            json(&before),
            json(&refresh),
            json(&after),
            json(&unchanged),
            json(&old),
            scene.messages()
        )
    });
    expect![[r#"
        {
          "result": {
            "items": [
              {
                "code": "CN9002",
                "codeDescription": {
                  "href": "https://canoalang.org/errors/CN9002"
                },
                "message": "`rounds` is never changed; write `const`.",
                "range": {
                  "end": {
                    "character": 12,
                    "line": 10
                  },
                  "start": {
                    "character": 6,
                    "line": 10
                  }
                },
                "severity": 2,
                "source": "canoa"
              }
            ],
            "kind": "full",
            "resultId": "1"
          }
        }
        []
        {
          "method": "workspace/diagnostic/refresh"
        }
        {
          "result": {
            "items": [
              {
                "code": "CN9002",
                "codeDescription": {
                  "href": "https://canoalang.org/errors/CN9002"
                },
                "message": "`rounds` is never changed; write `const`.",
                "range": {
                  "end": {
                    "character": 12,
                    "line": 10
                  },
                  "start": {
                    "character": 6,
                    "line": 10
                  }
                },
                "severity": 2,
                "source": "canoa"
              },
              {
                "code": "CN3102",
                "codeDescription": {
                  "href": "https://canoalang.org/errors/CN3102"
                },
                "message": "this copies a `State` in every round of the loop\n\n`c` is used later at line 14",
                "range": {
                  "end": {
                    "character": 18,
                    "line": 12
                  },
                  "start": {
                    "character": 17,
                    "line": 12
                  }
                },
                "severity": 2,
                "source": "canoa"
              }
            ],
            "kind": "full",
            "resultId": "2"
          }
        }
        {
          "result": {
            "kind": "unchanged",
            "resultId": "2"
          }
        }
        {
          "result": {
            "items": [
              {
                "code": "CN9002",
                "codeDescription": {
                  "href": "https://canoalang.org/errors/CN9002"
                },
                "message": "`rounds` is never changed; write `const`.",
                "range": {
                  "end": {
                    "character": 12,
                    "line": 10
                  },
                  "start": {
                    "character": 6,
                    "line": 10
                  }
                },
                "severity": 2,
                "source": "canoa"
              }
            ],
            "kind": "full",
            "resultId": "3"
          }
        }
        []"#]].assert_eq(&record);
}

// project

const BAD_PROJECT: &str = r#"{ "src": "src", "targets": { "ts": { "platform": "moon" } } }"#;

#[test]
fn an_error_in_canoa_json_closed_then_open() {
    let mut scene = Scene::new(&[
        ("canoa.json", BAD_PROJECT),
        ("src/main.cn", "export fn main() {}\n"),
    ]);
    scene.open("src/main.cn");
    let closed = scene.messages();
    scene.open("canoa.json");
    let pull = scene.request("textDocument/diagnostic", scene.doc("canoa.json"));
    expect![[r#"
        [
          {
            "method": "window/showMessage",
            "params": {
              "message": "`canoa.json`: `platform` takes one of `browser`, `node`, `bun`, `deno`, and `moon` is given.",
              "type": 1
            }
          }
        ]"#]].assert_eq(&closed);
    expect![[r#"
        {
          "result": {
            "items": [
              {
                "code": "CN5004",
                "codeDescription": {
                  "href": "https://canoalang.org/errors/CN5004"
                },
                "message": "`platform` takes one of `browser`, `node`, `bun`, `deno`, and `moon` is given.",
                "range": {
                  "end": {
                    "character": 55,
                    "line": 0
                  },
                  "start": {
                    "character": 49,
                    "line": 0
                  }
                },
                "severity": 1,
                "source": "canoa"
              }
            ],
            "kind": "full",
            "resultId": "1"
          }
        }"#]].assert_eq(&json(&pull));
    expect!["[]"].assert_eq(&scene.messages());
}

const LIB: &str = r#"{ "name": "lib", "src": "src", "targets": { "ts": { "platform": "node" } } }"#;

#[test]
fn a_dependency_package_edited_in_its_own_document() {
    let mut scene = Scene::new(&[
        (
            "canoa.json",
            r#"{ "name": "app", "src": "src", "dependencies": { "lib": "./lib" }, "targets": { "ts": { "platform": "node" } } }"#,
        ),
        (
            "src/main.cn",
            "import { size } from \"lib/util\"\n\nexport fn main() {\n  const n = size()\n  print(n)\n}\n",
        ),
        ("lib/canoa.json", LIB),
        ("lib/src/util.cn", "export fn size(): int { return 1 }\n"),
    ]);
    scene.open("src/main.cn");
    scene.open("lib/canoa.json");
    scene.change(
        "lib/canoa.json",
        &LIB.replace(r#""src": "src""#, r#""src": "source""#),
    );
    let edited = scene.request("textDocument/diagnostic", scene.doc("lib/canoa.json"));
    let open = scene.messages();
    scene.close("lib/canoa.json");
    let back = scene.request("textDocument/hover", scene.after("src/main.cn", "print(n"));
    expect![[r#"
        {
          "result": {
            "items": [
              {
                "code": "CN5103",
                "codeDescription": {
                  "href": "https://canoalang.org/errors/CN5103"
                },
                "message": "The source folder `source` does not exist.",
                "range": {
                  "end": {
                    "character": 32,
                    "line": 0
                  },
                  "start": {
                    "character": 24,
                    "line": 0
                  }
                },
                "severity": 1,
                "source": "canoa"
              }
            ],
            "kind": "full",
            "resultId": "1"
          }
        }"#]]
    .assert_eq(&json(&edited));
    expect!["[]"].assert_eq(&open);
    expect![[r#"
        {
          "kind": "markdown",
          "value": "```canoa\nconst n: int\n```"
        }"#]]
    .assert_eq(&json(&back["result"]["contents"]));
    expect!["[]"].assert_eq(&scene.messages());
}

// root packages

#[test]
fn the_workspace_template() {
    let mut scene = Scene::new(&[
        (
            "shared/canoa.json",
            r#"{ "name": "shared", "src": "src", "targets": { "ts": { "platform": "node" } } }"#,
        ),
        (
            "shared/src/todo.cn",
            "export type Todo = { id: int, title: string, done: bool }\n\nexport fn open(todos: Todo[]): Todo[] {\n  return todos.filter((t) => !t.done)\n}\n",
        ),
        (
            "web/canoa.json",
            r#"{ "name": "web", "src": "src", "dependencies": { "shared": "../shared" }, "targets": { "ts": { "platform": "node" } } }"#,
        ),
        (
            "web/src/main.cn",
            "import { Todo, open } from \"shared/todo\"\n\nexport fn main() {\n  const todos: Todo[] = [{ id: 1, title: \"a\", done: false }]\n  print(open(todos).length)\n}\n",
        ),
    ]);
    scene.open("web/src/main.cn");
    scene.open("shared/src/todo.cn");
    let definition = scene.request(
        "textDocument/definition",
        scene.after("shared/src/todo.cn", "(todos: To"),
    );
    let shared = scene.request("textDocument/diagnostic", scene.doc("shared/src/todo.cn"));
    scene.change(
        "shared/src/todo.cn",
        &scene.texts["shared/src/todo.cn"].replace("title", "name"),
    );
    let web = scene.request("textDocument/diagnostic", scene.doc("web/src/main.cn"));
    expect![[r#"
        [
          {
            "result": [
              {
                "range": {
                  "end": {
                    "character": 16,
                    "line": 0
                  },
                  "start": {
                    "character": 12,
                    "line": 0
                  }
                },
                "uri": "shared/src/todo.cn"
              }
            ]
          },
          {
            "result": {
              "items": [],
              "kind": "full",
              "resultId": "1"
            }
          },
          {
            "result": {
              "items": [
                {
                  "code": "CN2334",
                  "codeDescription": {
                    "href": "https://canoalang.org/errors/CN2334"
                  },
                  "message": "Field `name` is missing.",
                  "range": {
                    "end": {
                      "character": 59,
                      "line": 3
                    },
                    "start": {
                      "character": 25,
                      "line": 3
                    }
                  },
                  "severity": 1,
                  "source": "canoa"
                },
                {
                  "code": "CN2330",
                  "codeDescription": {
                    "href": "https://canoalang.org/errors/CN2330"
                  },
                  "message": "This record has no field `title`.",
                  "range": {
                    "end": {
                      "character": 39,
                      "line": 3
                    },
                    "start": {
                      "character": 34,
                      "line": 3
                    }
                  },
                  "severity": 1,
                  "source": "canoa"
                }
              ],
              "kind": "full",
              "resultId": "1"
            }
          }
        ]"#]]
    .assert_eq(&json(&json!([definition, shared, web])));
    expect!["[]"].assert_eq(&scene.messages());
}

#[test]
fn a_dependency_added_then_removed() {
    let without = r#"{ "name": "app", "src": "src", "targets": { "ts": { "platform": "node" } } }"#;
    let with = without.replace(
        r#""src": "src","#,
        r#""src": "src", "dependencies": { "lib": "./lib" },"#,
    );
    let mut scene = Scene::new(&[
        ("canoa.json", without),
        (
            "src/main.cn",
            "import { size } from \"lib/util\"\n\nexport fn main() {\n  print(size())\n}\n",
        ),
        ("lib/canoa.json", LIB),
        ("lib/src/util.cn", "export fn size(): int { return 1 }\n"),
    ]);
    scene.open("src/main.cn");
    scene.open("canoa.json");
    let pull =
        |scene: &mut Scene| scene.request("textDocument/diagnostic", scene.doc("src/main.cn"));
    let before = pull(&mut scene);
    scene.change("canoa.json", &with);
    let added = pull(&mut scene);
    scene.change("canoa.json", without);
    let removed = pull(&mut scene);
    expect![[r#"
        [
          {
            "result": {
              "items": [
                {
                  "code": "CN2201",
                  "codeDescription": {
                    "href": "https://canoalang.org/errors/CN2201"
                  },
                  "message": "Cannot find the module `lib/util`.",
                  "range": {
                    "end": {
                      "character": 31,
                      "line": 0
                    },
                    "start": {
                      "character": 21,
                      "line": 0
                    }
                  },
                  "severity": 1,
                  "source": "canoa"
                }
              ],
              "kind": "full",
              "resultId": "1"
            }
          },
          {
            "result": {
              "items": [],
              "kind": "full",
              "resultId": "2"
            }
          },
          {
            "result": {
              "items": [
                {
                  "code": "CN2201",
                  "codeDescription": {
                    "href": "https://canoalang.org/errors/CN2201"
                  },
                  "message": "Cannot find the module `lib/util`.",
                  "range": {
                    "end": {
                      "character": 31,
                      "line": 0
                    },
                    "start": {
                      "character": 21,
                      "line": 0
                    }
                  },
                  "severity": 1,
                  "source": "canoa"
                }
              ],
              "kind": "full",
              "resultId": "3"
            }
          }
        ]"#]]
    .assert_eq(&json(&json!([before, added, removed])));
    expect!["[]"].assert_eq(&scene.messages());
}

#[test]
fn a_loose_file_and_a_file_outside_the_source_folder() {
    let mut scene = Scene::new(&[
        ("loose/notes.cn", "fn main( {\n  print(1)\n}\n"),
        ("pkg/canoa.json", PROJECT),
        ("pkg/src/main.cn", "export fn main() {}\n"),
        ("pkg/tools/gen.cn", "fn  helper() {   }\n"),
    ]);
    let mut record = Vec::new();
    scene.open("loose/notes.cn");
    record.push(scene.request("textDocument/diagnostic", scene.doc("loose/notes.cn")));
    record.push(scene.request("textDocument/formatting", scene.doc("loose/notes.cn")));
    record.push(scene.request("textDocument/hover", scene.after("loose/notes.cn", "pri")));
    scene.change("loose/notes.cn", "fn  main() {\n  print(1)\n}\n");
    record.push(scene.request("textDocument/formatting", scene.doc("loose/notes.cn")));
    scene.close("loose/notes.cn");
    scene.open("loose/notes.cn");
    scene.open("pkg/tools/gen.cn");
    record.push(scene.request("textDocument/diagnostic", scene.doc("pkg/tools/gen.cn")));
    record.push(scene.request("textDocument/formatting", scene.doc("pkg/tools/gen.cn")));
    record.push(scene.request(
        "textDocument/hover",
        scene.after("pkg/tools/gen.cn", "help"),
    ));
    expect![[r#"
        [
          {
            "result": {
              "items": [
                {
                  "code": "CN1110",
                  "codeDescription": {
                    "href": "https://canoalang.org/errors/CN1110"
                  },
                  "message": "Expected `,` or `}`, found `(`.",
                  "range": {
                    "end": {
                      "character": 8,
                      "line": 1
                    },
                    "start": {
                      "character": 7,
                      "line": 1
                    }
                  },
                  "severity": 1,
                  "source": "canoa"
                },
                {
                  "code": "CN1110",
                  "codeDescription": {
                    "href": "https://canoalang.org/errors/CN1110"
                  },
                  "message": "Expected `)`.",
                  "range": {
                    "end": {
                      "character": 1,
                      "line": 2
                    },
                    "start": {
                      "character": 1,
                      "line": 2
                    }
                  },
                  "severity": 1,
                  "source": "canoa"
                }
              ],
              "kind": "full",
              "resultId": "1"
            }
          },
          {
            "result": null
          },
          {
            "result": null
          },
          {
            "result": [
              {
                "newText": "",
                "range": {
                  "end": {
                    "character": 4,
                    "line": 0
                  },
                  "start": {
                    "character": 3,
                    "line": 0
                  }
                }
              }
            ]
          },
          {
            "result": {
              "items": [],
              "kind": "full",
              "resultId": "1"
            }
          },
          {
            "result": [
              {
                "newText": "helper() {",
                "range": {
                  "end": {
                    "character": 17,
                    "line": 0
                  },
                  "start": {
                    "character": 3,
                    "line": 0
                  }
                }
              }
            ]
          },
          {
            "result": null
          }
        ]"#]]
    .assert_eq(&json(&json!(record)));
    expect![[r#"
        [
          {
            "method": "window/showMessage",
            "params": {
              "message": "This file is not inside a Canoa package: no `canoa.json` above it. Only syntax errors and formatting work.",
              "type": 3
            }
          },
          {
            "method": "window/showMessage",
            "params": {
              "message": "This file is outside the source folder of its package `pkg/canoa.json`. Only syntax errors and formatting work.",
              "type": 3
            }
          }
        ]"#]].assert_eq(&scene.messages());
}

// positions

#[test]
fn positions_with_utf16_and_utf8() {
    let text = "export fn main() {\n  const s = \"é😀中\"; const n: int = s\n  print(n)\n}\n";
    let mut record = String::new();
    for encodings in [json!(["utf-16"]), json!(["utf-8"])] {
        let capabilities = json!({"general": {"positionEncodings": encodings}, "textDocument": {"diagnostic": {}}});
        let mut scene = Scene::with(
            &[("canoa.json", PROJECT), ("src/main.cn", text)],
            capabilities,
        );
        scene.open("src/main.cn");
        let pull = scene.request("textDocument/diagnostic", scene.doc("src/main.cn"));
        let hover = scene.request(
            "textDocument/hover",
            scene.after("src/main.cn", "; const n"),
        );
        let ranges = json!([
            pull["result"]["items"][0]["range"],
            hover["result"]["range"]
        ]);
        record += &format!("{}\n", serde_json::to_string(&ranges).unwrap());
    }
    expect![[r#"
        [{"end":{"character":36,"line":1},"start":{"character":35,"line":1}},{"end":{"character":27,"line":1},"start":{"character":26,"line":1}}]
        [{"end":{"character":41,"line":1},"start":{"character":40,"line":1}},{"end":{"character":32,"line":1},"start":{"character":31,"line":1}}]
    "#]].assert_eq(&record);
}

// completion

/// The labels of a completion right after `needle` in `src/main.<ext>`, once in a `.cn` and once
/// in a `.canoa` file.
fn complete(text: &str, needle: &str) -> String {
    both(|ext| {
        let path = format!("src/main.{ext}");
        let mut scene = Scene::new(&[("canoa.json", PROJECT), (&path, text)]);
        scene.open(&path);
        labels(&scene.request("textDocument/completion", scene.after(&path, needle)))
    })
}

#[test]
fn completion_offers_variants_after_a_leading_dot() {
    let text = "export enum Align { Left, Right }\nexport fn f(a: Align): bool { return a == . }\n";
    let labels = both(|ext| {
        let path = format!("src/layout.{ext}");
        let mut scene = Scene::new(&[("canoa.json", PROJECT), (&path, text)]);
        scene.open(&path);
        let answer = scene.request("textDocument/completion", scene.at(&path, 1, 43));
        labels(&answer)
    });
    expect![[r#"["Left", "Right"]"#]].assert_eq(&labels);
}

#[test]
fn completion_row_1_offers_nothing_in_comments_literals_and_target_text() {
    let text = "// a comment\nts`const value = 1`\n\n@rust(inline)\nfn helper() {}\n\nexport fn main() {\n  const n = 12\n  const c = 'x'\n  const s = \"word\"\n  const t = `text ${n} more`\n  print(n)\n}\n";
    let record: Vec<_> = [
        "// a com",
        "ts`const va",
        "@rust(inl",
        "= 1",
        "'x",
        "\"wo",
        "`te",
    ]
    .iter()
    .map(|needle| complete(text, needle))
    .collect();
    expect![[r#"
        []
        []
        []
        []
        []
        []
        []"#]]
    .assert_eq(&record.join("\n"));
}

#[test]
fn completion_expected_enum_of_an_argument_a_return_an_assignment_and_a_comparison() {
    let head = "enum Align { Left, Right }\n\nenum Shape { Circle(radius: float), Rect(width: float, height: float), Empty }\n\ntype Opt = { a: Align }\n\nfn take(n: int, a: Align) {}\n\nfn pick(s: Shape): Align { return Align.Left }\n\n";
    let record: Vec<_> = [
        ("fn f() {\n  take(1, .)\n}\n", "take(1, ."),
        ("fn f(): Align {\n  return .\n}\n", "return ."),
        (
            "fn f() {\n  let a: Align = .Left\n  a = .\n  print(a)\n}\n",
            "  a = .",
        ),
        ("fn f(a: Align): bool {\n  return a != .\n}\n", "a != ."),
        (
            "fn f(s: Shape) {\n  match (s) {\n    .\n  }\n}\n",
            "match (s) {\n    .",
        ),
        ("fn f(s: Shape) {\n  if (s is .) {}\n}\n", "s is ."),
        (
            "fn f() {\n  const o: Opt = { a: . }\n  print(o)\n}\n",
            "{ a: .",
        ),
        ("fn g(a: Align = .) {}\n", "Align = ."),
        ("type Two = { b: Align = . }\n", "b: Align = ."),
        (
            "fn f() {\n  const xs: Align[] = [.]\n  print(xs)\n}\n",
            "[.",
        ),
        (
            "fn f() {\n  const g = (): Align => { return . }\n  print(g)\n}\n",
            "=> { return .",
        ),
        ("fn f() {\n  take(1, pick(.))\n}\n", "pick(."),
    ]
    .iter()
    .map(|(body, needle)| complete(&format!("{head}{body}"), needle))
    .collect();
    expect![[r#"
        ["Left", "Right"]
        ["Left", "Right"]
        ["Left", "Right"]
        ["Left", "Right"]
        ["Circle", "Empty", "Rect"]
        ["Circle", "Empty", "Rect"]
        ["Left", "Right"]
        ["Left", "Right"]
        ["Left", "Right"]
        ["Left", "Right"]
        ["Left", "Right"]
        ["Circle", "Empty", "Rect"]"#]]
    .assert_eq(&record.join("\n"));
}

#[test]
fn completion_resolve_with_the_same_and_a_newer_version() {
    let record = both(|ext| {
        let path = format!("src/main.{ext}");
        let text = "/** The count of items. */\nfn total(): int { return 1 }\n\nexport fn main() {\n  print(tot)\n}\n";
        let mut scene = Scene::new(&[("canoa.json", PROJECT), (&path, text)]);
        scene.open(&path);
        let answer = scene.request("textDocument/completion", scene.after(&path, "print(tot"));
        let items = answer["result"]["items"].as_array().unwrap();
        let mut item = items
            .iter()
            .find(|item| item["label"] == "total")
            .unwrap()
            .clone();
        item["data"]["uri"] = json!(scene.uri(&path));
        let same = scene.request("completionItem/resolve", item.clone());
        scene.change(&path, &text.replace("print(tot)", "print(tota)"));
        let newer = scene.request("completionItem/resolve", item);
        json(&json!([
            same["result"]["documentation"],
            newer["result"]["documentation"]
        ]))
    });
    expect![[r#"
        [
          {
            "kind": "markdown",
            "value": "The count of items."
          },
          null
        ]"#]]
    .assert_eq(&record);
}

#[test]
fn completion_resolve_takes_the_item_at_its_index() {
    // `Pair` is a local value and a type: two items with one label, told apart by `data.index`.
    let text = "/** Two ints. */\ntype Pair = { left: int, right: int }\n\nexport fn main() {\n  /** Not a doc comment of a declaration. */\n  const Pair = 3\n  print(Pa)\n}\n";
    let record = both(|ext| {
        let path = format!("src/main.{ext}");
        let mut scene = Scene::new(&[("canoa.json", PROJECT), (&path, text)]);
        scene.open(&path);
        let answer = scene.request("textDocument/completion", scene.after(&path, "print(Pa"));
        let items = answer["result"]["items"].as_array().unwrap();
        let pairs: Vec<_> = items
            .iter()
            .filter(|item| item["label"] == "Pair")
            .cloned()
            .collect();
        let resolved: Vec<_> = pairs
            .into_iter()
            .map(|mut item| {
                item["data"]["uri"] = json!(scene.uri(&path));
                let answer = scene.request("completionItem/resolve", item);
                json!([answer["result"]["kind"], answer["result"]["documentation"]])
            })
            .collect();
        json(&json!(resolved))
    });
    expect![[r#"
        [
          [
            6,
            null
          ],
          [
            22,
            {
              "kind": "markdown",
              "value": "Two ints."
            }
          ]
        ]"#]]
    .assert_eq(&record);
}

/// The labels of a completion right after `needle` in `src/main.<ext>`, with the other files of the
/// project, once in a `.cn` and once in a `.canoa` file.
fn complete_in(files: &[(&str, &str)], text: &str, needle: &str) -> String {
    both(|ext| {
        let path = format!("src/main.{ext}");
        let mut files = files.to_vec();
        if !files.iter().any(|(path, _)| *path == "canoa.json") {
            files.push(("canoa.json", PROJECT));
        }
        files.push((&path, text));
        let mut scene = Scene::new(&files);
        scene.open(&path);
        labels(&scene.request("textDocument/completion", scene.after(&path, needle)))
    })
}

/// Each item of a completion answer as `label: detail`, one per line.
fn details(answer: &Value) -> String {
    let items = answer["result"]["items"]
        .as_array()
        .expect("a completion list");
    let lines: Vec<_> = items
        .iter()
        .map(|item| format!("{}: {}", item["label"].as_str().unwrap(), item["detail"]))
        .collect();
    lines.join("\n")
}

#[test]
fn completion_row_2_module_paths() {
    let files = [
        (
            "canoa.json",
            r#"{ "name": "app", "src": "src", "dependencies": { "lib": "./lib" }, "targets": { "ts": { "platform": "node" } } }"#,
        ),
        ("lib/canoa.json", LIB),
        ("lib/src/util.cn", "export fn size(): int { return 1 }\n"),
        ("src/days.cn", "export fn day(): int { return 1 }\n"),
        (
            "src/ui/view.cn",
            "import { day } from \"../d\"\n\nexport fn show() {}\n",
        ),
    ];
    let text = "import { day } from \"./d\"\n\nexport fn main() {}\n";
    let record = both(|ext| {
        let path = format!("src/main.{ext}");
        let mut files = files.to_vec();
        files.push((&path, text));
        let mut scene = Scene::new(&files);
        scene.open(&path);
        scene.open("src/ui/view.cn");
        let main = scene.request("textDocument/completion", scene.after(&path, "from \"./d"));
        let view = scene.request(
            "textDocument/completion",
            scene.after("src/ui/view.cn", "from \"../d"),
        );
        let edit = &main["result"]["items"][0]["textEdit"];
        format!("{}\n{}\n{}", labels(&main), labels(&view), json(edit))
    });
    expect![[r#"
        ["./days", "./ui/view", "lib/util", "std:env", "std:html", "std:http", "std:json", "std:process", "std:time"]
        ["../days", "../main", "lib/util", "std:env", "std:html", "std:http", "std:json", "std:process", "std:time"]
        {
          "newText": "./days",
          "range": {
            "end": {
              "character": 24,
              "line": 0
            },
            "start": {
              "character": 21,
              "line": 0
            }
          }
        }"#]]
    .assert_eq(&record);
}

#[test]
fn completion_row_3_import_names() {
    let files = [(
        "src/api.cn",
        "export type User = { name: string }\nexport fn greet(): string { return \"Hi\" }\nexport const limit = 1\nfn hidden() {}\n",
    )];
    let text = "import { greet,  } from \"./api\"\n\nexport fn main() {\n  print(greet())\n}\n";
    let record: Vec<_> = ["greet, ", "{ gre", "import "]
        .iter()
        .map(|needle| complete_in(&files, text, needle))
        .collect();
    expect![[r#"
        ["User", "limit"]
        ["User", "greet", "limit"]
        []"#]]
    .assert_eq(&record.join("\n"));
}

const MEMBERS: &str = "import * as api from \"./api\"

type Pair = { left: int, right: int }

impl Pair {
  fn sum(self): int { return self.left + self.right }
  fn origin(): Pair { return { left: 0, right: 0 } }
}

enum Align: string { Left = \"left\", Right = \"right\" }

export fn main(o: Pair?) {
  const p: Pair = { left: 1, right: 2 }
  print(p.sum())
  print(Pair.origin())
  print(Align.from(\"left\"))
  const a: Align = .Left
  print(a.raw)
  print(o?.left)
  print(api.greet())
}
";

#[test]
fn completion_row_4_members() {
    let files = [(
        "src/api.cn",
        "export fn greet(): string { return \"Hi\" }\nexport const limit = 1\n",
    )];
    let record: Vec<_> = ["(p.", "(Pair.", "(Align.", "(a.", "(o?.", "(api."]
        .iter()
        .map(|needle| complete_in(&files, MEMBERS, needle))
        .collect();
    expect![[r#"
        ["left", "right", "sum"]
        ["origin"]
        ["Left", "Right", "all", "from"]
        ["raw"]
        ["left", "right", "sum"]
        ["greet", "limit"]"#]]
    .assert_eq(&record.join("\n"));
    let record = both(|ext| {
        let path = format!("src/main.{ext}");
        let mut scene = Scene::new(&[("canoa.json", PROJECT), files[0], (&path, MEMBERS)]);
        scene.open(&path);
        details(&scene.request("textDocument/completion", scene.after(&path, "(p.")))
    });
    expect![[r#"
        left: "Pair.left: int"
        right: "Pair.right: int"
        sum: "impl Pair\nfn sum(self): int""#]]
    .assert_eq(&record);
}

#[test]
fn completion_row_6_raw_values() {
    let text = "export enum Align: string { Left = \"left\", Right = \"right\" }\n\nexport fn pad(text: string, align: Align): string { return text }\n\nexport fn main() {\n  print(pad(\"x\", \"r\"))\n}\n";
    let record = both(|ext| {
        let path = format!("src/main.{ext}");
        let mut scene = Scene::new(&[("canoa.json", PROJECT), (&path, text)]);
        scene.open(&path);
        let answer = scene.request(
            "textDocument/completion",
            scene.after(&path, "pad(\"x\", \"r"),
        );
        json(&answer["result"]["items"])
    });
    expect![[r#"
        [
          {
            "data": {
              "index": 0,
              "offset": 167,
              "uri": "src/main.cn",
              "version": 1
            },
            "detail": "Align.Left = \"left\"",
            "filterText": "\"left\"",
            "insertTextFormat": 1,
            "kind": 20,
            "label": ".Left",
            "sortText": "0000",
            "textEdit": {
              "newText": ".Left",
              "range": {
                "end": {
                  "character": 20,
                  "line": 5
                },
                "start": {
                  "character": 17,
                  "line": 5
                }
              }
            }
          },
          {
            "data": {
              "index": 1,
              "offset": 167,
              "uri": "src/main.cn",
              "version": 1
            },
            "detail": "Align.Right = \"right\"",
            "filterText": "\"right\"",
            "insertTextFormat": 1,
            "kind": 20,
            "label": ".Right",
            "sortText": "0001",
            "textEdit": {
              "newText": ".Right",
              "range": {
                "end": {
                  "character": 20,
                  "line": 5
                },
                "start": {
                  "character": 17,
                  "line": 5
                }
              }
            }
          }
        ]"#]]
    .assert_eq(&record);
}

#[test]
fn completion_row_7_types() {
    let files = [("src/api.cn", "export type User = { name: string }\n")];
    let head = "import * as api from \"./api\"\n\ntype Pair = { left: int }\n\n";
    let record: Vec<_> = [
        ("fn wrap<T>(value: T, other: ) {}\n", "other: "),
        ("fn f():  {}\n", "f(): "),
        ("fn f() {\n  const v: \n}\n", "v: "),
        ("fn g<T extends >() {}\n", "extends "),
        ("fn f() {\n  const x = 1 as \n}\n", "1 as "),
        ("const m: Map<string, > = 1\n", "string, "),
        ("type A = \n", "A = "),
        ("fn h(x: Pa) {}\n", "x: Pa"),
    ]
    .iter()
    .map(|(body, needle)| complete_in(&files, &format!("{head}{body}"), needle))
    .collect();
    expect![[r#"
        ["T", "Pair", "Array", "Bytes", "Error", "Map", "Math", "Range", "Result", "Set", "Task", "TextWriter", "bool", "char", "f32", "float", "i16", "i32", "i64", "i8", "int", "never", "string", "u16", "u32", "u64", "u8", "void", "api"]
        ["Pair", "Array", "Bytes", "Error", "Map", "Math", "Range", "Result", "Set", "Task", "TextWriter", "bool", "char", "f32", "float", "i16", "i32", "i64", "i8", "int", "never", "string", "u16", "u32", "u64", "u8", "void", "api"]
        ["Pair", "Array", "Bytes", "Error", "Map", "Math", "Range", "Result", "Set", "Task", "TextWriter", "bool", "char", "f32", "float", "i16", "i32", "i64", "i8", "int", "never", "string", "u16", "u32", "u64", "u8", "void", "api"]
        ["T", "Pair", "Array", "Bytes", "Error", "Map", "Math", "Range", "Result", "Set", "Task", "TextWriter", "bool", "char", "f32", "float", "i16", "i32", "i64", "i8", "int", "never", "string", "u16", "u32", "u64", "u8", "void", "api"]
        ["Pair", "Array", "Bytes", "Error", "Map", "Math", "Range", "Result", "Set", "Task", "TextWriter", "bool", "char", "f32", "float", "i16", "i32", "i64", "i8", "int", "never", "string", "u16", "u32", "u64", "u8", "void", "api"]
        ["Pair", "Array", "Bytes", "Error", "Map", "Math", "Range", "Result", "Set", "Task", "TextWriter", "bool", "char", "f32", "float", "i16", "i32", "i64", "i8", "int", "never", "string", "u16", "u32", "u64", "u8", "void", "api"]
        ["A", "Pair", "Array", "Bytes", "Error", "Map", "Math", "Range", "Result", "Set", "Task", "TextWriter", "bool", "char", "f32", "float", "i16", "i32", "i64", "i8", "int", "never", "string", "u16", "u32", "u64", "u8", "void", "api"]
        ["Pair", "Array", "Bytes", "Error", "Map", "Math", "Range", "Result", "Set", "Task", "TextWriter", "bool", "char", "f32", "float", "i16", "i32", "i64", "i8", "int", "never", "string", "u16", "u32", "u64", "u8", "void", "api"]"#]].assert_eq(&record.join("\n"));
}

#[test]
fn completion_leaves_out_the_names_of_a_lambda_or_an_arm_that_has_ended() {
    // Row 9 offers the parameters of the enclosing lambdas only; an expression body ends with no `}`.
    let text = "enum Shape { Circle(radius: float), Empty }\n\nexport fn main(shape: Shape) {\n  const step = (value: int) => value + 1\n  const size = match (shape) {\n    .Circle(radius) => radius,\n    .Empty => 0.0,\n  }\n  print(step(1))\n  print(size)\n}\n";
    let inside = complete(text, "=> val");
    let arm = complete(text, "=> rad");
    let after = complete(text, "print(si");
    assert!(inside.contains("\"value\""), "{inside}");
    assert!(arm.contains("\"radius\""), "{arm}");
    assert!(
        !after.contains("\"value\"") && !after.contains("\"radius\""),
        "{after}"
    );
    assert!(
        after.contains("\"step\"") && after.contains("\"size\""),
        "{after}"
    );
    // The word being typed at the end of an expression body is still inside it.
    let typing = complete(
        "export fn main() {\n  const step = (value: int) => val\n}\n",
        "=> val",
    );
    assert!(typing.contains("\"value\""), "{typing}");
    let typing = complete(
        "export fn main() { const step = (value: int) => val}",
        "=> val",
    );
    assert!(typing.contains("\"value\""), "{typing}");
}

#[test]
fn completion_row_8_items() {
    let text = "fn helper() {}\n\nimpl Item {\n  \n}\n\ntype Item = { size: int }\n";
    let record: Vec<_> = ["fn helper() {}\n", "impl Item {\n  "]
        .iter()
        .map(|needle| complete(text, needle))
        .collect();
    expect![[r##"
        ["#if", "async", "const", "enum", "export", "extern", "fn", "impl", "import", "let", "public", "test", "type"]
        ["#if", "async", "fn"]"##]]
    .assert_eq(&record.join("\n"));
}

const NAMES_9: &str = "import { greet } from \"./api\"
import * as api from \"./api\"

type Pair = { left: int, right: int }

const limit = 3

fn helper(): int { return 1 }

impl Pair {
  fn sum(self): int {
    return self.left
  }
}

export fn main(count: int) {
  const outer = 1
  if (count > 0) {
    const inner = 2
    const Pair = 3
    
  }
  print(outer ?? )
}
";

#[test]
fn completion_row_9_names_and_keywords() {
    let files = [(
        "src/api.cn",
        "export fn greet(): string { return \"Hi\" }\n",
    )];
    let record: Vec<_> = [
        "const Pair = 3\n    ",
        "print(",
        "outer ?? ",
        "\n    return ",
    ]
    .iter()
    .map(|needle| complete_in(&files, NAMES_9, needle))
    .collect();
    expect![[r##"
        ["Pair", "inner", "outer", "count", "helper", "limit", "main", "api", "greet", "assert", "assertEqual", "compare", "print", "trap", "Array", "Bytes", "Error", "Map", "Math", "Pair", "Range", "Result", "Set", "Task", "TextWriter", "bool", "char", "f32", "float", "i16", "i32", "i64", "i8", "int", "never", "string", "u16", "u32", "u64", "u8", "void", "#if", "async", "await", "break", "const", "continue", "false", "for", "if", "let", "match", "new", "null", "return", "spawn", "true", "try", "while"]
        ["outer", "count", "helper", "limit", "main", "api", "greet", "assert", "assertEqual", "compare", "print", "trap", "Array", "Bytes", "Error", "Map", "Math", "Pair", "Range", "Result", "Set", "Task", "TextWriter", "bool", "char", "f32", "float", "i16", "i32", "i64", "i8", "int", "never", "string", "u16", "u32", "u64", "u8", "void", "async", "await", "false", "match", "new", "null", "spawn", "true", "try"]
        ["outer", "count", "helper", "limit", "main", "api", "greet", "assert", "assertEqual", "compare", "print", "trap", "Array", "Bytes", "Error", "Map", "Math", "Pair", "Range", "Result", "Set", "Task", "TextWriter", "bool", "char", "f32", "float", "i16", "i32", "i64", "i8", "int", "never", "string", "u16", "u32", "u64", "u8", "void", "async", "await", "break", "continue", "false", "match", "new", "null", "return", "spawn", "true", "try"]
        ["helper", "limit", "main", "api", "greet", "assert", "assertEqual", "compare", "print", "trap", "Array", "Bytes", "Error", "Map", "Math", "Pair", "Range", "Result", "Set", "Task", "TextWriter", "bool", "char", "f32", "float", "i16", "i32", "i64", "i8", "int", "never", "string", "u16", "u32", "u64", "u8", "void", "async", "await", "false", "match", "new", "null", "self", "spawn", "true", "try"]"##]].assert_eq(&record.join("\n"));
}

// hover

/// The results of `method` right after each needle in `src/main.<ext>`, once in a `.cn` and once
/// in a `.canoa` file, with the other files of the project.
fn ask(method: &str, files: &[(&str, &str)], text: &str, needles: &[&str]) -> String {
    both(|ext| {
        let path = format!("src/main.{ext}");
        let mut files = files.to_vec();
        if !files.iter().any(|(path, _)| *path == "canoa.json") {
            files.push(("canoa.json", PROJECT));
        }
        files.push((&path, text));
        let mut scene = Scene::new(&files);
        scene.open(&path);
        let answers: Vec<_> = needles
            .iter()
            .map(|needle| scene.request(method, scene.after(&path, needle))["result"].clone())
            .collect();
        json(&json!(answers))
    })
}

const NAMES: &str = "import * as api from \"./api\"

type Pair = { left: int, right: int }

enum Shape { Circle(radius: float), Empty }

fn first<T>(items: T[]): T? { return items.first() }

export fn main() {
  const pair: Pair = { left: 1, right: 2 }
  print(pair.left)
  const shape: Shape = .Empty
  print(shape)
  print(api.size())
  print(first([1]))
}
";

#[test]
fn hover_on_a_local_a_parameter_a_field_a_variant_and_a_module_alias() {
    let files = [("src/api.cn", "export fn size(): int { return 1 }\n")];
    let needles = [
        "print(pai",
        "{ return ite",
        "print(pair.le",
        "= .Em",
        "print(ap",
    ];
    expect![[r#"
        [
          {
            "contents": {
              "kind": "markdown",
              "value": "```canoa\nconst pair: Pair\n```"
            },
            "range": {
              "end": {
                "character": 12,
                "line": 10
              },
              "start": {
                "character": 8,
                "line": 10
              }
            }
          },
          {
            "contents": {
              "kind": "markdown",
              "value": "```canoa\nitems: T[]\n```"
            },
            "range": {
              "end": {
                "character": 42,
                "line": 6
              },
              "start": {
                "character": 37,
                "line": 6
              }
            }
          },
          {
            "contents": {
              "kind": "markdown",
              "value": "```canoa\nPair.left: int\n```"
            },
            "range": {
              "end": {
                "character": 17,
                "line": 10
              },
              "start": {
                "character": 13,
                "line": 10
              }
            }
          },
          {
            "contents": {
              "kind": "markdown",
              "value": "```canoa\nShape.Empty\n```"
            },
            "range": {
              "end": {
                "character": 29,
                "line": 11
              },
              "start": {
                "character": 24,
                "line": 11
              }
            }
          },
          {
            "contents": {
              "kind": "markdown",
              "value": "```canoa\nmodule api\n```"
            },
            "range": {
              "end": {
                "character": 11,
                "line": 13
              },
              "start": {
                "character": 8,
                "line": 13
              }
            }
          }
        ]"#]]
    .assert_eq(&ask("textDocument/hover", &files, NAMES, &needles));
}

const POINT: &str = "type Point = { x: float, y: float }

impl Point {
  /** The length of the vector. */
  fn norm(self): float { return self.x + self.y }
}

fn largest<T extends Comparable>(items: T[]): T? {
  return items.first()
}

export fn main() {
  const p: Point = { x: 3.0, y: 4.0 }
  print(p.norm())
  print(largest([1, 2]))
}
";

#[test]
fn hover_on_a_function_of_an_impl_and_a_type_parameter() {
    let needles = ["p.no", "items: T", "items.fir", "fn larg"];
    let answers = ask("textDocument/hover", &[], POINT, &needles);
    expect![[r#"
        [
          {
            "contents": {
              "kind": "markdown",
              "value": "```canoa\nimpl Point\nfn norm(self): float\n```\n\nThe length of the vector."
            },
            "range": {
              "end": {
                "character": 14,
                "line": 13
              },
              "start": {
                "character": 10,
                "line": 13
              }
            }
          },
          {
            "contents": {
              "kind": "markdown",
              "value": "```canoa\nT extends Comparable\n```"
            },
            "range": {
              "end": {
                "character": 41,
                "line": 7
              },
              "start": {
                "character": 40,
                "line": 7
              }
            }
          },
          {
            "contents": {
              "kind": "markdown",
              "value": "```canoa\nimpl Array\nfn first(self): T?\n```"
            },
            "range": {
              "end": {
                "character": 20,
                "line": 8
              },
              "start": {
                "character": 15,
                "line": 8
              }
            }
          },
          {
            "contents": {
              "kind": "markdown",
              "value": "```canoa\nfn largest<T extends Comparable>(items: T[]): T?\n```"
            },
            "range": {
              "end": {
                "character": 10,
                "line": 7
              },
              "start": {
                "character": 3,
                "line": 7
              }
            }
          }
        ]"#]].assert_eq(&answers);
}

const PAD: &str = "/** The text with one space on the side of the alignment. */
public fn pad(text: string, align: Align): string {
  return align == .Left ? `${text} ` : ` ${text}`
}

public enum Align: string { Left = \"left\", Right = \"right\" }
";

const TWO_TARGETS: &str = r#"{ "src": "src", "targets": { "ts": { "platform": "node" }, "swift": { "module": "Pad" } } }"#;

#[test]
fn hover_on_a_public_declaration_with_the_native_lines_of_two_targets() {
    let files = [("canoa.json", TWO_TARGETS)];
    expect![[r#"
        [
          {
            "contents": {
              "kind": "markdown",
              "value": "```canoa\npublic fn pad(text: string, align: Align): string\n```\n\nThe text with one space on the side of the alignment.\n\n**ts**\n```ts\nexport function pad(text: string, align: Align): string [free]\n```\n\n**swift**\n```swift\nnonisolated public func pad(_ text: String, _ align: Align) -> String [free]\n```"
            },
            "range": {
              "end": {
                "character": 13,
                "line": 1
              },
              "start": {
                "character": 10,
                "line": 1
              }
            }
          }
        ]"#]].assert_eq(&ask("textDocument/hover", &files, PAD, &["public fn pa"]));
}

#[test]
fn hover_on_a_public_declaration_with_an_error_in_another_file() {
    let files = [
        ("canoa.json", TWO_TARGETS),
        ("src/broken.cn", "const n: int = \"one\"\n"),
    ];
    expect![[r#"
        [
          {
            "contents": {
              "kind": "markdown",
              "value": "```canoa\npublic fn pad(text: string, align: Align): string\n```\n\nThe text with one space on the side of the alignment.\n\nNative signatures appear when the package has no errors."
            },
            "range": {
              "end": {
                "character": 13,
                "line": 1
              },
              "start": {
                "character": 10,
                "line": 1
              }
            }
          }
        ]"#]].assert_eq(&ask("textDocument/hover", &files, PAD, &["public fn pa"]));
}

const NOW: &str = "/** The time in milliseconds. */\nextern fn nowMs(): int\n\nexport fn main() {\n  print(nowMs())\n}\n";

#[test]
fn hover_on_a_non_public_extern_fn() {
    let files = [("canoa.json", TWO_TARGETS)];
    expect![[r#"
        [
          {
            "contents": {
              "kind": "markdown",
              "value": "```canoa\nextern fn nowMs(): int\n```\n\nThe time in milliseconds.\n\n**ts**\n```ts\nexport function nowMs(): number\n```\n\n**swift**\n```swift\nfunc nowMs() -> Int\n```"
            },
            "range": {
              "end": {
                "character": 13,
                "line": 4
              },
              "start": {
                "character": 8,
                "line": 4
              }
            }
          }
        ]"#]].assert_eq(&ask("textDocument/hover", &files, NOW, &["print(now"]));
}

const INLINE: &str = "/** The time in milliseconds. */
extern fn nowMs(): int {
  ts`Date.now()`
}

extern type View { ts`HTMLElement` swift`UIView` }

export fn main() {
  print(nowMs())
}
";

#[test]
fn hover_on_an_inline_extern_fn_and_an_extern_type() {
    let files = [("canoa.json", TWO_TARGETS)];
    expect![[r#"
        [
          {
            "contents": {
              "kind": "markdown",
              "value": "```canoa\nextern fn nowMs(): int\n```\n\nThe time in milliseconds.\n\n**ts**\n```ts\nfunction nowMs(): number\n```\n\n**swift**\n```swift\nfunc nowMs() -> Int\n```"
            },
            "range": {
              "end": {
                "character": 13,
                "line": 8
              },
              "start": {
                "character": 8,
                "line": 8
              }
            }
          },
          {
            "contents": {
              "kind": "markdown",
              "value": "```canoa\nextern type View\n```\n\n**ts**\n```ts\ntype View = HTMLElement\n```\n\n**swift**\n```swift\nUIView\n```"
            },
            "range": {
              "end": {
                "character": 16,
                "line": 5
              },
              "start": {
                "character": 12,
                "line": 5
              }
            }
          }
        ]"#]].assert_eq(&ask(
        "textDocument/hover",
        &files,
        INLINE,
        &["print(now", "extern type Vi"],
    ));
}

// signature help

#[test]
fn signature_help_at_each_comma_and_after_a_rest_parameter() {
    let text = "fn add(a: int, b: int, c: int): int { return a + b + c }\n\nfn sum(first: int, ...rest: int[]): int { return first }\n\nexport fn main() {\n  print(add(1, 2, 3))\n  print(sum(1, 2, 3, 4))\n}\n";
    let needles = ["add(1", "add(1, 2", "add(1, 2, 3", "sum(1, 2, 3, 4"];
    expect![[r#"
        [
          {
            "activeParameter": 0,
            "activeSignature": 0,
            "signatures": [
              {
                "label": "fn add(a: int, b: int, c: int): int",
                "parameters": [
                  {
                    "label": [
                      7,
                      13
                    ]
                  },
                  {
                    "label": [
                      15,
                      21
                    ]
                  },
                  {
                    "label": [
                      23,
                      29
                    ]
                  }
                ]
              }
            ]
          },
          {
            "activeParameter": 1,
            "activeSignature": 0,
            "signatures": [
              {
                "label": "fn add(a: int, b: int, c: int): int",
                "parameters": [
                  {
                    "label": [
                      7,
                      13
                    ]
                  },
                  {
                    "label": [
                      15,
                      21
                    ]
                  },
                  {
                    "label": [
                      23,
                      29
                    ]
                  }
                ]
              }
            ]
          },
          {
            "activeParameter": 2,
            "activeSignature": 0,
            "signatures": [
              {
                "label": "fn add(a: int, b: int, c: int): int",
                "parameters": [
                  {
                    "label": [
                      7,
                      13
                    ]
                  },
                  {
                    "label": [
                      15,
                      21
                    ]
                  },
                  {
                    "label": [
                      23,
                      29
                    ]
                  }
                ]
              }
            ]
          },
          {
            "activeParameter": 1,
            "activeSignature": 0,
            "signatures": [
              {
                "label": "fn sum(first: int, ...rest: int[]): int",
                "parameters": [
                  {
                    "label": [
                      7,
                      17
                    ]
                  },
                  {
                    "label": [
                      19,
                      33
                    ]
                  }
                ]
              }
            ]
          }
        ]"#]]
    .assert_eq(&ask("textDocument/signatureHelp", &[], text, &needles));
}

#[test]
fn signature_help_in_a_call_with_no_closing_parenthesis() {
    let text = "/** Adds two numbers. */\nfn add(a: int, b: int): int { return a + b }\n\nexport fn main() {\n  print(add(1, \n}\n";
    expect![[r#"
        [
          {
            "activeParameter": 1,
            "activeSignature": 0,
            "signatures": [
              {
                "documentation": {
                  "kind": "markdown",
                  "value": "Adds two numbers."
                },
                "label": "fn add(a: int, b: int): int",
                "parameters": [
                  {
                    "label": [
                      7,
                      13
                    ]
                  },
                  {
                    "label": [
                      15,
                      21
                    ]
                  }
                ]
              }
            ]
          }
        ]"#]]
    .assert_eq(&ask("textDocument/signatureHelp", &[], text, &["add(1, "]));
}

// definition

#[test]
fn definition_of_a_local_an_imported_name_a_module_a_shorthand_field_and_a_prelude_name() {
    let files = [("src/api.cn", "export fn size(): int { return 1 }\n")];
    let text = "import { size } from \"./api\"\nimport * as api from \"./api\"\n\ntype Item = { title: string }\n\nexport fn main() {\n  const title = \"a\"\n  const item: Item = { title }\n  print(size())\n  print(api.size())\n  print(item.title)\n}\n";
    let needles = [
        ": Item = { tit",
        "print(ite",
        "import { si",
        "print(siz",
        "print(ap",
        "item.tit",
        "pri",
    ];
    let answers = ask("textDocument/definition", &files, text, &needles);
    let ranges: Vec<Value> = serde_json::from_str(&answers).unwrap();
    let lines: Vec<_> = ranges
        .iter()
        .map(|answer| match answer.as_array() {
            None => "null".to_string(),
            Some(locations) => locations
                .iter()
                .map(|location| {
                    let range = &location["range"];
                    format!(
                        "{} {}:{}-{}:{}",
                        location["uri"].as_str().unwrap(),
                        range["start"]["line"],
                        range["start"]["character"],
                        range["end"]["line"],
                        range["end"]["character"]
                    )
                })
                .collect::<Vec<_>>()
                .join(", "),
        })
        .collect();
    expect![[r#"
        src/main.cn 6:8-6:13
        src/main.cn 7:8-7:12
        src/api.cn 0:10-0:14
        src/api.cn 0:10-0:14
        src/api.cn 0:0-0:0
        src/main.cn 3:14-3:19
        null"#]]
    .assert_eq(&lines.join("\n"));
}

// symbols

#[test]
fn document_symbols_of_every_row_and_items_in_if() {
    let text = "/** A point. */
type Point = {
  /** Across. */
  x: float,
  y: float,
}

type Id = int

extern type View {
  ts`HTMLElement`
}

enum Shape { Circle(radius: float), Empty }

impl Point {
  fn norm(self): float { return self.x }
  const ORIGIN: float = 0.0
}

const limit = 3

let count = 0

/** Runs. */
@ts(inline)
fn run() {}

extern fn nowMs(): int

#if (ts) {
  fn onlyTs() {}
}

test \"adds\" {
  assert(1 + 1 == 2)
}

test `plain` {
  assertEqual(\"a\", \"a\")
}
";
    let record = both(|ext| {
        let path = format!("src/main.{ext}");
        let mut scene = Scene::new(&[("canoa.json", PROJECT), (&path, text)]);
        scene.open(&path);
        let answer = scene.request("textDocument/documentSymbol", scene.doc(&path));
        fn line(symbol: &Value, depth: usize, out: &mut Vec<String>) {
            let at = |range: &Value| {
                format!(
                    "{}:{}-{}:{}",
                    range["start"]["line"],
                    range["start"]["character"],
                    range["end"]["line"],
                    range["end"]["character"]
                )
            };
            out.push(format!(
                "{}{} {} {} {}",
                "  ".repeat(depth),
                symbol["name"].as_str().unwrap(),
                symbol["kind"],
                at(&symbol["range"]),
                at(&symbol["selectionRange"])
            ));
            for child in symbol["children"].as_array().unwrap() {
                line(child, depth + 1, out);
            }
        }
        let mut out = Vec::new();
        for symbol in answer["result"].as_array().unwrap() {
            line(symbol, 0, &mut out);
        }
        out.join("\n")
    });
    expect![[r#"
        Point 23 0:0-5:1 1:5-1:10
          x 8 2:2-3:10 3:2-3:3
          y 8 4:2-4:10 4:2-4:3
        Id 26 7:0-7:13 7:5-7:7
        View 5 9:0-11:1 9:12-9:16
        Shape 10 13:0-13:43 13:5-13:10
          Circle 22 13:13-13:34 13:13-13:19
          Empty 22 13:36-13:41 13:36-13:41
        impl Point 5 15:0-18:1 15:5-15:10
          norm 6 16:2-16:40 16:5-16:9
          ORIGIN 14 17:2-17:27 17:8-17:14
        limit 14 20:0-20:15 20:6-20:11
        count 13 22:0-22:13 22:4-22:9
        run 12 24:0-26:11 26:3-26:6
        nowMs 12 28:0-28:22 28:10-28:15
        onlyTs 12 31:2-31:16 31:5-31:11
        test "adds" 12 34:0-36:1 34:5-34:11
        test "plain" 12 38:0-40:1 38:5-38:12"#]]
    .assert_eq(&record);
}

// formatting

#[test]
fn formatting_a_text_that_changes_one_that_does_not_and_one_with_a_syntax_error() {
    let record = both(|ext| {
        let path = format!("src/main.{ext}");
        let mut scene = Scene::new(&[
            ("canoa.json", PROJECT),
            (&path, "export fn main()   {\n    print( 1 )\n}\n"),
        ]);
        scene.open(&path);
        let mut answers = vec![scene.request("textDocument/formatting", scene.doc(&path))];
        scene.change(&path, "export fn main() {\n  print(1)\n}\n");
        answers.push(scene.request("textDocument/formatting", scene.doc(&path)));
        scene.change(&path, "export fn main( {\n  print(1)\n}\n");
        answers.push(scene.request("textDocument/formatting", scene.doc(&path)));
        json(&json!(answers))
    });
    expect![[r#"
        [
          {
            "result": [
              {
                "newText": "{\n  print(1",
                "range": {
                  "end": {
                    "character": 13,
                    "line": 1
                  },
                  "start": {
                    "character": 17,
                    "line": 0
                  }
                }
              }
            ]
          },
          {
            "result": []
          },
          {
            "result": null
          }
        ]"#]]
    .assert_eq(&record);
}

// code actions

/// The code actions of the whole text of `src/main.cn` with this `context.only`.
fn actions(text: &str, only: Value) -> String {
    let mut scene = Scene::new(&[("canoa.json", PROJECT), ("src/main.cn", text)]);
    scene.open("src/main.cn");
    let end = json!({"line": text.lines().count(), "character": 0});
    let range = json!({"start": {"line": 0, "character": 0}, "end": end});
    let params = json!({"textDocument": {"uri": scene.uri("src/main.cn")}, "range": range, "context": {"diagnostics": [], "only": only}});
    json(&scene.request("textDocument/codeAction", params))
}

#[test]
fn code_actions_a_safe_fix_of_syn14_and_a_fix_that_is_not_safe() {
    let record = [
        actions(
            "export fn main() {\n  print(1 === 1)\n}\n",
            json!(["quickfix"]),
        ),
        actions(
            "fn between(x: int): bool {\n  return 1 < x < 3\n}\n",
            json!(["quickfix"]),
        ),
    ];
    expect![[r#"
        {
          "result": [
            {
              "diagnostics": [
                {
                  "code": "CN1531",
                  "codeDescription": {
                    "href": "https://canoalang.org/errors/CN1531"
                  },
                  "message": "Canoa has one equality, and it compares by content: write `==`.",
                  "range": {
                    "end": {
                      "character": 13,
                      "line": 1
                    },
                    "start": {
                      "character": 10,
                      "line": 1
                    }
                  },
                  "severity": 1,
                  "source": "canoa"
                }
              ],
              "edit": {
                "changes": {
                  "src/main.cn": [
                    {
                      "newText": "==",
                      "range": {
                        "end": {
                          "character": 13,
                          "line": 1
                        },
                        "start": {
                          "character": 10,
                          "line": 1
                        }
                      }
                    }
                  ]
                }
              },
              "isPreferred": true,
              "kind": "quickfix",
              "title": "Write `==`"
            }
          ]
        }
        {
          "result": [
            {
              "diagnostics": [
                {
                  "code": "CN2322",
                  "codeDescription": {
                    "href": "https://canoalang.org/errors/CN2322"
                  },
                  "message": "`a < b < c` compares a `bool`. Write `a < b && b < c`.",
                  "range": {
                    "end": {
                      "character": 18,
                      "line": 1
                    },
                    "start": {
                      "character": 9,
                      "line": 1
                    }
                  },
                  "severity": 1,
                  "source": "canoa"
                }
              ],
              "edit": {
                "changes": {
                  "src/main.cn": [
                    {
                      "newText": " && x",
                      "range": {
                        "end": {
                          "character": 14,
                          "line": 1
                        },
                        "start": {
                          "character": 14,
                          "line": 1
                        }
                      }
                    }
                  ]
                }
              },
              "isPreferred": false,
              "kind": "quickfix",
              "title": "Write `a < b && b < c`"
            }
          ]
        }"#]]
    .assert_eq(&record.join("\n"));
}

#[test]
fn code_actions_fix_all_over_three_rounds_and_the_filters() {
    let text = "export fn main() {\n  var x = 1\n  print(x === 1)\n}\n";
    let record = [
        actions(text, json!(["source.fixAll.canoa"])),
        actions(text, json!(["source"])),
        actions(text, json!(["quickfix"])),
    ];
    expect![[r#"
        {
          "result": [
            {
              "edit": {
                "changes": {
                  "src/main.cn": [
                    {
                      "newText": "const x = 1\n  print(x ",
                      "range": {
                        "end": {
                          "character": 11,
                          "line": 2
                        },
                        "start": {
                          "character": 2,
                          "line": 1
                        }
                      }
                    }
                  ]
                }
              },
              "kind": "source.fixAll.canoa",
              "title": "Apply all safe fixes"
            }
          ]
        }
        {
          "result": [
            {
              "edit": {
                "changes": {
                  "src/main.cn": [
                    {
                      "newText": "const x = 1\n  print(x ",
                      "range": {
                        "end": {
                          "character": 11,
                          "line": 2
                        },
                        "start": {
                          "character": 2,
                          "line": 1
                        }
                      }
                    }
                  ]
                }
              },
              "kind": "source.fixAll.canoa",
              "title": "Apply all safe fixes"
            }
          ]
        }
        {
          "result": [
            {
              "diagnostics": [
                {
                  "code": "CN1504",
                  "codeDescription": {
                    "href": "https://canoalang.org/errors/CN1504"
                  },
                  "message": "Canoa declares a variable with `let`, or with `const` when it never changes: `let x = ...`.",
                  "range": {
                    "end": {
                      "character": 5,
                      "line": 1
                    },
                    "start": {
                      "character": 2,
                      "line": 1
                    }
                  },
                  "severity": 1,
                  "source": "canoa"
                }
              ],
              "edit": {
                "changes": {
                  "src/main.cn": [
                    {
                      "newText": "let",
                      "range": {
                        "end": {
                          "character": 5,
                          "line": 1
                        },
                        "start": {
                          "character": 2,
                          "line": 1
                        }
                      }
                    }
                  ]
                }
              },
              "isPreferred": true,
              "kind": "quickfix",
              "title": "Write `let`"
            },
            {
              "diagnostics": [
                {
                  "code": "CN1531",
                  "codeDescription": {
                    "href": "https://canoalang.org/errors/CN1531"
                  },
                  "message": "Canoa has one equality, and it compares by content: write `==`.",
                  "range": {
                    "end": {
                      "character": 13,
                      "line": 2
                    },
                    "start": {
                      "character": 10,
                      "line": 2
                    }
                  },
                  "severity": 1,
                  "source": "canoa"
                }
              ],
              "edit": {
                "changes": {
                  "src/main.cn": [
                    {
                      "newText": "==",
                      "range": {
                        "end": {
                          "character": 13,
                          "line": 2
                        },
                        "start": {
                          "character": 10,
                          "line": 2
                        }
                      }
                    }
                  ]
                }
              },
              "isPreferred": true,
              "kind": "quickfix",
              "title": "Write `==`"
            }
          ]
        }"#]].assert_eq(&record.join("\n"));
}

// stage B

#[test]
fn stage_b_without_a_typescript_package() {
    let files = [
        ("canoa.json", PROJECT),
        ("src/main.cn", "export fn main() {\n  print(1)\n}\n"),
    ];
    let mut scene = Scene::with(&files, refreshing());
    scene.open("src/main.cn");
    scene.open("canoa.json");
    scene.notify("textDocument/didSave", scene.doc("src/main.cn"));
    scene.idle();
    let refresh = scene.wait("workspace/diagnostic/refresh");
    let pull = scene.request("textDocument/diagnostic", scene.doc("canoa.json"));
    expect![[r#"
        [
          {
            "method": "workspace/diagnostic/refresh"
          },
          {
            "result": {
              "items": [
                {
                  "code": "CN5202",
                  "codeDescription": {
                    "href": "https://canoalang.org/errors/CN5202"
                  },
                  "message": "TypeScript target code was not checked: the project has no `typescript` package.",
                  "range": {
                    "end": {
                      "character": 33,
                      "line": 0
                    },
                    "start": {
                      "character": 29,
                      "line": 0
                    }
                  },
                  "severity": 2,
                  "source": "canoa"
                }
              ],
              "kind": "full",
              "resultId": "1"
            }
          }
        ]"#]].assert_eq(&json(&json!([refresh, pull])));
}

#[test]
fn stage_b_a_save_puts_each_root_package_of_the_file_into_the_queue() {
    let files = [
        (
            "shared/canoa.json",
            r#"{ "name": "shared", "src": "src", "targets": { "ts": { "platform": "node" } } }"#,
        ),
        (
            "shared/src/todo.cn",
            "export type Todo = { id: int, done: bool }\n",
        ),
        (
            "web/canoa.json",
            r#"{ "name": "web", "src": "src", "dependencies": { "shared": "../shared" }, "targets": { "ts": { "platform": "node" } } }"#,
        ),
        (
            "web/src/main.cn",
            "import { Todo } from \"shared/todo\"\n\nexport fn main() {\n  const todo: Todo = { id: 1, done: false }\n  print(todo.id)\n}\n",
        ),
    ];
    let mut scene = Scene::with(&files, refreshing());
    scene.open("web/src/main.cn");
    scene.open("shared/src/todo.cn");
    scene.open("web/canoa.json");
    scene.open("shared/canoa.json");
    scene.notify("textDocument/didSave", scene.doc("shared/src/todo.cn"));
    scene.idle();
    scene.wait("workspace/diagnostic/refresh");
    scene.wait("workspace/diagnostic/refresh");
    let web = scene.request("textDocument/diagnostic", scene.doc("web/canoa.json"));
    let shared = scene.request("textDocument/diagnostic", scene.doc("shared/canoa.json"));
    let codes = |pull: &Value| pull["result"]["items"][0]["code"].clone();
    expect![[r#"
        [
          "CN5202",
          "CN5202"
        ]"#]]
    .assert_eq(&json(&json!([codes(&web), codes(&shared)])));
}

#[test]
fn stage_b_a_save_during_a_job_runs_the_job_again() {
    let text = "export fn main() {\n  print(1)\n}\n";
    let mut scene = Scene::with(
        &[("canoa.json", PROJECT), ("src/main.cn", text)],
        refreshing(),
    );
    scene.open("src/main.cn");
    scene.open("canoa.json");
    scene.notify("textDocument/didSave", scene.doc("src/main.cn"));
    // The first job takes the text before the change, so its result is old and never returned;
    // only the job of the second save sends a refresh.
    let idle = json!({"method": "canoa/idle"});
    let change = scene.edit("src/main.cn", &text.replace('1', "2"));
    let save = json!({"method": "textDocument/didSave", "params": scene.doc("src/main.cn")});
    scene.batch(vec![idle, change, save]);
    let refresh = scene.wait("workspace/diagnostic/refresh");
    let pull = scene.request("textDocument/diagnostic", scene.doc("canoa.json"));
    expect![[r#"
        [
          {
            "method": "workspace/diagnostic/refresh"
          },
          "CN5202"
        ]"#]]
    .assert_eq(&json(&json!([refresh, pull["result"]["items"][0]["code"]])));
}
