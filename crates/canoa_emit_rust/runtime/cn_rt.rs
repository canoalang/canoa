// The Rust runtime of Canoa (TGT6) for M1. `canoa_emit_rust::project_files` embeds this file and
// writes it as `cn_rt.rs`, the module `canoa::cn_rt` of the root file (architecture, section 11.4).
// The root file includes it with `include!`, so it holds no inner attribute and no inner doc comment
// (TGT3). It holds `print` and the flush, the text of numbers (NUM5), the order of strings (STR5),
// the trap protocol (ERR2, ERR3), the checked operations of the Rust column of
// `language/numbers-and-text.md`, section 6, and the start function of MOD3
// (`language/execution.md`, sections 3 and 5).

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::fmt::{NumBuffer, Write as _};
use std::io::{IsTerminal, Write};
use std::panic::{self, AssertUnwindSafe, PanicHookInfo};

// TGT3: 64-bit platforms only, so a build for a 32-bit target fails here.
const _: () = assert!(usize::BITS == 64);

/// The largest `int`, 2^53 - 1 (NUM1).
const MAX: i64 = 9_007_199_254_740_991;
const MAX_F: f64 = 9_007_199_254_740_991.0;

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
    out.push_str(x.format_into(&mut NumBuffer::new()));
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
        out.push_str((a as u64).format_into(&mut NumBuffer::new()));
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
        out.push_str((n - 1).unsigned_abs().format_into(&mut NumBuffer::new()));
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

/// The most bytes that the buffer of `print` holds.
const LIMIT: usize = 65_536;

/// The buffer of standard output under the start function.
struct Out {
    bytes: Vec<u8>,
    /// Standard output is a terminal: flush point 5.
    terminal: bool,
}

impl Out {
    fn push(&mut self, line: &[u8]) {
        if self.bytes.len() + line.len() > LIMIT {
            self.flush();
        }
        if line.len() > LIMIT {
            write_stdout(line);
        } else {
            self.bytes.extend_from_slice(line);
        }
        if self.terminal {
            self.flush();
        }
    }

    fn flush(&mut self) {
        if !self.bytes.is_empty() {
            write_stdout(&self.bytes);
            self.bytes.clear();
        }
    }
}

thread_local! {
    /// `Some` on the thread of the isolate under the start function; elsewhere `print` writes through.
    static OUT: RefCell<Option<Out>> = const { RefCell::new(None) };
    /// The current thread is the thread of the isolate.
    static ISOLATE: Cell<bool> = const { Cell::new(false) };
}

/// The native write of standard output. An error of the write is ignored (STR7).
fn write_stdout(bytes: &[u8]) {
    let mut stdout = std::io::stdout().lock();
    let _ = stdout.write_all(bytes);
    let _ = stdout.flush();
}

/// Writes what the buffer holds: the flush points of section 3.7.
fn flush() {
    OUT.with_borrow_mut(|out| {
        if let Some(out) = out {
            out.flush();
        }
    });
}

/// `print(x)`: `text` writes the text of `x` into a buffer of this call. The line goes on only when
/// it is complete, so a `print` inside `x` writes its line first, and a trap in `x` writes nothing.
pub fn print(text: impl FnOnce(&mut String)) {
    let mut line = String::new();
    text(&mut line);
    line.push('\n');
    OUT.with_borrow_mut(|out| match out {
        Some(out) => out.push(line.as_bytes()),
        None => write_stdout(line.as_bytes()),
    });
}

/// Makes the current thread the thread of the isolate (FFI10). The root file exports it as
/// `crate::canoa::cn_isolate` (`language/interop.md`, section 11).
pub fn cn_isolate() {
    ISOLATE.set(true);
}

/// The first line of the trap that `payload` carries: a `CnTrap`; the native panic of `/` or `%` by
/// zero, which a form without `zeroTest` meets, as the line of its trap (ERR2, "Native failures");
/// or a foreign exception (ERR5; `execution.md`, section 5.6).
pub(crate) fn trap_line(payload: &(dyn Any + Send)) -> &str {
    if let Some(trap) = payload.downcast_ref::<CnTrap>() {
        return &trap.line;
    }
    match payload.downcast_ref::<&str>() {
        Some(
            &("attempt to divide by zero"
            | "attempt to calculate the remainder with a divisor of zero"),
        ) => "canoa: trap: division by zero",
        _ => "canoa: trap: foreign exception",
    }
}

/// Step 7 of section 3.6: flushes standard output, writes the trap line and its line feed to
/// standard error in one write, and ends the process with 70.
fn stop(line: &str) -> ! {
    flush();
    let _ = std::io::stderr()
        .lock()
        .write_all(format!("{line}\n").as_bytes());
    std::process::exit(70)
}

/// The panic hook of section 5.5 (CD-execution-27).
fn hook(info: &PanicHookInfo<'_>, previous: &(dyn Fn(&PanicHookInfo<'_>) + Sync + Send)) {
    if !ISOLATE.get() {
        previous(info);
    } else if cfg!(panic = "abort") {
        stop(trap_line(info.payload()));
    }
}

/// The work of the start function of a program around `main`, which gives the status
/// (section 3.6). Async (step 5) and the arguments (step 4) come after M1.
pub fn start(main: impl FnOnce() -> i64) -> i32 {
    // 1. Mark: the buffer of `print`, with the one test whether standard output is a terminal.
    let terminal = std::io::stdout().is_terminal();
    OUT.set(Some(Out {
        bytes: Vec::new(),
        terminal,
    }));
    // 2. Handlers.
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| hook(info, &previous)));
    // 3. Isolate.
    cn_isolate();
    // 6 to 8. The main task; a trap, or a status outside 0 to 255, ends the program with 70.
    let status = match panic::catch_unwind(AssertUnwindSafe(main)) {
        Ok(status) => status,
        Err(payload) => stop(trap_line(payload.as_ref())),
    };
    let Ok(status) = u8::try_from(status) else {
        stop("canoa: trap: conversion out of range")
    };
    // 11 and 12. Flush, and return the status.
    flush();
    i32::from(status)
}
