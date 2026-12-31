//! Native tests of the runtime, `runtime/cn_rt.rs`: the text of floats against Node, the checked operations at the
//! edges of the number lab, the trap lines of ERR2 and the order of strings. The start function ends the process
//! on a trap (the flush, the line on standard error, the status 70), so `target_tests` checks that on compiled
//! programs.

use std::panic::{self, AssertUnwindSafe};
use std::sync::Once;

use crate::cn_rt::{self, CnTrap};

/// `<the 16 hex digits of the bits> <the text>`: `String(x)` of Node 26.14.0 for the 1,000 seeded doubles of the
/// number lab (`labs/number-tower`, `run.sh floattext`), then for the 285 cases of its `cases/floattext.in`.
const FLOAT_TEXT: &str = include_str!("../runtime/test/float_text.txt");

/// `<operation> <operands> [# note] => <result>`: the cases of `labs/number-tower/cases/edges.expected` on `int`
/// and `float`, then the index functions of NUM1, which the lab did not run.
const INT_EDGES: &str = include_str!("../runtime/test/int_edges.txt");

/// The result of `f`, or the line of the trap that it raises.
fn run<T>(f: impl FnOnce() -> T) -> Result<T, String> {
    quiet();
    panic::catch_unwind(AssertUnwindSafe(f)).map_err(|payload| match payload.downcast::<CnTrap>() {
        Ok(trap) => trap.line,
        Err(_) => "a panic that is not a trap".to_owned(),
    })
}

/// A trap is a panic. This hook keeps the panics of traps off standard error; it passes every other panic on.
fn quiet() {
    static HOOK: Once = Once::new();
    HOOK.call_once(|| {
        let previous = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            if !info.payload().is::<CnTrap>() {
                previous(info);
            }
        }));
    });
}

fn from_bits(text: &str) -> f64 {
    let hex = text.strip_prefix("f:").unwrap_or(text);
    f64::from_bits(u64::from_str_radix(hex, 16).expect("16 hex digits"))
}

/// The bits of `x`, with one NaN: the sign and the payload of a NaN are not part of the value (VAL10).
fn bits(x: f64) -> String {
    let x = if x.is_nan() { f64::NAN } else { x };
    format!("f:{:016x}", x.to_bits())
}

fn float_text(x: f64) -> String {
    let mut out = String::new();
    cn_rt::write_float(&mut out, x);
    out
}

#[test]
fn the_text_of_a_float_is_that_of_node() {
    for line in FLOAT_TEXT.lines() {
        let (hex, text) = line.split_once(' ').expect("the bits and the text");
        assert_eq!(float_text(from_bits(hex)), text, "the bits {hex}");
    }
    assert_eq!(FLOAT_TEXT.lines().count(), 1_285);
}

/// The kind of trap of an edge case (ERR2).
fn trap_kind(op: &str, operands: &[&str]) -> &'static str {
    match op {
        "a.div" | "a.rem" => "division by zero",
        "a.pow" if operands[1].starts_with('-') => "negative exponent",
        "a.add" | "a.sub" | "a.mul" | "a.pow" => "integer overflow",
        "a.floor" | "a.ceil" | "a.trunc" | "a.round" => "conversion out of range",
        "idx.add" | "idx.mul" | "idx.cadd" | "idx.cmul" => "index out of range",
        _ => panic!("no case of `{op}` traps"),
    }
}

/// Each operation through the runtime function or the native form that the Rust column of
/// `numbers-and-text.md`, section 6, prints for it.
#[test]
fn the_checked_operations_meet_the_edges_of_the_lab() {
    for line in INT_EDGES.lines() {
        let (case, expected) = line.split_once(" => ").expect("a result");
        let case = case.split(" #").next().unwrap_or(case);
        let mut words = case.split(' ');
        let op = words.next().expect("an operation");
        let operands: Vec<&str> = words.collect();
        let int = |i: usize| operands[i].parse::<i64>().expect("an int");
        let float = |i: usize| from_bits(operands[i]);
        let actual = run(|| match op {
            "a.add" => cn_rt::int_add(int(0), int(1)).to_string(),
            "a.sub" => cn_rt::int_sub(int(0), int(1)).to_string(),
            "a.mul" => cn_rt::int_mul(int(0), int(1)).to_string(),
            "a.neg" => (-int(0)).to_string(),
            "a.div" => cn_rt::int_div(int(0), int(1)).to_string(),
            "a.rem" => cn_rt::int_rem(int(0), int(1)).to_string(),
            "a.fdiv" => bits(int(0) as f64 / int(1) as f64),
            "a.pow" => cn_rt::int_pow(int(0), int(1)).to_string(),
            "a.floor" => cn_rt::int_from_float(float(0).floor()).to_string(),
            "a.ceil" => cn_rt::int_from_float(float(0).ceil()).to_string(),
            "a.trunc" => cn_rt::int_from_float(float(0).trunc()).to_string(),
            "a.round" => cn_rt::int_from_float(cn_rt::round_half_up(float(0))).to_string(),
            "a.text" => {
                let mut out = String::new();
                cn_rt::write_int(&mut out, int(0));
                format!("\"{out}\"")
            }
            "tofloat" => bits(int(1) as f64),
            "f.rem" => bits(float(0) % float(1)),
            "idx.add" => cn_rt::idx_add(int(0), int(1)).to_string(),
            "idx.mul" => cn_rt::idx_mul(int(0), int(1)).to_string(),
            "idx.cadd" => cn_rt::idx_checked_add(int(0), int(1)).to_string(),
            "idx.cmul" => cn_rt::idx_checked_mul(int(0), int(1)).to_string(),
            _ => panic!("an operation of the fixture: {op}"),
        });
        let expected = match expected {
            "trap" => Err(format!("canoa: trap: {}", trap_kind(op, &operands))),
            value => Ok(value.to_owned()),
        };
        assert_eq!(actual, expected, "{line}");
    }
}

#[test]
fn traps_carry_the_lines_of_err2() {
    assert_eq!(
        run(|| cn_rt::trap("the message")),
        Err::<(), _>("canoa: trap: the message".to_owned())
    );
    assert_eq!(
        run(|| cn_rt::assert(false, "never written")),
        Err("canoa: trap: assertion failed".to_owned())
    );
    assert_eq!(run(|| cn_rt::assert(true, "")), Ok(()));
    assert_eq!(
        run(|| cn_rt::int_from_float(f64::NAN)),
        Err("canoa: trap: conversion out of range".to_owned())
    );
    assert_eq!(run(|| cn_rt::int_from_float(-0.0)), Ok(0));
}

/// The line that the start function writes for each panic that reaches it (ERR2, ERR5).
#[test]
fn a_panic_gives_the_line_of_its_trap() {
    quiet();
    let line = |f: fn() -> i64| {
        let payload = panic::catch_unwind(f).expect_err("a panic");
        cn_rt::trap_line(payload.as_ref()).to_owned()
    };
    assert_eq!(
        line(|| cn_rt::int_div(7, 0)),
        "canoa: trap: division by zero"
    );
    assert_eq!(
        line(|| 7 / std::hint::black_box(0)),
        "canoa: trap: foreign exception"
    );
    assert_eq!(
        line(|| 7 % std::hint::black_box(0)),
        "canoa: trap: foreign exception"
    );
    assert_eq!(line(|| unreachable!()), "canoa: trap: foreign exception");
}

#[test]
fn the_float_functions_follow_ecmascript() {
    let pow = |a: f64, b: f64| float_text(cn_rt::float_pow(a, b));
    assert_eq!(pow(2.0, 10.0), "1024");
    assert_eq!(pow(1.0, f64::INFINITY), "NaN");
    assert_eq!(pow(-1.0, f64::NEG_INFINITY), "NaN");
    assert_eq!(pow(2.0, f64::NAN), "NaN");
    assert_eq!(pow(f64::NAN, 0.0), "1");
    assert_eq!(pow(-8.0, 1.0 / 3.0), "NaN");
    assert_eq!(pow(0.5, f64::INFINITY), "0");
    let round = |x: f64| float_text(cn_rt::round_half_up(x));
    assert_eq!(round(2.5), "3");
    assert_eq!(round(-2.5), "-2");
    assert_eq!(round(0.49999999999999994), "0");
    assert_eq!(round(4503599627370495.5), "4503599627370496");
}

/// The numbers that `write_short` and `write_fixed` write: decimals of a few digits, and the values next to them.
fn decimals() -> impl Iterator<Item = f64> {
    let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
    (0..4_000).flat_map(move |count| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let whole = (seed >> (30 + seed % 34)) as f64;
        let decimal = whole / 10f64.powi(count % 9);
        [decimal, decimal.next_up(), decimal.next_down()]
    })
}

#[test]
fn a_decimal_has_its_shortest_text() {
    for x in decimals().filter(|x| (1e-6..1e8).contains(x)) {
        // Rust writes the shortest digits too. It differs only on a tie, which needs more digits than these have.
        assert_eq!(float_text(x), x.to_string(), "{x:e}");
        assert_eq!(float_text(-x), (-x).to_string(), "-{x:e}");
    }
}

#[test]
fn to_fixed_rounds_the_exact_value_half_up() {
    let ties = (0..4_096).map(|n| f64::from(n) / 128.0);
    for x in decimals().chain(ties) {
        // At most 52 bits stand after the point of a value from 1 on, and `exact` has all of their digits.
        let x = x + 1.0;
        let exact = format!("{x:.60}").replace('.', "");
        for d in 0..=8 {
            let (digits, rest) = exact.split_at(exact.len() - 60 + d);
            let rounded = digits.parse::<u128>().unwrap() + u128::from(rest >= "5");
            let mut text = rounded.to_string();
            if d > 0 {
                text.insert(text.len() - d, '.');
            }
            assert_eq!(cn_rt::to_fixed_text(x, d as i64), text, "{x:e} {d}");
        }
    }
}

#[test]
fn json_text_escapes_the_same_bytes_at_every_place() {
    let escaped = |found: char| match found {
        '"' => "\\\"".to_owned(),
        '\\' => "\\\\".to_owned(),
        '\u{8}' => "\\b".to_owned(),
        '\t' => "\\t".to_owned(),
        '\n' => "\\n".to_owned(),
        '\u{c}' => "\\f".to_owned(),
        '\r' => "\\r".to_owned(),
        '\0'..' ' => format!("\\u{:04x}", found as u32),
        _ => found.to_string(),
    };
    for length in 0..40 {
        for at in 0..=length {
            for found in ('\0'..='\u{ff}').chain(['\u{2028}', '\u{1f600}']) {
                let (before, after) = ("a".repeat(at), "b".repeat(length - at));
                let text = format!("{before}{found}{after}{found}");
                let expected: String = text.chars().map(escaped).collect();
                assert_eq!(cn_rt::json_quote(&text), format!("\"{expected}\""));
            }
        }
    }
    // The search has steps of 16 and 64 bytes, and starts with 32 bytes after an escape.
    for length in 40..200 {
        let text = format!("\"{}\n{}", "a".repeat(length), "b".repeat(length));
        let expected: String = text.chars().map(escaped).collect();
        assert_eq!(cn_rt::json_quote(&text), format!("\"{expected}\""));
    }
}

/// `kind` after the payload makes a level pass the levels below it. When one of those needs the same, the value goes to
/// the other reader: the time would grow with the depth.
#[test]
fn the_one_pass_json_reader_looks_one_time_ahead_for_a_kind() {
    fn tree(p: &mut cn_rt::CnJsonDirect) -> Option<usize> {
        let leaf = p.tag()? == "Leaf";
        p.open(b'{')?;
        let mut depth = 0;
        loop {
            match p.member(0, &["kind", "child"])? {
                0 | 2 => p.skip()?,
                1 if leaf => return None,
                1 => depth = 1 + tree(p)?,
                _ => return Some(depth),
            }
        }
    }
    let leaf = format!(r#"{{"kind":"Leaf","text":"{}"}}"#, "a".repeat(4_000));
    let read = |open: &str, close: &str, levels: usize| {
        let text = format!("{}{leaf}{}", open.repeat(levels), close.repeat(levels));
        cn_rt::json_direct(&text, tree)
    };
    assert_eq!(read(r#"{"kind":"Node","child":"#, "}", 400), Some(400));
    assert_eq!(read(r#"{"child":"#, r#","kind":"Node"}"#, 1), Some(1));
    assert_eq!(read(r#"{"child":"#, r#","kind":"Node"}"#, 2), None);
}

/// The reader of a type takes the query of a URL as an object, and gives up on what is not usual there.
#[test]
fn the_one_pass_json_reader_takes_a_query() {
    type Fields = (
        Option<String>,
        Option<i64>,
        Vec<String>,
        Option<bool>,
        Option<f64>,
    );
    fn list<const Q: bool>(p: &mut cn_rt::CnJsonDirect<Q>) -> Option<Vec<String>> {
        p.open(b'[')?;
        let mut all = Vec::new();
        while p.item()? {
            all.push(p.string()?);
        }
        Some(all)
    }
    // As the printer writes it for a record.
    fn fields<const Q: bool>(p: &mut cn_rt::CnJsonDirect<Q>) -> Option<Fields> {
        p.open(b'{')?;
        let (mut next, mut q, mut id, mut tag, mut on, mut at) = (0, None, None, None, None, None);
        if p.usual("\"q\":") {
            q = Some(p.string()?);
        }
        if p.usual(",\"id\":") {
            id = Some(p.wide()?);
        }
        loop {
            next = match p.member(next, &["q", "id", "tag", "on", "at"])? {
                0 if q.is_none() => {
                    q = Some(p.string()?);
                    1
                }
                1 if id.is_none() => {
                    id = Some(p.wide()?);
                    2
                }
                2 if tag.is_none() => {
                    tag = Some(list(p)?);
                    3
                }
                3 if on.is_none() => {
                    on = Some(p.bool()?);
                    4
                }
                4 if at.is_none() => {
                    at = Some(p.float()?);
                    5
                }
                5 => {
                    p.skip()?;
                    next
                }
                cn_rt::JSON_END => break,
                _ => return None,
            };
        }
        Some((q, id, tag.unwrap_or_default(), on, at))
    }
    // The other reader takes any object.
    let whole = |r: &cn_rt::CnJsonReader, at| match cn_rt::json_open(r, at, -3) {
        0.. => Ok((None, None, Vec::new(), None, None)),
        _ => cn_rt::json_error(r),
    };
    let codec = cn_rt::json_codec(fields, fields, whole);
    let decode = |text: &str| codec(&cn_rt::json_parse_generic(text), 0);
    let ask = |query: &str| cn_rt::json_query(|| decode(query));
    let text = |text: &str| Some(text.to_owned());
    let tags = |tags: &[&str]| tags.iter().map(|tag| (*tag).to_owned()).collect::<Vec<_>>();
    for (query, fields) in [
        ("", (None, None, tags(&[]), None, None)),
        (
            "q=a b&id=9007199254740993&tag=1&tag=&on=on&at=-1.5",
            (
                text("a b"),
                Some(9_007_199_254_740_993),
                tags(&["1", ""]),
                Some(true),
                Some(-1.5),
            ),
        ),
        (
            "at=0&tag=\"&q=",
            (text(""), None, tags(&["\""]), None, Some(0.0)),
        ),
        (
            "x=%&on=false&q=null&y=",
            (text("null"), None, tags(&[]), Some(false), None),
        ),
        ("tag=a=b&tags=c", (None, None, tags(&["a=b"]), None, None)),
        (
            "x=%zz&q=a&x=%C3&=1",
            (text("a"), None, tags(&[]), None, None),
        ),
        (
            "tag=%C3%a9+%26&tag=%2B%25&q=%00%22&on=true",
            (
                text("\0\""),
                None,
                tags(&["\u{e9} &", "+%"]),
                Some(true),
                None,
            ),
        ),
    ] {
        assert_eq!(ask(query), Some(fields), "{query}");
    }
    for query in [
        "q",
        "q=a&",
        "&q=a",
        "q=a&&id=1",
        "q=%4",
        "q=%4&id=1",
        "q=%4g",
        "q=%+1",
        "q=%%341",
        "q=%C3",
        "q=%ED%A0%80",
        "q=a&q=%41",
        "%71=a",
        "id=%31",
        "on=%6fn",
        "q=a&q=b",
        "tag=a&q=b&tag=c",
        "id=",
        "id=007",
        "id=1.5",
        "id=1 ",
        "id=\"1\"",
        "on=1",
        "on=once",
        "on=",
        "at=",
        "at=1e3",
        "at=-0",
        "at=.5",
        "at=1x",
        "{}",
        "{\"q\":\"a\"}",
        " ",
    ] {
        assert_eq!(ask(query), None, "{query}");
    }
    // Only the text of `json_query` is a query, also after a trap in front of the reader.
    assert!(run(|| cn_rt::json_query(|| -> Result<(), ()> { cn_rt::trap("no") })).is_err());
    assert!(decode("{}").is_ok() && decode("q=a").is_err());
    // A type that is no object takes no query.
    let number = cn_rt::json_codec(|p| p.int(), |p| p.int(), |r, _| cn_rt::json_error(r));
    assert!(cn_rt::json_query(|| number(&cn_rt::json_parse_generic("5"), 0)).is_none());
    // The text of a function that is not generic is JSON, also in front of the query.
    let after = || {
        assert_eq!(cn_rt::json_open(&cn_rt::json_parse("{}"), 0, -3), 0);
        decode("q=a")
    };
    assert_eq!(
        cn_rt::json_query(after).and_then(|fields| fields.0),
        text("a")
    );
}

#[test]
fn the_text_of_an_int_has_its_digits() {
    let text = |x: i64| {
        let mut out = String::from(">");
        cn_rt::write_int(&mut out, x);
        out
    };
    for x in -120..=120 {
        assert_eq!(text(x), format!(">{x}"));
    }
    assert_eq!(text(i64::MIN), ">-9223372036854775808");
}

/// STR5: scalar by scalar, which is the order of the UTF-8 bytes.
#[test]
fn strings_compare_by_scalars() {
    let pairs = [
        ("", "", 0),
        ("", "a", -1),
        ("b", "a", 1),
        ("ab", "abc", -1),
        ("Z", "a", -1),
        ("\u{E9}", "e\u{301}", 1),
        ("\u{FF5E}", "\u{1F600}", -1),
        ("a\u{0}", "a", 1),
        ("\u{7F}", "\u{80}", -1),
    ];
    for (a, b, order) in pairs {
        assert_eq!(cn_rt::str_compare(a, b), order, "{a:?} and {b:?}");
    }
}

#[test]
fn arrays_handle_signed_at_and_checked_growth() {
    let mut values = Vec::new();
    cn_rt::push(&mut values, 1);
    cn_rt::spread(&mut values, &[2, 3]);
    cn_rt::spread_move(&mut values, vec![4]);
    assert_eq!(values, [1, 2, 3, 4]);
    for (index, expected) in [
        (0, Some(&1)),
        (3, Some(&4)),
        (-1, Some(&4)),
        (-4, Some(&1)),
        (-5, None),
        (4, None),
        (-9_007_199_254_740_991, None),
        (9_007_199_254_740_991, None),
    ] {
        assert_eq!(cn_rt::arr_at(&values, index), expected);
    }
    assert_eq!(cn_rt::arr_at::<i64>(&[], -1), None);
    cn_rt::grow(2_147_483_647);
    for index in [-1_i64, 4, 9_007_199_254_740_991] {
        let payload = panic::catch_unwind(|| values[index as usize]).expect_err("out of bounds");
        assert_eq!(
            cn_rt::trap_line(payload.as_ref()),
            "canoa: trap: index out of range"
        );
    }
}

#[test]
fn array_ranges_clamp_and_splice_moves_removed_values() {
    let bounds = [
        -9_007_199_254_740_991,
        -5,
        -4,
        -1,
        0,
        2,
        4,
        9_007_199_254_740_991,
    ];
    let values = vec![vec![1], vec![2], vec![3], vec![4]];
    for start in bounds {
        for end in bounds {
            let first = if start < 0 { 4 + start } else { start }.clamp(0, 4) as usize;
            let last = if end < 0 { 4 + end } else { end }.clamp(0, 4) as usize;
            let expected = values
                .iter()
                .skip(first)
                .take(last.saturating_sub(first))
                .cloned()
                .collect::<Vec<_>>();
            assert_eq!(cn_rt::arr_slice(&values, start, Some(end)), expected);
        }
    }
    let mut copied = cn_rt::arr_slice(&values, 0, None);
    copied[0].push(9);
    assert_eq!(values[0], [1]);
    assert!(cn_rt::arr_slice::<i64>(&[], -1, None).is_empty());
    for start in bounds {
        for count in bounds {
            let mut actual = vec![1, 2, 3, 4];
            let first = if start < 0 { 4 + start } else { start }.clamp(0, 4) as usize;
            let count_clamped = count.clamp(0, (4 - first) as i64) as usize;
            let removed = cn_rt::arr_splice(&mut actual, start, count, vec![8, 9]);
            assert_eq!(removed, [1, 2, 3, 4][first..first + count_clamped]);
            let expected = [1, 2, 3, 4][..first]
                .iter()
                .chain([8, 9].iter())
                .chain([1, 2, 3, 4][first + count_clamped..].iter())
                .copied()
                .collect::<Vec<_>>();
            assert_eq!(actual, expected);
        }
    }
    let mut empty: Vec<Option<i64>> = Vec::new();
    assert!(cn_rt::arr_splice(&mut empty, -1, i64::MAX, vec![None, Some(7)]).is_empty());
    assert_eq!(cn_rt::arr_splice(&mut empty, 0, -1, vec![]), []);
    assert_eq!(
        cn_rt::arr_splice(&mut empty, 0, i64::MAX, vec![]),
        [None, Some(7)]
    );
    assert!(empty.is_empty());
    let mut concatenated = cn_rt::arr_concat(&values, &[&values, &[]]);
    concatenated[0].push(8);
    assert_eq!(values[0], [1]);
    assert_eq!(concatenated[4], [1]);
    assert_eq!(concatenated.len(), 8);
    assert_eq!(cn_rt::arr_concat::<i64>(&[], &[&[], &[7]]), [7]);
    struct NotClone(i64);
    let mut values = vec![NotClone(1), NotClone(2)];
    let removed = cn_rt::arr_splice(&mut values, -1, 1, vec![NotClone(3)]);
    assert_eq!(removed[0].0, 2);
    assert_eq!(values[1].0, 3);
}

#[test]
fn filled_arrays_check_counts_and_copy_nested_values() {
    assert_eq!(cn_rt::arr_filled(3, 7), [7, 7, 7]);
    assert!(cn_rt::arr_filled(0, vec![1]).is_empty());
    for count in [-1, -9_007_199_254_740_991] {
        assert_eq!(
            run(|| cn_rt::arr_filled(count, 1)),
            Err("canoa: trap: invalid argument".into())
        );
    }
    let original = vec![1];
    let mut values = cn_rt::arr_filled(2, original.clone());
    values[0].push(2);
    assert_eq!(values[1], [1]);
    assert_eq!(original, [1]);
    assert_eq!(cn_rt::arr_filled(2, None::<i64>), [None, None]);
    assert_eq!(cn_rt::arr_filled(2_147_483_647, ()).len(), 2_147_483_647);
}

#[test]
#[allow(clippy::disallowed_methods, clippy::disallowed_types)]
fn array_size_limits_cannot_be_caught_as_traps() {
    use std::process::Command;
    if let Ok(scene) = std::env::var("CANOA_ARRAY_LIMIT_CHILD") {
        // Zero-sized elements exercise a full array without allocating storage.
        let mut values = vec![(); 2_147_483_647];
        let _ = panic::catch_unwind(AssertUnwindSafe(|| match scene.as_str() {
            "push" => cn_rt::push(&mut values, ()),
            "spread" => cn_rt::spread(&mut values, &[()]),
            "move" => cn_rt::spread_move(&mut values, vec![()]),
            "front" => cn_rt::arr_insert_front(&mut values, vec![()]),
            "splice" => {
                cn_rt::arr_splice(&mut values, 0, 1, vec![(), ()]);
            }
            "concat" => {
                cn_rt::arr_concat(&values, &[&[()]]);
            }
            "filled" => {
                cn_rt::arr_filled(2_147_483_648, ());
            }
            "size" => cn_rt::grow(2_147_483_648),
            _ => unreachable!(),
        }));
        return;
    }
    for scene in [
        "push", "spread", "move", "front", "splice", "concat", "filled", "size",
    ] {
        let output = Command::new(std::env::current_exe().expect("test executable"))
            .args([
                "--exact",
                "runtime_tests::array_size_limits_cannot_be_caught_as_traps",
                "--nocapture",
            ])
            .env("CANOA_ARRAY_LIMIT_CHILD", scene)
            .current_dir(std::env::temp_dir())
            .output()
            .expect("limit child runs");
        assert!(!output.status.success(), "{scene}: process continued");
        assert!(!String::from_utf8_lossy(&output.stderr).contains("canoa: trap:"));
    }
}

#[test]
fn native_entry_preserves_traps_and_converts_foreign_panics() {
    assert_eq!(run(|| cn_rt::cn_entry(|| 42)), Ok(42));
    assert_eq!(
        run(|| cn_rt::cn_entry(|| cn_rt::trap("conversion out of range"))),
        Err("canoa: trap: conversion out of range".into())
    );
    assert_eq!(
        run(|| cn_rt::cn_entry(|| panic!("foreign failure"))),
        Err("canoa: trap: foreign exception".into())
    );
}

#[test]
fn module_cells_initialize_once_and_guard_initialized_reads() {
    cn_rt::isolate();
    let cell = cn_rt::CnCell::new("count", || 1i64);
    assert_eq!(cell.get(), 1);
    cell.set(4);
    assert_eq!(cell.get(), 4);
    assert_eq!(
        std::thread::spawn(move || run(|| cell.get()))
            .join()
            .unwrap(),
        if cfg!(debug_assertions) {
            Err("canoa: trap: wrong thread".into())
        } else {
            Ok(4)
        }
    );

    let failed = cn_rt::CnCell::<i64>::new("failed", || cn_rt::trap("first failure"));
    assert_eq!(
        run(|| failed.get()),
        Err("canoa: trap: first failure".into())
    );
    assert_eq!(
        run(|| failed.set(2)),
        Err("canoa: trap: initializer of failed failed".into())
    );

    thread_local! {
        static CYCLE: cn_rt::CnCell<i64> = cn_rt::CnCell::new("cycle", || CYCLE.with(|cell| cell.get()));
    }
    assert_eq!(
        run(|| CYCLE.with(|cell| cell.get())),
        Err("canoa: trap: cycle is used while it is being initialized".into())
    );
    assert_eq!(
        run(|| CYCLE.with(|cell| cell.get())),
        Err("canoa: trap: initializer of cycle failed".into())
    );
}

#[test]
fn nested_test_strings_quote_scalars_without_json_escape_rules() {
    assert_eq!(
        cn_rt::test_quote("\"\\\n\r\t\u{0}\u{b}\u{1f}\u{7f}é😀"),
        "\"\\\"\\\\\\n\\r\\t\\u{0}\\u{b}\\u{1f}\u{7f}é😀\""
    );
}

#[test]
fn test_conditions_require_an_active_test_for_both_boolean_values() {
    for value in [false, true] {
        assert_eq!(
            run(|| cn_rt::test_check(value)),
            Err("canoa: trap: test assertion outside a test".into())
        );
    }
}

#[test]
fn opaque_errors_preserve_scalar_equality_and_display() {
    let source = cn_rt::error_from("Error".to_owned(), "message".to_owned());
    let copy = source.clone();
    assert_eq!(cn_rt::error_name(&copy), "Error");
    assert_eq!(cn_rt::error_message(&copy), "message");
    for (name, message, expected) in [
        ("", "", ""),
        ("Name", "", "Name"),
        ("", "message", "message"),
        ("Name", "message", "Name: message"),
    ] {
        let value = cn_rt::error_from(name.to_owned(), message.to_owned());
        assert_eq!(cn_rt::error_show(&value), expected);
        assert!(cn_rt::error_eq(
            &value,
            &cn_rt::error_from(name.to_owned(), message.to_owned())
        ));
    }
    let composed = cn_rt::error_from("é".to_owned(), "é".to_owned());
    let decomposed = cn_rt::error_from("e\u{301}".to_owned(), "é".to_owned());
    assert!(!cn_rt::error_eq(&composed, &decomposed));
    let decomposed = cn_rt::error_from("é".to_owned(), "e\u{301}".to_owned());
    assert!(!cn_rt::error_eq(&composed, &decomposed));
    assert_eq!(cn_rt::CnError::new("message").name, "Error");
}

#[test]
fn display_keeps_outer_and_inner_text_distinct_through_generic_containers() {
    assert_eq!(cn_rt::show_text(&"text".to_owned()), "text");
    assert_eq!(cn_rt::inner_text(&"text".to_owned()), "\"text\"");
    assert_eq!(cn_rt::show_text(&Some("text".to_owned())), "text");
    assert_eq!(cn_rt::inner_text(&Some("text".to_owned())), "\"text\"");
    assert_eq!(cn_rt::show_text(&None::<String>), "null");
    assert_eq!(
        cn_rt::show_text(&vec![Some("text".to_owned()), None]),
        "[\"text\", null]"
    );
    assert_eq!(
        cn_rt::show_text(&("text".to_owned(), f64::NAN)),
        "[\"text\", NaN]"
    );
    assert_eq!(cn_rt::show_text(&-0.0f64), "0");
    assert_eq!(cn_rt::show_text(&Ok::<(), String>(())), "Ok()");
    assert_eq!(
        cn_rt::show_text(&Err::<std::convert::Infallible, _>("message".to_owned())),
        "Err(\"message\")"
    );
    let error = cn_rt::error_from("Error".to_owned(), "message".to_owned());
    assert_eq!(cn_rt::show_text(&vec![error]), "[Error: message]");
    assert_eq!(
        cn_rt::show_text(&Vec::<std::convert::Infallible>::new()),
        "[]"
    );
}

/// `int_sum` is the loop that tests and stores each sum, also in what a trap leaves in the total.
#[test]
fn a_sum_of_parts_is_the_sum_of_a_loop() {
    const MAX: i64 = 9_007_199_254_740_991;
    let mut lists: Vec<Vec<i64>> = vec![vec![], vec![MAX], vec![-MAX, -1], vec![MAX, 1, -5]];
    for len in [255, 256, 257, 600] {
        lists.push((0..len).map(|i| i * 7919 % 1000 - 500).collect());
        lists.push(vec![MAX / 256; len as usize]);
        lists.push(
            (0..len)
                .map(|i| if i % 2 == 0 { MAX } else { -MAX })
                .collect(),
        );
        lists.push(
            (0..len)
                .map(|i| if i == len - 1 { MAX } else { 1 })
                .collect(),
        );
    }
    for list in &lists {
        for start in [0, 1, -1, MAX, -MAX] {
            let (mut parts, mut each) = (start, start);
            let left = run(|| cn_rt::int_sum(&mut parts, list.iter(), |x| *x));
            let right = run(|| {
                for x in list {
                    each = cn_rt::int_add(each, *x);
                }
            });
            assert_eq!((left, parts), (right, each), "{start} {}", list.len());
        }
    }
}

#[test]
fn eight_parts_of_a_text_stand_in_the_value() {
    for len in 1..=20 {
        let text = vec!["x"; len].join(",");
        let all: Vec<_> = text.split(',').collect();
        assert_eq!(cn_rt::Parts::new(text.split(',')).to_vec(), all);
    }
}
