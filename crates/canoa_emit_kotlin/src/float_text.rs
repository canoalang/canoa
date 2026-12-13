//! The text of a `float` (NUM5; numbers-and-text, section 7.2) and the Kotlin literal of section 2.4.

use canoa_ir::float_text;

/// The literal of a finite `float`: the text `D` of NUM5, with `.0` when `D` has no `.` and no `e`
/// (numbers-and-text, section 2.4).
pub(crate) fn float_literal(x: f64) -> String {
    if x == 0.0 && x.is_sign_negative() {
        return "-0.0".into();
    }
    let mut text = float_text(x);
    if !text.contains(['.', 'e']) {
        text.push_str(".0");
    }
    text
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
