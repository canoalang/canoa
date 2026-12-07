// SSR of a table of 1,000 rows: generated style against hand-written Rust.
//   g0   = rust/04-ssr-table.rs            (draft 1 read by the letter)
//   g1   = refined/rust/04-ssr-table.rs    (refined rules)
//   hand = bench/ssr_hand.rs               (idiomatic Rust)
#[path = "../rust/04-ssr-table.rs"]
mod g0;
#[path = "../refined/rust/04-ssr-table.rs"]
mod g1;
#[path = "ssr_hand.rs"]
mod hand;

use std::hint::black_box;
use std::time::Instant;

const ROWS: i64 = 1000;
const REPEAT: usize = 200;
const RUNS: usize = 15;

fn measure(mut f: impl FnMut() -> usize) -> (f64, usize) {
    let mut best = f64::INFINITY;
    let mut len = 0;
    for _ in 0..RUNS {
        let t = Instant::now();
        for _ in 0..REPEAT {
            len = black_box(f());
        }
        let dt = t.elapsed().as_secs_f64() * 1e6 / REPEAT as f64;
        if dt < best {
            best = dt;
        }
    }
    (best, len)
}

fn report(variant: &str, r: (f64, usize)) {
    println!("rust  SSR 1,000 rows               {:<26} {:>9.1} us/page  {} bytes", variant, r.0, r.1);
}

fn main() {
    let p0 = g0::make_page(ROWS);
    report("g0 (letter)", measure(|| g0::render(black_box(&p0)).len()));
    let p1 = g1::make_page(ROWS);
    report("g1 (refined)", measure(|| g1::render(black_box(&p1)).len()));
    let ph = hand::make_page(ROWS);
    report("hand (same escape)", measure(|| hand::render_same_escape(black_box(&ph)).len()));
    report("hand", measure(|| hand::render(black_box(&ph)).len()));
}
