#![forbid(unsafe_code)]

const TRACE: bool = true;
const MOD: i64 = 1_000_000_007;
#[derive(Default)]
struct Copies {
    nodes: usize,
    elements: usize,
}
#[derive(Clone)]
struct Item {
    id: i64,
    name: String,
    qty: i64,
    tags: Vec<String>,
}
#[derive(Clone)]
struct Meta {
    owner: String,
    labels: Vec<String>,
}
#[derive(Clone)]
struct State {
    items: Vec<Item>,
    total: i64,
    version: i64,
    meta: Meta,
}
enum Action {
    Add(i64, i64),
    Rename(i64, String),
    Clear,
}
#[derive(Clone)]
struct Draft {
    title: String,
    lines: Vec<String>,
}
#[derive(Clone)]
enum Doc {
    Empty,
    Editing(Draft, bool),
    Saved(Draft, i64),
    Failed(String),
}
enum Event {
    Open(String),
    Type(String),
    Save,
    Fail(String),
}
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Reference,
    Every,
    Some,
    Two,
    Take,
}

fn copy_state(state: &State, _copies: &mut Copies) -> State {
    if TRACE {
        _copies.nodes += state.items.len() + 2;
        _copies.elements += state.items.len()
            + state.meta.labels.len()
            + state.items.iter().map(|it| it.tags.len()).sum::<usize>();
    }
    state.clone()
}
fn copy_draft(draft: &Draft, _copies: &mut Copies) -> Draft {
    if TRACE {
        _copies.nodes += 1;
        _copies.elements += draft.lines.len();
    }
    draft.clone()
}
fn copy_doc(doc: &Doc, _copies: &mut Copies) -> Doc {
    if TRACE {
        _copies.nodes += 1;
        if let Doc::Editing(draft, _) | Doc::Saved(draft, _) = doc {
            _copies.nodes += 1;
            _copies.elements += draft.lines.len();
        }
    }
    doc.clone()
}
fn initial() -> State {
    let items: Vec<Item> = (0..10_000)
        .map(|id| Item {
            id,
            name: format!("item {id}"),
            qty: id % 7,
            tags: vec!["new".into(), "stock".into()],
        })
        .collect();
    State {
        total: items.iter().map(|it| it.qty).sum(),
        items,
        version: 0,
        meta: Meta {
            owner: "lab".into(),
            labels: vec!["a".into(), "b".into()],
        },
    }
}
fn action(i: i64) -> Action {
    let id = i * 7919 % 10_000;
    if i % 10 == 9 {
        Action::Rename(id, format!("renamed {i}"))
    } else if i == 25 {
        Action::Clear
    } else {
        Action::Add(id, i + 1)
    }
}
// VAL5 explicitly classifies program 3's reduce as owned under both rules.
// The consuming map owns its elements; this is not an ordinary loop over views.
fn reduce_owned(state: State, action: &Action) -> State {
    let total = match action {
        Action::Add(_, amount) => state.total + amount,
        Action::Clear => 0,
        Action::Rename(_, _) => state.total,
    };
    let items = state
        .items
        .into_iter()
        .map(|mut it| {
            match action {
                Action::Add(id, amount) if it.id == *id => it.qty += amount,
                Action::Rename(id, name) if it.id == *id => it.name = name.clone(),
                Action::Clear => it.qty = 0,
                _ => {}
            }
            it
        })
        .collect();
    State {
        items,
        total,
        version: state.version + 1,
        meta: state.meta,
    }
}
// The proposed readonly adapter of an already-owned function copies its argument.
fn reduce_readonly(state: &State, action: &Action, copies: &mut Copies) -> State {
    reduce_owned(copy_state(state, copies), action)
}
fn checksum(state: &State) -> i64 {
    let mut hash = 0;
    for it in &state.items {
        hash = (hash * 31 + it.qty + it.id) % MOD;
        if it.name.starts_with("renamed") {
            hash += 1;
        }
    }
    hash + state.total + state.version
}
fn reducer(history: bool, copies: &mut Copies) -> i64 {
    let mut state = initial();
    let mut old = Vec::new();
    for i in 0..40 {
        if history {
            old.push(copy_state(&state, copies));
        }
        state = reduce_owned(state, &action(i));
    }
    let mut digest = checksum(&state);
    if history {
        digest +=
            old.iter().map(|s| s.version + s.total).sum::<i64>() + old[0].total + old[39].total;
    }
    digest % MOD
}
fn retained_reducer(mode: Mode, copies: &mut Copies) -> i64 {
    let before = initial();
    let action = Action::Add(0, 5);
    let mut after = if mode == Mode::Two {
        reduce_readonly(&before, &action, copies)
    } else {
        reduce_owned(copy_state(&before, copies), &action)
    };
    let digest = checksum(&after);
    after.items[0].tags[0] = "changed".into();
    assert_eq!(
        before.items[0].tags[0], "new",
        "reducer input aliases result"
    );
    after.meta.labels[0] = "changed".into();
    assert_eq!(
        before.meta.labels[0], "a",
        "reducer metadata aliases result"
    );
    assert_eq!(before.meta.owner, "lab");
    digest
}
fn step_owned(doc: Doc, event: &Event) -> Doc {
    match doc {
        Doc::Empty => match event {
            Event::Open(title) => Doc::Editing(
                Draft {
                    title: title.clone(),
                    lines: vec![],
                },
                false,
            ),
            _ => Doc::Empty,
        },
        Doc::Editing(mut draft, dirty) => match event {
            Event::Type(line) => {
                draft.lines.push(line.clone());
                Doc::Editing(draft, true)
            }
            Event::Save => {
                if dirty {
                    Doc::Saved(draft, 1)
                } else {
                    Doc::Editing(draft, false)
                }
            }
            Event::Fail(reason) => Doc::Failed(reason.clone()),
            Event::Open(_) => Doc::Editing(draft, dirty),
        },
        Doc::Saved(mut draft, revision) => match event {
            Event::Type(line) => {
                draft.lines.push(line.clone());
                Doc::Editing(draft, true)
            }
            Event::Save => Doc::Saved(draft, revision + 1),
            _ => Doc::Saved(draft, revision),
        },
        doc @ Doc::Failed(_) => doc,
    }
}
fn step_readonly(doc: &Doc, event: &Event, copies: &mut Copies) -> Doc {
    match doc {
        Doc::Empty => match event {
            Event::Open(title) => Doc::Editing(
                Draft {
                    title: title.clone(),
                    lines: vec![],
                },
                false,
            ),
            _ => copy_doc(doc, copies),
        },
        Doc::Editing(draft, dirty) => match event {
            Event::Type(line) => {
                let mut next = copy_draft(draft, copies);
                next.lines.push(line.clone());
                Doc::Editing(next, true)
            }
            Event::Save => {
                if *dirty {
                    Doc::Saved(copy_draft(draft, copies), 1)
                } else {
                    copy_doc(doc, copies)
                }
            }
            Event::Fail(reason) => Doc::Failed(reason.clone()),
            Event::Open(_) => copy_doc(doc, copies),
        },
        Doc::Saved(draft, revision) => match event {
            Event::Type(line) => {
                let mut next = copy_draft(draft, copies);
                next.lines.push(line.clone());
                Doc::Editing(next, true)
            }
            Event::Save => Doc::Saved(copy_draft(draft, copies), revision + 1),
            _ => copy_doc(doc, copies),
        },
        Doc::Failed(_) => copy_doc(doc, copies),
    }
}
fn text(doc: &Doc) -> String {
    match doc {
        Doc::Empty => "E".into(),
        Doc::Editing(draft, dirty) => format!(
            "D:{}:{}:{}",
            draft.title,
            i32::from(*dirty),
            draft.lines.join("|")
        ),
        Doc::Saved(draft, revision) => {
            format!("S:{}:{revision}:{}", draft.title, draft.lines.join("|"))
        }
        Doc::Failed(reason) => format!("F:{reason}"),
    }
}
fn hash(text: &str) -> i64 {
    text.bytes()
        .fold(0, |h, byte| (h * 31 + i64::from(byte)) % MOD)
}
fn machine(mode: Mode, copies: &mut Copies) -> i64 {
    let mut doc = Doc::Editing(
        Draft {
            title: "notes".into(),
            lines: (0..10_000).map(|i| format!("line {i}")).collect(),
        },
        false,
    );
    let event = Event::Type("x".into());
    for _ in 0..200 {
        doc = if mode == Mode::Every {
            step_readonly(&doc, &event, copies)
        } else {
            step_owned(doc, &event)
        };
    }
    hash(&text(&doc))
}
fn machine_cases(mode: Mode, copies: &mut Copies) -> i64 {
    let draft = Draft {
        title: "a".into(),
        lines: vec!["1".into()],
    };
    let states = [
        Doc::Empty,
        Doc::Editing(draft.clone(), false),
        Doc::Editing(draft, true),
        Doc::Saved(
            Draft {
                title: "a".into(),
                lines: vec!["1".into(), "2".into()],
            },
            2,
        ),
        Doc::Failed("bad".into()),
    ];
    let events = [
        Event::Open("next".into()),
        Event::Type("x".into()),
        Event::Save,
        Event::Fail("oops".into()),
    ];
    let mut digest = 0;
    for state in &states {
        for event in &events {
            let before = text(state);
            let mut result = if mode == Mode::Every || mode == Mode::Two {
                step_readonly(state, event, copies)
            } else {
                step_owned(copy_doc(state, copies), event)
            };
            digest = (digest * 31 + hash(&text(&result))) % MOD;
            if let Doc::Editing(draft, _) | Doc::Saved(draft, _) = &mut result {
                if let Some(line) = draft.lines.first_mut() {
                    *line = "changed".into();
                }
            }
            assert_eq!(text(state), before, "machine input aliases result");
        }
    }
    digest
}
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let workload = &args[1];
    let mode = match args[2].as_str() {
        "reference" => Mode::Reference,
        "every" => Mode::Every,
        "some" => Mode::Some,
        "two" => Mode::Two,
        "take" => Mode::Take,
        _ => panic!("invalid mode"),
    };
    let n: usize = args[3].parse().expect("nonnegative repetitions");
    assert!(matches!(
        workload.as_str(),
        "reducer" | "reducer-history" | "reducer-retained" | "machine" | "machine-cases"
    ));
    let mut copies = Copies::default();
    let mut digest = 0;
    for _ in 0..n {
        let value = match workload.as_str() {
            "reducer" => reducer(false, &mut copies),
            "reducer-history" => reducer(true, &mut copies),
            "reducer-retained" => retained_reducer(mode, &mut copies),
            "machine" => machine(mode, &mut copies),
            "machine-cases" => machine_cases(mode, &mut copies),
            _ => unreachable!(),
        };
        digest = (digest * 31 + value) % MOD;
    }
    if TRACE {
        println!("{digest} {} {}", copies.nodes, copies.elements);
    } else {
        println!("{digest}");
    }
}
