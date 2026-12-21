#![forbid(unsafe_code)]

use std::collections::HashMap;

struct Entry {
    #[allow(dead_code)]
    key: String,
    lines: Vec<String>,
}

struct Cache {
    entries: HashMap<String, Entry>,
    hits: i64,
}

// The part of the state is lent to the caller, not copied.
fn lookup<'a>(cache: &'a mut Cache, key: &str) -> Option<&'a [String]> {
    let entry = cache.entries.get(key)?;
    cache.hits += 1;
    Some(&entry.lines)
}

fn main() {
    let n: i64 = std::env::args()
        .nth(1)
        .expect("size argument")
        .parse()
        .expect("integer size");
    assert!((0..=1_000_000).contains(&n));
    let mut cache = Cache { entries: HashMap::new(), hits: 0 };
    for k in 0..20 {
        let lines = (0..20).map(|j| format!("line {k}.{j}")).collect();
        cache.entries.insert(format!("k{k}"), Entry { key: format!("k{k}"), lines });
    }
    let mut digest = 0_i64;
    for i in 0..n {
        if let Some(lines) = lookup(&mut cache, &format!("k{}", i % 24)) {
            let flag = i64::from(lines[(i % 20) as usize].ends_with('7'));
            digest = (digest * 31 + lines.len() as i64 + flag) % 1_000_000_007;
        }
    }
    println!("{digest} {}", cache.hits);
}
