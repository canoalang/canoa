// Reducer over 10,000 records: generated style against hand-written Rust.
// Build and run: see tools/bench.sh. Output: one line for each task and variant.
//   g0   = rust/03-reducer.rs            (draft 1 read by the letter)
//   g1   = refined/rust/03-reducer.rs    (refined rules)
//   hand = bench/reducer_hand.rs         (idiomatic Rust)
#[path = "../rust/03-reducer.rs"]
mod g0;
#[path = "../refined/rust/03-reducer.rs"]
mod g1;
#[path = "reducer_hand.rs"]
mod hand;

use std::hint::black_box;
use std::time::Instant;

const N: i64 = 10_000;
const STEPS: i64 = 200; // actions for the tasks without a history
const KEPT: i64 = 50; // actions for the tasks that keep every old state
const RUNS: usize = 9;

fn measure<S, R>(mut setup: impl FnMut() -> S, mut work: impl FnMut(S) -> R, mut check: impl FnMut(&R) -> i64) -> (f64, i64) {
    let mut best = f64::INFINITY;
    let mut sum = 0;
    for _ in 0..RUNS {
        let s = setup();
        let t = Instant::now();
        let r = black_box(work(black_box(s)));
        let dt = t.elapsed().as_secs_f64() * 1e3;
        sum = check(&r);
        if dt < best {
            best = dt;
        }
    }
    (best, sum)
}

fn report(task: &str, variant: &str, per: i64, r: (f64, i64)) {
    println!("rust  {:<28} {:<22} {:>10.3} ms {:>10.2} us/action  check {}", task, variant, r.0, r.0 * 1e3 / per as f64, r.1);
}

fn main() {
    // ---- task A: apply 200 actions, keep only the current state
    {
        let (s0, acts) = (g0::initial(N), g0::script(N, STEPS));
        report("A no history, in place", "g0 = g1", STEPS, measure(|| s0.clone(), |mut s| { for a in &acts { g0::apply(&mut s, a); } s }, |s| g0::checksum(s)));
        report("A no history, immutable", "g0 (letter)", STEPS, measure(|| s0.clone(), |mut s| { for a in &acts { s = g0::reduce(&s, a); } s }, |s| g0::checksum(s)));
    }
    {
        let (s0, acts) = (g1::initial(N), g1::script(N, STEPS));
        report("A no history, immutable", "g1 (refined)", STEPS, measure(|| s0.clone(), |mut s| { for a in &acts { s = g1::reduce(s, a); } s }, |s| g1::checksum(s)));
    }
    {
        let (s0, acts) = (hand::initial(N), hand::script(N, STEPS));
        report("A no history, in place", "hand", STEPS, measure(|| s0.clone(), |mut s| { for a in &acts { hand::apply(&mut s, a); } s }, |s| hand::checksum(s)));
        report("A no history, immutable", "hand (by value)", STEPS, measure(|| s0.clone(), |mut s| { for a in &acts { s = hand::reduce(s, a); } s }, |s| hand::checksum(s)));
    }
    // ---- task B: apply 50 actions, keep every old state
    {
        let (s0, acts) = (g0::initial(N), g0::script(N, KEPT));
        let check = |r: &(Vec<g0::State>, g0::State)| g0::checksum(&r.1) + r.0.iter().map(|h| h.total).sum::<i64>();
        report("B history, in place", "g0 = g1", KEPT, measure(|| s0.clone(), |mut s| { let mut h = Vec::new(); for a in &acts { h.push(s.clone()); g0::apply(&mut s, a); } (h, s) }, check));
        report("B history, immutable", "g0 (letter)", KEPT, measure(|| s0.clone(), |mut s| { let mut h = Vec::new(); for a in &acts { h.push(s.clone()); s = g0::reduce(&s, a); } (h, s) }, check));
    }
    {
        let (s0, acts) = (g1::initial(N), g1::script(N, KEPT));
        let check = |r: &(Vec<g1::State>, g1::State)| g1::checksum(&r.1) + r.0.iter().map(|h| h.total).sum::<i64>();
        report("B history, immutable", "g1 (refined)", KEPT, measure(|| s0.clone(), |mut s| { let mut h = Vec::new(); for a in &acts { h.push(s.clone()); s = g1::reduce(s, a); } (h, s) }, check));
    }
    {
        let (s0, acts) = (hand::initial(N), hand::script(N, KEPT));
        let check = |r: &(Vec<hand::State>, hand::State)| hand::checksum(&r.1) + r.0.iter().map(|h| h.total).sum::<i64>();
        report("B history", "hand (clone)", KEPT, measure(|| s0.clone(), |mut s| { let mut h = Vec::new(); for a in &acts { h.push(s.clone()); hand::apply(&mut s, a); } (h, s) }, check));
        let check = |r: &(Vec<hand::shared::State>, hand::shared::State)| hand::shared::checksum(&r.1) + r.0.iter().map(|h| h.total).sum::<i64>();
        report("B history", "hand (Rc sharing)", KEPT, measure(|| hand::shared::from(&s0), |mut s| { let mut h = Vec::new(); for a in &acts { let next = hand::shared::reduce(&s, a); h.push(s); s = next; } (h, s) }, check));
    }
    // ---- task D: one copy of the state (10,000 items), by representation of the parts
    {
        use std::rc::Rc;
        use std::sync::Arc;
        #[derive(Clone)]
        struct ItemA { id: i64, name: Arc<str>, qty: i64, tags: Vec<Arc<str>> }
        #[derive(Clone)]
        struct ItemR { id: i64, name: Rc<str>, qty: i64, tags: Rc<[Rc<str>]> }
        let s0 = g0::initial(N);
        let a0: Vec<ItemA> = s0.items.iter().map(|it| ItemA { id: it.id, name: it.name.as_str().into(), qty: it.qty, tags: it.tags.iter().map(|t| t.as_str().into()).collect() }).collect();
        let r0: Vec<ItemR> = s0.items.iter().map(|it| ItemR { id: it.id, name: it.name.as_str().into(), qty: it.qty, tags: it.tags.iter().map(|t| Rc::<str>::from(t.as_str())).collect() }).collect();
        let arc0: Vec<Arc<g0::Item>> = s0.items.iter().cloned().map(Arc::new).collect();
        let rc0: Vec<Rc<g0::Item>> = s0.items.iter().cloned().map(Rc::new).collect();
        report("D one copy of 10,000 items", "String, Vec<String>", 1, measure(|| (), |_| s0.items.clone(), |v| v.len() as i64));
        report("D one copy of 10,000 items", "Arc<str>, Vec<Arc<str>>", 1, measure(|| (), |_| a0.clone(), |v| v.len() as i64 + v[0].id + v[0].qty + v[0].name.len() as i64 + v[0].tags.len() as i64));
        report("D one copy of 10,000 items", "Rc<str>, Rc<[Rc<str>]>", 1, measure(|| (), |_| r0.clone(), |v| v.len() as i64 + v[0].id + v[0].qty + v[0].name.len() as i64 + v[0].tags.len() as i64));
        report("D one copy of 10,000 items", "Vec<Arc<Item>>", 1, measure(|| (), |_| arc0.clone(), |v| v.len() as i64));
        report("D one copy of 10,000 items", "Vec<Rc<Item>>", 1, measure(|| (), |_| rc0.clone(), |v| v.len() as i64));
    }
    // ---- task C: recount (a loop over one field, a change of another field), 100 times
    {
        let s0 = g0::initial(N);
        report("C recount x100", "g0 (letter: copy)", 100, measure(|| s0.clone(), |mut s| { for _ in 0..100 { g0::recount(black_box(&mut s)); } s }, |s| s.total));
        let s0 = g1::initial(N);
        report("C recount x100", "g1 (refined)", 100, measure(|| s0.clone(), |mut s| { for _ in 0..100 { g1::recount(black_box(&mut s)); } s }, |s| s.total));
        let s0 = hand::initial(N);
        report("C recount x100", "hand", 100, measure(|| s0.clone(), |mut s| { for _ in 0..100 { hand::recount(black_box(&mut s)); } s }, |s| s.total));
    }
}
