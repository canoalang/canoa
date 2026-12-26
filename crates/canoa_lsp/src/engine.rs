//! The TypeScript engine: the client of `tsc --api` of a project (editors and LSP, section 4; TOOL7). Every method name
//! and field of its protocol is here; `canoa_host` knows only frames.
use canoa_base::Span;
use canoa_host::{Child, HostError};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// The wire form of one minor version of `tsc --api` (section 4.7).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Wire {
    V7_0,
    V7_1,
}

impl Wire {
    fn of(version: (u16, u16)) -> Option<Wire> {
        match version {
            (7, 0) => Some(Wire::V7_0),
            (7, 1) => Some(Wire::V7_1),
            _ => None,
        }
    }
}

/// The `tsc` that serves the root package in `root`, or the message that says why there is none (section 4.2, rule 3).
pub(crate) fn find(root: &Path) -> Result<(PathBuf, Wire), String> {
    let Some(tsc) = canoa_host::editor_tsc(root) else {
        return Err("The project has no `typescript` package, so Canoa gives no suggestions on TypeScript values.".into());
    };
    let version = tsc.version;
    let mut numbers = version.split('.').map_while(|part| part.parse().ok());
    let minor = numbers.next().zip(numbers.next());
    if minor.is_some_and(|(major, _)| major < 7) {
        return Err(format!(
            "TypeScript `{version}` has no editor API. Suggestions on TypeScript values need `typescript` 7.0 or later."
        ));
    }
    let supported = canoa_host::SUPPORTED_TSC;
    let Some(wire) = minor
        .filter(|minor| supported.contains(minor))
        .and_then(Wire::of)
    else {
        let versions: Vec<_> = supported
            .iter()
            .filter(|row| Wire::of(**row).is_some())
            .map(|(major, minor)| format!("`{major}.{minor}`"))
            .collect();
        return Err(format!(
            "TypeScript `{version}` is not a supported version for suggestions: {}.",
            versions.join(", ")
        ));
    };
    match tsc.program {
        Ok(program) => Ok((program, wire)),
        Err(package) => Err(format!(
            "`typescript` `{version}` needs the package `{package}`."
        )),
    }
}

/// A position in a file of the check folder: its absolute path and a UTF-16 offset from the start of the file.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct EnginePos {
    pub file: PathBuf,
    pub utf16: u32,
}

/// One question of the server (section 4.6).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Ask {
    Hover,
    Definition,
    /// `member`: right after a `.` of Canoa code, not in raw text.
    Completion {
        member: bool,
    },
    /// The position is on the last word of the callee.
    Signature,
}

/// One entry of `getCompletionsAtPosition`. `kind` is a number of the LSP `CompletionItemKind`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct EngineItem {
    pub name: String,
    pub kind: Value,
    pub sort: Value,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Answer {
    /// `named`: a symbol with a name stands at the position.
    Hover {
        named: bool,
        /// The word of a declaration that is only a type; `type_text` is then empty.
        head: Option<&'static str>,
        type_text: String,
        doc: String,
    },
    Completion(Vec<EngineItem>),
    /// The declaration of `name` starts at this offset of a file, before its comments.
    Definition {
        at: EnginePos,
        name: String,
    },
    Signature {
        type_text: String,
        doc: String,
    },
    /// The engine had no answer, or a call failed.
    Nothing,
}

/// A hover or a signature in progress.
struct Question {
    id: Value,
    ask: Ask,
    at: EnginePos,
    named: bool,
    /// The word of the declaration of an interface or of a type alias.
    head: Option<&'static str>,
    /// The handle of the symbol, or `null`.
    symbol: Value,
    type_text: String,
    /// The index of the node that declares the symbol, for a definition.
    node: usize,
}

enum Op {
    Changed(Vec<(PathBuf, Arc<str>)>),
    Ask(Value, Ask, EnginePos),
}

/// A call that waits for its answer.
enum Call {
    Initialize,
    Open,
    /// With the snapshot before the change.
    Changed(Value),
    Release,
    Completion(Value),
    Symbol(Question),
    Alias(Question),
    Type(Question),
    Text(Question),
    Doc(Question),
    Source(Question),
}

/// The engine of one root package. It sends one call at a time: a question reads the snapshot that the changes before
/// it made.
pub(crate) struct Engine {
    child: Child,
    wire: Wire,
    config: PathBuf,
    next_id: u64,
    /// The handles of the last snapshot and of the project; `None` before the project is open.
    open: Option<(Value, Value)>,
    queue: VecDeque<Op>,
    running: Option<(u64, Call)>,
}

/// `SymbolFlags.Alias`.
const ALIAS: u64 = 2_097_152;
/// `SymbolFlags.Interface` and `SymbolFlags.TypeAlias`: names with no value of their own.
const INTERFACE: u64 = 64;
const TYPE_ALIAS: u64 = 524_288;
/// `SymbolFlags.Variable`, `SymbolFlags.Function` and `SymbolFlags.Class`: an interface can have the name of a value.
const VALUE: u64 = 3 | 16 | 32;
/// `TypeFormatFlags.NoTruncation`.
const NO_TRUNCATION: u32 = 1;

impl Engine {
    /// Starts `<tsc> --api --async --cwd <root>`, sends `initialize`, and opens
    /// `<root>/.canoa/check/ts/tsconfig.json`. Frames go to `on_event`.
    // `--runExternalCode` is never passed: it would start programs that the `tsconfig.json` names.
    pub fn start(
        tsc: &Path,
        root: &Path,
        wire: Wire,
        on_event: impl FnMut(Option<Vec<u8>>) + Send + 'static,
    ) -> Result<Engine, HostError> {
        let cwd = root.to_string_lossy();
        let args = ["--api", "--async", "--cwd", &cwd];
        let child = Child::start(tsc, &args, root, on_event)?;
        Ok(Engine::with(child, root, wire))
    }

    fn with(child: Child, root: &Path, wire: Wire) -> Engine {
        let mut engine = Engine {
            child,
            wire,
            config: root.join(".canoa/check/ts/tsconfig.json"),
            next_id: 0,
            open: None,
            queue: VecDeque::new(),
            running: None,
        };
        engine.call(Call::Initialize, "initialize", json!({}));
        engine
    }

    /// Tells the engine that the server wrote these files of the check folder, with these texts.
    pub fn changed(&mut self, files: Vec<(PathBuf, Arc<str>)>) {
        if !files.is_empty() {
            self.queue.push_back(Op::Changed(files));
            self.next();
        }
    }

    /// Puts a question to the engine. The answer comes later from `on_frame`.
    pub fn ask(&mut self, waiting: Value, ask: Ask, at: EnginePos) {
        self.queue.push_back(Op::Ask(waiting, ask, at));
        self.next();
    }

    /// Reads one frame of the engine. Returns the answer of a question when its last call is answered. An error means
    /// that the engine is broken: the frame is not JSON-RPC, or it answers an unknown id (section 4.8).
    pub fn on_frame(&mut self, frame: &[u8]) -> Result<Option<(Value, Answer)>, String> {
        let message: Value = serde_json::from_slice(frame)
            .ok()
            .filter(|message: &Value| message["jsonrpc"] == "2.0")
            .ok_or("a frame of the TypeScript engine is not JSON-RPC")?;
        if message.get("method").is_some() {
            return Ok(None);
        }
        let (_, call) = self
            .running
            .take_if(|(id, _)| message["id"] == *id)
            .ok_or_else(|| {
                format!(
                    "the TypeScript engine answered the unknown id {}",
                    message["id"]
                )
            })?;
        let answer = match message.get("error") {
            Some(error) => {
                canoa_host::lsp_log(&format!("The TypeScript engine answered an error: {error}"));
                self.failed(call)
            }
            None => self.answered(call, &message["result"]),
        };
        self.next();
        Ok(answer)
    }

    /// Closes the standard input of the child, waits at most `wait`, then kills it.
    pub fn stop(self, wait: Duration) {
        self.child.stop(wait);
    }

    fn call(&mut self, call: Call, method: &str, params: Value) {
        self.next_id += 1;
        let message =
            json!({"jsonrpc": "2.0", "id": self.next_id, "method": method, "params": params});
        self.child.send(message.to_string().into_bytes());
        self.running = Some((self.next_id, call));
    }

    /// Sends a call about the open project.
    fn project_call(&mut self, call: Call, method: &str, mut params: Value) {
        if let Some((snapshot, project)) = &self.open {
            params["snapshot"] = snapshot.clone();
            params["project"] = project.clone();
        }
        self.call(call, method, params);
    }

    /// Starts the next operation when no call waits.
    fn next(&mut self) {
        if self.running.is_some() {
            return;
        }
        let Some((snapshot, _)) = &self.open else {
            // The engine reads each file when it opens the project, so the changes before it are in the snapshot.
            while matches!(self.queue.front(), Some(Op::Changed(_))) {
                self.queue.pop_front();
            }
            if !self.queue.is_empty() {
                self.open_project();
            }
            return;
        };
        match self.queue.pop_front() {
            None => {}
            Some(Op::Changed(files)) => {
                let old = snapshot.clone();
                let params = match self.wire {
                    Wire::V7_0 => {
                        let paths: Vec<_> = files.iter().map(|(path, _)| path).collect();
                        json!({"fileChanges": {"changed": paths}})
                    }
                    Wire::V7_1 => {
                        let files: serde_json::Map<_, _> = files
                            .iter()
                            .map(|(path, text)| (path.to_string_lossy().into(), json!(&**text)))
                            .collect();
                        json!({"snapshot": old, "changes": {
                            "openProjects": [self.config],
                            "fileSystem": {"kind": "layer", "files": files},
                        }})
                    }
                };
                self.call(Call::Changed(old), "updateSnapshot", params);
            }
            Some(Op::Ask(id, Ask::Completion { member }, at)) => {
                let mut params = json!({"file": at.file, "position": at.utf16});
                if member {
                    params["triggerCharacter"] = json!(".");
                }
                self.project_call(Call::Completion(id), "getCompletionsAtPosition", params);
            }
            Some(Op::Ask(id, ask, at)) => {
                let params = json!({"file": at.file, "position": at.utf16});
                let question = Question {
                    id,
                    ask,
                    at,
                    named: false,
                    head: None,
                    symbol: Value::Null,
                    type_text: String::new(),
                    node: 0,
                };
                self.project_call(Call::Symbol(question), "getSymbolAtPosition", params);
            }
        }
    }

    fn open_project(&mut self) {
        let method = match self.wire {
            Wire::V7_0 => "updateSnapshot",
            Wire::V7_1 => "createSnapshot",
        };
        self.call(Call::Open, method, json!({"openProjects": [self.config]}));
    }

    fn answered(&mut self, call: Call, result: &Value) -> Option<(Value, Answer)> {
        match call {
            Call::Initialize => self.open_project(),
            Call::Open => {
                let project = &result["projects"][0];
                let project = match self.wire {
                    Wire::V7_0 => &project["id"],
                    Wire::V7_1 => &project["handle"],
                };
                if project.is_null() {
                    return self.failed(Call::Open);
                }
                self.open = Some((result["snapshot"].clone(), project.clone()));
            }
            Call::Changed(old) => {
                if let Some((snapshot, _)) = &mut self.open {
                    *snapshot = result["snapshot"].clone();
                }
                self.call(Call::Release, "release", json!({"snapshot": old}));
            }
            Call::Release => {}
            Call::Completion(id) => {
                let items = result["entries"].as_array().map(|entries| {
                    entries
                        .iter()
                        .filter_map(|entry| {
                            Some(EngineItem {
                                name: entry["name"].as_str()?.into(),
                                kind: entry["kind"].clone(),
                                sort: entry["sortText"].clone(),
                            })
                        })
                        .collect()
                });
                return Some((id, items.map_or(Answer::Nothing, Answer::Completion)));
            }
            Call::Symbol(mut question) => {
                let name = result["name"].as_str().unwrap_or("");
                // In a comment the symbol is the module of the file, whose name is its path in quotes (section 4.7).
                if name.starts_with('"') && question.ask != Ask::Definition {
                    return Some((question.id, Answer::Nothing));
                }
                question.named = !name.is_empty();
                question.symbol = self.handle(result);
                // The documentation of an alias is empty.
                if result["flags"]
                    .as_u64()
                    .is_some_and(|flags| flags & ALIAS != 0)
                {
                    let params = json!({"symbol": question.symbol});
                    self.project_call(Call::Alias(question), "getAliasedSymbol", params);
                } else if question.ask == Ask::Definition {
                    return self.declaration(question, result);
                } else {
                    self.describe(question, result);
                }
            }
            Call::Alias(mut question) => {
                question.symbol = self.handle(result);
                if question.ask == Ask::Definition {
                    return self.declaration(question, result);
                }
                self.describe(question, result);
            }
            Call::Type(question) => {
                // The type of a keyword, and of a name that TypeScript does not know (section 4.7).
                if result["id"].is_null() || result["intrinsicName"] == "error" {
                    // At a place for a type, a name that is also a value is its interface.
                    if question.head.is_some() {
                        let params = json!({"symbol": question.symbol});
                        self.project_call(Call::Doc(question), "getDocumentationComment", params);
                        return None;
                    }
                    return Some((question.id, Answer::Nothing));
                }
                let params = json!({"type": result["id"], "flags": NO_TRUNCATION});
                self.project_call(Call::Text(question), "typeToString", params);
            }
            Call::Text(mut question) => {
                question.type_text = result.as_str().unwrap_or_default().into();
                question.head = None;
                if question.symbol.is_null() {
                    return Some(question.answer(""));
                }
                let params = json!({"symbol": question.symbol});
                self.project_call(Call::Doc(question), "getDocumentationComment", params);
            }
            Call::Source(question) => {
                // The nodes of the encoded tree have 28 bytes; the kind, the start and the end come first.
                let data = result["data"].as_str().unwrap_or_default();
                let start = number(data, 40).and_then(|nodes| {
                    let node = question.node.checked_mul(28)?.checked_add(nodes as usize)?;
                    number(data, node.checked_add(4)?)
                });
                let Some(utf16) = start else {
                    return Some((question.id, Answer::Nothing));
                };
                let (file, name) = (question.at.file, question.type_text);
                let at = EnginePos { file, utf16 };
                return Some((question.id, Answer::Definition { at, name }));
            }
            Call::Doc(question) => return Some(question.answer(result.as_str().unwrap_or(""))),
        }
        None
    }

    /// A call that the engine answers with an error ends its question; the engine stays on (section 4.7).
    fn failed(&mut self, call: Call) -> Option<(Value, Answer)> {
        let id = match call {
            Call::Initialize | Call::Release => return None,
            // The next question opens the project again.
            Call::Open => match self.queue.pop_front()? {
                Op::Changed(_) => return None,
                Op::Ask(id, ..) => id,
            },
            Call::Changed(_) => {
                self.open = None;
                return None;
            }
            Call::Completion(id) => id,
            Call::Symbol(question)
            | Call::Alias(question)
            | Call::Type(question)
            | Call::Text(question)
            | Call::Doc(question)
            | Call::Source(question) => question.id,
        };
        Some((id, Answer::Nothing))
    }

    /// The handle by which later calls name a symbol.
    fn handle(&self, symbol: &Value) -> Value {
        match self.wire {
            Wire::V7_0 => &symbol["id"],
            Wire::V7_1 => &symbol["reference"],
        }
        .clone()
    }

    /// Asks for the place of the declaration of a symbol, whose handle is `<node>.<kind>.<file>`.
    fn declaration(&mut self, mut question: Question, symbol: &Value) -> Option<(Value, Answer)> {
        let place = [&symbol["valueDeclaration"], &symbol["declarations"][0]];
        let place = place
            .into_iter()
            .find_map(Value::as_str)
            .and_then(|handle| {
                let mut parts = handle.splitn(3, '.');
                let node = parts.next()?.parse().ok()?;
                Some((node, PathBuf::from(parts.nth(1)?)))
            });
        let Some((node, file)) = place else {
            return Some((question.id, Answer::Nothing));
        };
        let params = json!({"file": file});
        question.node = node;
        question.at.file = file;
        question.type_text = symbol["name"].as_str().unwrap_or_default().into();
        self.project_call(Call::Source(question), "getSourceFile", params);
        None
    }

    /// Goes on with the type of a symbol. An interface and a type alias show their heads.
    fn describe(&mut self, mut question: Question, symbol: &Value) {
        let flags = symbol["flags"].as_u64().unwrap_or(0);
        question.head = match flags {
            _ if question.ask != Ask::Hover => None,
            _ if flags & INTERFACE != 0 => Some("interface"),
            _ if flags & TYPE_ALIAS != 0 => Some("type"),
            _ => None,
        };
        if question.head.is_none() || flags & VALUE != 0 {
            return self.ask_type(question);
        }
        let params = json!({"symbol": question.symbol});
        self.project_call(Call::Doc(question), "getDocumentationComment", params);
    }

    fn ask_type(&mut self, question: Question) {
        let params = json!({"file": question.at.file, "position": question.at.utf16});
        self.project_call(Call::Type(question), "getTypeAtPosition", params);
    }
}

impl Question {
    fn answer(self, doc: &str) -> (Value, Answer) {
        let (type_text, doc) = (self.type_text, doc.trim().to_string());
        let answer = match self.ask {
            Ask::Signature => Answer::Signature { type_text, doc },
            _ => Answer::Hover {
                named: self.named,
                head: self.head,
                type_text,
                doc,
            },
        };
        (self.id, answer)
    }
}

/// The little-endian number of four bytes at an offset of base64 data.
fn number(data: &str, at: usize) -> Option<u32> {
    let byte = |at: usize| {
        let digit = |at: usize| {
            let digit = *data.as_bytes().get(at)?;
            Some(u32::from(match digit {
                b'A'..=b'Z' => digit - b'A',
                b'a'..=b'z' => digit - b'a' + 26,
                b'0'..=b'9' => digit - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                _ => return None,
            }))
        };
        let (group, rest) = (at / 3 * 4, at % 3);
        let two = digit(group + rest)? << 6 | digit(group + rest + 1)?;
        Some(two >> (4 - 2 * rest) & 0xff)
    };
    (0..4).try_fold(0, |value, index| {
        Some(value | byte(at.checked_add(index)?)? << (8 * index))
    })
}

/// The parts of `text` between the separators at bracket depth 0, trimmed. A string is one unit.
fn parts(text: &str, separator: char) -> Vec<Span> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut end = |at: usize, next: usize| {
        let part = &text[start..at];
        let left = start + (part.len() - part.trim_start().len());
        let right = left + part.trim().len();
        if left < right {
            parts.push(Span::new(left as u32, right as u32));
        }
        start = next;
    };
    for (at, c, depth) in depths(text) {
        if depth == 0 && c == separator {
            end(at, at + c.len_utf8());
        }
    }
    end(text.len(), text.len());
    parts
}

/// Each character of a type text outside strings, with its offset and the bracket depth: an opening bracket has the
/// depth before it, and its closing bracket the same one. A `>` that follows `=` is an arrow.
fn depths(text: &str) -> impl Iterator<Item = (usize, char, u32)> {
    let mut depth = 0u32;
    let mut before = ' ';
    let mut string = false;
    text.char_indices().filter_map(move |(at, c)| {
        let last = before;
        before = if last == '\\' && c == '\\' { ' ' } else { c };
        if c == '"' && last != '\\' {
            string = !string;
        }
        if string {
            return None;
        }
        let mut at_depth = depth;
        match c {
            '(' | '[' | '{' | '<' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            '>' if last != '=' => depth = depth.saturating_sub(1),
            _ => return Some((at, c, depth)),
        }
        at_depth = at_depth.min(depth);
        Some((at, c, at_depth))
    })
}

/// One signature of a type text: its label and the ranges of its parameters.
#[derive(PartialEq, Eq, Debug)]
pub(crate) struct Label {
    pub text: String,
    pub params: Vec<Span>,
}

/// The signatures of a type text (section 4.7, point 3): `(a: A) => R`, or the call signatures of `{ (a: A): R; … }`.
pub(crate) fn labels(type_text: &str) -> Vec<Label> {
    let text = type_text.trim();
    let list = text
        .strip_prefix('{')
        .and_then(|text| text.strip_suffix('}'));
    let signatures: Vec<&str> = match list {
        Some(list) => parts(list, ';')
            .into_iter()
            .map(|part| &list[part.start as usize..part.end as usize])
            .collect(),
        None => vec![text],
    };
    signatures.into_iter().filter_map(label).collect()
}

fn label(text: &str) -> Option<Label> {
    if !text.starts_with(['(', '<']) {
        return None;
    }
    let open = depths(text)
        .find(|(_, c, depth)| *depth == 0 && *c == '(')?
        .0;
    let close = open
        + depths(&text[open..])
            .find(|(_, c, depth)| *depth == 0 && *c == ')')?
            .0;
    // `(() => void) | undefined` starts with a parenthesis and has no parameters.
    if !text[close + 1..].trim_start().starts_with([':', '=']) {
        return None;
    }
    let shift = open as u32 + 1;
    let params = parts(&text[open + 1..close], ',')
        .into_iter()
        .map(|part| Span::new(part.start + shift, part.end + shift))
        .collect();
    Some(Label {
        text: text.into(),
        params,
    })
}

// `cat` stands for the engine: it gives back each frame that the client sends, and the test answers it.
#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use expect_test::expect;
    use std::sync::mpsc;

    struct Lab {
        engine: Engine,
        sent: mpsc::Receiver<Option<Vec<u8>>>,
        calls: String,
    }
    impl Lab {
        fn new(wire: Wire) -> Self {
            let (sender, sent) = mpsc::channel();
            let child = Child::start(Path::new("cat"), &[], Path::new("/"), move |frame| {
                let _ = sender.send(frame);
            })
            .unwrap();
            Self {
                engine: Engine::with(child, Path::new("/p"), wire),
                sent,
                calls: String::new(),
            }
        }
        /// Records the next call and answers it with these fields.
        fn answer(&mut self, mut fields: Value) -> Result<Option<(Value, Answer)>, String> {
            let call = self.sent.recv_timeout(Duration::from_secs(10)).unwrap();
            let call: Value = serde_json::from_slice(&call.unwrap()).unwrap();
            let method = call["method"].as_str().unwrap();
            self.calls
                .push_str(&format!("{method} {}\n", call["params"]));
            fields["jsonrpc"] = json!("2.0");
            fields["id"] = call["id"].clone();
            self.engine.on_frame(fields.to_string().as_bytes())
        }
        /// Answers these calls with results. Only the last call ends a question.
        fn results(&mut self, results: Vec<Value>) -> Option<(Value, Answer)> {
            let mut last = None;
            for result in results {
                assert_eq!(last, None);
                last = self.answer(json!({"result": result})).unwrap();
            }
            last
        }
    }
    fn at(utf16: u32) -> EnginePos {
        EnginePos {
            file: "/p/.canoa/check/ts/src/main.cn.ts".into(),
            utf16,
        }
    }
    /// The frames of a hover on an imported name after a change, then of a completion.
    fn session(wire: Wire, open: [Value; 3], symbols: [Value; 2]) -> String {
        let mut lab = Lab::new(wire);
        lab.engine.ask(json!("a"), Ask::Hover, at(802));
        let [start, opened, changed] = open;
        let [alias, symbol] = symbols;
        // `typeToString` and `getDocumentationComment` give plain texts.
        let hover = |type_text: &str| Answer::Hover {
            named: true,
            head: None,
            type_text: type_text.into(),
            doc: "Shows a node.".into(),
        };
        let texts = [
            json!({"id": 86, "flags": 1048576, "objectFlags": 16}),
            json!("(node: NucloNode) => void"),
            json!("Shows a node."),
        ];
        let question = [alias, symbol].into_iter().chain(texts);
        let first = [start, opened].into_iter().chain(question).collect();
        assert_eq!(
            lab.results(first),
            Some((json!("a"), hover("(node: NucloNode) => void")))
        );
        lab.engine.changed(vec![(at(0).file, "document.x".into())]);
        let member = Ask::Completion { member: true };
        lab.engine.ask(json!(2), member, at(9));
        let entries = json!({"isIncomplete": false, "entries": [{"name": "title", "kind": 5, "sortText": "11"}]});
        let title = EngineItem {
            name: "title".into(),
            kind: json!(5),
            sort: json!("11"),
        };
        assert_eq!(
            lab.results(vec![changed, json!(true), entries]),
            Some((json!(2), Answer::Completion(vec![title])))
        );
        lab.calls
    }

    #[test]
    fn the_calls_of_7_0_with_the_results_of_7_0_2() {
        let config = "/p/.canoa/check/ts/tsconfig.json";
        let project = json!([{"id": config, "configFileName": config}]);
        let symbol = |id: u32, flags: u32| json!({"id": id, "project": config, "name": "render", "flags": flags, "checkFlags": 0});
        let calls = session(
            Wire::V7_0,
            [
                json!({"useCaseSensitiveFileNames": true, "currentDirectory": "/p"}),
                json!({"snapshot": 1, "projects": project}),
                json!({"snapshot": 2, "projects": project}),
            ],
            [symbol(1, 2097152), symbol(2, 16)],
        );
        expect![[r#"
            initialize {}
            updateSnapshot {"openProjects":["/p/.canoa/check/ts/tsconfig.json"]}
            getSymbolAtPosition {"file":"/p/.canoa/check/ts/src/main.cn.ts","position":802,"project":"/p/.canoa/check/ts/tsconfig.json","snapshot":1}
            getAliasedSymbol {"project":"/p/.canoa/check/ts/tsconfig.json","snapshot":1,"symbol":1}
            getTypeAtPosition {"file":"/p/.canoa/check/ts/src/main.cn.ts","position":802,"project":"/p/.canoa/check/ts/tsconfig.json","snapshot":1}
            typeToString {"flags":1,"project":"/p/.canoa/check/ts/tsconfig.json","snapshot":1,"type":86}
            getDocumentationComment {"project":"/p/.canoa/check/ts/tsconfig.json","snapshot":1,"symbol":2}
            updateSnapshot {"fileChanges":{"changed":["/p/.canoa/check/ts/src/main.cn.ts"]}}
            release {"snapshot":1}
            getCompletionsAtPosition {"file":"/p/.canoa/check/ts/src/main.cn.ts","position":9,"project":"/p/.canoa/check/ts/tsconfig.json","snapshot":2,"triggerCharacter":"."}
        "#]].assert_eq(&calls);
    }

    #[test]
    fn the_calls_of_7_1_with_the_results_of_7_1_2() {
        let config = "/p/.canoa/check/ts/tsconfig.json";
        let symbol = |id: u64, file: &str, flags: u32| json!({"reference": {"kind": 0, "file": {"fileName": file, "path": file, "nodeId": "110"}, "id": id}, "name": "render", "flags": flags});
        let calls = session(
            Wire::V7_1,
            [
                json!({"caseSensitivity": 1, "currentDirectory": "/p"}),
                json!({"snapshot": 1, "projects": [{"id": config, "handle": 1, "configFileName": config, "dirty": false}]}),
                json!({"snapshot": 2, "projects": [], "operation": {}}),
            ],
            [
                symbol(
                    281474976713930,
                    "/p/.canoa/check/ts/src/main.cn.ts",
                    2097152,
                ),
                symbol(281474976713932, "/p/node_modules/nuclo/index.d.ts", 16),
            ],
        );
        expect![[r#"
            initialize {}
            createSnapshot {"openProjects":["/p/.canoa/check/ts/tsconfig.json"]}
            getSymbolAtPosition {"file":"/p/.canoa/check/ts/src/main.cn.ts","position":802,"project":1,"snapshot":1}
            getAliasedSymbol {"project":1,"snapshot":1,"symbol":{"file":{"fileName":"/p/.canoa/check/ts/src/main.cn.ts","nodeId":"110","path":"/p/.canoa/check/ts/src/main.cn.ts"},"id":281474976713930,"kind":0}}
            getTypeAtPosition {"file":"/p/.canoa/check/ts/src/main.cn.ts","position":802,"project":1,"snapshot":1}
            typeToString {"flags":1,"project":1,"snapshot":1,"type":86}
            getDocumentationComment {"project":1,"snapshot":1,"symbol":{"file":{"fileName":"/p/node_modules/nuclo/index.d.ts","nodeId":"110","path":"/p/node_modules/nuclo/index.d.ts"},"id":281474976713932,"kind":0}}
            updateSnapshot {"changes":{"fileSystem":{"files":{"/p/.canoa/check/ts/src/main.cn.ts":"document.x"},"kind":"layer"},"openProjects":["/p/.canoa/check/ts/tsconfig.json"]},"snapshot":1}
            release {"snapshot":1}
            getCompletionsAtPosition {"file":"/p/.canoa/check/ts/src/main.cn.ts","position":9,"project":1,"snapshot":2,"triggerCharacter":"."}
        "#]].assert_eq(&calls);
    }

    #[test]
    fn a_definition_reads_the_start_of_the_node_that_declares_the_symbol() {
        // The nodes start at byte 44; the second one starts at offset 0x010203.
        let mut bytes = [0u8; 44 + 2 * 28];
        bytes[40] = 44;
        bytes[44 + 28 + 4..][..3].copy_from_slice(&[3, 2, 1]);
        const DIGITS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let data: String = bytes
            .chunks(3)
            .flat_map(|three| {
                let bits = (0..3).fold(0, |bits, at| {
                    bits << 8 | usize::from(three.get(at).copied().unwrap_or(0))
                });
                [18, 12, 6, 0].map(|shift| DIGITS[bits >> shift & 63] as char)
            })
            .collect();
        let ask = |data: Value, handle: &str| {
            let mut lab = Lab::new(Wire::V7_0);
            lab.engine.ask(json!(1), Ask::Definition, at(0));
            let symbol = json!({"id": 1, "name": "make", "flags": 16, "declarations": [handle]});
            let open = json!({"snapshot": 1, "projects": [{"id": "p"}]});
            let mut answers = vec![json!({}), open, symbol];
            if handle.contains('/') {
                answers.push(json!({"data": data}));
            }
            lab.results(answers)
        };
        let found = Answer::Definition {
            at: EnginePos {
                file: "/p/a.b/index.d.ts".into(),
                utf16: 0x010203,
            },
            name: "make".into(),
        };
        let handle = "1.263./p/a.b/index.d.ts";
        assert_eq!(ask(json!(data), handle), Some((json!(1), found)));
        let data = data.as_str();
        for (data, handle) in [
            ("AAAA", handle),
            ("", handle),
            ("", "x"),
            ("", "1.2"),
            (data, "999999999999999999.1./a.ts"),
        ] {
            assert_eq!(ask(json!(data), handle), Some((json!(1), Answer::Nothing)));
        }
    }

    #[test]
    fn an_error_ends_only_its_question() {
        let mut lab = Lab::new(Wire::V7_0);
        let error =
            || json!({"error": {"code": -32603, "message": "api: invalid request: no project"}});
        let open = || json!({"snapshot": 1, "projects": [{"id": "p"}]});
        lab.engine.ask(json!(1), Ask::Hover, at(0));
        lab.engine.ask(json!(2), Ask::Signature, at(0));
        lab.engine.ask(json!(3), Ask::Hover, at(0));
        lab.results(vec![json!({})]);
        // The project does not open for the first question; the second one opens it.
        assert_eq!(lab.answer(error()), Ok(Some((json!(1), Answer::Nothing))));
        lab.results(vec![open()]);
        assert_eq!(lab.answer(error()), Ok(Some((json!(2), Answer::Nothing))));
        // The type of a keyword is the error type.
        let keyword = json!({"id": 5, "flags": 1, "intrinsicName": "error"});
        assert_eq!(
            lab.results(vec![Value::Null, keyword]),
            Some((json!(3), Answer::Nothing))
        );
        // After a change that fails the project opens again.
        lab.engine.changed(vec![(at(0).file, "".into())]);
        lab.engine.ask(json!(4), Ask::Hover, at(0));
        assert_eq!(lab.answer(error()), Ok(None));
        assert_eq!(
            lab.results(vec![open(), json!({"name": "\"/p/main.cn\"", "id": 1})]),
            Some((json!(4), Answer::Nothing))
        );
    }

    #[test]
    fn a_frame_that_is_no_answer_of_the_running_call_is_an_error() {
        let mut lab = Lab::new(Wire::V7_0);
        for frame in [
            "",
            "hello",
            "{}",
            r#"{"jsonrpc":"2.0","id":7,"result":null}"#,
        ] {
            assert!(lab.engine.on_frame(frame.as_bytes()).is_err(), "{frame}");
        }
        // A notification is not an answer.
        let note = br#"{"jsonrpc":"2.0","method":"log","params":{}}"#;
        assert_eq!(lab.engine.on_frame(note), Ok(None));
    }

    #[test]
    fn the_signatures_of_a_type_text() {
        let list = |text: &str| {
            let mut out = String::new();
            for label in labels(text) {
                let params: Vec<_> = label
                    .params
                    .iter()
                    .map(|span| &label.text[span.start as usize..span.end as usize])
                    .collect();
                out.push_str(&format!("{} | {}\n", label.text, params.join(" | ")));
            }
            out
        };
        for (text, expected) in [
            ("() => void", "() => void | \n"),
            (
                "(event: Event, more?: { a: string; b: [x: number, y: string]; }) => void",
                "(event: Event, more?: { a: string; b: [x: number, y: string]; }) => void | event: Event | more?: { a: string; b: [x: number, y: string]; }\n",
            ),
            (
                "{ (a: string): void; <T extends (x: string) => void>(b: T, ...rest: number[]): T; label: string; }",
                "(a: string): void | a: string\n<T extends (x: string) => void>(b: T, ...rest: number[]): T | b: T | ...rest: number[]\n",
            ),
            (
                "(sep: \"),\\\"(\", é: Map<string, () => number>) => A",
                "(sep: \"),\\\"(\", é: Map<string, () => number>) => A | sep: \"),\\\"(\" | é: Map<string, () => number>\n",
            ),
            ("(() => void) | undefined", ""),
            ("string", ""),
            ("Handler", ""),
            ("{ q: number; }", ""),
            ("typeof Widget", ""),
        ] {
            assert_eq!(list(text), expected, "{text}");
        }
    }
}
