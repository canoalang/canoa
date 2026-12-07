// Number kernels, Rust target. Build and run: see ../README.md (run.sh does it).
//   CN_OUT=<build dir> rustc --edition 2024 -O rust/bench_main.rs -o <build dir>/rust/bench
#![allow(unused_parens)]
use std::hint::black_box;
use std::time::{Duration, Instant};

#[path = "rt.rs"]
mod rt;

pub struct H {
    samples: usize,
    sample: Duration,
    warm: Duration,
    only: Option<String>,
}

impl H {
    /// Runs `f` until the warm-up time is over, then takes timed runs: `samples` at least, and for `sample` at least.
    /// Prints the best and the median.
    pub fn bench<F: FnMut() -> i64>(&mut self, kernel: &str, variant: &str, mut f: F) {
        if let Some(o) = &self.only {
            if !o.split(',').any(|k| k == kernel) {
                return;
            }
        }
        let t0 = Instant::now();
        let mut check = f();
        let mut runs = 1;
        while runs < 3 || t0.elapsed() < self.warm {
            check = f();
            runs += 1;
        }
        let mut times: Vec<u128> = Vec::with_capacity(self.samples);
        let s0 = Instant::now();
        while times.len() < self.samples || (s0.elapsed() < self.sample && times.len() < 5000) {
            let t = Instant::now();
            let r = f();
            times.push(t.elapsed().as_nanos());
            assert_eq!(r, check, "{kernel} {variant}: the result changed between runs");
        }
        times.sort();
        println!("RESULT\trust\t{kernel}\t{variant}\t{}\t{}\t{check}", times[0], times[times.len() / 2]);
    }
}

pub struct Data {
    xs64: Vec<i64>, xs32: Vec<i32>,
    da64: Vec<i64>, da32: Vec<i32>,
    db64: Vec<i64>, db32: Vec<i32>,
    big64: Vec<i64>,
    bytes: Vec<u8>,
    sorted64: Vec<i64>, sorted32: Vec<i32>,
    keys64: Vec<i64>, keys32: Vec<i32>,
    ma: Vec<f64>, mb: Vec<f64>,
    fib_n: i64, sieve_n: i64, format_n: i64, mat_n: i64,
}

fn env_num(name: &str, default: i64) -> i64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

/// The same pseudo-random data on every target: a 32-bit LCG, values from bits 8..32.
fn make_data() -> Data {
    let mut seed: u32 = 12345;
    let mut next = move || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as i64
    };
    let n = 1_000_000usize;
    let mat_n = env_num("CN_MAT_N", 160);
    let xs64: Vec<i64> = (0..n).map(|_| next() % 1000).collect();
    let da64: Vec<i64> = (0..n).map(|_| next() % 41 - 20).collect();
    let db64: Vec<i64> = (0..n).map(|_| next() % 41 - 20).collect();
    let big64: Vec<i64> = (0..n).map(|_| 5_000_000_000 + next() % 1_000_000).collect();
    let bytes: Vec<u8> = (0..n).map(|_| (next() >> 16) as u8).collect();
    let sorted64: Vec<i64> = (0..n as i64).map(|i| 2 * i).collect();
    let keys64: Vec<i64> = (0..200_000).map(|_| next() % 2_000_000).collect();
    let ma: Vec<f64> = (0..mat_n * mat_n).map(|_| (next() % 1000) as f64 / 1000.0).collect();
    let mb: Vec<f64> = (0..mat_n * mat_n).map(|_| (next() % 1000) as f64 / 1000.0).collect();
    let narrow = |v: &Vec<i64>| v.iter().map(|&x| x as i32).collect::<Vec<i32>>();
    Data {
        xs32: narrow(&xs64), da32: narrow(&da64), db32: narrow(&db64), sorted32: narrow(&sorted64), keys32: narrow(&keys64),
        xs64, da64, db64, big64, bytes, sorted64, keys64, ma, mb,
        fib_n: env_num("CN_FIB_N", 35), sieve_n: env_num("CN_SIEVE_N", 5_000_000), format_n: env_num("CN_FORMAT_N", 200_000), mat_n,
    }
}

pub fn mat_checksum(c: &[f64]) -> i64 {
    let mut s = 0.0;
    for &x in c {
        s += x;
    }
    (s * 1000.0) as i64
}

// K4: fixed-width wrapping types (NUM3). The same code in designs A, B and C.
fn fnv1a32(data: &[u8]) -> u32 {
    let mut h: u32 = 0x811c9dc5;
    for &b in data {
        h = (h ^ b as u32).wrapping_mul(0x01000193);
    }
    h
}

fn fnv1a64(data: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in data {
        h = (h ^ b as u64).wrapping_mul(0x100000001b3);
    }
    h
}

include!(concat!(env!("CN_OUT"), "/rust/kernels_gen.rs"));

fn main() {
    let mut h = H {
        samples: env_num("CN_SAMPLES", 15) as usize,
        sample: Duration::from_millis(env_num("CN_SAMPLE_MS", 500) as u64),
        warm: Duration::from_millis(env_num("CN_WARM_MS", 300) as u64),
        only: std::env::var("CN_ONLY").ok(),
    };
    let d = make_data();
    h.bench("fnv1a32", "NUM3", || fnv1a32(black_box(&d.bytes)) as i64);
    h.bench("fnv1a64", "NUM3", || fnv1a64(black_box(&d.bytes)) as i64);
    run_small(&mut h, &d);
    run_big(&mut h, &d);
}
