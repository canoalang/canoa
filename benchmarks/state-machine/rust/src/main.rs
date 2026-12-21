#![forbid(unsafe_code)]

struct Draft {
    #[allow(dead_code)]
    title: String,
    lines: Vec<String>,
}

enum Doc {
    Empty,
    Editing(Draft, bool),
    Saved(Draft, i64),
}

enum Event {
    Open(String),
    Type(usize, String),
    Save,
}

fn event(i: i64) -> Event {
    if i == 0 {
        Event::Open("bench".into())
    } else if i % 100 == 99 {
        Event::Save
    } else {
        Event::Type((i % 1000) as usize, format!("line {i}"))
    }
}

fn step(doc: Doc, event: Event) -> Doc {
    match (doc, event) {
        (Doc::Empty, Event::Open(title)) => Doc::Editing(Draft { title, lines: vec![String::new(); 1000] }, false),
        (Doc::Editing(mut draft, _) | Doc::Saved(mut draft, _), Event::Type(slot, line)) => {
            draft.lines[slot] = line;
            Doc::Editing(draft, true)
        }
        (Doc::Editing(draft, true), Event::Save) => Doc::Saved(draft, 1),
        (Doc::Saved(draft, revision), Event::Save) => Doc::Saved(draft, revision + 1),
        (doc, _) => doc,
    }
}

fn chars(draft: &Draft) -> usize {
    draft.lines.iter().map(|line| line.chars().count()).sum()
}

fn digest(doc: &Doc) -> String {
    match doc {
        Doc::Empty => "empty".into(),
        Doc::Editing(draft, dirty) => format!("editing {} {} {dirty}", draft.lines.len(), chars(draft)),
        Doc::Saved(draft, revision) => format!("saved {} {} {revision}", draft.lines.len(), chars(draft)),
    }
}

fn main() {
    let n: i64 = std::env::args()
        .nth(1)
        .expect("size argument")
        .parse()
        .expect("integer size");
    assert!((0..=10_000_000).contains(&n));
    let mut doc = Doc::Empty;
    for i in 0..n {
        doc = step(doc, event(i));
    }
    println!("{}", digest(&doc));
}
