//! A file can start with its own inner attributes.
#![allow(clippy::needless_return)]

use std::cell::Cell;

#[derive(Default)]
pub struct Counter(Cell<i64>);

impl Counter {
    pub fn add(&self) -> i64 {
        self.0.set(self.0.get() + 1);
        return self.0.get();
    }
}

pub fn twice(x: i64) -> i64 {
    x * 2
}

pub fn half(x: i64) -> Result<i64, String> {
    if x % 2 == 0 { Ok(x / 2) } else { Err("odd".to_string()) }
}

pub fn unused() {}
