//! The requests at foreign places (editors and LSP, sections 4.2 to 4.8): Canoa's own answer is the fallback of each,
//! and the TypeScript engine of the root package answers those that it can.
use crate::engine::{self, Answer, Ask, Engine, EnginePos};
use crate::{position, range};
use canoa_base::{Encoding, FileId, Span};
use canoa_host::{CheckFolder, HostError, Stopwatch};
use canoa_project::{OutputFile, Snapshot, Workspace};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;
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
}

/// A request that waits for the engine, with the state that its answer is made from (section 2.5, rule 6).
struct Waiting {
    id: Value,
    text: Arc<str>,
    word: Span,
    argument: u32,
    /// The word is a module value with an initializer, which the generated file reads with `cn_get_<name>()`.
    getter: bool,
    encoding: Encoding,
    fallback: Value,
    asked: Stopwatch,
}

/// The engine of one root package.
#[derive(Default)]
pub(crate) struct Foreign {
    engine: Option<Engine>,
    /// The engine did not start, or it failed: it stays off until the server restarts.
    failed: bool,
    /// The user knows that the engine is off (section 4.2, rule 3).
    announced: bool,
    /// The generated file of each module in the check folder, with the Canoa text that it was made from.
    outputs: BTreeMap<Box<str>, (Arc<str>, OutputFile)>,
    waiting: Vec<Waiting>,
}

impl Foreign {
    /// A stage-B job wrote the check folder: the engine starts, or learns of the new files. Returns the message of an
    /// engine that does not start.
    pub fn checked(
        &mut self,
        root: &Path,
        snapshot: &Snapshot,
        folder: CheckFolder,
        on_event: impl FnMut(Option<Vec<u8>>) + Send + 'static,
    ) -> Option<Value> {
        self.outputs = folder
            .outputs
            .into_iter()
            .filter_map(|(path, output)| {
                let text = snapshot.text(snapshot.file(&path)?);
                Some((path, (text, output)))
            })
            .collect();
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
        fallback: Value,
        encoding: Encoding,
        settled: bool,
    ) -> Vec<Value> {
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
            encoding,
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
/// question to it (section 4.5). `None` when the file has an error or the position has no place in it.
fn position_of(
    outputs: &mut BTreeMap<Box<str>, (Arc<str>, OutputFile)>,
    engine: &mut Engine,
    root: &Path,
    workspace: &Workspace,
    place: &Place,
) -> Result<Option<(EnginePos, bool)>, HostError> {
    let path = place.snapshot.path(place.file);
    let text = place.snapshot.text(place.file);
    // A `.` with no name after it is a syntax error, so a probe word stands there.
    // spec gap: section 4.4 has only the probe `x` and says that it gives no error. As a statement of its own,
    // `document.x` drops a value (CN2614), so the probe is a call there.
    let probe = place.ask == (Ask::Completion { member: true }) && place.word.is_empty();
    let probes: &[&str] = if probe { &["x", "x()"] } else { &[""] };
    let made = probes.iter().find_map(|probe| {
        if probe.is_empty() {
            return made_from(outputs, &place.snapshot, path, text.clone());
        }
        let (before, after) = text.split_at(place.at as usize);
        let text: Arc<str> = [before, probe, after].concat().into();
        let mut fork = workspace.fork();
        fork.set_text(path, text.clone());
        made_from(outputs, &fork.snapshot(), path, text)
    });
    match made {
        None => return Ok(None),
        Some(Made::Kept) => {}
        Some(Made::New(text, output)) => {
            if !canoa_host::write_check_file(root, &output)? {
                return Ok(None);
            }
            let written = canoa_host::check_file(root, &output);
            engine.changed(vec![(written, output.text.as_str().into())]);
            outputs.insert(path.into(), (text, output));
        }
    }
    let (text, output) = &outputs[path];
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

/// The generated file of a Canoa text.
enum Made {
    /// The check folder holds it.
    Kept,
    New(Arc<str>, OutputFile),
}

/// The generated file of `text`, the text of `path` in `snapshot`; `None` when the text has an error.
fn made_from(
    outputs: &BTreeMap<Box<str>, (Arc<str>, OutputFile)>,
    snapshot: &Snapshot,
    path: &str,
    text: Arc<str>,
) -> Option<Made> {
    if outputs.get(path).is_some_and(|(made, _)| *made == text) {
        return Some(Made::Kept);
    }
    let output = canoa_project::typescript_emit_file(snapshot, snapshot.file(path)?)?;
    Some(Made::New(text, output))
}

impl Waiting {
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
                type_text,
                doc,
            } => {
                let name = &self.text[self.word.start as usize..self.word.end as usize];
                let mut markdown = String::from("```ts\n");
                if named {
                    markdown.push_str(&format!("{name}: "));
                }
                markdown.push_str(&format!("{}\n```", value(&type_text)));
                if !doc.is_empty() {
                    markdown.push_str(&format!("\n\n{doc}"));
                }
                Some(
                    json!({"contents":{"kind":"markdown","value":markdown},"range":range(&self.text,self.word,self.encoding)}),
                )
            }
            Answer::Completion(items) => {
                let edit = range(&self.text, self.word, self.encoding);
                let items: Vec<_> = items
                    .into_iter()
                    .map(|item| {
                        let mut value = json!({"label":item.name,"textEdit":{"range":edit,"newText":item.name}});
                        for (key, field) in [("kind", item.kind), ("sortText", item.sort)] {
                            if !field.is_null() {
                                value[key] = field;
                            }
                        }
                        value
                    })
                    .collect();
                Some(json!({"isIncomplete":false,"items":items}))
            }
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
