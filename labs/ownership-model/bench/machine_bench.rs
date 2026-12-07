// A state machine (program 7) with a large payload: a draft of 10,000 lines, 200 `Type` events.
// What one event costs under each rule. Build and run: tools/bench.sh
#![forbid(unsafe_code)]
use std::hint::black_box;
use std::time::Instant;

#[derive(Clone)]
struct Draft {
    title: String,
    lines: Vec<String>,
}

#[derive(Clone)]
enum Doc {
    Empty,
    Editing { draft: Draft, dirty: bool },
}

struct Editor {
    doc: Doc,
    cursor: i64,
}

// Draft 1 by the letter: a pattern binding is a view; a store from a view is a COPY.
fn step_letter(doc: Doc, line: &str) -> Doc {
    match &doc {
        Doc::Editing { draft, .. } => {
            let mut next = draft.clone();
            next.lines.push(line.to_string());
            Doc::Editing { draft: next, dirty: true }
        }
        Doc::Empty => doc,
    }
}

// Refined: the payload of an owner at its last use MOVES.
fn step_refined(doc: Doc, line: &str) -> Doc {
    match doc {
        Doc::Editing { draft, .. } => {
            let mut next = draft;
            next.lines.push(line.to_string());
            Doc::Editing { draft: next, dirty: true }
        }
        Doc::Empty => doc,
    }
}

// The machine is a field of a record passed with `&`: `ed.doc = step(ed.doc, line)`.
// `ed.doc` is not an owner local, so it cannot move: the argument is a COPY under both rule sets.
fn on_key_field(ed: &mut Editor, line: &str) {
    ed.doc = step_refined(ed.doc.clone(), line);
    ed.cursor += 1;
}

// Option for TYP3: a payload field can change in place after narrowing:
// `if (ed.doc is .Editing) { ed.doc.draft.lines.push(line); ed.doc.dirty = true }`
fn on_key_in_place(ed: &mut Editor, line: &str) {
    if let Doc::Editing { draft, dirty } = &mut ed.doc {
        draft.lines.push(line.to_string());
        *dirty = true;
    }
    ed.cursor += 1;
}

fn lines_of(doc: &Doc) -> i64 {
    match doc {
        Doc::Editing { draft, dirty } => draft.lines.len() as i64 + draft.title.len() as i64 + *dirty as i64,
        Doc::Empty => 0,
    }
}

fn measure(d0: &Doc, mut work: impl FnMut(Doc) -> Doc) -> (f64, i64) {
    let mut best = f64::INFINITY;
    let mut check = 0;
    for _ in 0..9 {
        let d = d0.clone();
        let t = Instant::now();
        let r = black_box(work(black_box(d)));
        let dt = t.elapsed().as_secs_f64() * 1e6 / 200.0;
        check = lines_of(&r);
        if dt < best {
            best = dt;
        }
    }
    (best, check)
}

fn report(variant: &str, r: (f64, i64)) {
    println!("rust  E machine, 10,000 lines      {:<34} {:>9.2} us/event  check {}", variant, r.0, r.1);
}

fn main() {
    let d0 = Doc::Editing { draft: Draft { title: "notes".to_string(), lines: (0..10_000).map(|i| format!("line {i}")).collect() }, dirty: false };
    report("local, letter (copy the payload)", measure(&d0, |mut doc| { for _ in 0..200 { doc = step_letter(doc, "x"); } doc }));
    report("local, refined (move)", measure(&d0, |mut doc| { for _ in 0..200 { doc = step_refined(doc, "x"); } doc }));
    report("field of an `&` record (copy)", measure(&d0, |doc| { let mut ed = Editor { doc, cursor: 0 }; for _ in 0..200 { on_key_field(&mut ed, "x"); } black_box(ed.cursor); ed.doc }));
    report("field, payload changed in place", measure(&d0, |doc| { let mut ed = Editor { doc, cursor: 0 }; for _ in 0..200 { on_key_in_place(&mut ed, "x"); } black_box(ed.cursor); ed.doc }));
}
