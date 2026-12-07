// Edge-equivalence suite, Rust target. Each case runs the code that an emitter prints for the operation,
// with the helpers of rt.rs. A trap is a panic, caught here for each case.
//   rustc --edition 2024 -O rust/edges.rs -o <build dir>/rust/edges
//   edges <cases.in>                 prints `<case> => <result>` for each line
//   edges --native-parse <parse.in>  the same cases with the parsers of the standard library alone
//   edges --floattext <doubles.bin>  prints the text of each double (ECMAScript rules), one on each line
#![allow(unused_parens)]
use std::io::Write;

#[path = "rt.rs"]
mod rt;
use rt::trap;

fn fbits(x: f64) -> String {
    if x.is_nan() { "f:7ff8000000000000".to_string() } else { format!("f:{:016x}", x.to_bits()) }
}
fn pf(s: &str) -> f64 {
    f64::from_bits(u64::from_str_radix(&s[2..], 16).unwrap())
}

// Calls `$m!(T, args)` with the Rust type of a Canoa type name. `int` is an i64 in a 53-bit range.
macro_rules! with_ty {
    ($name:expr, $m:ident, $($args:tt)*) => {
        match $name {
            "i8" => $m!(i8, $($args)*), "i16" => $m!(i16, $($args)*), "i32" => $m!(i32, $($args)*), "i64" => $m!(i64, $($args)*),
            "u8" => $m!(u8, $($args)*), "u16" => $m!(u16, $($args)*), "u32" => $m!(u32, $($args)*), "u64" => $m!(u64, $($args)*),
            "int" => $m!(i64, $($args)*),
            other => panic!("type {other}"),
        }
    };
}
// Fixed-width arithmetic (NUM3): the wrapping methods. A shift count is taken modulo the width.
macro_rules! wop {
    ($t:ty, $op:expr, $x:expr, $y:expr) => {{
        let (x, y) = ($x as $t, $y as $t);
        let r: $t = match $op {
            "w.add" => x.wrapping_add(y),
            "w.sub" => x.wrapping_sub(y),
            "w.mul" => x.wrapping_mul(y),
            "w.div" => { if y == 0 { trap("division by zero") } x.wrapping_div(y) }
            "w.rem" => { if y == 0 { trap("division by zero") } x.wrapping_rem(y) }
            "w.shl" => x.wrapping_shl($y as u32),
            "w.shr" => x.wrapping_shr($y as u32),
            "w.neg" => x.wrapping_neg(),
            "w.not" => !x,
            "w.and" => x & y,
            "w.or" => x | y,
            _ => x ^ y,
        };
        r.to_string()
    }};
}
// `T(x)`: traps when the value does not fit.  `T.wrap(x)`: keeps the low bits.
macro_rules! conv_to {
    ($t:ty, $x:expr) => { match <$t>::try_from($x) { Ok(r) => r.to_string(), Err(_) => trap("the value does not fit") } };
}
macro_rules! conv_from {
    ($s:ty, $t:expr, $v:expr) => {{
        let x = $v as $s;
        if $t == "int" {
            match i64::try_from(x) { Ok(r) if r >= -rt::ia::MAX && r <= rt::ia::MAX => r.to_string(), _ => trap("the value does not fit") }
        } else {
            with_ty!($t, conv_to, x)
        }
    }};
}
macro_rules! wrap_to { ($t:ty, $x:expr) => { ($x as $t).to_string() }; }
macro_rules! wrap_from { ($s:ty, $t:expr, $v:expr) => {{ let x = $v as $s; with_ty!($t, wrap_to, x) }}; }
macro_rules! to_float { ($s:ty, $v:expr) => { ($v as $s) as f64 }; }

fn eval(op: &str, a: &[&str]) -> String {
    let i = |k: usize| a[k].parse::<i64>().unwrap();
    let j = |k: usize| a[k].parse::<i32>().unwrap();
    let w = |k: usize| a[k].parse::<i128>().unwrap();
    let f = |k: usize| pf(a[k]);
    use rt::{ia, ib};
    match op {
        // design A
        "a.add" => ia::add(i(0), i(1)).to_string(),
        "a.sub" => ia::sub(i(0), i(1)).to_string(),
        "a.mul" => ia::mul(i(0), i(1)).to_string(),
        "a.neg" => i(0).wrapping_neg().to_string(), // the range is symmetric: no check
        "a.div" => ia::div(i(0), i(1)).to_string(),
        "a.rem" => ia::rem(i(0), i(1)).to_string(),
        "a.pow" => ia::pow(i(0), i(1)).to_string(),
        "a.fdiv" => fbits(i(0) as f64 / i(1) as f64),
        "a.floor" => ia::from_float(f(0).floor()).to_string(),
        "a.round" => ia::from_float(rt::round_half_up(f(0))).to_string(),
        "a.trunc" => ia::from_float(f(0).trunc()).to_string(),
        "a.ceil" => ia::from_float(f(0).ceil()).to_string(),
        "a.text" => format!("\"{}\"", i(0)),
        // design B
        "b.add" => ib::add(j(0), j(1)).to_string(),
        "b.sub" => ib::sub(j(0), j(1)).to_string(),
        "b.mul" => ib::mul(j(0), j(1)).to_string(),
        "b.neg" => ib::sub(0, j(0)).to_string(),
        "b.div" => ib::div(j(0), j(1)).to_string(),
        "b.rem" => { if j(1) == 0 { trap("division by zero") } j(0).wrapping_rem(j(1)).to_string() }
        // design C
        "c.add" => j(0).wrapping_add(j(1)).to_string(),
        "c.sub" => j(0).wrapping_sub(j(1)).to_string(),
        "c.mul" => j(0).wrapping_mul(j(1)).to_string(),
        "c.neg" => j(0).wrapping_neg().to_string(),
        "c.div" => { if j(1) == 0 { trap("division by zero") } j(0).wrapping_div(j(1)).to_string() }
        "c.rem" => { if j(1) == 0 { trap("division by zero") } j(0).wrapping_rem(j(1)).to_string() }
        // fixed-width types
        "w.neg" | "w.not" => with_ty!(a[0], wop, op, w(1), 0i128),
        _ if op.starts_with("w.") => with_ty!(a[0], wop, op, w(1), w(2)),
        "conv" => with_ty!(a[0], conv_from, a[1], w(2)),
        "wrap" => with_ty!(a[0], wrap_from, a[1], w(2)),
        "tofloat" => fbits(with_ty!(a[0], to_float, w(1))),
        "tof32" => fbits((with_ty!(a[0], to_float, w(1)) as f32) as f64), // `f32(float(x))`
        "f32.of" => fbits(f(0) as f32 as f64),
        "f32.add" => fbits((f(0) as f32 + f(1) as f32) as f64),
        "f32.mul" => fbits((f(0) as f32 * f(1) as f32) as f64),
        "f32.div" => fbits((f(0) as f32 / f(1) as f32) as f64),
        // float
        "f.text" => { let mut s = String::from("\""); rt::float_text(f(0), &mut s); s.push('"'); s }
        "f.rem" => fbits(f(0) % f(1)),
        "f.pow" => fbits(rt::pow_float(f(0), f(1))),
        "f.exp" => fbits(f(0).exp()),
        "f.log" => fbits(f(0).ln()),
        "f.sin" => fbits(f(0).sin()),
        "f.sqrt" => fbits(f(0).sqrt()),
        // what the standard library answers without a helper (the README shows these side by side)
        "n.round" => { let mut s = String::from("\""); rt::float_text(f(0).round(), &mut s); s.push('"'); s }
        "n.toint" => (f(0) as i64).to_string(),
        "n.text" => format!("\"{}\"", f(0)),
        "n.div32" => (j(0) / j(1)).to_string(),
        "n.rem32" => (j(0) % j(1)).to_string(),
        "n.shl32" => (j(0) << j(1)).to_string(),
        "n.i2f32" => fbits(i(0) as f32 as f64),
        "n.pow" => { let mut s = String::from("\""); rt::float_text(f(0).powf(f(1)), &mut s); s.push('"'); s }
        other => panic!("unknown operation {other}"),
    }
}

fn parse_case(line: &str, native: bool) -> String {
    let op = &line[..line.find(' ').unwrap()];
    let text = &line[line.find('|').unwrap() + 1..line.rfind('|').unwrap()];
    match (op, native) {
        ("p.int", false) => rt::parse_int(text).map_or("none".to_string(), |v| v.to_string()),
        ("p.float", false) => rt::parse_float(text).map_or("none".to_string(), fbits),
        ("p.int", true) => text.parse::<i64>().map_or("none".to_string(), |v| v.to_string()),
        _ => text.parse::<f64>().map_or("none".to_string(), fbits),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = std::io::stdout();
    let mut out = std::io::BufWriter::new(out.lock());
    if args[1] == "--floattext" {
        let bytes = std::fs::read(&args[2]).unwrap();
        let mut s = String::new();
        for c in bytes.chunks_exact(8) {
            s.clear();
            rt::float_text(f64::from_le_bytes(c.try_into().unwrap()), &mut s);
            s.push('\n');
            out.write_all(s.as_bytes()).unwrap();
        }
        // the time of the helper against the formatter of the standard library, without the output
        let xs: Vec<f64> = bytes.chunks_exact(8).map(|c| f64::from_le_bytes(c.try_into().unwrap())).collect();
        let mut total = 0usize;
        let t = std::time::Instant::now();
        for &x in &xs { s.clear(); rt::float_text(x, &mut s); total += s.len() }
        let helper = t.elapsed().as_nanos() as f64 / xs.len() as f64;
        let t = std::time::Instant::now();
        for &x in &xs { s.clear(); { use std::fmt::Write; let _ = write!(s, "{}", x); } total += s.len() }
        let native = t.elapsed().as_nanos() as f64 / xs.len() as f64;
        eprintln!("TIME\trust\tfloat text\thelper {helper:.0} ns\tstandard library `{{}}` {native:.0} ns\t({total})");
        return;
    }
    std::panic::set_hook(Box::new(|_| {}));
    let native = args[1] == "--native-parse";
    let text = std::fs::read_to_string(&args[if native { 2 } else { 1 }]).unwrap();
    for line in text.lines() {
        let result = if line.starts_with("p.") {
            parse_case(line, native)
        } else {
            let body = line.split(" # ").next().unwrap();
            let parts: Vec<&str> = body.split(' ').collect();
            std::panic::catch_unwind(|| eval(parts[0], &parts[1..])).unwrap_or_else(|_| "trap".to_string())
        };
        writeln!(out, "{line} => {result}").unwrap();
    }
}
