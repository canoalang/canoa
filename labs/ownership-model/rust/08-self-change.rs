// Hand-written as the Rust emitter would print 08-self-change.canoa (draft 1: VAL4, VAL8, TGT3).
#![forbid(unsafe_code)]
#![allow(dead_code)] // generated code: an unused variant is not an error (FINDING F8-2)
#[macro_use]
#[path = "cn_rt.rs"]
mod cn_rt;
use cn_rt::*;
use std::cell::{Cell, RefCell};

#[derive(Clone, Debug, PartialEq)]
struct Job {
    id: i64,
    retries: i64,
}

#[derive(Clone, Debug, PartialEq)]
enum Phase {
    Idle,
    Running { job: Job, step: i64 },
    Done { summary: String },
}

// top-level `let` -> thread_local (TGT3)
thread_local! {
    static QUEUE: RefCell<Vec<Job>> = RefCell::new(Vec::new());
    static LOG: RefCell<Vec<String>> = RefCell::new(Vec::new());
    static PROCESSED: Cell<i64> = Cell::new(0);
}

// effects: writes `queue`
fn enqueue(id: i64) {
    QUEUE.with_borrow_mut(|queue| queue.push(Job { id: id, retries: 0 }));
}

// text: owned (stored). effects: writes `log`
fn note(text: String) {
    LOG.with_borrow_mut(|log| log.push(text)); // a local at its last use -> MOVE
}

// effects: writes `queue`, reads `queue`
fn grow() -> i64 {
    enqueue(99);
    QUEUE.with_borrow(|queue| queue.len() as i64)
}

fn size_then(jobs: &[Job], after: i64) -> String {
    template!(jobs.len() as i64, " then ", after)
}

// effects: reads and writes `queue`, writes `processed`
fn drain() -> i64 {
    let mut count: i64 = 0;
    // A loop over a top-level place. The body calls `enqueue`; its effect summary says "writes
    // queue" -> the loop works on a COPY taken before (VAL4, VAL8).
    // Without the copy rustc accepts the code and the program panics: "already borrowed".
    let queue_copy = QUEUE.with_borrow(|queue| queue.clone());
    for job in &queue_copy {
        count = count + 1;
        if job.id < 3 {
            enqueue(job.id + 10);
        }
    }
    PROCESSED.set(PROCESSED.get() + count);
    count
}

fn phase_text(phase: &Phase) -> String {
    match phase {
        Phase::Idle => "idle".to_string(),
        Phase::Running { job, step } => template!("running ", job.id, " step ", *step),
        Phase::Done { summary } => template!("done: ", summary),
    }
}

fn main() {
    // 1. the body changes the root of the place of the loop -> the loop works on a COPY taken before
    let mut xs: Vec<i64> = vec![1, 2, 3];
    let xs_copy = xs.clone();
    for x in &xs_copy {
        let x = *x;
        if x < 3 {
            xs.push(x * 10);
        }
    }
    println!("{}", xs.iter().map(|v| v.to_string()).collect::<Vec<String>>().join(","));

    let mut jobs: Vec<Job> = vec![Job { id: 1, retries: 0 }, Job { id: 2, retries: 0 }];
    let jobs_copy = jobs.clone(); // COPY taken before (VAL4): a deep copy
    for job in &jobs_copy {
        jobs[0].retries = jobs[0].retries + job.id;
        jobs.push(Job { id: job.id + 100, retries: job.retries });
    }
    println!("{}", template!(jobs.len() as i64, " ", jobs[0].retries, " ", jobs[2].id, " ", jobs[3].id, " ", jobs[2].retries));

    // 2. the arm changes the root of the matched place -> the match works on a COPY taken before
    let mut phase = Phase::Running { job: Job { id: 7, retries: 1 }, step: 1 };
    match phase.clone() {
        Phase::Running { job, step } => {
            phase = Phase::Done { summary: template!("job ", job.id) };
            println!("{}", template!(job.id, " ", job.retries, " ", step, " -> ", phase_text(&phase)));
        }
        _ => {
            println!("not running");
        }
    }

    // 3.
    enqueue(1);
    enqueue(2);
    enqueue(5);
    // binding to a `const`: a view of a top-level `let`; `drain` may change it while `before`
    // lives (effect summary) -> COPY (VAL8)
    let before = QUEUE.with_borrow(|queue| queue.clone());
    let n = drain();
    println!(
        "{}",
        template!(before.len() as i64, " ", n, " ", QUEUE.with_borrow(|queue| queue.len() as i64), " ", PROCESSED.get())
    );

    // binding to a `const`: a view of `queue`; `note` writes only `log` -> ALIAS.
    // FINDING F8-1 (restructuring): a view of a thread_local lives only inside `with_borrow`.
    // The statements up to the last use of `head` move into a closure.
    QUEUE.with_borrow(|queue| {
        let head = &queue[0];
        note(template!("head ", head.id));
        println!("{}", template!(head.id, " ", LOG.with_borrow(|log| log.len() as i64)));
    });

    // The first argument is a view of `queue`. The second argument calls `grow`, which changes
    // `queue` (effect summary) -> the first argument is a COPY taken before (VAL8).
    let arg0 = QUEUE.with_borrow(|queue| queue.clone());
    println!("{}", size_then(&arg0, grow()));
    println!("{}", template!(QUEUE.with_borrow(|queue| queue.len() as i64), " ", QUEUE.with_borrow(|queue| queue[5].id)));
}
