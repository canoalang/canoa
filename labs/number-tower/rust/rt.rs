// Runtime helpers that a Canoa runtime for Rust would hold. std only, no unsafe.
// Each helper sits between `// region: name` and `// endregion`; tools/sizes.ts counts their lines.
#![allow(dead_code)]

// region: trap
#[cold]
#[inline(never)]
pub fn trap(message: &str) -> ! {
    panic!("{}", message)
}
// endregion

// region: int-a
/// Design A: `int` is an i64 that stays in -(2^53 - 1) ..= 2^53 - 1.
pub mod ia {
    use super::trap;
    pub const MAX: i64 = 9_007_199_254_740_991;
    #[inline(always)]
    pub fn add(a: i64, b: i64) -> i64 {
        let r = a.wrapping_add(b); // cannot wrap: both operands are below 2^53
        if r > MAX || r < -MAX { trap("int out of range") }
        r
    }
    #[inline(always)]
    pub fn sub(a: i64, b: i64) -> i64 {
        let r = a.wrapping_sub(b);
        if r > MAX || r < -MAX { trap("int out of range") }
        r
    }
    #[inline(always)]
    pub fn mul(a: i64, b: i64) -> i64 {
        match a.checked_mul(b) {
            Some(r) if r <= MAX && r >= -MAX => r,
            _ => trap("int out of range"),
        }
    }
    /// `a.div(b)`: rounds toward zero. The range is symmetric, so only zero traps.
    #[inline(always)]
    pub fn div(a: i64, b: i64) -> i64 {
        if b == 0 { trap("division by zero") }
        a.wrapping_div(b)
    }
    /// `a % b`: sign of the left operand.
    #[inline(always)]
    pub fn rem(a: i64, b: i64) -> i64 {
        if b == 0 { trap("division by zero") }
        a.wrapping_rem(b)
    }
    /// `a ** b` on two `int`: exact, traps out of range and for a negative exponent.
    pub fn pow(a: i64, b: i64) -> i64 {
        if b < 0 { trap("negative exponent") }
        let (mut base, mut e, mut r) = (a, b, 1i64);
        while e > 0 {
            if e & 1 == 1 { r = mul(r, base) }
            e >>= 1;
            if e > 0 { base = mul(base, base) }
        }
        r
    }
    /// `float` to `int` after `Math.floor`, `Math.round`, `Math.trunc`, `Math.ceil`: traps on NaN and out of range.
    #[inline(always)]
    pub fn from_float(r: f64) -> i64 {
        if !(r >= -(MAX as f64) && r <= MAX as f64) { trap("float out of int range") }
        r as i64
    }
}
// endregion

// region: int-b
/// Design B: `int` is an i32, overflow traps.
pub mod ib {
    use super::trap;
    #[inline(always)]
    pub fn add(a: i32, b: i32) -> i32 { match a.checked_add(b) { Some(r) => r, None => trap("int overflow") } }
    #[inline(always)]
    pub fn sub(a: i32, b: i32) -> i32 { match a.checked_sub(b) { Some(r) => r, None => trap("int overflow") } }
    #[inline(always)]
    pub fn mul(a: i32, b: i32) -> i32 { match a.checked_mul(b) { Some(r) => r, None => trap("int overflow") } }
    #[inline(always)]
    pub fn div(a: i32, b: i32) -> i32 { match a.checked_div(b) { Some(r) => r, None => trap("division by zero or overflow") } }
    #[inline(always)]
    pub fn rem(a: i32, b: i32) -> i32 { match a.checked_rem(b) { Some(r) => r, None => trap("division by zero or overflow") } }
}
// endregion

// region: int-n64
/// Reference only: the native 64-bit integer with a trap at 64 bits (what Swift does). Not a Canoa candidate:
/// TypeScript cannot give this result with `number`.
pub mod n64 {
    use super::trap;
    #[inline(always)]
    pub fn add(a: i64, b: i64) -> i64 { match a.checked_add(b) { Some(r) => r, None => trap("int overflow") } }
    #[inline(always)]
    pub fn sub(a: i64, b: i64) -> i64 { match a.checked_sub(b) { Some(r) => r, None => trap("int overflow") } }
    #[inline(always)]
    pub fn mul(a: i64, b: i64) -> i64 { match a.checked_mul(b) { Some(r) => r, None => trap("int overflow") } }
}
// endregion

// region: float-to-int
/// `Math.round` of ECMAScript: the nearest whole number, a tie goes toward +infinity.
/// Rust `f64::round` goes away from zero (-2.5 gives -3), so it cannot be used.
#[inline]
pub fn round_half_up(x: f64) -> f64 {
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}
// endregion

// region: float-pow
/// `x ** y` on `float`, with the ECMAScript special cases that C `pow` answers with 1.
#[inline]
pub fn pow_float(x: f64, y: f64) -> f64 {
    if y.is_nan() || (y.is_infinite() && x.abs() == 1.0) { return f64::NAN }
    x.powf(y)
}
// endregion

// region: float-text
/// Text of a `float` by the ECMAScript `Number::toString` rules. Appends to `out`.
pub fn float_text(x: f64, out: &mut String) {
    use std::fmt::Write;
    if x.is_nan() { out.push_str("NaN"); return }
    if x == 0.0 { out.push('0'); return } // also -0
    if x.is_infinite() { out.push_str(if x > 0.0 { "Infinity" } else { "-Infinity" }); return }
    let a = x.abs();
    if x < 0.0 { out.push('-') }
    if a < 9_007_199_254_740_992.0 && a.fract() == 0.0 {
        let mut b = std::fmt::NumBuffer::<u64>::new();
        out.push_str((a as u64).format_into(&mut b)); // a whole number below 2^53 prints all its digits
        return;
    }
    // `{:e}` gives the shortest digits that read back as `a`: "d.ddde-7". Rust never writes a '+'.
    let mut sci = Stack { len: 0, bytes: [0; 32] };
    let _ = write!(sci, "{:e}", a);
    let (mut digits, mut k, mut e) = sci.split();
    // When two candidates are at the same distance, Rust takes the upper one and ECMAScript engines take the one
    // with the even last digit ("662936471232937.25" is "...7.3" in Rust and "...7.2" in JavaScript).
    // A tie needs a value with few bits after the point; the precision form `{:.N$e}` rounds the exact value half to even.
    let bits = a.to_bits();
    let biased = (bits >> 52) as i32;
    let mantissa = (bits & ((1 << 52) - 1)) | (if biased != 0 { 1 << 52 } else { 0 });
    if digits[k - 1] & 1 == 1 && biased.max(1) - 1075 + mantissa.trailing_zeros() as i32 >= -25 {
        let mut even = Stack { len: 0, bytes: [0; 32] };
        let _ = write!(even, "{:.*e}", k - 1, a);
        if even.text() != sci.text() && even.text().parse::<f64>() == Ok(a) { (digits, k, e) = even.split() }
    }
    let n = e + 1; // the value is 0.d1d2..dk * 10^n
    let d = &digits[..k];
    let push = |out: &mut String, bytes: &[u8]| for &c in bytes { out.push(c as char) };
    if (k as i32) <= n && n <= 21 {
        push(out, d);
        for _ in 0..(n - k as i32) { out.push('0') }
    } else if 0 < n && n <= 21 {
        push(out, &d[..n as usize]);
        out.push('.');
        push(out, &d[n as usize..]);
    } else if -6 < n && n <= 0 {
        out.push_str("0.");
        for _ in 0..(-n) { out.push('0') }
        push(out, d);
    } else {
        out.push(d[0] as char);
        if k > 1 { out.push('.'); push(out, &d[1..]) }
        out.push('e');
        out.push(if n - 1 < 0 { '-' } else { '+' });
        let mut b = std::fmt::NumBuffer::<u32>::new();
        out.push_str((n - 1).unsigned_abs().format_into(&mut b));
    }
}
struct Stack { len: usize, bytes: [u8; 32] }
impl Stack {
    fn text(&self) -> &str { std::str::from_utf8(&self.bytes[..self.len]).unwrap_or("") }
    /// "d.ddde-7" as its digits (trailing zeros removed), their count and the exponent.
    fn split(&self) -> ([u8; 20], usize, i32) {
        let s = &self.bytes[..self.len];
        let epos = s.iter().position(|&c| c == b'e').unwrap_or(s.len());
        let (mut e, mut neg) = (0i32, false);
        for &c in &s[(epos + 1).min(s.len())..] {
            if c == b'-' { neg = true } else { e = e * 10 + (c - b'0') as i32 }
        }
        let mut digits = [0u8; 20];
        let mut k = 0usize;
        for &c in &s[..epos] {
            if c != b'.' { digits[k] = c; k += 1 }
        }
        while k > 1 && digits[k - 1] == b'0' { k -= 1 }
        (digits, k, if neg { -e } else { e })
    }
}
impl std::fmt::Write for Stack {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        let b = s.as_bytes();
        if self.len + b.len() > self.bytes.len() { return Err(std::fmt::Error) }
        self.bytes[self.len..self.len + b.len()].copy_from_slice(b);
        self.len += b.len();
        Ok(())
    }
}
// endregion

// region: parse
/// `int.parse(text)`: the grammar is `-?[0-9]+`. The whole text or none; none also outside the range of `int`.
pub fn parse_int(text: &str) -> Option<i64> {
    let b = text.as_bytes();
    let digits = if b.first() == Some(&b'-') { &b[1..] } else { b };
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) { return None }
    match text.parse::<i64>() {
        Ok(v) if v >= -ia::MAX && v <= ia::MAX => Some(v),
        _ => None,
    }
}
/// `float.parse(text)`: `-?[0-9]+(.[0-9]+)?([eE][+-]?[0-9]+)?`, or `NaN`, `Infinity`, `-Infinity`. The whole text or none.
/// The scan comes first because `str::parse` also accepts "inf", "nan", ".5", "5." and "+5".
pub fn parse_float(text: &str) -> Option<f64> {
    match text {
        "NaN" => return Some(f64::NAN),
        "Infinity" => return Some(f64::INFINITY),
        "-Infinity" => return Some(f64::NEG_INFINITY),
        _ => {}
    }
    let b = text.as_bytes();
    let digits = |i: &mut usize| { let s = *i; while *i < b.len() && b[*i].is_ascii_digit() { *i += 1 } *i > s };
    let mut i = if b.first() == Some(&b'-') { 1 } else { 0 };
    if !digits(&mut i) { return None }
    if i < b.len() && b[i] == b'.' { i += 1; if !digits(&mut i) { return None } }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        i += 1;
        if i < b.len() && (b[i] == b'+' || b[i] == b'-') { i += 1 }
        if !digits(&mut i) { return None }
    }
    if i != b.len() { return None }
    text.parse::<f64>().ok()
}
// endregion

// region: string-scalars
/// `s.length`: the number of scalars.
#[inline]
pub fn str_length(s: &str) -> usize { s.chars().count() }
/// The byte offset of scalar position `i` (`i == length` gives `s.len()`), or None past the end.
/// `Chars::nth` skips whole blocks of bytes, so this is far faster than a loop over `char_indices`.
#[inline]
pub fn str_offset(s: &str, i: usize) -> Option<usize> {
    if i == 0 { return Some(0) }
    let mut it = s.chars();
    it.nth(i - 1)?;
    Some(s.len() - it.as_str().len())
}
/// `s.at(i)`.
#[inline]
pub fn str_at(s: &str, i: usize) -> Option<char> { s.chars().nth(i) }
/// `s.slice(a, b)` with scalar positions; positions past the end stop at the end.
pub fn str_slice(s: &str, a: usize, b: usize) -> &str {
    if b <= a { return "" }
    let Some(start) = str_offset(s, a) else { return "" };
    let rest = &s[start..];
    match str_offset(rest, b - a) { Some(n) => &rest[..n], None => rest }
}
/// `s.indexOf(needle)` as a scalar position.
pub fn str_index_of(s: &str, needle: &str) -> Option<usize> {
    s.find(needle).map(|o| s[..o].chars().count())
}
// endregion
