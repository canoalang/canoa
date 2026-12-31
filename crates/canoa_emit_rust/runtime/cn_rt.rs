// The Rust runtime of Canoa (TGT6) for M1. `canoa_emit_rust::project_files` embeds this file and
// writes it as `cn_rt.rs`, the module `canoa::cn_rt` of the root file (architecture, section 11.4).
// The root file includes it with `include!`, so it holds no inner attribute and no inner doc comment
// (TGT3). It holds `print` and the flush, the text of numbers (NUM5), the order of strings (STR5),
// the trap protocol (ERR2, ERR3), the checked operations of the Rust column of
// `language/numbers-and-text.md`, section 6, and the start function of MOD3
// (`language/execution.md`, sections 3 and 5).

use core::fmt::NumBuffer;
use std::any::Any;
use std::cell::{Cell, OnceCell, RefCell};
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

/// The entry conversion of an `int` (FFI9, rule 5).
pub fn int_in(x: i64) -> i64 {
    if !(-9007199254740991..=9007199254740991).contains(&x) {
        trap("conversion out of range");
    }
    x
}

/// The native entry preserves Canoa traps and converts foreign panics.
pub fn cn_entry<T>(run: impl FnOnce() -> T) -> T {
    match panic::catch_unwind(AssertUnwindSafe(run)) {
        Ok(value) => value,
        Err(payload) if payload.is::<CnTrap>() => panic::resume_unwind(payload),
        Err(payload) => {
            let line = trap_line(payload.as_ref());
            trap(
                line.strip_prefix("canoa: trap: ")
                    .unwrap_or("foreign exception"),
            )
        }
    }
}

/// `cn_entry` around each poll of a `public async fn`.
pub async fn cn_entry_async<F: std::future::Future>(body: F) -> F::Output {
    let mut body = std::pin::pin!(body);
    std::future::poll_fn(move |cx| cn_entry(|| body.as_mut().poll(cx))).await
}

/// `time.now()`: whole milliseconds since 1970, rounded down.
pub fn now() -> i64 {
    match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        Ok(after) => after.as_millis() as i64,
        Err(before) => -(before.duration().as_nanos().div_ceil(1_000_000) as i64),
    }
}

/// `time.monotonic()`: milliseconds since the first call.
pub fn monotonic() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs_f64()
        * 1000.0
}

/// `env.get(name)`; each invalid sequence of the value becomes U+FFFD (CD-prelude-33).
pub fn env_get(name: &str) -> Option<String> {
    if name.is_empty() || name.contains(['=', '\0']) {
        return None;
    }
    std::env::var_os(name).map(|value| value.to_string_lossy().into_owned())
}

/// `process.exit(code)`.
pub fn cn_exit(code: i64) -> ! {
    if !(0..=255).contains(&code) {
        trap("conversion out of range");
    }
    cn_flush();
    std::process::exit(code as i32)
}

/// `html.escape(text)` (CD-prelude-35).
pub fn html_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    html_escape_to(&mut out, text);
    out
}
/// Appends the text of `html_escape`.
pub fn html_escape_to(out: &mut String, text: &str) {
    replace_signs_to(
        out,
        text,
        *b"&<>\"'",
        ["&amp;", "&lt;", "&gt;", "&quot;", "&#39;"],
    );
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
    r.wrapping_add(MAX) as u64 > 2 * MAX as u64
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

/// `for (const x of xs) { total += f(x) }`, `Checked`. LLVM makes no vector code of a loop that tests each sum. A
/// part whose absolute values keep `total` in the range has no sum outside it, so it needs one test. The sums of any
/// other part are tested and stored one by one: after a trap `total` holds the last of them (ERR3, point 4).
#[inline(always)]
pub fn int_sum<T>(total: &mut i64, xs: std::slice::Iter<'_, T>, f: impl Fn(&T) -> i64) {
    // 256 values of the range add to at most 2^61.
    for part in xs.as_slice().chunks(256) {
        let (mut sum, mut size) = (0i64, 0u64);
        for x in part {
            let x = f(x);
            sum = sum.wrapping_add(x);
            size = size.wrapping_add(x.unsigned_abs());
        }
        if total.unsigned_abs().wrapping_add(size) <= MAX as u64 {
            *total += sum;
        } else {
            for x in part {
                *total = int_add(*total, f(x));
            }
        }
    }
}

/// NUM5 accepts ASCII decimal digits and an optional minus, never a plus.
pub fn parse_int(text: &str) -> Option<i64> {
    let (minus, digits) = match text.as_bytes() {
        [b'-', digits @ ..] => (true, digits),
        digits => (false, digits),
    };
    if digits.is_empty() {
        return None;
    }
    let mut n = 0i64;
    for byte in digits {
        let digit = byte.wrapping_sub(b'0');
        // `n` is at most 2^53 here, so the next one fits in 64 bits.
        if digit > 9 || n > MAX {
            return None;
        }
        n = n * 10 + i64::from(digit);
    }
    (n <= MAX).then_some(if minus { -n } else { n })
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

// ----- The fixed widths (NUM3, NUM6; `numbers-and-text.md`, sections 6.3 and 6.5) -----

/// The whole-number types of a fixed width.
pub trait CnWhole: Copy {
    fn wrap_div(self, by: Self) -> Option<Self>;
    fn wrap_rem(self, by: Self) -> Option<Self>;
}

/// `a.div(b)`: toward zero; `MIN.div(-1)` is `MIN`.
#[inline(always)]
pub fn wrap_div<T: CnWhole>(a: T, b: T) -> T {
    match a.wrap_div(b) {
        Some(quotient) => quotient,
        None => trap("division by zero"),
    }
}

/// `a % b`: the sign of `a`; `MIN % -1` is 0.
#[inline(always)]
pub fn wrap_rem<T: CnWhole>(a: T, b: T) -> T {
    match a.wrap_rem(b) {
        Some(remainder) => remainder,
        None => trap("division by zero"),
    }
}

/// `T(x)` with `fitTest`.
#[inline(always)]
pub fn fit<T: TryFrom<U>, U>(x: U) -> T {
    match T::try_from(x) {
        Ok(value) => value,
        Err(_) => trap("conversion out of range"),
    }
}

#[inline(always)]
pub fn int_from_i64(x: i64) -> i64 {
    if out_of_range(x) {
        trap("conversion out of range")
    }
    x
}

#[inline(always)]
pub fn int_from_u64(x: u64) -> i64 {
    if x > MAX as u64 {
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

#[inline(always)]
pub fn float_sign(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        x
    }
}

/// `Math.min` of ECMAScript: NaN wins, and `-0.0` is below `0.0`.
#[inline(always)]
pub fn float_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || a < b || a == b && a.is_sign_negative() {
        a
    } else {
        b
    }
}

#[inline(always)]
pub fn float_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || a > b || a == b && a.is_sign_positive() {
        a
    } else {
        b
    }
}

#[inline(always)]
pub fn char_from(n: i64) -> char {
    match u32::try_from(n).ok().and_then(char::from_u32) {
        Some(c) => c,
        None => trap("invalid char"),
    }
}

/// The whole text is a decimal number or one of the three names (NUM5).
pub fn parse_float(text: &str) -> Option<f64> {
    if matches!(text, "NaN" | "Infinity" | "-Infinity") {
        return text.parse().ok();
    }
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|c| c.is_ascii_digit());
    let body = text.strip_prefix('-').unwrap_or(text);
    let (number, exponent) = match body.split_once(['e', 'E']) {
        Some((number, exponent)) => (
            number,
            digits(exponent.strip_prefix(['+', '-']).unwrap_or(exponent)),
        ),
        None => (body, true),
    };
    let number = match number.split_once('.') {
        Some((whole, fraction)) => digits(whole) && digits(fraction),
        None => digits(number),
    };
    (number && exponent).then(|| text.parse().ok()).flatten()
}

/// `x.toFixed(d)` (NUM6; `numbers-and-text.md`, section 7.3).
pub fn to_fixed(out: &mut String, x: f64, d: i64) {
    if !(0..=100).contains(&d) {
        trap("invalid argument");
    }
    let a = x.abs();
    if !a.is_finite() || a >= 1e21 {
        return write_float(out, x);
    }
    if x < 0.0 {
        out.push('-');
    }
    let d = d as usize;
    if write_fixed(out, a, d) {
        return;
    }
    // The last bit of `a` is the place `2^-f`, so `a` has `f` decimal digits: at `d + 1` a tie.
    let bits = a.to_bits();
    let exponent = ((bits >> 52) as i64).max(1) - 1075;
    let mantissa = (bits & ((1 << 52) - 1)) | u64::from(bits >> 52 != 0) << 52;
    let f = -(exponent + mantissa.trailing_zeros() as i64);
    if mantissa == 0 || f != d as i64 + 1 {
        let _ = write!(out, "{a:.d$}");
        return;
    }
    let mut text = format!("{a:.*}", d + 1).into_bytes();
    text.pop();
    if d == 0 {
        text.pop();
    }
    let mut i = text.len();
    loop {
        if i == 0 {
            text.insert(0, b'1');
            break;
        }
        i -= 1;
        match text[i] {
            b'.' => {}
            b'9' => text[i] = b'0',
            _ => {
                text[i] += 1;
                break;
            }
        }
    }
    out.extend(text.into_iter().map(char::from));
}

pub fn to_fixed_text(x: f64, d: i64) -> String {
    let mut out = String::new();
    to_fixed(&mut out, x, d);
    out
}

// ----- The text of numbers (NUM5; `numbers-and-text.md`, sections 7.1 and 7.2) -----

/// Appends the decimal digits of `x`, with `-` in front of a negative value. No allocation. Most numbers of a page have one
/// or two digits, and for them the buffer costs more than the digits. It stays a call: a writer that calls itself for each
/// level of a value would hold the buffer of the digits in each one.
#[inline(never)]
pub fn write_int(out: &mut String, x: i64) {
    let digit = |x: i64| char::from(b'0' + x as u8);
    match x {
        0..10 => out.push(digit(x)),
        10..100 => {
            out.push(digit(x / 10));
            out.push(digit(x % 10));
        }
        _ => out.push_str(x.format_into(&mut NumBuffer::new())),
    }
}

/// Appends the decimal digits of a `u64`, as `write_int`.
#[inline(never)]
pub fn write_uint(out: &mut String, x: u64) {
    out.push_str(x.format_into(&mut NumBuffer::new()));
}

/// Appends the digits of `x`, with a point before the last `places` of them.
fn write_places(out: &mut String, x: u64, places: usize) {
    let mut buffer = NumBuffer::new();
    let digits = x.format_into(&mut buffer);
    let (whole, fraction) = digits.split_at(digits.len().saturating_sub(places));
    out.push_str(if whole.is_empty() { "0" } else { whole });
    if places > 0 {
        out.push('.');
        (digits.len()..places).for_each(|_| out.push('0'));
        out.push_str(fraction);
    }
}

/// Appends a positive number with at most 6 digits after the point and 15 digits in all, such as a price, and tells
/// whether it is one. Two decimals of at most 15 digits are never the same `f64`, so one that reads back as `a` is the
/// shortest text and no tie; the division is the one of a parser.
fn write_short(out: &mut String, a: f64) -> bool {
    let short = 1..1_000_000_000_000_000;
    let cents = (a * 1e2 + 0.5) as i64;
    if short.contains(&cents) && cents as f64 / 1e2 == a {
        write_uint(out, cents as u64 / 100);
        out.push('.');
        out.push(char::from(b'0' + (cents / 10 % 10) as u8));
        if cents % 10 > 0 {
            out.push(char::from(b'0' + (cents % 10) as u8));
        }
        return true;
    }
    let (mut whole, mut places) = ((a * 1e6 + 0.5) as i64, 6);
    if !short.contains(&whole) || whole as f64 / 1e6 != a {
        return false;
    }
    while whole % 10 == 0 {
        (whole, places) = (whole / 10, places - 1);
    }
    write_places(out, whole as u64, places);
    true
}

/// `a.toFixed(d)` for a number whose value times `10^d` fits into 128 bits, with a tie rounded up; tells whether it is
/// one.
fn write_fixed(out: &mut String, a: f64, d: usize) -> bool {
    let bits = a.to_bits();
    // The last bit of `a` is the place `2^-below`.
    let below = 1075 - (bits >> 52) as i64;
    if d > 6 || !(1..=100).contains(&below) {
        return false;
    }
    let exact = u128::from(bits & ((1 << 52) - 1) | 1 << 52) * 10u128.pow(d as u32);
    let whole = u64::try_from((exact + (1 << (below - 1))) >> below);
    whole.is_ok_and(|whole| {
        write_places(out, whole, d);
        true
    })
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
    if a < 9_007_199_254_740_992.0 && a as i64 as f64 == a {
        // A whole value below 2^53: rule 6 gives its digits.
        return write_uint(out, a as u64);
    }
    if write_short(out, a) {
        return;
    }
    // Rust gives the shortest digits that read back as `a`, but on a tie it takes the upper candidate, where
    // ECMAScript takes the even one. A tie needs at most 25 bits after the binary point.
    let bits = a.to_bits();
    let exponent = (bits >> 52) as i32;
    let significand = (bits & ((1 << 52) - 1)) | if exponent == 0 { 0 } else { 1 << 52 };
    let after_point = 1075 - exponent.max(1) - significand.trailing_zeros() as i32;
    if after_point > 25 && a >= 1e-6 {
        let _ = write!(out, "{a}");
        return;
    }
    let mut shortest = Digits::default();
    let _ = write!(shortest, "{a:e}");
    let (mut digits, mut k, mut e) = shortest.split();
    // A tie has one digit more after the decimal point than the shortest digits, and `{:.*e}` rounds the exact value
    // half to even.
    let tie = after_point <= 25 && (after_point < 1 || after_point == k as i32 - e);
    if tie && (digits[k - 1] - b'0') % 2 == 1 {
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
    test: RefCell<Option<CnTestContext>>,
    test_failure: RefCell<Option<String>>,
    starting: Cell<&'static str>,
}
thread_local! {
    static CN: CnState = const { CnState {
        under_main: Cell::new(false), terminal: Cell::new(false), isolate: Cell::new(false),
        unobserved: Cell::new(false), out: RefCell::new(Vec::new()), args: RefCell::new(Vec::new()),
        test: RefCell::new(None), test_failure: RefCell::new(None),
        starting: Cell::new(""),
    } };
}
static ISOLATE: std::sync::OnceLock<std::thread::ThreadId> = std::sync::OnceLock::new();

fn write_stdout(bytes: &[u8]) {
    let mut stdout = std::io::stdout().lock();
    let _ = stdout.write_all(bytes);
    let _ = stdout.flush();
}

thread_local! {
    /// Whether `CnState::out` holds lines. Each `extern fn` asks for it.
    static WAITING: Cell<bool> = const { Cell::new(false) };
}

#[inline(always)]
pub fn cn_flush() {
    if WAITING.get() {
        write_waiting();
    }
}

#[cold]
#[inline(never)]
fn write_waiting() {
    WAITING.set(false);
    CN.with(|s| {
        let mut out = s.out.borrow_mut();
        write_stdout(&out);
        out.clear();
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
            WAITING.set(true);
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
        let line = trap_line(info.payload());
        if CN.with(|s| s.test.borrow().is_some()) {
            cn_test_trap(&line);
        }
        cn_trap_exit(&line);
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

/// The byte position of the scalar position `p`, at most the length.
fn str_byte(s: &str, p: i64) -> usize {
    s.char_indices().nth(p as usize).map_or(s.len(), |(i, _)| i)
}

/// `s.at(i)` (STR2): a negative position counts from the end.
pub fn str_at(s: &str, i: i64) -> Option<char> {
    if i < 0 {
        s.chars().rev().nth((-1 - i) as usize)
    } else {
        s.chars().nth(i as usize)
    }
}

/// `s.slice(a, b)` (STR2).
pub fn str_slice(s: &str, a: i64, b: i64) -> &str {
    let n = if a < 0 || b < 0 { str_count(s) } else { 0 };
    let from = if a < 0 { (n + a).max(0) } else { a };
    let to = if b < 0 { (n + b).max(0) } else { b };
    if from >= to {
        return "";
    }
    let rest = &s[str_byte(s, from)..];
    &rest[..str_byte(rest, to - from)]
}

pub fn str_index_of(s: &str, t: &str) -> Option<i64> {
    s.find(t).map(|p| str_count(&s[..p]))
}

pub fn str_last_index_of(s: &str, t: &str) -> Option<i64> {
    s.rfind(t).map(|p| str_count(&s[..p]))
}

pub fn str_split(s: &str, t: &str) -> Vec<String> {
    str_split_view(s, t).map(String::from).collect()
}

/// The parts of a `split` in the view form that a local holds. Up to eight stand in the value itself: a list for the
/// fields of each line of a text costs an allocation for each line.
pub struct Parts<'a> {
    few: [&'a str; 8],
    len: usize,
    /// All parts, when there are more than eight.
    many: Vec<&'a str>,
}
impl<'a> Parts<'a> {
    #[inline(always)]
    pub fn new(mut from: impl Iterator<Item = &'a str>) -> Self {
        let (mut few, mut len, mut many) = ([""; 8], 0, Vec::new());
        for part in from.by_ref().take(8) {
            few[len] = part;
            len += 1;
        }
        if len == 8
            && let Some(part) = from.next()
        {
            many.extend(few);
            many.push(part);
            many.extend(from);
        }
        Self { few, len, many }
    }
}
impl<'a> std::ops::Deref for Parts<'a> {
    type Target = [&'a str];
    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        if self.many.is_empty() {
            &self.few[..self.len]
        } else {
            &self.many
        }
    }
}

/// The parts of `str_split` as views of `s` (`targets/rust.md`, row 131).
pub fn str_split_view<'a, 'b>(s: &'a str, t: &'b str) -> std::str::Split<'a, &'b str> {
    if t.is_empty() {
        trap("invalid argument");
    }
    s.split(t)
}

/// The white space of ECMAScript (STR3), which is not that of `char::is_whitespace`.
fn is_space(c: char) -> bool {
    matches!(c, '\u{9}'..='\u{D}' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}'
        | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{FEFF}')
}

pub fn str_trim(s: &str) -> &str {
    s.trim_matches(is_space)
}

pub fn str_trim_start(s: &str) -> &str {
    s.trim_start_matches(is_space)
}

pub fn str_trim_end(s: &str) -> &str {
    s.trim_end_matches(is_space)
}

/// The text with `new[n]` in the place of each ASCII character `signs[n]`.
pub fn replace_signs<const N: usize>(text: &str, signs: [u8; N], new: [&str; N]) -> String {
    let mut out = String::with_capacity(text.len());
    replace_signs_to(&mut out, text, signs, new);
    out
}
/// What `replace_signs_to` does, for signs of any number.
pub type ReplaceSigns = fn(&mut String, &str, &[u8], &[&str]);
/// A host with a faster form of `replace_signs_to` puts it here before the program starts (CD-rust-46). It gets the
/// arguments of that function, and has to append the same text.
pub static CN_REPLACE_SIGNS: std::sync::OnceLock<ReplaceSigns> = std::sync::OnceLock::new();
/// Appends the text of `replace_signs`.
#[inline]
pub fn replace_signs_to<const N: usize>(
    out: &mut String,
    text: &str,
    signs: [u8; N],
    new: [&str; N],
) {
    match CN_REPLACE_SIGNS.get() {
        Some(replace) => replace(out, text, &signs, &new),
        None => replace_signs_by_words(out, text, signs, new),
    }
}
/// It looks at 8 bytes at a time: most texts have no such character.
fn replace_signs_by_words<const N: usize>(
    out: &mut String,
    text: &str,
    signs: [u8; N],
    new: [&str; N],
) {
    const LOW: u64 = 0x7f7f_7f7f_7f7f_7f7f;
    let mut from = 0;
    let mut put = |at: usize| {
        if let Some(index) = signs.iter().position(|sign| *sign == text.as_bytes()[at]) {
            out.push_str(&text[from..at]);
            out.push_str(new[index]);
            from = at + 1;
        }
    };
    let (words, rest) = text.as_bytes().as_chunks::<8>();
    for (index, word) in words.iter().enumerate() {
        let word = u64::from_le_bytes(*word);
        // The high bit of each byte that is one of the characters.
        let mut found = signs.iter().fold(0, |found, sign| {
            let other = word ^ u64::from_le_bytes([*sign; 8]);
            found | !(((other & LOW) + LOW) | other | LOW)
        });
        while found != 0 {
            put(index * 8 + found.trailing_zeros() as usize / 8);
            found &= found - 1;
        }
    }
    (words.len() * 8..words.len() * 8 + rest.len()).for_each(put);
    out.push_str(&text[from..]);
}

/// `s.replaceAll(t, r)`: `r` is read with the four patterns of `$` (numbers-and-text, section 10.7).
pub fn str_replace_all(s: &str, t: &str, r: &str) -> String {
    if !r.contains('$') {
        return s.replace(t, r);
    }
    let mut out = String::new();
    let mut end = 0;
    for (at, _) in s.match_indices(t) {
        out.push_str(&s[end..at]);
        end = at + t.len();
        let mut rest = r;
        while let Some(p) = rest.find('$') {
            out.push_str(&rest[..p]);
            let part = match rest.as_bytes().get(p + 1) {
                Some(b'$') => Some("$"),
                Some(b'&') => Some(t),
                Some(b'`') => Some(&s[..at]),
                Some(b'\'') => Some(&s[end..]),
                _ => None,
            };
            out.push_str(part.unwrap_or("$"));
            rest = &rest[p + 1 + usize::from(part.is_some())..];
        }
        out.push_str(rest);
    }
    out.push_str(&s[end..]);
    out
}

/// The scalars that fill `s` up to `n`.
fn str_fill<'a>(s: &str, n: i64, f: &'a str) -> impl Iterator<Item = char> + 'a {
    let m = (n - str_count(s)).max(0) as usize;
    f.chars().cycle().take(m)
}

pub fn str_pad_start(s: &str, n: i64, f: &str) -> String {
    let mut out: String = str_fill(s, n, f).collect();
    out.push_str(s);
    out
}

pub fn str_pad_end(s: &str, n: i64, f: &str) -> String {
    let mut out = String::from(s);
    out.extend(str_fill(s, n, f));
    out
}

pub fn str_repeat(s: &str, n: i64) -> String {
    if n < 0 {
        trap("invalid argument");
    }
    if s.is_empty() {
        return String::new();
    }
    s.repeat(n as usize)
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

pub fn bytes_slice(b: &[u8], start: i64, end: i64) -> Vec<u8> {
    arr_slice(b, start, Some(end))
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
impl CnText for std::convert::Infallible {
    fn write_text(&self, _out: &mut String) {
        match *self {}
    }
}
impl CnText for bool {
    fn write_text(&self, out: &mut String) {
        out.push_str(if *self { "true" } else { "false" });
    }
}
impl CnText for char {
    fn write_text(&self, out: &mut String) {
        out.push(*self);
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

/// The value of a variable that function values share (VAL7). The borrow ends before other code runs.
pub fn var_get<T: Clone>(var: &std::cell::RefCell<T>) -> T {
    var.borrow().clone()
}

/// Four-state module storage; no borrow lives across code that may write the cell. The cell of a binding with a
/// pattern has no name: the name that started last reads it.
pub struct CnCell<T, C = RefCell<T>> {
    name: &'static str,
    state: Cell<u8>,
    value: OnceCell<C>,
    init: fn() -> T,
}
impl<T, C: From<T>> CnCell<T, C> {
    pub const fn new(name: &'static str, init: fn() -> T) -> Self {
        Self {
            name,
            state: Cell::new(0),
            value: OnceCell::new(),
            init,
        }
    }
    fn ensure(&self) -> &C {
        check_thread();
        let name = || match self.name {
            "" => CN.with(|s| s.starting.get()),
            name => name,
        };
        if let Some(value) = self.value.get() {
            return value;
        }
        match self.state.get() {
            1 => trap(&format!("{} is used while it is being initialized", name())),
            3 => trap(&format!("initializer of {} failed", name())),
            _ => {}
        }
        self.state.set(1);
        CN.with(|s| s.starting.set(name()));
        match panic::catch_unwind(AssertUnwindSafe(self.init)) {
            Ok(value) => self.value.get_or_init(|| value.into()),
            Err(error) => {
                self.state.set(3);
                panic::resume_unwind(error);
            }
        }
    }
}
impl<T> CnCell<T, T> {
    /// The value of a `const`.
    pub fn held(&self) -> &T {
        self.ensure()
    }
}
impl<T: Clone> CnCell<T> {
    pub fn get(&self) -> T {
        self.ensure().borrow().clone()
    }
    pub fn set(&self, value: T) {
        *self.ensure().borrow_mut() = value;
    }
    /// The value for one read of a part of it, or for a call that writes nothing of the cell.
    pub fn view(&self) -> std::cell::Ref<'_, T> {
        self.ensure().borrow()
    }
    /// The value for one change in place.
    pub fn change(&self) -> std::cell::RefMut<'_, T> {
        self.ensure().borrow_mut()
    }
}

/// One change in place of a number, a `bool` or a `char` of a module: the value goes back at the end.
pub struct CnChange<T: Copy + 'static> {
    cell: &'static std::thread::LocalKey<Cell<T>>,
    value: T,
}
impl<T: Copy> CnChange<T> {
    pub fn new(cell: &'static std::thread::LocalKey<Cell<T>>) -> Self {
        Self {
            cell,
            value: cell.get(),
        }
    }
}
impl<T: Copy> std::ops::Deref for CnChange<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.value
    }
}
impl<T: Copy> std::ops::DerefMut for CnChange<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.value
    }
}
impl<T: Copy> Drop for CnChange<T> {
    fn drop(&mut self) {
        self.cell.set(self.value);
    }
}

/// A list of a module whose every use is one access. The list leaves the cell for the access and goes back at its
/// end, also when the access traps, so an access has no count to keep. An access inside another one finds no list
/// and panics, as the borrow of a `RefCell` does.
pub struct CnList<T>(Cell<Option<T>>);
struct CnListOut<'a, T: Default>(&'a Cell<Option<T>>, T);
impl<T: Default> CnList<T> {
    pub const fn new(list: T) -> Self {
        Self(Cell::new(Some(list)))
    }
    #[inline(always)]
    pub fn read<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        let list = CnListOut(&self.0, self.0.take().expect("already borrowed"));
        f(&list.1)
    }
    #[inline(always)]
    pub fn write<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        let mut list = CnListOut(&self.0, self.0.take().expect("already borrowed"));
        f(&mut list.1)
    }
}
impl<T: Default> Drop for CnListOut<'_, T> {
    #[inline(always)]
    fn drop(&mut self) {
        // The cell holds `None`: `forget` leaves out the code that would drop a list in it.
        std::mem::forget(self.0.replace(Some(std::mem::take(&mut self.1))));
    }
}

#[derive(Clone, Copy)]
struct CnTestContext {
    name: &'static str,
    file: &'static str,
    line: u32,
}
pub struct CnTest {
    pub name: &'static str,
    pub file: &'static str,
    pub line: u32,
    pub run: fn(),
}
pub fn fail_test(message: &str, line: i64) {
    CN.with(|s| {
        let context = s.test.borrow().expect("active test");
        let mut failure = s.test_failure.borrow_mut();
        if failure.is_none() {
            *failure = Some(format!(
                "{} at {}:{line}",
                message.replace('\n', "\\n"),
                context.file
            ));
        }
    });
}
/// The alias probe (TEST7, point 3): one line on standard error (ir, CD-ir-37).
static PROBED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub fn probe(func: &str, line: i64, name: &str, text: &str) {
    let line = format!("canoa: probe: {func}:{line} {name} = {text}\n");
    PROBED.fetch_add(line.len(), std::sync::atomic::Ordering::Relaxed);
    let _ = std::io::stderr().lock().write_all(line.as_bytes());
}

/// Whether the probe still writes: its lines stop after 1 MiB.
pub fn probe_on() -> bool {
    PROBED.load(std::sync::atomic::Ordering::Relaxed) < 1 << 20
}

pub fn fail_test_equal(actual: &str, expected: &str, line: i64) {
    fail_test(&format!("expected {expected}, got {actual}"), line);
}
fn cn_test_trap(line: &str) -> ! {
    if let Some(context) = CN.with(|s| *s.test.borrow()) {
        print(|out| {
            write!(
                out,
                "FAILED {}: {} at {}:{}",
                context.name,
                line.strip_prefix("canoa: ")
                    .unwrap_or(line)
                    .replace('\n', "\\n"),
                context.file,
                context.line
            )
            .expect("string write");
        });
    }
    cn_trap_exit(line)
}
/// The first test to run, or nothing when the arguments name no test.
fn cn_test_start(
    args: impl IntoIterator<Item = std::ffi::OsString>,
    names: &[&str],
) -> Option<usize> {
    let selectors: Vec<_> = args
        .into_iter()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let start = if let Some(name) = selectors.first() {
        let found = names.iter().position(|test| test == name);
        if selectors.len() != 1 || found.is_none() {
            let _ = std::io::stderr().write_all(format!("canoa: unknown test {name}\n").as_bytes());
            return None;
        }
        found
    } else {
        Some(0)
    };
    cn_start();
    isolate();
    CN.with(|s| s.args.borrow_mut().clear());
    start
}
fn cn_test_begin(name: &'static str, file: &'static str, line: u32) {
    CN.with(|s| {
        *s.test.borrow_mut() = Some(CnTestContext { name, file, line });
        *s.test_failure.borrow_mut() = None;
    });
}
fn cn_test_end(name: &str) {
    let failure = CN.with(|s| s.test_failure.borrow_mut().take());
    print(|out| {
        match failure {
            Some(message) => write!(out, "FAILED {name}: {message}"),
            None => write!(out, "ok {name}"),
        }
        .expect("string write");
    });
    CN.with(|s| *s.test.borrow_mut() = None);
}
pub fn cn_test_run(args: impl IntoIterator<Item = std::ffi::OsString>, tests: &[CnTest]) -> i32 {
    let names: Vec<_> = tests.iter().map(|test| test.name).collect();
    let Some(start) = cn_test_start(args, &names) else {
        return 2;
    };
    for test in &tests[start..] {
        cn_test_begin(test.name, test.file, test.line);
        if let Err(error) = panic::catch_unwind(AssertUnwindSafe(test.run)) {
            cn_test_trap(&trap_line(&*error));
        }
        cn_test_end(test.name);
    }
    cn_end(0)
}
pub fn test_quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' => {
                write!(out, "\\u{{{:x}}}", c as u32).expect("string write");
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn test_check(condition: bool) -> bool {
    if !CN.with(|state| state.test.borrow().is_some()) {
        trap("test assertion outside a test");
    }
    condition
}

/// Native data layout of the opaque prelude failure (ERR5).
#[derive(Clone, PartialEq)]
pub struct CnError {
    pub name: String,
    pub message: String,
}
impl CnError {
    pub fn new(message: &str) -> Self {
        Self {
            name: "Error".to_owned(),
            message: message.to_owned(),
        }
    }
}
pub fn error_from(name: String, message: String) -> CnError {
    CnError { name, message }
}
/// The `Error` of a native failure: the simple name of its type and its text.
pub fn error_in<E: std::fmt::Display>(error: E) -> CnError {
    let path = std::any::type_name::<E>();
    let path = path.split('<').next().unwrap_or(path);
    let name = path.rsplit("::").next().unwrap_or(path);
    error_from(name.to_owned(), error.to_string())
}
pub fn error_name(value: &CnError) -> &str {
    &value.name
}
pub fn error_message(value: &CnError) -> &str {
    &value.message
}
pub fn error_eq(left: &CnError, right: &CnError) -> bool {
    left == right
}
pub fn error_show(value: &CnError) -> String {
    if value.name.is_empty() {
        value.message.clone()
    } else if value.message.is_empty() {
        value.name.clone()
    } else {
        format!("{}: {}", value.name, value.message)
    }
}

/// Append the outer and nested STR7 text of a value.
pub trait CnShow {
    fn cn_show(&self, out: &mut String);
    fn cn_inner(&self, out: &mut String) {
        self.cn_show(out);
    }
}
pub fn show_text<T: CnShow + ?Sized>(value: &T) -> String {
    let mut out = String::new();
    value.cn_show(&mut out);
    out
}
pub fn inner_text<T: CnShow + ?Sized>(value: &T) -> String {
    let mut out = String::new();
    value.cn_inner(&mut out);
    out
}
impl CnShow for str {
    fn cn_show(&self, out: &mut String) {
        out.push_str(self);
    }
    fn cn_inner(&self, out: &mut String) {
        out.push_str(&test_quote(self));
    }
}
impl CnShow for String {
    fn cn_show(&self, out: &mut String) {
        self.as_str().cn_show(out);
    }
    fn cn_inner(&self, out: &mut String) {
        self.as_str().cn_inner(out);
    }
}
impl CnShow for bool {
    fn cn_show(&self, out: &mut String) {
        out.push_str(if *self { "true" } else { "false" });
    }
}
impl CnShow for i64 {
    fn cn_show(&self, out: &mut String) {
        out.push_str(&self.to_string());
    }
}
impl CnShow for f64 {
    fn cn_show(&self, out: &mut String) {
        write_float(out, *self);
    }
}
impl CnShow for () {
    fn cn_show(&self, _out: &mut String) {}
}
impl CnShow for std::convert::Infallible {
    fn cn_show(&self, _out: &mut String) {
        match *self {}
    }
}
impl<T: CnShow + ?Sized> CnShow for Box<T> {
    fn cn_show(&self, out: &mut String) {
        (**self).cn_show(out);
    }
    fn cn_inner(&self, out: &mut String) {
        (**self).cn_inner(out);
    }
}
impl<T: CnShow> CnShow for Option<T> {
    fn cn_show(&self, out: &mut String) {
        match self {
            Some(value) => value.cn_show(out),
            None => out.push_str("null"),
        }
    }
    fn cn_inner(&self, out: &mut String) {
        match self {
            Some(value) => value.cn_inner(out),
            None => out.push_str("null"),
        }
    }
}
impl<T: CnShow> CnShow for Vec<T> {
    fn cn_show(&self, out: &mut String) {
        out.push('[');
        for (index, value) in self.iter().enumerate() {
            if index != 0 {
                out.push_str(", ");
            }
            value.cn_inner(out);
        }
        out.push(']');
    }
}
impl CnShow for CnError {
    fn cn_show(&self, out: &mut String) {
        if self.name.is_empty() {
            out.push_str(&self.message);
        } else if self.message.is_empty() {
            out.push_str(&self.name);
        } else {
            out.push_str(&self.name);
            out.push_str(": ");
            out.push_str(&self.message);
        }
    }
}
impl<T: CnShow, E: CnShow> CnShow for Result<T, E> {
    fn cn_show(&self, out: &mut String) {
        match self {
            Ok(value) => {
                out.push_str("Ok(");
                value.cn_inner(out);
            }
            Err(value) => {
                out.push_str("Err(");
                value.cn_inner(out);
            }
        }
        out.push(')');
    }
}
impl<A: CnShow, B: CnShow> CnShow for (A, B) {
    fn cn_show(&self, out: &mut String) {
        out.push('[');
        self.0.cn_inner(out);
        out.push_str(", ");
        self.1.cn_inner(out);
        out.push(']');
    }
}
impl<A: CnShow, B: CnShow, C: CnShow> CnShow for (A, B, C) {
    fn cn_show(&self, out: &mut String) {
        out.push('[');
        self.0.cn_inner(out);
        out.push_str(", ");
        self.1.cn_inner(out);
        out.push_str(", ");
        self.2.cn_inner(out);
        out.push(']');
    }
}
impl<A: CnShow, B: CnShow, C: CnShow, D: CnShow> CnShow for (A, B, C, D) {
    fn cn_show(&self, out: &mut String) {
        out.push('[');
        self.0.cn_inner(out);
        out.push_str(", ");
        self.1.cn_inner(out);
        out.push_str(", ");
        self.2.cn_inner(out);
        out.push_str(", ");
        self.3.cn_inner(out);
        out.push(']');
    }
}
impl<A: CnShow, B: CnShow, C: CnShow, D: CnShow, E: CnShow> CnShow for (A, B, C, D, E) {
    fn cn_show(&self, out: &mut String) {
        out.push('[');
        self.0.cn_inner(out);
        out.push_str(", ");
        self.1.cn_inner(out);
        out.push_str(", ");
        self.2.cn_inner(out);
        out.push_str(", ");
        self.3.cn_inner(out);
        out.push_str(", ");
        self.4.cn_inner(out);
        out.push(']');
    }
}
impl<A: CnShow, B: CnShow, C: CnShow, D: CnShow, E: CnShow, F: CnShow> CnShow
    for (A, B, C, D, E, F)
{
    fn cn_show(&self, out: &mut String) {
        out.push('[');
        self.0.cn_inner(out);
        out.push_str(", ");
        self.1.cn_inner(out);
        out.push_str(", ");
        self.2.cn_inner(out);
        out.push_str(", ");
        self.3.cn_inner(out);
        out.push_str(", ");
        self.4.cn_inner(out);
        out.push_str(", ");
        self.5.cn_inner(out);
        out.push(']');
    }
}

impl CnShow for char {
    fn cn_show(&self, out: &mut String) {
        out.push(*self);
    }
    fn cn_inner(&self, out: &mut String) {
        out.push_str(&test_quote(&self.to_string()));
    }
}

/// Total structural order shared by `Comparable` bounds (TYP7, VAL10).
pub trait CnCompare: PartialEq {
    fn cn_cmp(&self, other: &Self) -> i64;
}
impl CnCompare for bool {
    fn cn_cmp(&self, other: &Self) -> i64 {
        match (*self, *other) {
            (false, true) => -1,
            (true, false) => 1,
            _ => 0,
        }
    }
}
impl CnCompare for i64 {
    fn cn_cmp(&self, other: &Self) -> i64 {
        if self < other {
            -1
        } else if self > other {
            1
        } else {
            0
        }
    }
}
impl CnCompare for f64 {
    fn cn_cmp(&self, other: &Self) -> i64 {
        match (self.is_nan(), other.is_nan()) {
            (true, true) => 0,
            (true, false) => 1,
            (false, true) => -1,
            (false, false) => {
                if self < other {
                    -1
                } else if self > other {
                    1
                } else {
                    0
                }
            }
        }
    }
}
impl CnCompare for char {
    fn cn_cmp(&self, other: &Self) -> i64 {
        if self < other {
            -1
        } else if self > other {
            1
        } else {
            0
        }
    }
}
impl CnCompare for str {
    fn cn_cmp(&self, other: &Self) -> i64 {
        str_compare(self, other)
    }
}
impl CnCompare for String {
    fn cn_cmp(&self, other: &Self) -> i64 {
        str_compare(self.as_str(), other.as_str())
    }
}
impl CnCompare for () {
    fn cn_cmp(&self, _other: &Self) -> i64 {
        0
    }
}
impl CnCompare for std::convert::Infallible {
    fn cn_cmp(&self, _other: &Self) -> i64 {
        match *self {}
    }
}
impl<T: CnCompare + ?Sized> CnCompare for &T {
    fn cn_cmp(&self, other: &Self) -> i64 {
        (**self).cn_cmp(*other)
    }
}
impl<T: CnCompare + ?Sized> CnCompare for Box<T> {
    fn cn_cmp(&self, other: &Self) -> i64 {
        (**self).cn_cmp(&**other)
    }
}
impl<T: CnCompare> CnCompare for [T] {
    fn cn_cmp(&self, other: &Self) -> i64 {
        for (left, right) in self.iter().zip(other.iter()) {
            let order = left.cn_cmp(right);
            if order != 0 {
                return order;
            }
        }
        (self.len() as i64).cn_cmp(&(other.len() as i64))
    }
}
impl<T: CnCompare, E: CnCompare> CnCompare for Result<T, E> {
    fn cn_cmp(&self, other: &Self) -> i64 {
        match (self, other) {
            (Ok(left), Ok(right)) => left.cn_cmp(right),
            (Err(left), Err(right)) => left.cn_cmp(right),
            (Ok(_), Err(_)) => -1,
            (Err(_), Ok(_)) => 1,
        }
    }
}
impl<T: CnCompare> CnCompare for Vec<T> {
    fn cn_cmp(&self, other: &Self) -> i64 {
        self.as_slice().cn_cmp(other.as_slice())
    }
}
macro_rules! tuple_compare {
    ($($name:ident $idx:tt),+) => {
        impl<$($name: CnCompare),+> CnCompare for ($($name,)+) {
            fn cn_cmp(&self, other: &Self) -> i64 {
                $(
                    let order = self.$idx.cn_cmp(&other.$idx);
                    if order != 0 {
                        return order;
                    }
                )+
                0
            }
        }
    };
}
tuple_compare!(A 0, B 1);
tuple_compare!(A 0, B 1, C 2);
tuple_compare!(A 0, B 1, C 2, D 3);
tuple_compare!(A 0, B 1, C 2, D 3, E 4);
tuple_compare!(A 0, B 1, C 2, D 3, E 4, F 5);

pub trait CnHashKey {
    fn cn_hash<H: std::hash::Hasher>(&self, state: &mut H);
    fn cn_key_eq(&self, other: &Self) -> bool;
}

impl CnHashKey for std::convert::Infallible {
    fn cn_hash<H: std::hash::Hasher>(&self, _state: &mut H) {
        match *self {}
    }
    fn cn_key_eq(&self, _other: &Self) -> bool {
        match *self {}
    }
}

impl CnHashKey for bool {
    fn cn_hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(self, state);
    }
    fn cn_key_eq(&self, other: &Self) -> bool {
        self == other
    }
}

impl CnHashKey for i64 {
    fn cn_hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(self, state);
    }
    fn cn_key_eq(&self, other: &Self) -> bool {
        self == other
    }
}

impl CnHashKey for f64 {
    fn cn_hash<H: std::hash::Hasher>(&self, state: &mut H) {
        let bits = if *self == 0.0 {
            0.0f64.to_bits()
        } else {
            self.to_bits()
        };
        std::hash::Hash::hash(&bits, state);
    }
    fn cn_key_eq(&self, other: &Self) -> bool {
        if self.is_nan() && other.is_nan() {
            true
        } else {
            self == other
        }
    }
}

impl CnHashKey for char {
    fn cn_hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(self, state);
    }
    fn cn_key_eq(&self, other: &Self) -> bool {
        self == other
    }
}

impl CnHashKey for String {
    fn cn_hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.as_str().cn_hash(state);
    }
    fn cn_key_eq(&self, other: &Self) -> bool {
        self == other
    }
}

/// The key of a lookup in a map of texts.
impl CnHashKey for str {
    fn cn_hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(self, state);
    }
    fn cn_key_eq(&self, other: &Self) -> bool {
        self == other
    }
}

impl CnHashKey for f32 {
    fn cn_hash<H: std::hash::Hasher>(&self, state: &mut H) {
        f64::from(*self).cn_hash(state);
    }
    fn cn_key_eq(&self, other: &Self) -> bool {
        f64::from(*self).cn_key_eq(&f64::from(*other))
    }
}

macro_rules! whole {
    ($($name:ty),+) => {$(
        impl CnWhole for $name {
            #[inline(always)]
            fn wrap_div(self, by: Self) -> Option<Self> {
                if by == 0 { None } else { Some(self.wrapping_div(by)) }
            }
            #[inline(always)]
            fn wrap_rem(self, by: Self) -> Option<Self> {
                if by == 0 { None } else { Some(self.wrapping_rem(by)) }
            }
        }
    )+};
}
whole!(i8, i16, i32, i64, u8, u16, u32, u64);

/// What `i64` has above, because `int` shares it.
macro_rules! fixed {
    ($($name:ty),+) => {$(
        impl CnText for $name {
            fn write_text(&self, out: &mut String) {
                let _ = write!(out, "{self}");
            }
        }
        impl CnShow for $name {
            fn cn_show(&self, out: &mut String) {
                let _ = write!(out, "{self}");
            }
        }
        impl CnCompare for $name {
            fn cn_cmp(&self, other: &Self) -> i64 {
                self.cmp(other) as i64
            }
        }
        impl CnHashKey for $name {
            fn cn_hash<H: std::hash::Hasher>(&self, state: &mut H) {
                std::hash::Hash::hash(self, state);
            }
            fn cn_key_eq(&self, other: &Self) -> bool {
                self == other
            }
        }
    )+};
}
fixed!(i8, i16, i32, u8, u16, u32, u64);
impl CnText for f32 {
    fn write_text(&self, out: &mut String) {
        write_float(out, f64::from(*self));
    }
}
impl CnShow for f32 {
    fn cn_show(&self, out: &mut String) {
        write_float(out, f64::from(*self));
    }
}
impl CnCompare for f32 {
    fn cn_cmp(&self, other: &Self) -> i64 {
        f64::from(*self).cn_cmp(&f64::from(*other))
    }
}

macro_rules! tuple_hash_key {
    ($($name:ident $idx:tt),+) => {
        impl<$($name: CnHashKey),+> CnHashKey for ($($name,)+) {
            fn cn_hash<H: std::hash::Hasher>(&self, state: &mut H) {
                $(self.$idx.cn_hash(state);)+
            }
            fn cn_key_eq(&self, other: &Self) -> bool {
                $(self.$idx.cn_key_eq(&other.$idx))&&+
            }
        }
    };
}
tuple_hash_key!(A 0, B 1);
tuple_hash_key!(A 0, B 1, C 2);
tuple_hash_key!(A 0, B 1, C 2, D 3);
tuple_hash_key!(A 0, B 1, C 2, D 3, E 4);
tuple_hash_key!(A 0, B 1, C 2, D 3, E 4, F 5);

#[derive(Clone, Debug)]
struct MapEntry<K, V> {
    entry: (K, V),
    /// Only a map with a table has it.
    hash: u64,
}

/// A map of so many entries at most has no table: a lookup compares the keys, which costs less than a hash.
const MAP_SCAN: usize = 8;

/// A map in the order of its entries: the list of them, with a hole for each removed one, and an open table of their
/// positions (TGT3).
#[derive(Clone, Debug)]
pub struct CnMap<K, V> {
    entries: Vec<Option<MapEntry<K, V>>>,
    /// The position of an entry plus 1, or 0. At least half of the places are free.
    table: Vec<u32>,
    /// Only holes stand before it, so a map that gives its first entry and removes it walks no hole twice.
    first: usize,
    live: usize,
    hasher: std::hash::RandomState,
}

impl<K: CnHashKey, V> CnMap<K, V> {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            table: Vec::new(),
            first: 0,
            live: 0,
            hasher: std::hash::RandomState::new(),
        }
    }

    pub fn from_entries(entries: Vec<(K, V)>) -> Self {
        let mut map = Self::new();
        map.entries.reserve(entries.len());
        for (k, v) in entries {
            map.set(k, v);
        }
        map
    }

    fn hash<Q: CnHashKey + ?Sized>(&self, key: &Q) -> u64 {
        use std::hash::{BuildHasher, Hasher};
        let mut hasher = self.hasher.build_hasher();
        key.cn_hash(&mut hasher);
        hasher.finish()
    }

    /// The hash of the key, which a map without a table does not need, and the position of its entry.
    fn find<Q>(&self, key: &Q) -> (u64, Option<usize>)
    where
        K: std::borrow::Borrow<Q>,
        Q: CnHashKey + ?Sized,
    {
        let is = |slot: &Option<MapEntry<K, V>>, hash| {
            (slot.as_ref()).is_some_and(|found| {
                found.hash == hash
                    && std::borrow::Borrow::<Q>::borrow(&found.entry.0).cn_key_eq(key)
            })
        };
        if self.table.is_empty() {
            let place = self.entries[self.first..]
                .iter()
                .position(|slot| is(slot, 0));
            return (0, place.map(|place| place + self.first));
        }
        let hash = self.hash(key);
        let mask = self.table.len() - 1;
        let mut place = hash as usize & mask;
        loop {
            let Some(at) = (self.table[place] as usize).checked_sub(1) else {
                return (hash, None);
            };
            if is(&self.entries[at], hash) {
                return (hash, Some(at));
            }
            place = (place + 1) & mask;
        }
    }

    pub fn size(&self) -> i64 {
        self.live as i64
    }

    pub fn has<Q>(&self, key: &Q) -> bool
    where
        K: std::borrow::Borrow<Q>,
        Q: CnHashKey + ?Sized,
    {
        self.find(key).1.is_some()
    }

    pub fn get<Q>(&self, key: &Q) -> Option<V>
    where
        K: std::borrow::Borrow<Q>,
        Q: CnHashKey + ?Sized,
        V: Clone,
    {
        self.view(key).cloned()
    }

    /// `m.get(k)` where a reference is enough (VAL4).
    pub fn view<Q>(&self, key: &Q) -> Option<&V>
    where
        K: std::borrow::Borrow<Q>,
        Q: CnHashKey + ?Sized,
    {
        let slot = self.entries[self.find(key).1?].as_ref()?;
        Some(&slot.entry.1)
    }

    /// `m.get(k)!` as a place that changes (TYP5).
    pub fn get_mut<Q>(&mut self, key: &Q) -> Option<&mut V>
    where
        K: std::borrow::Borrow<Q>,
        Q: CnHashKey + ?Sized,
    {
        let at = self.find(key).1?;
        self.entries[at].as_mut().map(|slot| &mut slot.entry.1)
    }

    pub fn set(&mut self, key: K, value: V) {
        let (hash, found) = self.find(&key);
        match found.and_then(|at| self.entries[at].as_mut()) {
            Some(slot) => slot.entry.1 = value,
            None => {
                self.push(key, value, hash);
            }
        }
    }

    /// `m.set(k, E[m.get(k)])`: one lookup for the read and the write (TGT3).
    pub fn entry<'a, 'q, Q>(&'a mut self, key: &'q Q) -> CnEntry<'a, 'q, K, V, Q>
    where
        K: std::borrow::Borrow<Q>,
        Q: CnHashKey + ?Sized,
    {
        let (hash, found) = self.find(key);
        CnEntry {
            map: self,
            key,
            hash,
            found,
        }
    }

    /// A key that the map does not hold, with its value, at the end of the order.
    fn push(&mut self, key: K, value: V, mut hash: u64) -> usize {
        // A new entry grows the map: its size stays at most 2^31 - 1 (TYP5).
        grow(self.live + 1);
        if self.entries.len() >= MAP_SCAN.max(self.table.len() / 2) {
            self.rebuild();
            hash = if self.table.is_empty() {
                0
            } else {
                self.hash(&key)
            };
        }
        let at = self.entries.len();
        self.entries.push(Some(MapEntry {
            entry: (key, value),
            hash,
        }));
        if !self.table.is_empty() {
            Self::place(&mut self.table, hash, at);
        }
        self.live += 1;
        at
    }

    /// Removes the holes and makes a table for twice as many entries at least.
    fn rebuild(&mut self) {
        self.entries.retain(Option::is_some);
        self.first = 0;
        let hashed = !self.table.is_empty();
        self.table.clear();
        let scan = self.live < MAP_SCAN;
        if !scan {
            self.table
                .resize((self.live + 1).next_power_of_two() * 4, 0);
        }
        let mut entries = std::mem::take(&mut self.entries);
        for (at, slot) in entries.iter_mut().flatten().enumerate() {
            if scan {
                slot.hash = 0;
                continue;
            }
            if !hashed {
                slot.hash = self.hash(&slot.entry.0);
            }
            Self::place(&mut self.table, slot.hash, at);
        }
        self.entries = entries;
    }

    fn place(table: &mut [u32], hash: u64, at: usize) {
        let mask = table.len() - 1;
        let mut place = hash as usize & mask;
        while table[place] != 0 {
            place = (place + 1) & mask;
        }
        table[place] = at as u32 + 1;
    }

    pub fn delete<Q>(&mut self, key: &Q) -> bool
    where
        K: std::borrow::Borrow<Q>,
        Q: CnHashKey + ?Sized,
    {
        let Some(at) = self.find(key).1 else {
            return false;
        };
        self.entries[at] = None;
        self.live -= 1;
        while self.entries.get(self.first).is_some_and(Option::is_none) {
            self.first += 1;
        }
        // A loop over the map walks no more holes than entries, whatever was removed.
        if self.entries.len() > MAP_SCAN && self.entries.len() >= self.live * 2 {
            self.rebuild();
        }
        true
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.table.clear();
        self.first = 0;
        self.live = 0;
    }
}

/// The place of one key in a map, found once for its read and its write.
pub struct CnEntry<'a, 'q, K, V, Q: ?Sized> {
    map: &'a mut CnMap<K, V>,
    key: &'q Q,
    hash: u64,
    found: Option<usize>,
}

impl<K, V, Q> CnEntry<'_, '_, K, V, Q>
where
    K: CnHashKey + std::borrow::Borrow<Q>,
    Q: std::borrow::ToOwned<Owned = K> + ?Sized,
{
    /// The value of the key before the write.
    pub fn get(&self) -> Option<V>
    where
        V: Clone,
    {
        self.view().cloned()
    }

    pub fn view(&self) -> Option<&V> {
        let slot = self.map.entries[self.found?].as_ref()?;
        Some(&slot.entry.1)
    }

    /// Stores the value; clones the key only when it is new.
    pub fn set(&mut self, value: V) {
        match self.found.and_then(|at| self.map.entries[at].as_mut()) {
            Some(slot) => slot.entry.1 = value,
            None => self.found = Some(self.map.push(self.key.to_owned(), value, self.hash)),
        }
    }
}

/// The entries of a map in their order, for a loop that nothing in its body changes. It has no `Drop`, so a round
/// that leaves the loop can change the map.
pub struct CnEntries<'a, K, V> {
    entries: std::slice::Iter<'a, Option<MapEntry<K, V>>>,
}

impl<'a, K, V> Iterator for CnEntries<'a, K, V> {
    type Item = &'a (K, V);

    fn next(&mut self) -> Option<Self::Item> {
        let slot = self.entries.find_map(Option::as_ref)?;
        Some(&slot.entry)
    }
}

/// One part of each entry.
pub type CnParts<'a, K, V, T> = std::iter::Map<CnEntries<'a, K, V>, fn(&(K, V)) -> &T>;

impl<K, V> CnMap<K, V> {
    pub fn iter(&self) -> CnEntries<'_, K, V> {
        CnEntries {
            entries: self.entries[self.first..].iter(),
        }
    }

    pub fn iter_keys(&self) -> CnParts<'_, K, V, K> {
        self.iter().map(|entry| &entry.0)
    }

    pub fn iter_values(&self) -> CnParts<'_, K, V, V> {
        self.iter().map(|entry| &entry.1)
    }

    fn list<'a, T: Clone + 'a>(&self, parts: impl Iterator<Item = &'a T>) -> Vec<T> {
        let mut out = Vec::with_capacity(self.live);
        out.extend(parts.cloned());
        out
    }
}

impl<K: Clone, V: Clone> CnMap<K, V> {
    pub fn keys(&self) -> Vec<K> {
        self.list(self.iter_keys())
    }

    pub fn values(&self) -> Vec<V> {
        self.list(self.iter_values())
    }

    pub fn entries(&self) -> Vec<(K, V)> {
        self.list(self.iter())
    }
}

#[derive(Clone, Debug)]
pub struct CnSet<T> {
    inner: CnMap<T, ()>,
}

impl<T: CnHashKey> CnSet<T> {
    pub fn new() -> Self {
        Self {
            inner: CnMap::new(),
        }
    }

    pub fn from_values(values: Vec<T>) -> Self {
        let mut set = Self::new();
        for v in values {
            set.add(v);
        }
        set
    }

    pub fn size(&self) -> i64 {
        self.inner.size()
    }

    pub fn has<Q>(&self, value: &Q) -> bool
    where
        T: std::borrow::Borrow<Q>,
        Q: CnHashKey + ?Sized,
    {
        self.inner.has(value)
    }

    pub fn add(&mut self, value: T) {
        self.inner.set(value, ());
    }

    pub fn delete<Q>(&mut self, value: &Q) -> bool
    where
        T: std::borrow::Borrow<Q>,
        Q: CnHashKey + ?Sized,
    {
        self.inner.delete(value)
    }

    pub fn clear(&mut self) {
        self.inner.clear();
    }
}

impl<T> CnSet<T> {
    pub fn iter(&self) -> CnParts<'_, T, (), T> {
        self.inner.iter_keys()
    }
}

impl<T: Clone> CnSet<T> {
    pub fn values(&self) -> Vec<T> {
        self.inner.keys()
    }
}

/// The order of the entries does not count (TYP7).
impl<K: CnHashKey, V: PartialEq> PartialEq for CnMap<K, V> {
    fn eq(&self, other: &Self) -> bool {
        self.live == other.live
            && self
                .iter()
                .all(|(key, value)| other.view(key).is_some_and(|found| found == value))
    }
}
impl<K: CnShow, V: CnShow> CnShow for CnMap<K, V> {
    fn cn_show(&self, out: &mut String) {
        out.push_str("Map {");
        for (index, (key, value)) in self.iter().enumerate() {
            out.push_str(if index > 0 { ", " } else { " " });
            key.cn_inner(out);
            out.push_str(": ");
            value.cn_inner(out);
        }
        out.push_str(if self.live > 0 { " }" } else { "}" });
    }
}
impl<T: CnHashKey> PartialEq for CnSet<T> {
    fn eq(&self, other: &Self) -> bool {
        self.inner == other.inner
    }
}
impl<T: CnShow + Clone> CnShow for CnSet<T> {
    fn cn_show(&self, out: &mut String) {
        out.push_str("Set ");
        self.values().cn_show(out);
    }
}

// ----- std:json -----

/// `json.JsonError`.
#[derive(Clone, PartialEq)]
pub struct CnJsonError {
    pub message: String,
    pub path: String,
}
impl CnShow for CnJsonError {
    fn cn_show(&self, out: &mut String) {
        out.push_str("{ message: ");
        self.message.cn_inner(out);
        out.push_str(", path: ");
        self.path.cn_inner(out);
        out.push_str(" }");
    }
}
impl CnCompare for CnJsonError {
    fn cn_cmp(&self, other: &Self) -> i64 {
        let order = self.message.cmp(&other.message);
        order.then_with(|| self.path.cmp(&other.path)) as i64
    }
}
/// `json.Value`.
#[derive(Clone, PartialEq)]
pub enum CnJsonValue {
    Null,
    Bool { value: bool },
    Number { value: f64 },
    String { value: String },
    Array { items: Vec<CnJsonValue> },
    Object { fields: CnMap<String, CnJsonValue> },
}
impl CnShow for CnJsonValue {
    fn cn_show(&self, out: &mut String) {
        let (name, held): (_, &dyn CnShow) = match self {
            CnJsonValue::Null => return out.push_str("Null"),
            CnJsonValue::Bool { value } => ("Bool(", value),
            CnJsonValue::Number { value } => ("Number(", value),
            CnJsonValue::String { value } => ("String(", value),
            CnJsonValue::Array { items } => ("Array(", items),
            CnJsonValue::Object { fields } => ("Object(", fields),
        };
        out.push_str(name);
        held.cn_inner(out);
        out.push(')');
    }
}
/// Marks the quotes, backslashes and control characters of 8 bytes. The lowest marked byte is the first one of them.
fn json_special(word: u64) -> u64 {
    const LOW: u64 = u64::MAX / 255;
    let zero = |word: u64| word.wrapping_sub(LOW) & !word;
    let below = word.wrapping_sub(LOW * 0x20) & !word;
    (zero(word ^ (LOW * 0x22)) | zero(word ^ (LOW * 0x5C)) | below) & (LOW << 7)
}
/// The number of bytes before the next quote, backslash or control character, in a text that goes on after it.
fn json_until(bytes: &[u8]) -> usize {
    let (words, _) = bytes.as_chunks::<8>();
    for (index, word) in words.iter().enumerate() {
        let found = json_special(u64::from_le_bytes(*word));
        if found != 0 {
            return index * 8 + found.trailing_zeros() as usize / 8;
        }
    }
    let from = words.len() * 8;
    let special = |byte: &u8| !json_clean(&[*byte]);
    from + (bytes[from..].iter().position(special)).unwrap_or(bytes.len() - from)
}
/// The buffer of a function that makes JSON text, with the size that `json_sized` kept of its last text.
pub fn json_buffer(size: &'static std::thread::LocalKey<Cell<usize>>) -> String {
    String::with_capacity(size.get())
}
/// The finished text of `json_buffer`. Texts of one type often have nearly the same size.
pub fn json_sized(size: &'static std::thread::LocalKey<Cell<usize>>, mut text: String) -> String {
    size.set(text.len() + text.len() / 8);
    if text.capacity() > 2 * text.len() + 1024 {
        text.shrink_to_fit();
    }
    text
}
/// A string as JSON text (prelude 17.3).
pub fn json_quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    json_quote_to(&mut out, text);
    out
}
/// Appends the text of `json_quote`.
pub fn json_quote_to(out: &mut String, text: &str) {
    out.push('"');
    json_escape_to(out, text);
    out.push('"');
}
/// Appends the text of `json_quote` without its quotes.
pub fn json_escape_to(out: &mut String, text: &str) {
    const NEAR: usize = 32;
    let mut rest = text;
    let mut at = json_plain(rest.as_bytes());
    while let Some(&byte) = rest.as_bytes().get(at) {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        match byte {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            8 => out.push_str("\\b"),
            9 => out.push_str("\\t"),
            10 => out.push_str("\\n"),
            12 => out.push_str("\\f"),
            13 => out.push_str("\\r"),
            _ => _ = write!(out, "\\u{byte:04x}"),
        }
        // Where one escape is, the next one is often near, and this search has its place at once. A far one needs blocks.
        let near = &rest.as_bytes()[..rest.len().min(NEAR)];
        at = json_until(near);
        if at == NEAR {
            at += json_plain(&rest.as_bytes()[NEAR..]);
        }
    }
    out.push_str(rest);
}
/// The number of bytes at the start that a JSON string holds as they are.
#[inline(always)]
fn json_plain(bytes: &[u8]) -> usize {
    if json_short(bytes) {
        return bytes.len();
    }
    // A text of up to 32 bytes in two parts that share their middle.
    if bytes.len() <= 32
        && let (Some(first), Some(last)) = (bytes.first_chunk::<16>(), bytes.last_chunk::<16>())
        && json_clean(first)
        && json_clean(last)
    {
        return bytes.len();
    }
    let mut at = 0;
    while bytes[at..].first_chunk::<64>().is_some_and(json_clean) {
        at += 64;
    }
    while bytes[at..].first_chunk::<16>().is_some_and(json_clean) {
        at += 16;
    }
    let rest = &bytes[at..];
    // The last 16 bytes are the rest, and some that are known already.
    if rest.len() < 16 && bytes.last_chunk::<16>().is_some_and(json_clean) {
        return bytes.len();
    }
    at + json_until(rest)
}
/// Whether this is a text of at most 16 bytes, as most names are, with no byte that needs an escape. Two parts that
/// share their middle hold all of it.
fn json_short(bytes: &[u8]) -> bool {
    let found = if let (Some(first), Some(last)) = (bytes.first_chunk(), bytes.last_chunk()) {
        if bytes.len() > 16 {
            return false;
        }
        json_special(u64::from_le_bytes(*first)) | json_special(u64::from_le_bytes(*last))
    } else if let (Some(first), Some(last)) = (bytes.first_chunk(), bytes.last_chunk()) {
        let (first, last) = (u32::from_le_bytes(*first), u32::from_le_bytes(*last));
        json_special(u64::from(first) << 32 | u64::from(last))
    } else {
        let spaces = u64::from_le_bytes([b' '; 8]);
        json_special((bytes.iter()).fold(spaces, |word, &byte| word << 8 | u64::from(byte)))
    };
    found == 0
}
/// Whether no byte needs an escape: without a branch for each one, so that the compiler takes all of them at once.
fn json_clean<const N: usize>(block: &[u8; N]) -> bool {
    let special = |byte: u8| (byte < b' ') | (byte == b'"') | (byte == b'\\');
    !block
        .iter()
        .fold(false, |found, &byte| found | special(byte))
}
const JSON_BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
/// `Bytes` as JSON text: Base64 with padding.
pub fn json_base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4 + 2);
    out.push('"');
    for group in bytes.chunks(3) {
        let byte = |at: usize| group.get(at).copied().unwrap_or(0) as usize;
        let bits = byte(0) << 16 | byte(1) << 8 | byte(2);
        for at in 0..4 {
            out.push(if at > group.len() {
                '='
            } else {
                JSON_BASE64[bits >> (18 - 6 * at) & 63] as char
            });
        }
    }
    out.push('"');
    out
}
fn json_bytes(text: &str) -> Option<Vec<u8>> {
    let text = text.as_bytes();
    if !text.len().is_multiple_of(4) {
        return None;
    }
    let body = match text {
        [body @ .., b'=', b'='] | [body @ .., b'='] => body,
        _ => text,
    };
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut bits, mut count) = (0usize, 0);
    for byte in body {
        bits = bits << 6 | JSON_BASE64.iter().position(|known| known == byte)?;
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
            bits &= (1 << count) - 1;
        }
    }
    (bits == 0).then_some(out)
}
/// One value of a text in 8 bytes. The values stand in the order of the text.
#[derive(Clone, Copy)]
struct JsonNode {
    /// The first byte of the value, or of the key before it; `JSON_MARK` for an array or an object.
    from: u32,
    /// The value after the parts of an array or an object. For another value, the byte after its last one, with
    /// `JSON_MARK` for a string with an escape.
    next: u32,
}
const JSON_MARK: u32 = 1 << 31;
/// A value that the program reads now. The number of a value is its depth, so its parent has the number before it.
struct JsonPlace {
    node: usize,
    /// The first byte of the value.
    from: usize,
    /// The place in the array or in the map that holds the value.
    index: usize,
    /// The place and the node of the next part to read.
    next: (usize, usize),
    /// The members in the order of a map, once the value is read as one.
    entries: Option<Vec<usize>>,
}
/// The parsed text of `json.decode`; it keeps the first error.
pub struct CnJsonReader<'a> {
    text: &'a str,
    /// The text is the query of a URL, see `json_query`.
    query: bool,
    /// The values of the text, none for an invalid one, and whether a key holds an escape. `CnJsonDirect` reads most
    /// texts without them.
    nodes: OnceCell<(Vec<JsonNode>, bool)>,
    places: std::cell::RefCell<Vec<JsonPlace>>,
    /// In a box, because the reader stays on the stack below all levels of a value.
    error: OnceCell<Box<CnJsonError>>,
}
struct JsonParser<'a> {
    text: &'a str,
    at: usize,
}
impl JsonParser<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }
    fn space(&mut self) {
        while let Some(b' ' | b'\t' | b'\n' | b'\r') = self.peek() {
            self.at += 1;
        }
    }
    fn eat(&mut self, byte: u8) -> bool {
        let found = self.peek() == Some(byte);
        self.at += usize::from(found);
        found
    }
    fn digits(&mut self) -> bool {
        let from = self.at;
        while let Some(b'0'..=b'9') = self.peek() {
            self.at += 1;
        }
        self.at > from
    }
    fn number(&mut self) -> bool {
        self.eat(b'-');
        if !self.eat(b'0') && !self.digits() || self.eat(b'.') && !self.digits() {
            return false;
        }
        if self.eat(b'e') || self.eat(b'E') {
            if !self.eat(b'+') {
                self.eat(b'-');
            }
            return self.digits();
        }
        true
    }
    fn unit(&mut self) -> Option<u32> {
        let hex = self.text.as_bytes().get(self.at..self.at + 4)?;
        if !hex.iter().all(u8::is_ascii_hexdigit) {
            return None;
        }
        self.at += 4;
        u32::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()
    }
    /// The part of a string without an escape from here on.
    fn plain(&mut self) -> &str {
        let from = self.at;
        let rest = &self.text.as_bytes()[from..];
        // Most strings are short, and a block that holds their end does not tell where it is.
        let end = rest.iter().take(16).position(|byte| !json_clean(&[*byte]));
        self.at += end.unwrap_or_else(|| json_plain(rest));
        &self.text[from..self.at]
    }
    /// Passes a string after its first quote, and tells whether it holds an escape.
    fn skip(&mut self) -> Option<bool> {
        let mut escaped = false;
        loop {
            self.plain();
            if self.eat(b'"') {
                return Some(escaped);
            }
            if !self.eat(b'\\') {
                return None;
            }
            escaped = true;
            self.escape()?;
        }
    }
    /// Passes the key of a member and the colon after it.
    fn key(&mut self) -> Option<bool> {
        if !self.eat(b'"') {
            return None;
        }
        let escaped = self.skip()?;
        self.space();
        if !self.eat(b':') {
            return None;
        }
        self.space();
        Some(escaped)
    }
    /// The character of an escape after its backslash; half of a surrogate pair has none.
    fn escape(&mut self) -> Option<Option<char>> {
        let escape = self.peek()?;
        self.at += 1;
        Some(Some(match escape {
            b'"' | b'\\' | b'/' => escape as char,
            b'b' => '\u{8}',
            b'f' => '\u{c}',
            b'n' => '\n',
            b'r' => '\r',
            b't' => '\t',
            b'u' => {
                let mut unit = self.unit()?;
                if (0xD800..0xDC00).contains(&unit) {
                    let after = self.at;
                    let low = if self.eat(b'\\') && self.eat(b'u') {
                        self.unit()
                    } else {
                        None
                    };
                    match low {
                        Some(low @ 0xDC00..=0xDFFF) => {
                            unit = 0x10000 + ((unit - 0xD800) << 10) + (low - 0xDC00);
                        }
                        _ => self.at = after,
                    }
                }
                return Some(char::from_u32(unit));
            }
            _ => return None,
        }))
    }
    /// The text of a valid string after its first quote, and whether it holds half of a surrogate pair.
    fn string(&mut self) -> (String, bool) {
        let (mut out, mut half) = (String::new(), false);
        loop {
            out.push_str(self.plain());
            if !self.eat(b'\\') {
                return (out, half);
            }
            let found = self.escape().flatten();
            half |= found.is_none();
            out.push(found.unwrap_or('\u{FFFD}'));
        }
    }
    /// Reads the whole text without recursion, so no depth is a problem; tells also whether a key holds an escape.
    fn nodes(&mut self) -> Option<(Vec<JsonNode>, bool)> {
        let mut nodes: Vec<JsonNode> = Vec::new();
        // The arrays and the objects that hold the next value; whether each one is an object.
        let mut open: Vec<(usize, bool)> = Vec::new();
        let mut escaped = false;
        self.space();
        loop {
            let from = self.at as u32;
            if let Some((_, true)) = open.last() {
                escaped |= self.key()?;
            }
            let first = self.peek()?;
            let object = first == b'{';
            if object || first == b'[' {
                self.at += 1;
                self.space();
                let index = nodes.len();
                nodes.push(JsonNode {
                    from: from | JSON_MARK,
                    next: index as u32 + 1,
                });
                if !self.eat(if object { b'}' } else { b']' }) {
                    open.push((index, object));
                    continue;
                }
            } else {
                let mut mark = 0;
                match first {
                    b'"' => {
                        self.at += 1;
                        mark = if self.skip()? { JSON_MARK } else { 0 };
                    }
                    b'n' | b't' | b'f' => {
                        let word = match first {
                            b'n' => "null",
                            b't' => "true",
                            _ => "false",
                        };
                        if !self.text.as_bytes()[self.at..].starts_with(word.as_bytes()) {
                            return None;
                        }
                        self.at += word.len();
                    }
                    _ => {
                        if !self.number() {
                            return None;
                        }
                    }
                }
                nodes.push(JsonNode {
                    from,
                    next: self.at as u32 | mark,
                });
            }
            // Closes each array and object that ends here.
            loop {
                self.space();
                let Some(&(last, object)) = open.last() else {
                    return (self.at == self.text.len()).then_some((nodes, escaped));
                };
                if self.eat(b',') {
                    self.space();
                    break;
                }
                if !self.eat(if object { b'}' } else { b']' }) {
                    return None;
                }
                nodes[last].next = nodes.len() as u32;
                open.pop();
            }
        }
    }
}
pub fn json_parse(text: &str) -> CnJsonReader<'_> {
    json_reader(text, false)
}
/// `json_parse` for a generic function: the text is the query of `json_query` when that one waits for its reader.
pub fn json_parse_generic(text: &str) -> CnJsonReader<'_> {
    json_reader(text, IS_QUERY.take())
}
fn json_reader(text: &str, query: bool) -> CnJsonReader<'_> {
    grow(text.len());
    CnJsonReader {
        text,
        query,
        nodes: OnceCell::new(),
        places: std::cell::RefCell::new(Vec::new()),
        error: OnceCell::new(),
    }
}
impl<'a> CnJsonReader<'a> {
    fn parsed(&self) -> &(Vec<JsonNode>, bool) {
        self.nodes.get_or_init(|| {
            // The query that `CnJsonDirect` gave back is no JSON, also when it looks like it.
            let parsed = (!self.query).then(|| self.parser(0).nodes()).flatten();
            let parsed = parsed.unwrap_or_default();
            let first = parsed.0.first();
            self.places.borrow_mut().push(JsonPlace {
                node: 0,
                from: first.map_or(0, |node| (node.from & !JSON_MARK) as usize),
                index: 0,
                next: (0, 1),
                entries: None,
            });
            parsed
        })
    }
    fn nodes(&self) -> &[JsonNode] {
        &self.parsed().0
    }
    fn escaped(&self) -> bool {
        self.parsed().1
    }
    fn parser(&self, at: usize) -> JsonParser<'a> {
        JsonParser {
            text: self.text,
            at,
        }
    }
    /// The node after this one and its parts.
    fn after(&self, node: usize) -> usize {
        if self.nodes()[node].from & JSON_MARK == 0 {
            node + 1
        } else {
            self.nodes()[node].next as usize
        }
    }
    fn parts(&self, node: usize) -> impl Iterator<Item = usize> {
        let (mut part, end) = (node + 1, self.nodes()[node].next as usize);
        std::iter::from_fn(move || {
            let found = part;
            (found < end).then(|| {
                part = self.after(found);
                found
            })
        })
    }
    fn from(&self, node: usize) -> usize {
        (self.nodes()[node].from & !JSON_MARK) as usize
    }
    /// The key of a member, and whether it holds half of a surrogate pair.
    fn key(&self, node: usize) -> (String, bool) {
        self.parser(self.from(node) + 1).string()
    }
    /// Makes the part of `parent` the value with the next number.
    fn enter(&self, parent: usize, node: usize, from: usize, index: usize) -> i64 {
        let place = JsonPlace {
            node,
            from,
            index,
            next: (0, node + 1),
            entries: None,
        };
        let mut places = self.places.borrow_mut();
        match places.get_mut(parent + 1) {
            Some(old) => *old = place,
            None => places.push(place),
        }
        parent as i64 + 1
    }
    fn member(&self, parent: usize, node: usize, index: usize) -> i64 {
        let mut parser = self.parser(self.from(node));
        parser.key();
        self.enter(parent, node, parser.at, index)
    }
    /// 0 `null`, 1 a boolean, 2 a number, 3 a string, 4 an array, 5 an object, -1 an invalid text.
    fn kind(&self, at: i64) -> i64 {
        if self.nodes().is_empty() {
            return -1;
        }
        match self.text.as_bytes()[self.places.borrow()[at as usize].from] {
            b'n' => 0,
            b't' | b'f' => 1,
            b'"' => 3,
            b'[' => 4,
            b'{' => 5,
            _ => 2,
        }
    }
    /// The text of a value that is not an array or an object, and whether it holds an escape.
    fn leaf(&self, at: i64) -> (&'a str, bool) {
        let place = &self.places.borrow()[at as usize];
        let next = self.nodes()[place.node].next;
        (
            &self.text[place.from..(next & !JSON_MARK) as usize],
            next & JSON_MARK != 0,
        )
    }
    fn path(&self, at: i64) -> String {
        let mut path = "$".to_string();
        let places = self.places.borrow();
        for step in places[..=at as usize].windows(2) {
            if self.text.as_bytes()[step[0].from] == b'[' {
                path.push_str(&format!("[{}]", step[1].index));
            } else if step[0].entries.is_some() {
                path.push_str(&format!("[{}]", json_quote(&self.key(step[1].node).0)));
            } else {
                path.push_str(&format!(".{}", self.key(step[1].node).0));
            }
        }
        path
    }
    fn fail<T>(&self, at: i64, message: impl Into<String>) -> Option<T> {
        let error = CnJsonError {
            message: message.into(),
            path: self.path(at),
        };
        self.error.get_or_init(|| Box::new(error));
        None
    }
    fn expected<T>(&self, at: i64, expected: &str) -> Option<T> {
        let found = match self.kind(at) {
            0 => "null",
            1 => "a boolean",
            2 => "a number",
            3 => "a string",
            4 => "an array",
            5 => "an object",
            _ => return self.fail(at, "invalid JSON"),
        };
        self.fail(at, format!("expected {expected}, found {found}"))
    }
    fn string(&self, at: i64) -> Option<std::borrow::Cow<'a, str>> {
        if self.kind(at) != 3 {
            return self.expected(at, "a string");
        }
        let (text, escaped) = self.leaf(at);
        if !escaped {
            return Some(text[1..text.len() - 1].into());
        }
        let (text, half) = JsonParser { text, at: 1 }.string();
        if half {
            return self.fail(at, "half of a surrogate pair");
        }
        Some(text.into())
    }
    fn number(&self, at: i64, expected: &str) -> Option<f64> {
        if self.kind(at) != 2 {
            return self.expected(at, expected);
        }
        Some(self.leaf(at).0.parse().unwrap_or(0.0))
    }
    /// A number of at most 15 digits and no other part, the usual form of a whole number.
    fn short(&self, at: i64) -> Option<i128> {
        if self.kind(at) != 2 {
            return None;
        }
        let text = self.leaf(at).0;
        let digits = text.strip_prefix('-').unwrap_or(text).as_bytes();
        if digits.len() > 15 || !digits.iter().all(u8::is_ascii_digit) {
            return None;
        }
        let value = digits
            .iter()
            .fold(0, |value, digit| value * 10 + i64::from(digit - b'0'));
        Some(i128::from(if digits.len() < text.len() {
            -value
        } else {
            value
        }))
    }
    fn whole(&self, at: i64, low: i128, high: i128, name: &str) -> Option<i128> {
        let wide = matches!(name, "i64" | "u64");
        let value = if let Some(value) = self.short(at) {
            value
        } else if wide && self.kind(at) == 3 {
            let text = self.string(at)?;
            let digits = text.strip_prefix('-').unwrap_or(&text);
            if digits.is_empty()
                || !digits.bytes().all(|b| b.is_ascii_digit())
                || digits.len() > 1 && digits.starts_with('0')
            {
                return self.fail(at, "invalid digits");
            }
            text.parse().unwrap_or(i128::MAX)
        } else {
            let value = self.number(
                at,
                if wide {
                    "a number or a string"
                } else {
                    "a number"
                },
            )?;
            if !value.is_finite() || value.trunc() != value {
                return self.fail(at, "not a whole number");
            }
            value as i128
        };
        if value < low || value > high {
            return self.fail(at, format!("out of range for {name}"));
        }
        Some(value)
    }
    #[inline(never)]
    fn first_error(&self) -> CnJsonError {
        let error = self.error.get().map(|error| (**error).clone());
        error.unwrap_or_else(|| CnJsonError {
            message: "invalid JSON".to_string(),
            path: "$".to_string(),
        })
    }
    #[inline(never)]
    fn missing(&self, at: i64, name: &str) -> CnJsonError {
        CnJsonError {
            message: "missing field".to_string(),
            path: format!("{}.{name}", self.path(at)),
        }
    }
    #[inline(never)]
    fn unknown(&self, at: i64) -> CnJsonError {
        let mut message = "unknown variant ".to_string();
        let text = self.leaf(at).0;
        if self.kind(at) == 3 {
            message.push_str(&json_quote(&JsonParser { text, at: 1 }.string().0));
        } else {
            write_float(&mut message, text.parse().unwrap_or(0.0));
        }
        CnJsonError {
            message,
            path: self.path(at),
        }
    }
    /// The members in the order of a decoded map (prelude 17.5, rule 4).
    fn entries(&self, node: usize) -> Vec<usize> {
        let mut places = std::collections::HashMap::new();
        let mut members: Vec<(String, usize)> = Vec::new();
        for part in self.parts(node) {
            let key = self.key(part).0;
            match places.entry(key.clone()) {
                std::collections::hash_map::Entry::Occupied(place) => {
                    let place: &usize = place.get();
                    members[*place].1 = part;
                }
                std::collections::hash_map::Entry::Vacant(place) => {
                    place.insert(members.len());
                    members.push((key, part));
                }
            }
        }
        json_order(&mut members);
        members.into_iter().map(|(_, part)| part).collect()
    }
}
/// Opens an array (`expected` is -1, or the number of elements), a map (-2) or a record (-3), and gives its count (0
/// for a record); -1 after an error.
pub fn json_open(r: &CnJsonReader, at: i64, expected: i64) -> i64 {
    let open = || {
        let (kind, name) = if expected < -1 {
            (5, "an object")
        } else {
            (4, "an array")
        };
        if r.kind(at) != kind {
            return r.expected(at, name);
        }
        let node = r.places.borrow()[at as usize].node;
        if expected == -2 && r.escaped() && r.parts(node).any(|part| r.key(part).1) {
            return r.fail(at, "half of a surrogate pair");
        }
        if at >= 512 {
            return r.fail(at, "nesting deeper than 512");
        }
        if expected == -3 {
            return Some(0);
        }
        if expected == -2 {
            let entries = r.entries(node);
            let count = entries.len();
            r.places.borrow_mut()[at as usize].entries = Some(entries);
            return Some(count as i64);
        }
        let count = r.parts(node).count() as i64;
        if expected >= 0 && count != expected {
            return r.fail(at, format!("expected {expected} elements, found {count}"));
        }
        Some(count)
    };
    open().unwrap_or(-1)
}
pub fn json_item(r: &CnJsonReader, at: i64, index: i64) -> i64 {
    let (at, index) = (at as usize, index as usize);
    let mut places = r.places.borrow_mut();
    let place = &mut places[at];
    if let Some(entries) = &place.entries {
        let node = entries[index];
        drop(places);
        return r.member(at, node, index);
    }
    if index < place.next.0 {
        place.next = (0, place.node + 1);
    }
    while place.next.0 < index {
        place.next = (place.next.0 + 1, r.after(place.next.1));
    }
    let node = place.next.1;
    place.next = (index + 1, r.after(node));
    drop(places);
    r.enter(at, node, r.from(node), index)
}
pub fn json_key(r: &CnJsonReader, _at: i64, part: i64) -> String {
    r.key(r.places.borrow()[part as usize].node).0
}
/// The member with this name, or -1; the last one wins.
pub fn json_field(r: &CnJsonReader, at: i64, name: &str) -> i64 {
    let at = at as usize;
    let node = r.places.borrow()[at].node;
    if r.escaped() {
        let named = |part: &usize| r.key(*part) == (name.to_string(), false);
        return match r.parts(node).filter(named).last() {
            Some(part) => r.member(at, part, 0),
            None => -1,
        };
    }
    let text = r.text.as_bytes();
    let mut found = None;
    for part in r.parts(node) {
        let from = r.from(part) + 1;
        // The quote after the name first: most other keys have another length.
        if text.get(from + name.len()) == Some(&b'"')
            && &text[from..from + name.len()] == name.as_bytes()
        {
            found = Some((part, from + name.len() + 1));
        }
    }
    let Some((part, after)) = found else {
        return -1;
    };
    let mut parser = r.parser(after);
    parser.space();
    parser.eat(b':');
    parser.space();
    r.enter(at, part, parser.at, 0)
}
/// The kind of a value; a missing one is `null`.
pub fn json_kind(r: &CnJsonReader, at: i64) -> i64 {
    if at < 0 { 0 } else { r.kind(at) }
}
/// The error of a reader, as the `Result` that it returns. Without optimization a reader would keep a place on its stack
/// for each error that it can give, and the functions below stay calls, so that no reader holds a part of their stack.
pub fn json_error<T>(r: &CnJsonReader) -> Result<T, CnJsonError> {
    Err(r.first_error())
}
pub fn json_missing<T>(r: &CnJsonReader, at: i64, name: &str) -> Result<T, CnJsonError> {
    Err(r.missing(at, name))
}
pub fn json_unknown<T>(r: &CnJsonReader, at: i64) -> Result<T, CnJsonError> {
    Err(r.unknown(at))
}
/// A type that the reader reads as a whole.
pub trait CnJsonLeaf: Sized {
    fn cn_json(r: &CnJsonReader, at: i64) -> Option<Self>;
}
pub fn json_read<T: CnJsonLeaf>(r: &CnJsonReader, at: i64) -> Option<T> {
    T::cn_json(r, at)
}
/// An `i64`; the type `int` has the same native type.
pub fn json_wide(r: &CnJsonReader, at: i64) -> Option<i64> {
    r.whole(at, i64::MIN as i128, i64::MAX as i128, "i64")
        .map(|value| value as i64)
}
impl CnJsonLeaf for i64 {
    fn cn_json(r: &CnJsonReader, at: i64) -> Option<Self> {
        let max = (1 << 53) - 1;
        r.whole(at, -max, max, "int").map(|value| value as i64)
    }
}
macro_rules! json_whole {
    ($($ty:ident)*) => {$(
        impl CnJsonLeaf for $ty {
            fn cn_json(r: &CnJsonReader, at: i64) -> Option<Self> {
                r.whole(at, $ty::MIN as i128, $ty::MAX as i128, stringify!($ty)).map(|value| value as $ty)
            }
        }
    )*};
}
json_whole!(i8 i16 i32 u8 u16 u32 u64);
impl CnJsonLeaf for f64 {
    fn cn_json(r: &CnJsonReader, at: i64) -> Option<Self> {
        r.number(at, "a number")
    }
}
impl CnJsonLeaf for f32 {
    fn cn_json(r: &CnJsonReader, at: i64) -> Option<Self> {
        r.number(at, "a number").map(|value| value as f32)
    }
}
impl CnJsonLeaf for bool {
    fn cn_json(r: &CnJsonReader, at: i64) -> Option<Self> {
        if r.kind(at) == 1 {
            Some(r.leaf(at).0 == "true")
        } else {
            r.expected(at, "a boolean")
        }
    }
}
impl CnJsonLeaf for String {
    fn cn_json(r: &CnJsonReader, at: i64) -> Option<Self> {
        r.string(at).map(std::borrow::Cow::into_owned)
    }
}
impl CnJsonLeaf for char {
    fn cn_json(r: &CnJsonReader, at: i64) -> Option<Self> {
        let text = r.string(at)?;
        let mut scalars = text.chars();
        match (scalars.next(), scalars.next()) {
            (Some(only), None) => Some(only),
            _ => r.fail(at, "expected one character"),
        }
    }
}
impl CnJsonLeaf for Vec<u8> {
    fn cn_json(r: &CnJsonReader, at: i64) -> Option<Self> {
        json_bytes(&r.string(at)?).or_else(|| r.fail(at, "invalid Base64"))
    }
}

// ----- json.decode in one pass -----

/// Puts the members of an object in the order of a decoded map: first the whole numbers, as JavaScript does.
fn json_order<T>(members: &mut [(String, T)]) {
    fn number(key: &str) -> Option<u32> {
        let number: u32 = key.parse().ok()?;
        (number != u32::MAX && number.to_string() == *key).then_some(number)
    }
    if members.iter().any(|(key, _)| number(key).is_some()) {
        members.sort_by_key(|(key, _)| {
            let number = number(key);
            (number.is_none(), number)
        });
    }
}
/// The map of the members that a reader read; the last value of a key wins.
pub fn json_map<T>(mut members: Vec<(String, T)>) -> CnMap<String, T> {
    json_order(&mut members);
    CnMap::from_entries(members)
}
/// `CnJsonDirect::member` found the end of the object.
pub const JSON_END: usize = usize::MAX;
/// Reads a value in one pass and without a list of the values of the text. Each function gives `None` for all that is
/// not usual: an invalid text, a wrong type, a repeated member, an escape in a name. Then `CnJsonReader` reads the text
/// from the start, so it alone decides about those results and about every error.
///
/// With `QUERY` the text is the query of a URL, see `json_query`.
pub struct CnJsonDirect<'a, const QUERY: bool = false> {
    text: &'a str,
    at: usize,
    depth: usize,
    /// No part of the array or the object that opened last was read.
    first: bool,
    /// `tag` passed the text up to here to find a `kind`.
    ahead: usize,
    /// The field of a query that was read last.
    name: &'a str,
}
pub fn json_direct<T>(text: &str, read: impl Fn(&mut CnJsonDirect) -> Option<T>) -> Option<T> {
    read_direct(text, read)
}
fn read_direct<T, const QUERY: bool>(
    text: &str,
    read: impl Fn(&mut CnJsonDirect<QUERY>) -> Option<T>,
) -> Option<T> {
    let mut direct = CnJsonDirect {
        text,
        at: 0,
        depth: 0,
        // The end of an object takes this away. A query is always one.
        first: QUERY,
        ahead: 0,
        name: "",
    };
    direct.space();
    let value = read(&mut direct)?;
    direct.space();
    (direct.at == text.len() && !direct.first).then_some(value)
}
thread_local! {
    /// The text that a generic function reads next is a query. Its reader takes this away.
    static IS_QUERY: Cell<bool> = const { Cell::new(false) };
}
/// Runs `decode`, a generic function that calls `json.decode`, for the query of a URL in the place of a JSON text:
/// `a=1&b=x` is an object with the fields `a` and `b`. The type says whether a field is a text, a number, a `bool` (`on`
/// is `true`, as a form sends it) or a list, which takes the fields of its name that stand next to each other. `None` for
/// all that is not usual: a name without `=`, an escape outside of a text or a wrong one, a name that comes back later, a
/// value in another form than in a JSON text, a number that `json_direct` leaves to the other reader (with an exponent,
/// a `float` or an `int` of more than 15 digits, a `float` of `-0`, a whole number with a point), a type with something
/// else than fields and lists of them, and every error.
/// A field that the type does not have is passed without a look at its value, also when it comes back. It is for the Rust
/// text of a package that reads the query in its own way then.
///
/// The first text that a generic function decodes in `decode` is the query. A `json.decode` of a type that is written in
/// the program does not count, such as the one of a constant that `decode` is the first to read.
pub fn json_query<T, E>(decode: impl FnOnce() -> Result<T, E>) -> Option<T> {
    /// Puts the mark back, also when `decode` traps before it reads the text.
    struct Before(bool);
    impl Drop for Before {
        fn drop(&mut self) {
            IS_QUERY.set(self.0);
        }
    }
    let _before = Before(IS_QUERY.replace(true));
    decode().ok()
}
/// The reader of a type for a generic function: `direct` for a whole text, `query` for a query, and `read` for the rest.
pub fn json_codec<T>(
    direct: impl Fn(&mut CnJsonDirect) -> Option<T>,
    query: impl Fn(&mut CnJsonDirect<true>) -> Option<T>,
    read: impl Fn(&CnJsonReader, i64) -> Result<T, CnJsonError>,
) -> impl Fn(&CnJsonReader, i64) -> Result<T, CnJsonError> {
    move |r, at| {
        if r.query {
            return json_queried(r.text, &query);
        }
        if at == 0
            && let Some(value) = json_direct(r.text, &direct)
        {
            return Ok(value);
        }
        read(r, at)
    }
}
/// `json_direct` for a type whose values have any depth. The value waits on the heap: a place for it here would stay on
/// the stack below all levels of the other reader.
#[inline(never)]
pub fn json_deep<T>(text: &str, read: impl Fn(&mut CnJsonDirect) -> Option<T>) -> Option<Box<T>> {
    json_direct(text, read).map(Box::new)
}
/// `json_codec` for a type whose values have any depth.
pub fn json_deep_codec<T>(
    direct: impl Fn(&mut CnJsonDirect) -> Option<T>,
    query: impl Fn(&mut CnJsonDirect<true>) -> Option<T>,
    read: impl Fn(&CnJsonReader, i64) -> Result<T, CnJsonError>,
) -> impl Fn(&CnJsonReader, i64) -> Result<T, CnJsonError> {
    move |r, at| {
        if r.query {
            return json_queried(r.text, &query);
        }
        if at == 0
            && let Some(value) = json_deep(r.text, &direct)
        {
            return Ok(*value);
        }
        read(r, at)
    }
}
/// The value of a query for a codec. It stays a call, so that the codec holds no place for the value below the levels of
/// the other reader.
#[inline(never)]
fn json_queried<T>(
    text: &str,
    query: impl Fn(&mut CnJsonDirect<true>) -> Option<T>,
) -> Result<T, CnJsonError> {
    // Nobody sees this error.
    let (message, path) = Default::default();
    read_direct(text, query).ok_or(CnJsonError { message, path })
}
impl<'a, const QUERY: bool> CnJsonDirect<'a, QUERY> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }
    fn eat(&mut self, byte: u8) -> bool {
        let found = self.peek() == Some(byte);
        self.at += usize::from(found);
        found
    }
    fn space(&mut self) {
        while !QUERY && let Some(b' ' | b'\t' | b'\n' | b'\r') = self.peek() {
            self.at += 1;
        }
    }
    /// The function of the other reader that passes a part of the text.
    fn pass<T>(&mut self, part: impl Fn(&mut JsonParser<'a>) -> Option<T>) -> Option<T> {
        let mut parser = JsonParser {
            text: self.text,
            at: self.at,
        };
        let passed = part(&mut parser);
        self.at = parser.at;
        passed
    }
    /// Opens an array or an object with its first byte. `item`, `member` or `entry` closes it.
    pub fn open(&mut self, byte: u8) -> Option<()> {
        // A query is an object of values and of lists.
        let opens = if QUERY {
            b"{[".get(self.depth) == Some(&byte)
        } else {
            self.eat(byte) && self.depth < 512
        };
        if !opens {
            return None;
        }
        self.depth += 1;
        self.first = true;
        Some(())
    }
    /// Gives up inside of 32 arrays and objects, where the text sets how many follow. A level takes more stack here than
    /// in the other reader, which has to have room for 512 of them.
    pub fn shallow(&self) -> Option<()> {
        (self.depth < 32).then_some(())
    }
    fn more(&mut self, end: u8) -> Option<bool> {
        self.space();
        let first = std::mem::replace(&mut self.first, false);
        if QUERY {
            // A list goes on while its name does.
            let rest = &self.text[self.at..];
            let same = || {
                rest.strip_prefix('&')?
                    .strip_prefix(self.name)?
                    .strip_prefix('=')
            };
            let next = match (end, first) {
                (b']', true) => Some(rest),
                (b']', false) => same(),
                (_, true) => Some(rest).filter(|rest| !rest.is_empty()),
                _ if rest.is_empty() => None,
                _ => Some(rest.strip_prefix('&')?),
            };
            match next {
                Some(next) => self.at = self.text.len() - next.len(),
                None => self.depth -= 1,
            }
            return Some(next.is_some());
        }
        if self.eat(end) {
            self.depth -= 1;
            return Some(false);
        }
        if !first {
            if !self.eat(b',') {
                return None;
            }
            self.space();
        }
        Some(true)
    }
    /// Whether the array has one more element, which stands here then.
    pub fn item(&mut self) -> Option<bool> {
        self.more(b']')
    }
    /// One more element of a tuple.
    pub fn part(&mut self) -> Option<()> {
        (!QUERY && self.item()?).then_some(())
    }
    /// The end of a tuple.
    pub fn end(&mut self) -> Option<()> {
        (!self.item()?).then_some(())
    }
    fn colon(&mut self) -> Option<()> {
        self.space();
        let found = self.eat(b':');
        self.space();
        found.then_some(())
    }
    /// The place in `names` of the next member of the object, `names.len()` for another name, or `JSON_END`. The value
    /// of the member stands here then. Members often have the order of the type, so `next` is the place to try first.
    pub fn member(&mut self, next: usize, names: &[&str]) -> Option<usize> {
        if !self.more(b'}')? {
            return Some(JSON_END);
        }
        if QUERY {
            self.name = self.until(b'=')?;
            self.at += 1;
            let known = names.iter().position(|known| *known == self.name);
            return Some(known.unwrap_or(names.len()));
        }
        let rest = self.text.as_bytes()[self.at..].strip_prefix(b"\"")?;
        let found = match names.get(next) {
            Some(name)
                if rest.get(name.len()) == Some(&b'"') && rest.starts_with(name.as_bytes()) =>
            {
                self.at += name.len() + 2;
                next
            }
            _ => {
                let name = self.word()?;
                let known = names.iter().position(|known| *known == name);
                known.unwrap_or(names.len())
            }
        };
        self.colon()?;
        Some(found)
    }
    /// Whether the text goes on with `key`: a name with its quotes and its colon, and a comma after another member. The
    /// value of the member stands here then.
    #[inline]
    pub fn usual(&mut self, key: &str) -> bool {
        if QUERY {
            // `&name=` for `,"name":`, and no `&` for the first field.
            let comma = usize::from(key.starts_with(','));
            let rest = &self.text[self.at..];
            let rest = if comma == 1 {
                rest.strip_prefix('&')
            } else {
                Some(rest)
            };
            let name = &key[comma + 1..key.len() - 2];
            let value = rest.and_then(|rest| rest.strip_prefix(name)?.strip_prefix('='));
            let Some(value) = value.filter(|_| self.first == (comma == 0)) else {
                return false;
            };
            self.at = self.text.len() - value.len();
            self.name = &self.text[self.at - 1 - name.len()..self.at - 1];
            self.first = false;
            return true;
        }
        let found = self.first != key.starts_with(',')
            && self.text.as_bytes()[self.at..].starts_with(key.as_bytes());
        if found {
            self.at += key.len();
            self.first = false;
            self.space();
        }
        found
    }
    /// The text of a query up to `end`, or up to its own end for `&`. `None` when an escape or `&` stands before.
    fn until(&mut self, end: u8) -> Option<&'a str> {
        let rest = &self.text[self.at..];
        let stop = |byte: &u8| (*byte == end) | (*byte == b'&') | (*byte == b'%') | (*byte == b'+');
        // Most values are short. Of a long one 16 bytes are looked at together, as in `json_clean`.
        let near = rest.as_bytes().iter().take(16).position(stop);
        let length = near.unwrap_or_else(|| {
            let (blocks, _) = rest.as_bytes().as_chunks::<16>();
            let clean =
                |block: &&[u8; 16]| !block.iter().fold(false, |found, byte| found | stop(byte));
            let from = blocks.iter().take_while(clean).count() * 16;
            let tail = &rest.as_bytes()[from..];
            from + tail.iter().position(stop).unwrap_or(tail.len())
        });
        self.at += length;
        let found = self.peek().unwrap_or(b'&');
        (found == end).then(|| &rest[..length])
    }
    /// Whether the object that ended here is the whole text: then no other part of it makes the reader give up, and a
    /// default may run code of the program, because it runs one time.
    pub fn whole(&mut self) -> Option<()> {
        self.space();
        (self.depth == 0 && self.at == self.text.len()).then_some(())
    }
    /// The text of a field of a query that starts at `from` and has an escape: `+` is a space, and `%` stands before the
    /// two digits of a byte. `None` for a wrong escape, and for bytes that are no text.
    fn coded(&mut self, from: usize) -> Option<String> {
        let part = self.text[from..].split('&').next()?;
        self.at = from + part.len();
        let mut out = Vec::with_capacity(part.len());
        let mut bytes = part.bytes();
        while let Some(byte) = bytes.next() {
            let mut digit = || char::from(bytes.next()?).to_digit(16);
            out.push(match byte {
                b'+' => b' ',
                b'%' => (digit()? << 4 | digit()?) as u8,
                _ => byte,
            });
        }
        String::from_utf8(out).ok()
    }
    /// The key of the next member of a map, or no key at its end.
    pub fn entry(&mut self) -> Option<Option<String>> {
        if QUERY {
            // Any name is a key, so only a search would find one that comes back.
            return None;
        }
        if !self.more(b'}')? {
            return Some(None);
        }
        let key = self.string()?;
        self.colon()?;
        Some(Some(key))
    }
    /// The name of the variant of the object that stands here.
    pub fn tag(&mut self) -> Option<&'a str> {
        if QUERY {
            return None;
        }
        let (at, depth) = (self.at, self.depth);
        self.open(b'{')?;
        let tag = loop {
            match self.member(0, &["kind"])? {
                0 => break self.word()?,
                JSON_END => return None,
                // A second look at the same part: the time would grow with the depth.
                _ if at < self.ahead => return None,
                _ => self.leap()?,
            }
        };
        self.ahead = self.ahead.max(self.at);
        (self.at, self.depth) = (at, depth);
        Some(tag)
    }
    /// Goes to the end of a value that the reader comes back to, so nothing tests its parts here.
    fn leap(&mut self) -> Option<()> {
        let mut open = 0;
        loop {
            match self.peek()? {
                b',' | b']' | b'}' if open == 0 => return Some(()),
                b']' | b'}' => open -= 1,
                b'[' | b'{' => open += 1,
                b'"' => {
                    self.at += 1;
                    self.pass(JsonParser::skip)?;
                    continue;
                }
                _ => {}
            }
            self.at += 1;
        }
    }
    /// Passes a value.
    pub fn skip(&mut self) -> Option<()> {
        if QUERY {
            let rest = &self.text[self.at..];
            self.at += rest.find('&').unwrap_or(rest.len());
            return Some(());
        }
        match self.peek()? {
            b'[' => {
                self.shallow()?;
                self.open(b'[')?;
                while self.item()? {
                    self.skip()?;
                }
            }
            b'{' => {
                self.shallow()?;
                self.open(b'{')?;
                while self.more(b'}')? {
                    self.pass(JsonParser::key)?;
                    self.skip()?;
                }
            }
            b'"' => {
                self.at += 1;
                self.pass(JsonParser::skip)?;
            }
            b'n' => return self.null().then_some(()),
            b't' | b'f' => _ = self.bool()?,
            _ => return self.pass(|parser| parser.number().then_some(())),
        }
        Some(())
    }
    pub fn null(&mut self) -> bool {
        let found = !QUERY && self.text.as_bytes()[self.at..].starts_with(b"null");
        self.at += if found { 4 } else { 0 };
        found
    }
    pub fn bool(&mut self) -> Option<bool> {
        let rest = &self.text.as_bytes()[self.at..];
        if QUERY && rest.starts_with(b"on") {
            self.at += 2;
            return Some(true);
        }
        let found = rest.starts_with(b"true");
        if !found && !rest.starts_with(b"false") {
            return None;
        }
        self.at += if found { 4 } else { 5 };
        Some(found)
    }
    /// A string without an escape.
    pub fn word(&mut self) -> Option<&'a str> {
        if QUERY {
            return self.until(b'&');
        }
        let text = self.text;
        let from = self.at + 1;
        let rest = text.as_bytes()[self.at..].strip_prefix(b"\"")?;
        let end = from + json_until(rest);
        if text.as_bytes().get(end) != Some(&b'"') {
            return None;
        }
        self.at = end + 1;
        Some(&text[from..end])
    }
    pub fn string(&mut self) -> Option<String> {
        if QUERY {
            let from = self.at;
            let plain = self.word().map(str::to_owned);
            return plain.or_else(|| self.coded(from));
        }
        let from = self.at + 1;
        let rest = self.text.as_bytes()[self.at..].strip_prefix(b"\"")?;
        self.at = from + json_until(rest);
        let plain = &self.text[from..self.at];
        if self.eat(b'"') {
            return Some(plain.to_owned());
        }
        let mut out = String::with_capacity(plain.len() + 16);
        out.push_str(plain);
        while !self.eat(b'"') {
            if !self.eat(b'\\') {
                return None;
            }
            out.push(self.pass(JsonParser::escape)??);
            let from = self.at;
            self.at += json_until(&self.text.as_bytes()[from..]);
            out.push_str(&self.text[from..self.at]);
        }
        Some(out)
    }
    pub fn char(&mut self) -> Option<char> {
        let text = self.string()?;
        let mut scalars = text.chars();
        scalars.next().filter(|_| scalars.next().is_none())
    }
    pub fn bytes(&mut self) -> Option<Vec<u8>> {
        json_bytes(&self.string()?)
    }
    /// A number of at most 15 digits, as a whole number and the count of its digits after the point.
    fn number(&mut self) -> Option<(i64, usize)> {
        let bytes = &self.text.as_bytes()[self.at..];
        let minus = bytes.first() == Some(&b'-');
        let from = usize::from(minus);
        let (mut at, mut value, mut point) = (from, 0_i64, None);
        loop {
            match bytes.get(at) {
                Some(digit @ b'0'..=b'9') => {
                    value = value.wrapping_mul(10).wrapping_add(i64::from(digit - b'0'));
                }
                Some(b'.') if point.is_none() => point = Some(at),
                Some(b'.' | b'e' | b'E') => return None,
                _ => break,
            }
            at += 1;
        }
        let whole = point.unwrap_or(at) - from;
        let places = point.map_or(0, |point| at - point - 1);
        let zero = whole > 1 && bytes[from] == b'0';
        if whole == 0 || point.is_some() && places == 0 || zero || whole + places > 15 {
            return None;
        }
        self.at += at;
        Some((if minus { -value } else { value }, places))
    }
    /// A whole number of any type of whole numbers.
    pub fn fixed<T: TryFrom<i64>>(&mut self) -> Option<T> {
        let (value, places) = self.number()?;
        T::try_from(value).ok().filter(|_| places == 0)
    }
    pub fn int(&mut self) -> Option<i64> {
        self.fixed()
    }
    /// An `i64` or a `u64`, which a string can hold.
    pub fn wide<T: TryFrom<i64> + std::str::FromStr>(&mut self) -> Option<T> {
        if !QUERY && self.peek() != Some(b'"') {
            return self.fixed();
        }
        let text = self.word()?;
        let digits = text.strip_prefix('-').unwrap_or(text);
        let zero = digits.len() > 1 && digits.starts_with('0');
        if zero || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        text.parse().ok()
    }
    pub fn float(&mut self) -> Option<f64> {
        const POWERS: [f64; 16] = [
            1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15,
        ];
        let from = self.at;
        // `-0.0` is no whole number.
        if let Some((value, places)) = self.number()
            && (value != 0 || !self.text[from..].starts_with('-'))
        {
            // Both numbers are exact, so the quotient is the nearest `float`.
            return Some(value as f64 / POWERS[places]);
        }
        if QUERY {
            return None;
        }
        self.at = from;
        self.pass(|parser| parser.number().then_some(()))?;
        self.text[from..self.at].parse().ok()
    }
    pub fn value(&mut self) -> Option<CnJsonValue> {
        if QUERY {
            return None;
        }
        Some(match self.peek()? {
            b'n' => {
                self.null().then_some(())?;
                CnJsonValue::Null
            }
            b't' | b'f' => CnJsonValue::Bool {
                value: self.bool()?,
            },
            b'"' => CnJsonValue::String {
                value: self.string()?,
            },
            b'[' => {
                self.open(b'[')?;
                let mut items = Vec::new();
                while self.item()? {
                    items.push(self.value()?);
                }
                CnJsonValue::Array { items }
            }
            b'{' => {
                self.open(b'{')?;
                let mut members = Vec::new();
                while let Some(key) = self.entry()? {
                    members.push((key, self.value()?));
                }
                CnJsonValue::Object {
                    fields: json_map(members),
                }
            }
            _ => CnJsonValue::Number {
                value: self.float()?,
            },
        })
    }
}

// ----- std:http -----

/// `http.Headers`: the entries in the order of their first `set`; names compare without ASCII case (prelude 19.2).
#[derive(Clone)]
pub struct CnHeaders {
    pub cn_entries: Vec<(String, String)>,
}
pub fn http_headers(entries: Vec<(String, String)>) -> CnHeaders {
    if entries.len() < 2 {
        return CnHeaders {
            cn_entries: entries,
        };
    }
    // The places by name, so a long list costs no search for each entry.
    let mut places = std::collections::HashMap::new();
    let mut cn_entries: Vec<(String, String)> = Vec::with_capacity(entries.len());
    for (name, value) in entries {
        let place = *places
            .entry(name.to_ascii_lowercase())
            .or_insert(cn_entries.len());
        match cn_entries.get_mut(place) {
            Some((_, had)) => *had = value,
            None => cn_entries.push((name, value)),
        }
    }
    CnHeaders { cn_entries }
}
pub fn http_get(headers: &CnHeaders, name: &str) -> Option<String> {
    let mut entries = headers.cn_entries.iter();
    let found = entries.find(|(had, _)| had.eq_ignore_ascii_case(name));
    found.map(|(_, value)| value.clone())
}
impl CnHeaders {
    pub fn http_set(&mut self, name: &str, value: &str) {
        let mut entries = self.cn_entries.iter_mut();
        match entries.find(|(had, _)| had.eq_ignore_ascii_case(name)) {
            Some((_, had)) => *had = value.to_string(),
            None => self.cn_entries.push((name.into(), value.into())),
        }
    }
}
pub fn http_eq(left: &CnHeaders, right: &CnHeaders) -> bool {
    left == right
}
pub fn http_show(headers: &CnHeaders) -> String {
    let mut out = String::from("Headers {");
    for (index, (name, value)) in headers.cn_entries.iter().enumerate() {
        out.push_str(if index == 0 { " " } else { ", " });
        name.cn_inner(&mut out);
        out.push_str(": ");
        value.cn_inner(&mut out);
    }
    out.push_str(if headers.cn_entries.is_empty() {
        "}"
    } else {
        " }"
    });
    out
}
impl PartialEq for CnHeaders {
    fn eq(&self, other: &Self) -> bool {
        self.cn_entries.len() == other.cn_entries.len()
            && self.cn_entries.iter().all(|(name, value)| {
                let mut entries = other.cn_entries.iter();
                entries.any(|(had, held)| had.eq_ignore_ascii_case(name) && held == value)
            })
    }
}
impl CnShow for CnHeaders {
    fn cn_show(&self, out: &mut String) {
        out.push_str(&http_show(self));
    }
}
/// `http.Request`.
#[derive(Clone, PartialEq)]
pub struct CnRequest {
    pub method: String,
    pub path: String,
    pub query: String,
    pub headers: CnHeaders,
    pub body: Vec<u8>,
}
/// `http.Response`.
#[derive(Clone, PartialEq)]
pub struct CnResponse {
    pub status: i64,
    pub headers: CnHeaders,
    pub body: Vec<u8>,
}
/// `http.HttpErrorKind`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum CnHttpErrorKind {
    Network,
    Timeout,
    InvalidUrl,
}
impl CnHashKey for CnHttpErrorKind {
    fn cn_hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(self, state);
    }
    fn cn_key_eq(&self, other: &Self) -> bool {
        self == other
    }
}
impl CnShow for CnHttpErrorKind {
    fn cn_show(&self, out: &mut String) {
        out.push_str(match self {
            CnHttpErrorKind::Network => "Network",
            CnHttpErrorKind::Timeout => "Timeout",
            CnHttpErrorKind::InvalidUrl => "InvalidUrl",
        });
    }
}
impl CnCompare for CnHttpErrorKind {
    fn cn_cmp(&self, other: &Self) -> i64 {
        self.cmp(other) as i64
    }
}
/// `http.HttpError`.
#[derive(Clone, PartialEq)]
pub struct CnHttpError {
    pub kind: CnHttpErrorKind,
    pub message: String,
}
impl CnShow for CnHttpError {
    fn cn_show(&self, out: &mut String) {
        out.push_str("{ kind: ");
        self.kind.cn_show(out);
        out.push_str(", message: ");
        self.message.cn_inner(out);
        out.push_str(" }");
    }
}
impl CnCompare for CnHttpError {
    fn cn_cmp(&self, other: &Self) -> i64 {
        let order = self.kind.cmp(&other.kind);
        order.then_with(|| self.message.cmp(&other.message)) as i64
    }
}
/// `http.FetchOptions`.
#[derive(Clone, PartialEq)]
#[allow(non_snake_case)]
pub struct CnFetchOptions {
    pub url: String,
    pub method: Option<String>,
    pub headers: Option<CnHeaders>,
    pub body: Option<Vec<u8>>,
    pub timeoutMs: Option<i64>,
}
/// `http.ServeOptions`.
#[allow(non_snake_case)]
#[derive(Clone, PartialEq)]
pub struct CnServeOptions {
    pub port: i64,
    pub host: Option<String>,
    pub maxBodyBytes: Option<i64>,
}
impl CnShow for CnServeOptions {
    fn cn_show(&self, out: &mut String) {
        out.push_str(&format!("{{ port: {}, host: ", self.port));
        match &self.host {
            Some(host) => host.cn_inner(out),
            None => out.push_str("null"),
        }
        out.push_str(", maxBodyBytes: ");
        self.maxBodyBytes.cn_inner(out);
        out.push_str(" }");
    }
}

/// A range of `int` values (SYN7): the first value, the last one and the stride. `last` is a value of the range,
/// or lies before `first` in the direction of the stride when the range is empty.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CnRange {
    first: i64,
    last: i64,
    stride: i64,
}

impl CnRange {
    pub fn new(from: i64, to: i64, closed: bool) -> CnRange {
        CnRange {
            first: from,
            last: if closed { to } else { to - 1 },
            stride: 1,
        }
    }

    pub fn reversed(self) -> CnRange {
        CnRange {
            first: self.last,
            last: self.first,
            stride: -self.stride,
        }
    }

    pub fn step(self, n: i64) -> CnRange {
        if n <= 0 {
            trap("invalid argument");
        }
        let stride = int_mul(self.stride, n);
        let count = self.count();
        CnRange {
            first: self.first,
            last: if count == 0 {
                self.last
            } else {
                self.first + (self.last - self.first) / stride * stride
            },
            stride,
        }
    }

    fn count(self) -> i64 {
        let holds_one = if self.stride > 0 {
            self.first <= self.last
        } else {
            self.first >= self.last
        };
        if holds_one {
            (self.last - self.first) / self.stride + 1
        } else {
            0
        }
    }

    pub fn iter(self) -> impl Iterator<Item = i64> {
        (0..self.count()).map(move |index| self.first + index * self.stride)
    }
}
