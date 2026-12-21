#![forbid(unsafe_code)]

struct State {
    counter: i64,
    values: Vec<i64>,
}

impl State {
    fn bump(&mut self, step: i64) {
        self.counter += step;
    }

    fn record(&mut self) {
        let slot = (self.counter % 1000) as usize;
        self.values[slot] = (self.values[slot] + self.counter) % 1_000_003;
    }

    fn peek(&self) -> i64 {
        let slot = (self.counter * 7 % 1000) as usize;
        self.counter + self.values[slot]
    }
}

fn main() {
    let n: i64 = std::env::args()
        .nth(1)
        .expect("size argument")
        .parse()
        .expect("integer size");
    assert!((0..=100_000_000).contains(&n));
    let mut state = State { counter: 0, values: (0..1000).collect() };
    let mut digest = 0_i64;
    for i in 0..n {
        state.bump(i % 7 + 1);
        state.record();
        digest = (digest * 31 + state.peek()) % 1_000_000_007;
    }
    let sum: i64 = state.values.iter().sum();
    println!("{digest} {sum}");
}
