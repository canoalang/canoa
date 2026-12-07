// Hand-written as the Rust emitter would print 07-state-machine.canoa (draft 1, TGT3).
// Reading used here: a binding of a `match` pattern is a view of the matched value ("match is a
// read", VAL4). A view is never the source of a move, so a store from it is a COPY.
#![forbid(unsafe_code)]
#[macro_use]
#[path = "cn_rt.rs"]
mod cn_rt;
use cn_rt::*;

#[derive(Clone, Debug, PartialEq)]
struct Draft {
    title: String,
    lines: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
enum Doc {
    Empty,
    Editing { draft: Draft, dirty: bool },
    Saved { draft: Draft, revision: i64 },
    Failed { reason: String },
}

#[derive(Clone, Debug, PartialEq)]
enum Event {
    Open { title: String },
    Type { line: String },
    Save,
    Fail { reason: String },
}

#[derive(Clone, Debug, PartialEq)]
enum ParseError {
    Empty,
    Unknown { word: String },
}

fn parse(line: &str) -> Result<Event, ParseError> {
    let text = line.trim().to_string(); // binding: a temporary -> MOVE (`trim` gives an owned string)
    if text.is_empty() {
        return Err(ParseError::Empty);
    }
    if text.starts_with("open ") {
        return Ok(Event::Open { title: str_slice_from(&text, 5) }); // temporaries -> MOVE
    }
    if text.starts_with("type ") {
        return Ok(Event::Type { line: str_slice_from(&text, 5) });
    }
    if text == "save" {
        return Ok(Event::Save);
    }
    if text.starts_with("fail ") {
        return Ok(Event::Fail { reason: str_slice_from(&text, 5) });
    }
    Err(ParseError::Unknown { word: text }) // payload: a local at its last use -> MOVE
}

// doc: owned (the body returns it). event: read-only (the body stores parts of it).
fn step(doc: Doc, event: &Event) -> Doc {
    match &doc {
        Doc::Empty => match event {
            Event::Open { title } => {
                // payload `title`: a view of a part of a read-only parameter -> COPY
                return Doc::Editing { draft: Draft { title: title.clone(), lines: Vec::new() }, dirty: false };
            }
            _ => {
                return doc; // return: a local at its last use -> MOVE
            }
        },
        Doc::Editing { draft, dirty } => match event {
            Event::Type { line } => {
                // binding to a `let`: `draft` is a view of the payload of `doc` -> COPY
                // FINDING F7-1: `doc` is dead here. The whole draft is copied for each event.
                let mut next = draft.clone();
                next.lines.push(line.clone()); // a view of a part of a read-only parameter -> COPY
                return Doc::Editing { draft: next, dirty: true }; // `next`: last use -> MOVE
            }
            Event::Save => {
                // conditional: first branch stores a view -> COPY; second: `doc` at its last use -> MOVE
                return if *dirty { Doc::Saved { draft: draft.clone(), revision: 1 } } else { doc };
            }
            Event::Fail { reason } => {
                return Doc::Failed { reason: reason.clone() }; // COPY (a view)
            }
            Event::Open { .. } => {
                return doc; // MOVE
            }
        },
        Doc::Saved { draft, revision } => match event {
            Event::Type { line } => {
                let mut next = draft.clone(); // COPY (a view of the payload)
                next.lines.push(line.clone()); // COPY
                return Doc::Editing { draft: next, dirty: true };
            }
            Event::Save => {
                return Doc::Saved { draft: draft.clone(), revision: *revision + 1 }; // COPY (a view)
            }
            _ => {
                return doc; // MOVE
            }
        },
        Doc::Failed { .. } => {
            return doc; // MOVE
        }
    }
}

fn run(script: &[String]) -> Result<Doc, ParseError> {
    let mut doc = Doc::Empty;
    for line in script {
        // `try`: unwraps `.Ok` or returns the `.Err`
        let event = match parse(line) {
            Ok(value) => value,
            Err(error) => return Err(error),
        };
        // owned parameter: the value of `doc` is not read again before `doc` is assigned -> MOVE
        // AMBIGUOUS in draft 1: is this the "last use" of `doc`? By liveness yes. By text no.
        doc = step(doc, &event);
    }
    Ok(doc) // payload: a local at its last use -> MOVE
}

// doc: read-only. The result is owned.
fn title(doc: &Doc) -> Option<String> {
    match doc {
        Doc::Editing { draft, .. } => Some(draft.title.clone()), // a part of a read-only parameter -> COPY
        Doc::Saved { draft, .. } => Some(draft.title.clone()),   // COPY
        _ => None,
    }
}

fn describe(doc: &Doc) -> String {
    let t = title(doc); // temporary -> MOVE
    if t.is_none() {
        return "no title".to_string();
    }
    let t = t.unwrap(); // narrowed
    template!("\"", t, "\" (", str_len(&t), ")")
}

fn show(doc: &Doc) -> String {
    match doc {
        Doc::Empty => "empty".to_string(),
        Doc::Editing { draft, dirty } => {
            template!("editing ", draft.title, ": ", draft.lines.join("|"), if *dirty { " *" } else { "" })
        }
        Doc::Saved { draft, revision } => template!("saved ", draft.title, " r", *revision, ": ", draft.lines.join("|")),
        Doc::Failed { reason } => template!("failed: ", reason),
    }
}

fn main() {
    let ok = run(&[
        "open notes".to_string(),
        "type hello".to_string(),
        "type world".to_string(),
        "save".to_string(),
        "save".to_string(),
        "type again".to_string(),
    ]);
    match &ok {
        Ok(doc) => {
            println!("{}", describe(doc));
            println!("{}", show(doc));
        }
        Err(_) => {
            println!("error");
        }
    }

    let bad = run(&["open x".to_string(), "dance".to_string(), "save".to_string()]);
    match &bad {
        Ok(_) => {
            println!("unexpected");
        }
        Err(e) => match e {
            ParseError::Empty => {
                println!("empty line");
            }
            ParseError::Unknown { word } => {
                println!("{}", template!("unknown: ", word));
            }
        },
    }
    let blank = run(&["open x".to_string(), "   ".to_string()]);
    println!("{}", if matches!(blank, Err(_)) { "blank line rejected" } else { "unexpected" });

    let mut doc = Doc::Editing { draft: Draft { title: "a".to_string(), lines: vec!["1".to_string()] }, dirty: false };
    // binding to a `const`: `doc` is assigned while `before` lives -> COPY
    let before = doc.clone();
    doc = step(doc, &Event::Type { line: "2".to_string() }); // `doc`: MOVE (see `run`)
    doc = step(doc, &Event::Save);
    println!("{}", show(&before));
    println!("{}", show(&doc));

    let mut current: Option<Draft> = None;
    // conditional: a temporary; the second branch stores a part of a local -> COPY
    println!("{}", if current.is_none() { "no draft".to_string() } else { current.as_ref().unwrap().title.clone() });
    current = Some(Draft { title: "b".to_string(), lines: Vec::new() });
    if current.is_some() {
        current.as_mut().unwrap().lines.push("x".to_string());
        // binding to a `const`: `current` is changed while `kept` lives -> COPY
        let kept = current.as_ref().unwrap().clone();
        current.as_mut().unwrap().lines.push("y".to_string());
        println!("{}", template!(kept.lines.len() as i64, " ", current.as_ref().unwrap().lines.len() as i64));
    }
    println!("{}", describe(&Doc::Failed { reason: "disk".to_string() }));
    println!("{}", describe(&doc));
}
