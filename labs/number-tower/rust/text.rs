// Text lab, Rust target: string operations by scalar position (STR2), the representation of `char` (STR1),
// what the native string functions answer (STR3), and the builder forms for one page of 1,000 rows (STR4).
//   rustc --edition 2024 -O rust/text.rs -o <build dir>/rust/text
//   text facts | text ops | text page
#![allow(unused_parens)]
#[path = "rt.rs"]
mod rt;
use std::fmt::Write;
use std::hint::black_box;
use std::time::{Duration, Instant};

// ---------------------------------------------------------------- data (the same on every target)
struct Lcg(u32);
impl Lcg {
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        self.0 >> 8
    }
}
fn ascii_char(r: u32) -> char {
    let r = r % 64;
    (if r < 26 { b'a' + r as u8 } else if r < 52 { b'A' + (r - 26) as u8 } else if r < 62 { b'0' + (r - 52) as u8 } else { b' ' }) as char
}
/// `n` scalars. Mixed text: 1 of 16 outside the Basic Multilingual Plane, 1 of 16 CJK, 1 of 16 Latin-1, the rest ASCII.
fn make_text(g: &mut Lcg, n: usize, mixed: bool) -> String {
    let mut s = String::new();
    for _ in 0..n {
        let kind = if mixed { g.next() % 16 } else { 15 };
        let r = g.next();
        s.push(match kind {
            0 => char::from_u32(0x1F600 + r % 80).unwrap(),
            1 => char::from_u32(0x4E00 + r % 1024).unwrap(),
            2 => char::from_u32(0xE0 + r % 32).unwrap(),
            _ => ascii_char(r),
        });
    }
    s
}

struct H { samples: usize, sample: Duration, warm: Duration }
impl H {
    /// `f` does `per` operations and returns a checksum. Prints the best and the median time of one operation, in ns.
    fn bench<F: FnMut() -> u64>(&self, kernel: &str, variant: &str, per: usize, mut f: F) {
        let check = f();
        let t0 = Instant::now();
        while t0.elapsed() < self.warm { assert_eq!(f(), check) }
        let mut times: Vec<f64> = Vec::new();
        let s0 = Instant::now();
        while times.len() < self.samples || (s0.elapsed() < self.sample && times.len() < 5000) {
            let t = Instant::now();
            let r = f();
            times.push(t.elapsed().as_nanos() as f64);
            assert_eq!(r, check);
        }
        times.sort_by(|a, b| a.partial_cmp(b).unwrap());
        println!("RESULT\trust\t{kernel}\t{variant}\t{:.2}\t{:.2}\t{check}", times[0] / per as f64, times[times.len() / 2] / per as f64);
    }
}

// ---------------------------------------------------------------- STR2: operations by scalar position
fn ops(h: &H) {
    let mut g = Lcg(777);
    for (label, mixed) in [("ascii", false), ("non-BMP", true)] {
        for n in [64usize, 65536] {
            let texts: Vec<String> = (0..(if n == 64 { 16 } else { 1 })).map(|_| make_text(&mut g, n, mixed)).collect();
            let pos: Vec<usize> = if n == 64 { (0..8).map(|j| j * 8).collect() } else { (0..64).map(|j| (j * 1021 + 17) % (n - 16)).collect() };
            let needles: Vec<String> = texts.iter().map(|t| rt::str_slice(t, n - 16, n - 8).to_string()).collect();
            let per = texts.len() * pos.len();
            let k = |op: &str| format!("{op} {label} {n}");
            h.bench(&k("length"), "scalars", per, || { let mut s = 0u64; for t in &texts { for _ in &pos { s += rt::str_length(black_box(t)) as u64 } } s });
            h.bench(&k("length"), "native", per, || { let mut s = 0u64; for t in &texts { for _ in &pos { s += black_box(t).len() as u64 } } s });
            h.bench(&k("at"), "scalars", per, || { let mut s = 0u64; for t in &texts { for &p in &pos { s += rt::str_at(black_box(t), p).unwrap() as u64 } } s });
            h.bench(&k("at"), "native", per, || { let mut s = 0u64; for t in &texts { for &p in &pos { s += black_box(t).as_bytes()[p] as u64 } } s });
            h.bench(&k("slice"), "scalars", per, || { let mut s = 0u64; for t in &texts { for &p in &pos { s += black_box(rt::str_slice(black_box(t), p, p + 8)).chars().next().unwrap() as u64 } } s });
            h.bench(&k("slice"), "native", per, || { let mut s = 0u64; for t in &texts { for &p in &pos { let b = black_box(t).as_bytes(); s += black_box(&b[p..p + 8])[0] as u64 } } s });
            h.bench(&k("indexOf"), "scalars", per, || { let mut s = 0u64; for (t, nd) in texts.iter().zip(&needles) { for _ in &pos { s += rt::str_index_of(black_box(t), nd).unwrap() as u64 } } s });
            h.bench(&k("indexOf"), "native", per, || { let mut s = 0u64; for (t, nd) in texts.iter().zip(&needles) { for _ in &pos { s += black_box(t).find(nd.as_str()).unwrap() as u64 } } s });
            let per = texts.len();
            h.bench(&k("iterate"), "scalars: for c in s.chars()", per, || { let mut s = 0u64; for t in &texts { for c in black_box(t).chars() { s += c as u64 } } s });
            h.bench(&k("iterate"), "native: bytes", per, || { let mut s = 0u64; for t in &texts { for c in black_box(t).bytes() { s += c as u64 } } s });
            h.bench(&k("chars()"), "scalars: Vec<char>", per, || { let mut s = 0u64; for t in &texts { let v: Vec<char> = black_box(t).chars().collect(); s += v.len() as u64 + v[v.len() - 1] as u64 } s });
            h.bench(&k("chars()"), "native: Vec<u8>", per, || { let mut s = 0u64; for t in &texts { let v: Vec<u8> = black_box(t).as_bytes().to_vec(); s += v.len() as u64 + v[v.len() - 1] as u64 } s });
            if n == 65536 {
                // The loop that a TypeScript developer writes: `for (let i = 0; i < s.length; i++) use(s.at(i))`.
                for m in [4096usize, 16384] {
                    let t = rt::str_slice(&texts[0], 0, m).to_string();
                    h.bench(&format!("index loop {label} {m}"), "scalars: at(i) for each i", 1, || { let t = black_box(&t); let n = rt::str_length(t); let mut s = 0u64; for i in 0..n { s += rt::str_at(t, i).unwrap() as u64 } s });
                    h.bench(&format!("index loop {label} {m}"), "scalars: for c of s", 1, || { let mut s = 0u64; for c in black_box(&t).chars() { s += c as u64 } s });
                    h.bench(&format!("index loop {label} {m}"), "native: byte at i", 1, || { let b = black_box(&t).as_bytes(); let mut s = 0u64; for i in 0..b.len() { s += b[i] as u64 } s });
                }
            }
        }
    }
}

// ---------------------------------------------------------------- STR1, STR3: facts
fn scalars(s: &str) -> String { s.chars().map(|c| format!("U+{:04X}", c as u32)).collect::<Vec<_>>().join(" ") }
fn facts() {
    let fact = |name: &str, value: String| println!("FACT\trust\t{name}\t{value}");
    let samples = ["a", "\u{e9}", "e\u{301}", "\u{65e5}", "\u{1F600}", "\u{1F44D}\u{1F3FD}", "\u{1F1E7}\u{1F1F7}", "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}"];
    fact("01 type of a char", format!("`char`: a scalar value, {} bytes", std::mem::size_of::<char>()));
    fact("02 a value that is not a scalar (U+D800)", format!("{}", if char::from_u32(0xD800).is_none() { "cannot exist in a `char` or in a `String`" } else { "can exist" }));
    fact("03 native length", samples.iter().map(|s| s.len().to_string()).collect::<Vec<_>>().join(" ") + " (bytes)");
    fact("04 length in scalars (helper)", samples.iter().map(|s| rt::str_length(s).to_string()).collect::<Vec<_>>().join(" "));
    fact("05 native: U+00E9 == U+0065 U+0301", ("\u{e9}" == "e\u{301}").to_string());
    fact("06 native: U+0065 U+0301 starts with U+0065", "e\u{301}".starts_with("e").to_string());
    fact("07 native: U+0065 U+0301 includes U+0065", "e\u{301}".contains("e").to_string());
    fact("08 native: U+FF5E < U+1F600", ("\u{FF5E}" < "\u{1F600}").to_string());
    let mut keys = std::collections::HashSet::new();
    keys.insert("\u{e9}".to_string());
    keys.insert("e\u{301}".to_string());
    fact("09 native map: keys U+00E9 and U+0065 U+0301", format!("{} keys", keys.len()));
    fact("10 native upper case of U+00DF, U+0149", format!("{} | {}", scalars(&"\u{df}".to_uppercase()), scalars(&"\u{149}".to_uppercase())));
    fact("11 native lower case of U+0391 U+03A3, U+0130", format!("{} | {}", scalars(&"\u{391}\u{3a3}".to_lowercase()), scalars(&"\u{130}".to_lowercase())));
    let ws = [0x09u32, 0x0B, 0x1C, 0x1F, 0x85, 0xA0, 0x1680, 0x180E, 0x2028, 0x202F, 0x3000, 0xFEFF];
    fact("12 native trim removes", ws.iter().filter(|&&c| format!("{}x", char::from_u32(c).unwrap()).trim() == "x").map(|c| format!("U+{c:04X}")).collect::<Vec<_>>().join(" "));
    fact("13 native split of \"a,b,,c\" by \",\"", format!("{} parts", "a,b,,c".split(',').count()));
    fact("14 native split of \"ab\" by \"\"", format!("{} parts", "ab".split("").count()));
    fact("15 at(1), slice(1, 3), indexOf of U+1F600 in \"a\" U+1F600 \"b\" U+1F600 (helpers)", format!("{} | {} | {}",
        scalars(&rt::str_at("a\u{1F600}b\u{1F600}", 1).unwrap().to_string()), scalars(rt::str_slice("a\u{1F600}b\u{1F600}", 1, 3)), rt::str_index_of("a\u{1F600}b\u{1F600}", "\u{1F600}").unwrap()));
}

// ---------------------------------------------------------------- STR4: one page of 1,000 rows
struct Row { id: i64, name: String, qty: i64 }
fn page_push(rows: &[Row], cap: usize) -> String {
    let mut out = String::with_capacity(cap);
    let mut b = std::fmt::NumBuffer::<i64>::new();
    out.push_str("<table>\n");
    for r in rows {
        out.push_str("<tr><td>");
        out.push_str(r.id.format_into(&mut b));
        out.push_str("</td><td>");
        out.push_str(&r.name);
        out.push_str("</td><td>");
        out.push_str(r.qty.format_into(&mut b));
        out.push_str("</td></tr>\n");
    }
    out.push_str("</table>\n");
    out
}
fn page_write(rows: &[Row], cap: usize) -> String {
    let mut out = String::with_capacity(cap);
    out.push_str("<table>\n");
    for r in rows { let _ = write!(out, "<tr><td>{}</td><td>{}</td><td>{}</td></tr>\n", r.id, r.name, r.qty); }
    out.push_str("</table>\n");
    out
}
fn page_format(rows: &[Row]) -> String {
    let mut out = String::new();
    out.push_str("<table>\n");
    for r in rows { out.push_str(&format!("<tr><td>{}</td><td>{}</td><td>{}</td></tr>\n", r.id, r.name, r.qty)); }
    out.push_str("</table>\n");
    out
}
fn page_plus(rows: &[Row]) -> String {
    // `out += piece` as the source reads, with a String for each number
    let mut out = String::new();
    out += "<table>\n";
    for r in rows {
        out += "<tr><td>";
        out += &r.id.to_string();
        out += "</td><td>";
        out += &r.name;
        out += "</td><td>";
        out += &r.qty.to_string();
        out += "</td></tr>\n";
    }
    out += "</table>\n";
    out
}
fn page_join(rows: &[Row]) -> String {
    let parts: Vec<String> = rows.iter().map(|r| format!("<tr><td>{}</td><td>{}</td><td>{}</td></tr>\n", r.id, r.name, r.qty)).collect();
    format!("<table>\n{}</table>\n", parts.concat())
}
fn page(h: &H) {
    let rows: Vec<Row> = (1..=1000i64).map(|i| Row { id: i, name: format!("Product {i}"), qty: (i * 7919) % 1000 }).collect();
    let rows = &rows;
    h.bench("page", "push_str, NumBuffer, capacity 64 kB (STR4)", 1, || black_box(page_push(black_box(rows), 65536)).len() as u64);
    h.bench("page", "push_str, NumBuffer, no capacity", 1, || black_box(page_push(black_box(rows), 0)).len() as u64);
    h.bench("page", "`out += piece`, numbers through to_string()", 1, || black_box(page_plus(black_box(rows))).len() as u64);
    h.bench("page", "write! into the String", 1, || black_box(page_write(black_box(rows), 65536)).len() as u64);
    h.bench("page", "format! for each row", 1, || black_box(page_format(black_box(rows))).len() as u64);
    h.bench("page", "a String for each row, then concat", 1, || black_box(page_join(black_box(rows))).len() as u64);
}

fn main() {
    let env = |name: &str, d: u64| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let h = H { samples: env("CN_SAMPLES", 15) as usize, sample: Duration::from_millis(env("CN_SAMPLE_MS", 300)), warm: Duration::from_millis(env("CN_WARM_MS", 200)) };
    match std::env::args().nth(1).as_deref() {
        Some("facts") => facts(),
        Some("ops") => ops(&h),
        Some("page") => page(&h),
        _ => { facts(); ops(&h); page(&h) }
    }
}
