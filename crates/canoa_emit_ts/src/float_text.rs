//! The text of a `float` literal: the ECMAScript `Number::toString` text of NUM5 (`language/numbers-and-text.md`,
//! section 7.2), from the value. A port of `float_text` of the number lab (`labs/number-tower/rust/rt.rs`).

use std::fmt::Write as _;

/// The literal of `x` as the printer writes it: the text of NUM5, which reads back as the same value.
pub(crate) fn float_literal(x: f64) -> String {
    // spec gap: the text of NUM5 writes `-0.0` as `0`, which reads back as `0.0`; a literal keeps the sign.
    if x == 0.0 && x.is_sign_negative() {
        return "-0".into();
    }
    float_text(x)
}

/// The text of NUM5: steps 1 to 9 of section 7.2.
fn float_text(x: f64) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x == 0.0 {
        return "0".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    let mut out = String::new();
    if x < 0.0 {
        out.push('-');
    }
    let a = x.abs();
    if a < 9_007_199_254_740_992.0 && a.fract() == 0.0 {
        // A whole number below 2^53 prints all its digits (rule 6 gives the same text).
        let _ = write!(out, "{}", a as u64);
        return out;
    }
    // `{:e}` gives the shortest digits that read back as `a`, but on a tie it takes the upper candidate.
    let shortest = format!("{a:e}");
    let (mut digits, mut exponent) = split(&shortest);
    // The tie fix: with an odd last digit and at most 25 bits after the binary point, `{:.*e}` rounds the exact
    // value half to even; when that text differs and reads back as `a`, its digits win.
    let bits = a.to_bits();
    let biased = (bits >> 52) as i32;
    let significand = (bits & ((1 << 52) - 1)) | if biased != 0 { 1 << 52 } else { 0 };
    let odd = digits.last().is_some_and(|d| (d - b'0') % 2 == 1);
    if odd && biased.max(1) - 1075 + significand.trailing_zeros() as i32 >= -25 {
        let even = format!("{:.*e}", digits.len() - 1, a);
        if even != shortest && even.parse::<f64>() == Ok(a) {
            (digits, exponent) = split(&even);
        }
    }
    layout(&mut out, &digits, exponent + 1);
    out
}

/// `d.ddde-7` as its digits, without trailing zeros, and its exponent.
fn split(sci: &str) -> (Vec<u8>, i32) {
    let (mantissa, exponent) = sci.split_once('e').unwrap_or((sci, "0"));
    let mut digits: Vec<u8> = mantissa.bytes().filter(u8::is_ascii_digit).collect();
    while digits.len() > 1 && digits.last() == Some(&b'0') {
        digits.pop();
    }
    (digits, exponent.parse().unwrap_or(0))
}

/// Steps 6 to 9: the value is `0.d1d2..dk * 10^n`.
fn layout(out: &mut String, digits: &[u8], n: i32) {
    let k = digits.len() as i32;
    let push = |out: &mut String, part: &[u8]| out.extend(part.iter().map(|&d| char::from(d)));
    if k <= n && n <= 21 {
        push(out, digits);
        out.extend(std::iter::repeat_n('0', (n - k) as usize));
    } else if 0 < n && n <= 21 {
        push(out, &digits[..n as usize]);
        out.push('.');
        push(out, &digits[n as usize..]);
    } else if -6 < n && n <= 0 {
        out.push_str("0.");
        out.extend(std::iter::repeat_n('0', (-n) as usize));
        push(out, digits);
    } else {
        push(out, &digits[..1]);
        if k > 1 {
            out.push('.');
            push(out, &digits[1..]);
        }
        let _ = write!(
            out,
            "e{}{}",
            if n > 0 { '+' } else { '-' },
            (n - 1).unsigned_abs()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table of the TypeScript runtime tests: 1,000 values with the text of Node's `Number.prototype.toString`.
    const TABLE: &str = include_str!("../runtime/tests/float_text.txt");

    #[test]
    fn the_text_of_1000_values_is_the_text_of_node() {
        let mut count = 0;
        for line in TABLE.lines() {
            let (bits, text) = line.split_once(' ').expect("bits and text");
            let x = f64::from_bits(u64::from_str_radix(bits, 16).expect("hex bits"));
            assert_eq!(float_text(x), text, "the value with the bits {bits}");
            count += 1;
        }
        assert_eq!(count, 1000);
    }

    #[test]
    fn a_literal_reads_back_as_its_value() {
        for line in TABLE.lines() {
            let x = f64::from_bits(u64::from_str_radix(&line[..16], 16).expect("hex bits"));
            if x.is_finite() {
                assert_eq!(
                    float_literal(x).parse::<f64>().map(f64::to_bits),
                    Ok(x.to_bits())
                );
            }
        }
        assert_eq!(float_literal(-0.0), "-0");
        assert_eq!(float_literal(0.0), "0");
        assert_eq!(float_literal(1e21), "1e+21");
        // A tie: `.2` and `.3` both read back as `.25`, and the even digit wins.
        assert_eq!(
            float_literal(662_936_471_232_937.0 + 0.25),
            "662936471232937.2"
        );
    }
}
