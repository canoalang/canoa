//! The text of a `float` (NUM5; numbers-and-text, section 7.2) and the Kotlin literal of section 2.4.

use std::fmt::Write;

/// The literal of a finite `float`: the text `D` of NUM5, with `.0` when `D` has no `.` and no `e`
/// (numbers-and-text, section 2.4).
pub(crate) fn float_literal(x: f64) -> String {
    // spec problem: the text of NUM5 writes `-0.0` as `0`, which reads back as `+0.0`; the literal keeps the sign.
    if x == 0.0 && x.is_sign_negative() {
        return "-0.0".into();
    }
    let mut text = float_text(x);
    if !text.contains(['.', 'e']) {
        text.push_str(".0");
    }
    text
}

/// The text of NUM5: ECMAScript `Number::toString(x)`, by the Rust routine of section 7.2.
pub(crate) fn float_text(x: f64) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x == 0.0 {
        return "0".into();
    }
    if x < 0.0 {
        return format!("-{}", float_text(-x));
    }
    if x.is_infinite() {
        return "Infinity".into();
    }
    if x < 9_007_199_254_740_992.0 && x.fract() == 0.0 {
        // Exact: a whole value below 2^53.
        return format!("{}", x as u64);
    }
    let (digits, n) = shortest(x);
    layout(&digits, n)
}

/// The digits `s` and the exponent `n` of rule 5 for a finite `x > 0`: `x` reads back from `0.s * 10^n`.
fn shortest(x: f64) -> (String, i32) {
    let (digits, n) = split(&format!("{x:e}"));
    // The tie fix: `{:e}` takes the upper of two candidates that are equally close.
    let bits = x.to_bits();
    let field = ((bits >> 52) & 0x7ff) as i32;
    let significand = (bits & ((1 << 52) - 1)) | if field == 0 { 0 } else { 1 << 52 };
    let odd = digits.bytes().last().is_some_and(|digit| digit % 2 == 1);
    if odd && field.max(1) - 1075 + significand.trailing_zeros() as i32 >= -25 {
        let again = format!("{:.*e}", digits.len() - 1, x);
        if again.parse::<f64>() == Ok(x) {
            return split(&again);
        }
    }
    (digits, n)
}

/// The digits and `n` of a text in the `{:e}` form: `1.25e-7` gives `125` and -6.
fn split(scientific: &str) -> (String, i32) {
    let (mantissa, exponent) = scientific
        .split_once('e')
        .expect("the `e` form has an exponent");
    let digits = mantissa.chars().filter(char::is_ascii_digit).collect();
    let exponent: i32 = exponent
        .parse()
        .expect("the exponent of the `e` form is a number");
    (digits, exponent + 1)
}

/// Rules 6 to 9 of section 7.2.
fn layout(digits: &str, n: i32) -> String {
    let k = digits.len() as i32;
    let mut out = String::with_capacity(digits.len() + 8);
    if k <= n && n <= 21 {
        out.push_str(digits);
        out.extend(std::iter::repeat_n('0', (n - k) as usize));
    } else if 0 < n && n <= 21 {
        let (whole, fraction) = digits.split_at(n as usize);
        write!(out, "{whole}.{fraction}").expect("a write into a String");
    } else if -6 < n && n <= 0 {
        out.push_str("0.");
        out.extend(std::iter::repeat_n('0', (-n) as usize));
        out.push_str(digits);
    } else {
        let (first, rest) = digits.split_at(1);
        out.push_str(first);
        if !rest.is_empty() {
            out.push('.');
            out.push_str(rest);
        }
        let e = n - 1;
        write!(out, "e{}{}", if e < 0 { '-' } else { '+' }, e.abs())
            .expect("a write into a String");
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The fixture of the runtime test: the IEEE bits and the text of Node, for 1,285 values of the number lab.
    const FIXTURE: &str = include_str!("../runtime/test/floattext.txt");

    pub(crate) fn fixture() -> impl Iterator<Item = (f64, &'static str)> {
        FIXTURE.lines().map(|line| {
            let (hex, text) = line.split_once(' ').expect("a line is `<hex> <text>`");
            let bits = u64::from_str_radix(hex, 16).expect("the IEEE bits in hex");
            (f64::from_bits(bits), text)
        })
    }

    #[test]
    fn the_text_of_1285_values_is_the_text_of_node() {
        let mut count = 0;
        for (x, text) in fixture() {
            assert_eq!(float_text(x), text, "the bits {:016x}", x.to_bits());
            count += 1;
        }
        assert_eq!(count, 1285);
    }

    #[test]
    fn the_table_of_section_7_2() {
        let table = [
            (1.0, "1"),
            (-0.0, "0"),
            (100.0, "100"),
            (0.1, "0.1"),
            (0.1 + 0.2, "0.30000000000000004"),
            (123.456, "123.456"),
            (1.0 / 3.0, "0.3333333333333333"),
            (0.000001, "0.000001"),
            (1e-7, "1e-7"),
            (-1.5e-10, "-1.5e-10"),
            (1e20, "100000000000000000000"),
            (1e21, "1e+21"),
            (9_007_199_254_740_992.0, "9007199254740992"),
            (1_152_921_504_606_846_976.0, "1152921504606847000"),
            (1.5e300, "1.5e+300"),
            (5e-324, "5e-324"),
            (1.797_693_134_862_315_7e308, "1.7976931348623157e+308"),
            // A tie: .2 and .3 both read back, and NUM5 takes the even digit.
            (662_936_471_232_937.0 + 0.25, "662936471232937.2"),
            (f64::NAN, "NaN"),
            (f64::NEG_INFINITY, "-Infinity"),
            (f64::from(0.1_f32), "0.10000000149011612"),
        ];
        for (x, text) in table {
            assert_eq!(float_text(x), text);
        }
    }

    #[test]
    fn a_literal_reads_back_as_its_value() {
        assert_eq!(float_literal(1.0), "1.0");
        assert_eq!(float_literal(-0.0), "-0.0");
        assert_eq!(float_literal(0.0), "0.0");
        assert_eq!(float_literal(1e21), "1e+21");
        assert_eq!(float_literal(-2.5), "-2.5");
        for (x, _) in fixture().filter(|(x, _)| x.is_finite()) {
            let literal = float_literal(x);
            // Kotlin reads a decimal literal as Java does: the nearest `Double`, as Rust does.
            let back: f64 = literal.parse().expect("a literal is a number");
            assert_eq!(back.to_bits(), x.to_bits(), "{literal}");
        }
    }
}
