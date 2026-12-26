//! The requests at foreign places (editors and LSP, sections 4.2 to 4.8): Canoa's own answer is the fallback of each,
//! and the TypeScript engine of the root package answers those that it can.
use crate::engine::{self, Answer, Ask, Engine, EnginePos};
use crate::{position, range};
use canoa_base::{Encoding, FileId, Span};
use canoa_host::{CheckFolder, HostError, Stopwatch};
use canoa_project::{OutputFile, Snapshot, Workspace};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// A question without an answer after this time gets Canoa's answer (section 4.3).
const LIMIT: Duration = Duration::from_secs(2);

/// The foreign place of a request (section 4.6).
pub(crate) struct Place {
    pub snapshot: Arc<Snapshot>,
    pub file: FileId,
    pub ask: Ask,
    /// The offset of the question.
    pub at: u32,
    /// The word there: the range of a hover, the edit of a completion, the end of a callee.
    pub word: Span,
    /// The index of the argument of a signature.
    pub argument: u32,
    /// The question reads this text in place of the generated file (section 4.4).
    pub probe: Option<Probe>,
}

/// A text of its own for a question about names that the Canoa file does not hold yet. The names join those of the
/// fallback.
pub(crate) struct Probe {
    pub text: String,
    /// The offset of the question in the text.
    pub at: usize,
    /// The names that the import already has.
    pub listed: Vec<String>,
}

impl Probe {
    pub fn new(before: &str, after: &str, listed: Vec<String>) -> Self {
        Probe {
            text: format!("{before}{after}\n"),
            at: before.len(),
            listed,
        }
    }
}

/// A request that waits for the engine, with the state that its answer is made from (section 2.5, rule 6).
struct Waiting {
    id: Value,
    text: Arc<str>,
    word: Span,
    argument: u32,
    /// The word is a module value with an initializer, which the generated file reads with `cn_get_<name>()`.
    getter: bool,
    /// The names of a probe that the import already has.
    listed: Option<Vec<String>>,
    encoding: Encoding,
    root: PathBuf,
    fallback: Value,
    asked: Stopwatch,
}

type Outputs = BTreeMap<Box<str>, (Option<Arc<str>>, OutputFile)>;

/// The path of a module, the Canoa text of its generated file, and the file.
type Replaced = (Box<str>, Option<Arc<str>>, OutputFile);

/// The engine of one root package.
#[derive(Default)]
pub(crate) struct Foreign {
    engine: Option<Engine>,
    /// The engine did not start, or it failed: it stays off until the server restarts.
    failed: bool,
    /// The user knows that the engine is off (section 4.2, rule 3).
    announced: bool,
    /// The generated file that the server wrote for each module since the last check, with the Canoa text that it was
    /// made from; no text for a probe.
    outputs: Outputs,
    /// The generated file that a probe replaced: another module can import it.
    probed: Option<Replaced>,
    waiting: Vec<Waiting>,
}

impl Foreign {
    /// A stage-B job wrote the check folder: the engine starts, or learns of the new files. Returns the message of an
    /// engine that does not start.
    pub fn checked(
        &mut self,
        root: &Path,
        folder: CheckFolder,
        on_event: impl FnMut(Option<Vec<u8>>) + Send + 'static,
    ) -> Option<Value> {
        self.outputs.clear();
        self.probed = None;
        if let Some(engine) = &mut self.engine {
            engine.changed(folder.changed);
        } else if !self.failed
            && let Ok((tsc, wire)) = engine::find(root)
        {
            match Engine::start(&tsc, root, wire, on_event) {
                Ok(engine) => self.engine = Some(engine),
                Err(error) => {
                    self.failed = true;
                    let text = format!("The TypeScript engine did not start: `{error}`.");
                    canoa_host::lsp_log(&text);
                    return Some(message(2, &text));
                }
            }
        }
        None
    }

    /// Asks the engine about a request, whose answer from Canoa is `fallback`. Returns the messages for the client: none
    /// when the engine will answer. `settled`: no stage-B job writes the check folder now.
    pub fn request(
        &mut self,
        root: &Path,
        workspace: &Workspace,
        place: Place,
        mut fallback: Value,
        encoding: Encoding,
        settled: bool,
    ) -> Vec<Value> {
        // The client asks again while the user types, until the engine can answer.
        if matches!(place.ask, Ask::Completion { .. })
            && !self.failed
            && (self.engine.is_none() || !settled)
            && engine::find(root).is_ok()
        {
            fallback["result"]["isIncomplete"] = json!(true);
        }
        let Some(engine) = &mut self.engine else {
            let off = (!self.failed && !self.announced)
                .then(|| engine::find(root).err())
                .flatten();
            self.announced |= off.is_some();
            let off = off.map(|text| message(3, &text));
            return off.into_iter().chain([fallback]).collect();
        };
        if !settled {
            return vec![fallback];
        }
        let path = place.snapshot.path(place.file);
        let over = |probed: &mut Replaced| place.probe.is_none() || *probed.0 != *path;
        if let Some(own) = self.probed.take_if(over) {
            let (path, text, output) = own.clone();
            let restored = write(&mut self.outputs, engine, root, &path, text, output);
            if !matches!(restored, Ok(true)) {
                // `canoa check` holds the folder; the next question tries again.
                self.probed = Some(own);
                return vec![fallback];
            }
        }
        if place.probe.is_some() && self.probed.is_none() {
            self.probed = replaced(&self.outputs, root, path);
        }
        let position = position_of(&mut self.outputs, engine, root, workspace, &place);
        let (at, getter) = match position {
            Ok(Some(position)) => position,
            Ok(None) => return vec![fallback],
            Err(error) => {
                canoa_host::lsp_log(&error.to_string());
                return vec![fallback];
            }
        };
        engine.ask(fallback["id"].clone(), place.ask, at);
        self.waiting.push(Waiting {
            id: fallback["id"].clone(),
            text: place.snapshot.text(place.file),
            word: place.word,
            argument: place.argument,
            getter,
            listed: place.probe.map(|probe| probe.listed),
            encoding,
            root: root.into(),
            fallback,
            asked: Stopwatch::start(),
        });
        Vec::new()
    }

    /// A frame of the engine, or its end.
    pub fn event(&mut self, frame: Option<Vec<u8>>) -> Vec<Value> {
        let Some(engine) = &mut self.engine else {
            return Vec::new();
        };
        let reason = match frame.map(|frame| engine.on_frame(&frame)) {
            Some(Ok(None)) => return Vec::new(),
            Some(Ok(Some((id, answer)))) => {
                let at = self.waiting.iter().position(|waiting| waiting.id == id);
                return at
                    .map(|at| self.waiting.remove(at).answer(answer))
                    .into_iter()
                    .collect();
            }
            Some(Err(reason)) => reason,
            None => "the TypeScript engine ended".into(),
        };
        canoa_host::lsp_log(&reason);
        self.stop(Duration::ZERO);
        self.failed = true;
        self.waiting
            .drain(..)
            .map(|waiting| waiting.fallback)
            .chain([message(2, "The TypeScript engine stopped. Suggestions on TypeScript values are off until the language server restarts.")])
            .collect()
    }

    /// Whether no engine was started yet.
    pub fn can_start(&self) -> bool {
        self.engine.is_none() && !self.failed
    }

    /// Whether the request `id` waits; it waits no longer.
    pub fn cancel(&mut self, id: &Value) -> bool {
        let count = self.waiting.len();
        self.waiting.retain(|waiting| waiting.id != *id);
        self.waiting.len() < count
    }

    /// The answers of Canoa for the questions past the time limit. The engine stays on.
    pub fn expired(&mut self) -> impl Iterator<Item = Value> {
        self.waiting
            .extract_if(.., |waiting| waiting.asked.elapsed() >= LIMIT)
            .map(|waiting| waiting.fallback)
    }

    pub fn stop(&mut self, wait: Duration) {
        if let Some(engine) = self.engine.take() {
            engine.stop(wait);
        }
    }
}

fn message(kind: u8, text: &str) -> Value {
    json!({"jsonrpc":"2.0","method":"window/showMessage","params":{"type":kind,"message":text}})
}

/// Makes the check folder hold the generated file of the text of the question (section 4.4), and maps the position of the
/// question to it (section 4.5). `None` when the function there has an error or the position has no place in it.
fn position_of(
    outputs: &mut Outputs,
    engine: &mut Engine,
    root: &Path,
    workspace: &Workspace,
    place: &Place,
) -> Result<Option<(EnginePos, bool)>, HostError> {
    let path = place.snapshot.path(place.file);
    if let Some(probe) = &place.probe {
        let output = OutputFile {
            path: format!("{path}.ts").into(),
            text: probe.text.clone(),
            map: Default::default(),
            type_text: Vec::new(),
        };
        let position = EnginePos {
            file: canoa_host::check_file(root, &output),
            utf16: probe.text[..probe.at].encode_utf16().count() as u32,
        };
        let kept = (outputs.get(path)).is_some_and(|(_, output)| output.text == probe.text);
        if !kept && !write(outputs, engine, root, path, None, output)? {
            return Ok(None);
        }
        return Ok(Some((position, false)));
    }
    let text = place.snapshot.text(place.file);
    let made = |text: Arc<str>| {
        let mut fork = workspace.fork();
        fork.set_text(path, text.clone());
        made_from(outputs, workspace, &fork.snapshot(), path, text, place.at)
    };
    let made = if place.ask == (Ask::Completion { member: true }) {
        // A `.` with no name after it is a syntax error, so a probe word stands there.
        // As a statement of its own, `document.x` drops a value (CN2614), so the probe is a call there (section 4.4).
        let words: &[&str] = if place.word.is_empty() {
            &["x", "x()"]
        } else {
            &[""]
        };
        let (before, after) = text.split_at(place.at as usize);
        let named = |word: &str| -> Arc<str> { [before, word, after].concat().into() };
        words.iter().find_map(|word| made(named(word))).or_else(|| {
            let text = named(words[0]);
            let mut fork = workspace.fork();
            fork.set_text(path, text.clone());
            let snapshot = fork.snapshot();
            let parse = snapshot.parse(snapshot.file(path)?)?;
            made(canoa_ide::member_alone(&parse, &text, place.at)?.into())
        })
    } else {
        made(text)
    };
    match made {
        None => return Ok(None),
        Some(Made::Kept) => {}
        Some(Made::New(text, output)) => {
            if !write(outputs, engine, root, path, Some(text), output)? {
                return Ok(None);
            }
        }
    }
    let (Some(text), output) = &outputs[path] else {
        return Ok(None);
    };
    Ok((|| {
        let at = output.output_offset(text, place.word.start, place.at)? as usize;
        let (before, after) = output.text.split_at_checked(at)?;
        let name = &text[place.word.start as usize..place.word.end as usize];
        let position = EnginePos {
            file: canoa_host::check_file(root, output),
            utf16: before.encode_utf16().count() as u32,
        };
        Some((position, after.starts_with(&format!("cn_get_{name}()"))))
    })())
}

/// The generated file of a module, before a probe takes its place.
fn replaced(outputs: &Outputs, root: &Path, path: &str) -> Option<Replaced> {
    if let Some((text, output)) = outputs.get(path) {
        return Some((path.into(), text.clone(), output.clone()));
    }
    let mut output = OutputFile {
        path: format!("{path}.ts").into(),
        text: String::new(),
        map: Default::default(),
        type_text: Vec::new(),
    };
    let written = canoa_host::check_file(root, &output);
    output.text = canoa_host::read_text(&written).ok().flatten()?.to_string();
    Some((path.into(), None, output))
}

/// Writes the file of a module, and tells the engine. `false` while another process checks the project.
fn write(
    outputs: &mut Outputs,
    engine: &mut Engine,
    root: &Path,
    path: &str,
    text: Option<Arc<str>>,
    output: OutputFile,
) -> Result<bool, HostError> {
    if !canoa_host::write_check_file(root, &output)? {
        return Ok(false);
    }
    let written = canoa_host::check_file(root, &output);
    engine.changed(vec![(written, output.text.as_str().into())]);
    outputs.insert(path.into(), (text, output));
    Ok(true)
}

/// The generated file of a Canoa text.
enum Made {
    /// The check folder holds it.
    Kept,
    New(Arc<str>, OutputFile),
}

/// The generated file of `text`, the text of `path` in `snapshot`. An error in another function leaves that function
/// empty; `None` when the text has an error that this does not remove.
fn made_from(
    outputs: &Outputs,
    workspace: &Workspace,
    snapshot: &Snapshot,
    path: &str,
    text: Arc<str>,
    at: u32,
) -> Option<Made> {
    let kept = |text: &Arc<str>| {
        let made = outputs.get(path).and_then(|(made, _)| made.as_ref());
        made.is_some_and(|made| made == text)
    };
    if kept(&text) {
        return Some(Made::Kept);
    }
    let file = snapshot.file(path)?;
    if let Some(output) = canoa_project::typescript_emit_file(snapshot, file) {
        return Some(Made::New(text, output));
    }
    let built = crate::build(snapshot);
    let result = built.files.iter().find(|result| result.file == file)?;
    let text: Arc<str> = canoa_ide::without_errors(&built, result, at)?.into();
    if kept(&text) {
        return Some(Made::Kept);
    }
    let mut fork = workspace.fork();
    fork.set_text(path, text.clone());
    let snapshot = fork.snapshot();
    let output = canoa_project::typescript_emit_file(&snapshot, snapshot.file(path)?)?;
    Some(Made::New(text, output))
}

/// Whether a file of the check folder is a copy of a hand-written one.
fn copied(path: &Path) -> bool {
    let name = path.file_name().and_then(|name| name.to_str());
    name.is_some_and(|name| {
        !name.ends_with(".cn.ts")
            && !name.ends_with(".canoa.ts")
            && !matches!(name, "cn_rt.ts" | "cn_test.ts")
    })
}

impl Waiting {
    /// The place of a declaration, whose name stands after its comments and its keywords.
    fn declared(&self, at: engine::EnginePos, name: &str) -> Option<Value> {
        // The check folder holds copies of the hand-written files.
        let copies = self.root.join(canoa_host::CHECK_FOLDER);
        let path = match at.file.strip_prefix(&copies) {
            // A generated file is no source: Canoa answers.
            Ok(path) if !copied(path) => return None,
            Ok(path) => self.root.join(path),
            Err(_) => at.file.clone(),
        };
        let text = canoa_host::read_text(&path).ok().flatten()?;
        if name.starts_with('"') {
            let start = range(&text, Span::new(0, 0), self.encoding);
            return Some(json!([{"uri":crate::session::file_uri(&path),"range":start}]));
        }
        let mut units = 0;
        let from = text.char_indices().find(|(_, c)| {
            units += c.len_utf16() as u32;
            units > at.utf16
        });
        let mut from = from.map_or(text.len(), |(from, _)| from);
        loop {
            let rest = text[from..].trim_start();
            from = text.len() - rest.len();
            from += match rest {
                rest if rest.starts_with("/*") => rest.find("*/")? + 2,
                rest if rest.starts_with("//") => rest.find('\n')?,
                _ => break,
            };
        }
        let word = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
        let found = text[from..].match_indices(name).find(|(found, _)| {
            let (start, end) = (from + found, from + found + name.len());
            !text[..start].ends_with(word) && !text[end..].starts_with(word)
        });
        let start = (from + found.map_or(0, |(found, _)| found)) as u32;
        let end = start + found.map_or(0, |_| name.len()) as u32;
        let range = range(&text, Span::new(start, end), self.encoding);
        Some(json!([{"uri":crate::session::file_uri(&path),"range":range}]))
    }

    /// The answer of the request (section 4.7).
    fn answer(self, answer: Answer) -> Value {
        // The type of a module value is what its getter gives.
        let value = |text: &str| {
            let text = text
                .strip_prefix("() => ")
                .filter(|_| self.getter)
                .unwrap_or(text);
            text.to_string()
        };
        let result = match answer {
            Answer::Nothing => None,
            Answer::Hover {
                named,
                head,
                type_text,
                doc,
            } => {
                let name = &self.text[self.word.start as usize..self.word.end as usize];
                let mut markdown = String::from("```ts\n");
                match head {
                    Some(head) => markdown.push_str(&format!("{head} {name}\n```")),
                    None => {
                        if named {
                            markdown.push_str(&format!("{name}: "));
                        }
                        markdown.push_str(&format!("{}\n```", value(&type_text)));
                    }
                }
                if !doc.is_empty() {
                    markdown.push_str(&format!("\n\n{doc}"));
                }
                Some(
                    json!({"contents":{"kind":"markdown","value":markdown},"range":range(&self.text,self.word,self.encoding)}),
                )
            }
            Answer::Completion(items) => {
                let edit = range(&self.text, self.word, self.encoding);
                // A probe asks for names; a keyword and a name with other characters are none.
                const KEYWORD: u64 = 14;
                let word = |name: &str| {
                    !name.starts_with(|c: char| c.is_ascii_digit())
                        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                };
                let mut own = Vec::new();
                if self.listed.is_some() {
                    own = self.fallback["result"]["items"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default();
                }
                let mut known: HashSet<_> = self.listed.iter().flatten().cloned().collect();
                known.extend(
                    own.iter()
                        .filter_map(|item| Some(item["label"].as_str()?.to_string())),
                );
                let taken = |item: &engine::EngineItem| {
                    self.listed.is_none()
                        || item.kind != KEYWORD
                            && word(&item.name)
                            && item.name != "default"
                            && !known.contains(&item.name)
                };
                let items = items.into_iter().filter(taken);
                let items = items.map(|item| {
                    // The engine marks an optional field of an object literal: `behavior?`.
                    let name = item.name.trim_end_matches('?');
                    let mut value =
                        json!({"label":item.name,"textEdit":{"range":edit,"newText":name}});
                    if name != item.name {
                        value["filterText"] = json!(name);
                    }
                    for (key, field) in [("kind", item.kind), ("sortText", item.sort)] {
                        if !field.is_null() {
                            value[key] = field;
                        }
                    }
                    value
                });
                let items: Vec<_> = own.into_iter().chain(items).collect();
                Some(json!({"isIncomplete":false,"items":items}))
            }
            Answer::Definition { at, name } => self.declared(at, &name),
            Answer::Signature { type_text, doc } => {
                let labels = engine::labels(&value(&type_text));
                let count = self.argument as usize + 1;
                labels
                    .iter()
                    .position(|label| label.params.len() >= count)
                    .or(labels.len().checked_sub(1))
                    .map(|active| {
                        let rest = labels[active].params.last().is_some_and(|last| {
                            labels[active].text[last.start as usize..].starts_with("...")
                        });
                        let parameter = if rest {
                            self.argument.min(labels[active].params.len() as u32 - 1)
                        } else {
                            self.argument
                        };
                        let signatures: Vec<_> = labels
                            .iter()
                            .map(|label| {
                                let at = |offset| position(&label.text, offset, self.encoding)["character"].clone();
                                let params: Vec<_> = label
                                    .params
                                    .iter()
                                    .map(|span| json!({"label":[at(span.start),at(span.end)]}))
                                    .collect();
                                let mut signature = json!({"label":label.text,"parameters":params});
                                if !doc.is_empty() {
                                    signature["documentation"] = json!({"kind":"markdown","value":doc});
                                }
                                signature
                            })
                            .collect();
                        json!({"signatures":signatures,"activeSignature":active,"activeParameter":parameter})
                    })
            }
        };
        match result {
            Some(result) => json!({"jsonrpc":"2.0","id":self.id,"result":result}),
            None => self.fallback,
        }
    }
}
