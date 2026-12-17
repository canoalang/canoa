// The Rust runtime of Canoa (TGT6) for M1. `canoa_emit_rust::project_files` embeds this file and
// writes it as `cn_rt.rs`, the module `canoa::cn_rt` of the root file (architecture, section 11.4).
// The root file includes it with `include!`, so it holds no inner attribute and no inner doc comment
// (TGT3). It holds `print` and the flush, the text of numbers (NUM5), the order of strings (STR5),
// the trap protocol (ERR2, ERR3), the checked operations of the Rust column of
// `language/numbers-and-text.md`, section 6, and the start function of MOD3
// (`language/execution.md`, sections 3 and 5).

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::fmt::Write as _;
use std::io::{IsTerminal, Write};
use std::panic::{self, AssertUnwindSafe, PanicHookInfo};

// TGT3: 64-bit platforms only, so a build for a 32-bit target fails here.
const _: () = assert!(usize::BITS == 64);

/// The largest `int`, 2^53 - 1 (NUM1).
const MAX: i64 = 9_007_199_254_740_991;
const MAX_F: f64 = 9_007_199_254_740_991.0;

pub fn unwrap<T>(value: Option<T>) -> T {
    value.unwrap_or_else(|| trap("null value"))
}

// ----- Traps (ERR2, ERR3; `execution.md`, sections 5.3 and 5.5) -----

/// The payload of a trap. `line` is the first line that the trap writes, `canoa: trap: <kind>`,
/// without its line feed.
#[derive(Debug)]
pub struct CnTrap {
    pub line: String,
}

/// Raises the trap of `kind`, the text after `canoa: trap: `: an unwinding panic with a `CnTrap`.
#[cold]
pub fn trap(kind: &str) -> ! {
    panic::panic_any(CnTrap {
        line: format!("canoa: trap: {kind}"),
    })
}

/// `assert(condition, message)` outside a `test` block: the trap `assertion failed`. The message
/// is never written (ERR2).
pub fn assert(condition: bool, _message: &str) {
    if !condition {
        trap("assertion failed")
    }
}

// ----- `int` (NUM1, NUM2; `numbers-and-text.md`, sections 6.1 and 14.1) -----

/// Whether `r` lies outside the range of `int`, -(2^53 - 1) to 2^53 - 1.
#[inline(always)]
fn out_of_range(r: i64) -> bool {
    r.unsigned_abs() > MAX.unsigned_abs()
}

/// `a + b`, `Checked`. Two values of the range add to less than 2^54, so one test of the range is exact.
#[inline(always)]
pub fn int_add(a: i64, b: i64) -> i64 {
    let r = a.wrapping_add(b);
    if out_of_range(r) {
        trap("integer overflow")
    }
    r
}

/// `a - b`, `Checked`.
#[inline(always)]
pub fn int_sub(a: i64, b: i64) -> i64 {
    let r = a.wrapping_sub(b);
    if out_of_range(r) {
        trap("integer overflow")
    }
    r
}

/// `a * b`, `Checked`. A product can wrap 64 bits and land in the range, so the 64-bit overflow is
/// tested first.
#[inline(always)]
pub fn int_mul(a: i64, b: i64) -> i64 {
    match a.checked_mul(b) {
        Some(r) if !out_of_range(r) => r,
        _ => trap("integer overflow"),
    }
}

/// NUM5 accepts ASCII decimal digits and an optional minus, never a plus.
pub fn parse_int(text: &str) -> Option<i64> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    if digits.is_empty() || !digits.as_bytes().iter().all(u8::is_ascii_digit) {
        return None;
    }
    text.parse::<i64>().ok().filter(|&n| !out_of_range(n))
}

/// `a.div(b)` with `zeroTest`: toward zero. `MIN.div(-1)` cannot occur for `int`.
#[inline(always)]
pub fn int_div(a: i64, b: i64) -> i64 {
    if b == 0 {
        trap("division by zero")
    }
    a.wrapping_div(b)
}

/// `a % b` with `zeroTest`: the sign of `a`.
#[inline(always)]
pub fn int_rem(a: i64, b: i64) -> i64 {
    if b == 0 {
        trap("division by zero")
    }
    a.wrapping_rem(b)
}

/// `a ** b`: squares `base` only when a higher bit of `e` needs it, so it traps exactly when the
/// result leaves the range.
#[inline(always)]
pub fn int_pow(a: i64, b: i64) -> i64 {
    if b < 0 {
        trap("negative exponent")
    }
    let (mut base, mut e, mut r) = (a, b, 1);
    while e > 0 {
        if e % 2 == 1 {
            r = int_mul(r, base);
        }
        e /= 2;
        if e > 0 {
            base = int_mul(base, base);
        }
    }
    r
}

/// `a + b` with the mark `Index` (section 3.3.7): only the 64-bit word is tested.
#[inline(always)]
pub fn idx_add(a: i64, b: i64) -> i64 {
    match a.checked_add(b) {
        Some(r) => r,
        None => trap("index out of range"),
    }
}

/// `a * b` with the mark `Index`.
#[inline(always)]
pub fn idx_mul(a: i64, b: i64) -> i64 {
    match a.checked_mul(b) {
        Some(r) => r,
        None => trap("index out of range"),
    }
}

/// `a + b`, `Checked`, in index position: `int_add` with the trap `index out of range`.
#[inline(always)]
pub fn idx_checked_add(a: i64, b: i64) -> i64 {
    let r = a.wrapping_add(b);
    if out_of_range(r) {
        trap("index out of range")
    }
    r
}

/// `a * b`, `Checked`, in index position: `int_mul` with the trap `index out of range`.
#[inline(always)]
pub fn idx_checked_mul(a: i64, b: i64) -> i64 {
    match a.checked_mul(b) {
        Some(r) if !out_of_range(r) => r,
        _ => trap("index out of range"),
    }
}

/// The whole `float` that `Math.floor`, `Math.ceil`, `Math.trunc` or `Math.round` gives, as an
/// `int`: NaN, an infinity and a value outside the range trap.
#[inline(always)]
pub fn int_from_float(x: f64) -> i64 {
    if !(-MAX_F..=MAX_F).contains(&x) {
        trap("conversion out of range")
    }
    x as i64
}

// ----- `float` (NUM2; `numbers-and-text.md`, sections 4 and 6.2) -----

/// The step of `Math.round`: the nearest whole number, a tie toward +Infinity. `f64::round` takes a
/// tie away from zero, so it is not used.
#[inline(always)]
pub fn round_half_up(x: f64) -> f64 {
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

/// `a ** b`: NaN when `b` is NaN, or when `b` is infinite and `abs(a) == 1`, where `powf` gives 1.
#[inline(always)]
pub fn float_pow(a: f64, b: f64) -> f64 {
    if b.is_nan() || (b.is_infinite() && a.abs() == 1.0) {
        return f64::NAN;
    }
    a.powf(b)
}

// ----- The text of numbers (NUM5; `numbers-and-text.md`, sections 7.1 and 7.2) -----

/// Appends the decimal digits of `x`, with `-` in front of a negative value. No allocation.
pub fn write_int(out: &mut String, x: i64) {
    let _ = write!(out, "{x}");
}

/// Appends the ECMAScript `Number::toString` text of `x`.
pub fn write_float(out: &mut String, x: f64) {
    if x.is_nan() {
        out.push_str("NaN");
        return;
    }
    if x == 0.0 {
        out.push('0');
        return;
    }
    if x < 0.0 {
        out.push('-');
    }
    let a = x.abs();
    if a == f64::INFINITY {
        out.push_str("Infinity");
        return;
    }
    if a < 9_007_199_254_740_992.0 && a.fract() == 0.0 {
        // A whole value below 2^53: rule 6 gives its digits.
        let _ = write!(out, "{}", a as u64);
        return;
    }
    // `{:e}` gives the shortest digits that read back as `a` (`d.ddde-7`), but on a tie it takes
    // the upper candidate, where ECMAScript takes the even one.
    let mut shortest = Digits::default();
    let _ = write!(shortest, "{a:e}");
    let (mut digits, mut k, mut e) = shortest.split();
    // The tie fix: a tie needs at most 25 bits after the binary point, and `{:.*e}` rounds the exact
    // value half to even.
    let bits = a.to_bits();
    let exponent = (bits >> 52) as i32;
    let significand = (bits & ((1 << 52) - 1)) | if exponent == 0 { 0 } else { 1 << 52 };
    let after_point = 1075 - exponent.max(1) - significand.trailing_zeros() as i32;
    if (digits[k - 1] - b'0') % 2 == 1 && after_point <= 25 {
        let mut even = Digits::default();
        let _ = write!(even, "{a:.*e}", k - 1);
        if even.text() != shortest.text() && even.text().parse::<f64>() == Ok(a) {
            (digits, k, e) = even.split();
        }
    }
    // The value is 0.d1..dk times 10^n; rules 6 to 9 lay out the digits.
    let digits = &digits[..k];
    let n = e + 1;
    if (k as i32..=21).contains(&n) {
        push_ascii(out, digits);
        (k as i32..n).for_each(|_| out.push('0'));
    } else if (1..=21).contains(&n) {
        let (whole, fraction) = digits.split_at(n as usize);
        push_ascii(out, whole);
        out.push('.');
        push_ascii(out, fraction);
    } else if (-5..=0).contains(&n) {
        out.push_str("0.");
        (n..0).for_each(|_| out.push('0'));
        push_ascii(out, digits);
    } else {
        push_ascii(out, &digits[..1]);
        if k > 1 {
            out.push('.');
            push_ascii(out, &digits[1..]);
        }
        out.push_str(if n > 0 { "e+" } else { "e-" });
        let _ = write!(out, "{}", (n - 1).unsigned_abs());
    }
}

fn push_ascii(out: &mut String, bytes: &[u8]) {
    bytes.iter().for_each(|&byte| out.push(char::from(byte)));
}

/// The text of one `{:e}` form, on the stack.
#[derive(Default)]
struct Digits {
    len: usize,
    bytes: [u8; 32],
}

impl Digits {
    fn text(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len]).unwrap_or_default()
    }

    /// `d.ddde-7` as its digits without the zeros at the end, their count and the exponent.
    fn split(&self) -> ([u8; 20], usize, i32) {
        let text = &self.bytes[..self.len];
        let at = text.iter().position(|&c| c == b'e').unwrap_or(text.len());
        let mut digits = [0; 20];
        let mut k = 0;
        for &c in text[..at].iter().filter(|&&c| c != b'.') {
            digits[k] = c;
            k += 1;
        }
        while k > 1 && digits[k - 1] == b'0' {
            k -= 1;
        }
        let exponent = text.get(at + 1..).unwrap_or_default();
        let (sign, exponent) = match exponent.split_first() {
            Some((b'-', rest)) => (-1, rest),
            _ => (1, exponent),
        };
        let e = exponent
            .iter()
            .fold(0, |e, &c| e * 10 + i32::from(c - b'0'));
        (digits, k, sign * e)
    }
}

impl std::fmt::Write for Digits {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        let end = self.len + s.len();
        let bytes = self.bytes.get_mut(self.len..end).ok_or(std::fmt::Error)?;
        bytes.copy_from_slice(s.as_bytes());
        self.len = end;
        Ok(())
    }
}

// ----- Strings (STR5; `numbers-and-text.md`, section 8.5) -----

/// `compare(a, b)` on two strings: -1, 0 or 1. Rust orders `str` by bytes, which is the order of
/// scalars.
pub fn str_compare(a: &str, b: &str) -> i64 {
    a.cmp(b) as i64
}

// ----- `print` and the start function (MOD3, STR7; `execution.md`, sections 3.6 and 3.7) -----

const OUT_MAX: usize = 65_536;
struct CnState {
    under_main: Cell<bool>,
    terminal: Cell<bool>,
    isolate: Cell<bool>,
    unobserved: Cell<bool>,
    out: RefCell<Vec<u8>>,
    args: RefCell<Vec<String>>,
}
thread_local! {
    static CN: CnState = const { CnState {
        under_main: Cell::new(false), terminal: Cell::new(false), isolate: Cell::new(false),
        unobserved: Cell::new(false), out: RefCell::new(Vec::new()), args: RefCell::new(Vec::new()),
    } };
}
static ISOLATE: std::sync::OnceLock<std::thread::ThreadId> = std::sync::OnceLock::new();

fn write_stdout(bytes: &[u8]) {
    let mut stdout = std::io::stdout().lock();
    let _ = stdout.write_all(bytes);
    let _ = stdout.flush();
}

pub fn cn_flush() {
    CN.with(|s| {
        let mut out = s.out.borrow_mut();
        if !out.is_empty() {
            write_stdout(&out);
            out.clear();
        }
    });
}

pub fn print(text: impl FnOnce(&mut String)) {
    let mut line = String::new();
    text(&mut line);
    line.push('\n');
    CN.with(|s| {
        if !s.under_main.get() || !s.isolate.get() || s.terminal.get() {
            write_stdout(line.as_bytes());
            return;
        }
        if s.out.borrow().len() + line.len() > OUT_MAX {
            cn_flush();
        }
        if line.len() > OUT_MAX {
            write_stdout(line.as_bytes());
        } else {
            s.out.borrow_mut().extend_from_slice(line.as_bytes());
        }
    });
}

pub fn isolate() {
    let here = std::thread::current().id();
    let first = ISOLATE.get_or_init(|| here);
    if cfg!(debug_assertions) && *first != here {
        trap("wrong thread");
    }
    CN.with(|s| s.isolate.set(true));
}

#[inline(always)]
pub fn check_thread() {
    if cfg!(debug_assertions) && !CN.with(|s| s.isolate.get()) {
        trap("wrong thread");
    }
}

pub fn trap_line(payload: &(dyn Any + Send)) -> String {
    if let Some(trap) = payload.downcast_ref::<CnTrap>() {
        return trap.line.clone();
    }
    let message = payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied());
    if message.is_some_and(|s| s.starts_with("index out of bounds: ")) {
        "canoa: trap: index out of range".into()
    } else {
        "canoa: trap: foreign exception".into()
    }
}

pub fn cn_trap_exit(line: &str) -> ! {
    cn_flush();
    let _ = std::io::stderr()
        .lock()
        .write_all(format!("{line}\n").as_bytes());
    std::process::exit(70)
}

fn hook(info: &PanicHookInfo<'_>, previous: &(dyn Fn(&PanicHookInfo<'_>) + Sync + Send)) {
    if !CN.with(|s| s.isolate.get()) {
        previous(info);
    } else if cfg!(panic = "abort") {
        cn_trap_exit(&trap_line(info.payload()));
    }
}

pub fn cn_start() {
    CN.with(|s| {
        s.under_main.set(true);
        s.terminal.set(std::io::stdout().is_terminal());
    });
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| hook(info, &previous)));
}

pub fn cn_set_args(args: impl IntoIterator<Item = std::ffi::OsString>) {
    CN.with(|s| {
        *s.args.borrow_mut() = args
            .into_iter()
            .skip(1)
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    });
}

pub fn args() -> Vec<String> {
    CN.with(|s| s.args.borrow().clone())
}

pub fn cn_main_task<R>(f: impl FnOnce() -> R) -> R {
    match panic::catch_unwind(AssertUnwindSafe(f)) {
        Ok(value) => value,
        Err(payload) => cn_trap_exit(&trap_line(payload.as_ref())),
    }
}

pub fn cn_status(value: i64) -> i32 {
    if !(0..=255).contains(&value) {
        cn_trap_exit("canoa: trap: conversion out of range");
    }
    value as i32
}

pub fn cn_end(status: i32) -> i32 {
    cn_flush();
    if CN.with(|s| s.unobserved.get()) {
        70
    } else {
        status
    }
}

pub fn str_count(s: &str) -> i64 {
    s.chars().count() as i64
}

// ----- Arrays (TYP5; targets/rust.md, sections 8 and 12) -----

/// Collection growth past 2^31 - 1 is a limit, never a catchable trap.
#[inline(always)]
pub fn grow(len: usize) {
    if len > 2_147_483_647 {
        std::process::abort();
    }
}

#[inline(always)]
pub fn push<T>(xs: &mut Vec<T>, value: T) {
    // Spare capacity (including zero-sized elements) must not bypass the limit.
    if xs.len() == xs.capacity() || xs.len() >= 2_147_483_647 {
        grow(xs.len() + 1);
    }
    xs.push(value);
}

#[inline(always)]
pub fn spread<T: Clone>(xs: &mut Vec<T>, part: &[T]) {
    grow(xs.len() + part.len());
    xs.extend_from_slice(part);
}

#[inline(always)]
pub fn spread_move<T>(xs: &mut Vec<T>, part: Vec<T>) {
    grow(xs.len() + part.len());
    xs.extend(part);
}

/// A negative `at` position counts from the end. Absence does not trap.
#[inline(always)]
pub fn arr_at<T>(xs: &[T], index: i64) -> Option<&T> {
    let index = if index < 0 {
        index + xs.len() as i64
    } else {
        index
    };
    xs.get(index as usize)
}

#[inline(always)]
pub fn arr_shift<T>(xs: &mut Vec<T>) -> Option<T> {
    if xs.is_empty() {
        None
    } else {
        Some(xs.remove(0))
    }
}

#[inline(always)]
pub fn arr_insert_front<T>(xs: &mut Vec<T>, items: Vec<T>) {
    grow(xs.len() + items.len());
    drop(xs.splice(0..0, items));
}

#[inline(always)]
pub fn arr_swap<T>(xs: &mut [T], i: i64, j: i64) {
    if i < 0 || j < 0 || i >= xs.len() as i64 || j >= xs.len() as i64 {
        trap("index out of range");
    }
    xs.swap(i as usize, j as usize);
}

/// Clamp a signed position before converting it to a native index.
#[inline(always)]
fn arr_pos(index: i64, len: usize) -> usize {
    let len = len as i64;
    (if index < 0 { index + len } else { index }).clamp(0, len) as usize
}

pub fn arr_slice<T: Clone>(xs: &[T], start: i64, end: Option<i64>) -> Vec<T> {
    let start = arr_pos(start, xs.len());
    let end = arr_pos(end.unwrap_or(xs.len() as i64), xs.len()).max(start);
    xs[start..end].to_vec()
}

pub fn arr_splice<T>(xs: &mut Vec<T>, start: i64, count: i64, items: Vec<T>) -> Vec<T> {
    let start = arr_pos(start, xs.len());
    let count = count.clamp(0, (xs.len() - start) as i64) as usize;
    grow(xs.len() - count + items.len());
    xs.splice(start..start + count, items).collect()
}

pub fn arr_concat<T: Clone>(xs: &[T], others: &[&[T]]) -> Vec<T> {
    let mut count = xs.len();
    for part in others {
        count += part.len();
        grow(count);
    }
    let mut result = Vec::with_capacity(count);
    result.extend_from_slice(xs);
    for part in others {
        result.extend_from_slice(part);
    }
    result
}

pub fn arr_filled<T: Clone>(count: i64, value: T) -> Vec<T> {
    if count < 0 {
        trap("invalid argument");
    }
    grow(count as usize);
    vec![value; count as usize]
}

pub fn arr_to_sorted<T: Clone>(values: &[T], cmp: impl Fn(&T, &T) -> i64) -> Vec<T> {
    let mut result = values.to_vec();
    result.sort_by(|a, b| cmp(a, b).cmp(&0));
    result
}

pub fn arr_extreme<T: Clone>(
    values: &[T],
    cmp: impl Fn(&T, &T) -> i64,
    maximum: bool,
) -> Option<T> {
    let first = values.first()?;
    let mut best = first;
    for value in &values[1..] {
        let order = cmp(value, best);
        if if maximum { order > 0 } else { order < 0 } {
            best = value;
        }
    }
    Some(best.clone())
}

pub trait CnText {
    fn write_text(&self, out: &mut String);
}
impl CnText for bool {
    fn write_text(&self, out: &mut String) {
        out.push_str(if *self { "true" } else { "false" });
    }
}
impl CnText for i64 {
    fn write_text(&self, out: &mut String) {
        write!(out, "{self}").expect("write to string");
    }
}
impl CnText for f64 {
    fn write_text(&self, out: &mut String) {
        write_float(out, *self);
    }
}
pub fn join<T: CnText>(values: &[T], separator: &str) -> String {
    let mut out = String::new();
    for (index, value) in values.iter().enumerate() {
        if index != 0 {
            out.push_str(separator);
        }
        value.write_text(&mut out);
    }
    out
}
