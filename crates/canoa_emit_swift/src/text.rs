//! The text of names and literals in Swift: MOD5, and sections 2.4, 7.2 and 8.3 of `language/numbers-and-text.md`.

use std::fmt::Write;

use canoa_ir::{HttpType, MadeName, Name, TempPrefix};

/// The words that Swift reserves, in byte order. A name that is one of them is written in backticks (MOD5).
/// swiftc 6.4.2 rejects each of them as the name of a local, and `Type` and `Protocol` as the name of a member;
/// `any`, `borrowing`, `consuming`, `each`, `isolated`, `nonisolated`, `sending` and `some` start a longer type in the
/// place of a type. Every other word of Swift (`open`, `async`) works as a name.
const KEYWORDS: &[&str] = &[
    "Any",
    "Protocol",
    "Self",
    "Type",
    "_",
    "any",
    "as",
    "associatedtype",
    "await",
    "borrowing",
    "break",
    "case",
    "catch",
    "class",
    "consuming",
    "continue",
    "default",
    "defer",
    "deinit",
    "do",
    "each",
    "else",
    "enum",
    "extension",
    "fallthrough",
    "false",
    "fileprivate",
    "for",
    "func",
    "guard",
    "if",
    "import",
    "in",
    "init",
    "inout",
    "internal",
    "is",
    "isolated",
    "let",
    "nil",
    "nonisolated",
    "open",
    "operator",
    "precedencegroup",
    "private",
    "protocol",
    "public",
    "repeat",
    "rethrows",
    "return",
    "self",
    "sending",
    "some",
    "static",
    "struct",
    "subscript",
    "super",
    "switch",
    "throw",
    "throws",
    "true",
    "try",
    "typealias",
    "var",
    "where",
    "while",
];

/// A name as Swift writes it: in backticks when it is a reserved word (MOD5).
pub(crate) fn swift_name(name: &str) -> String {
    let native = standard_name(name);
    let name = &*native;
    if KEYWORDS.binary_search(&name).is_ok() {
        format!("`{name}`")
    } else {
        name.to_owned()
    }
}

/// Initializer call labels need no keyword escaping except `inout` (MOD5).
pub(crate) fn argument_label(name: &str) -> String {
    if name == "inout" {
        "`inout`".into()
    } else {
        standard_name(name)
    }
}

/// The canonical spelling of a name of the IR (`toolchain/ir.md`, section 12.5), with no escape.
pub(crate) fn plain_name(name: &Name) -> String {
    match name {
        Name::User(name) => name.to_string(),
        Name::Temp { prefix, n } => {
            let prefix = match prefix {
                TempPrefix::T => 't',
                TempPrefix::B => 'b',
                TempPrefix::S => 's',
                TempPrefix::I => 'i',
                TempPrefix::W => 'w',
                TempPrefix::E => 'e',
            };
            format!("cn_{prefix}{n}")
        }
        Name::Label(n) => format!("cn_l{n}"),
        // The names `CnRequest` and `CnResponse` stay free for the project (`targets/swift.md`, section 3).
        Name::Made(MadeName::Http(HttpType::Request)) => "CnHttpRequest".into(),
        Name::Made(MadeName::Http(HttpType::Response)) => "CnHttpResponse".into(),
        Name::Made(name) => name.canonical(),
    }
}

/// The name of a `public` declaration by the fixed rule of MOD5: `area_of` is `areaOf`.
pub(crate) fn public_name(name: &Name) -> String {
    canoa_base::native_camel_name(&plain_name(name))
}

/// A string literal from its scalars (section 8.3).
pub(crate) fn string_literal(text: &str) -> String {
    format!("\"{}\"", escaped(text))
}

/// The scalars of a string literal between its quotes, with the escapes of section 8.3.
pub(crate) fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0'..='\u{1f}' | '\u{7f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => {
                let _ = write!(out, "\\u{{{:x}}}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out
}

/// A `float` literal (section 2.4): the text `D` of NUM5, with `.0` when `D` has no `.` and no `e`.
pub(crate) fn float_literal(x: f64) -> String {
    if x.is_nan() {
        return "Double.nan".to_owned();
    }
    if x.is_infinite() {
        return if x > 0.0 {
            "Double.infinity"
        } else {
            "-Double.infinity"
        }
        .to_owned();
    }
    // NUM4 preserves the sign of a literal zero.
    if x == 0.0 {
        return if x.is_sign_negative() { "-0.0" } else { "0.0" }.to_owned();
    }
    // spec problem: swiftc 6.4.2 rejects the text of most subnormal values as a literal ("'5e-324' underflows
    // and loses precision"; `1e-310` too), so a subnormal value is written by its bits.
    if x.abs() < f64::MIN_POSITIVE {
        return format!("Double(bitPattern: {:#x})", x.to_bits());
    }
    let text = float_text(x);
    if text.contains(['.', 'e']) {
        text
    } else {
        text + ".0"
    }
}

pub(crate) use canoa_ir::float_text;

/// Swift standard names used by generated declarations (target section 3.4, L1).
pub(crate) fn standard_name(name: &str) -> String {
    const L1: &[&str] = canoa_base::SWIFT_STANDARD_NAMES;
    if L1.contains(&name) {
        format!("cn_{name}")
    } else {
        name.to_string()
    }
}

/// L2 affects exported top-level names; members and private names retain their spelling.
pub(crate) fn export_name(name: &str) -> String {
    const L2: &[&str] = canoa_base::SWIFT_RUNTIME_NAMES;
    if L2.contains(&name) {
        format!("cn_{name}")
    } else {
        name.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keywords_are_sorted_and_escaped() {
        assert!(KEYWORDS.is_sorted());
        assert_eq!(swift_name("in"), "`in`");
        assert_eq!(swift_name("Self"), "`Self`");
        assert_eq!(swift_name("open"), "`open`");
        assert_eq!(swift_name("String"), "cn_String");
        assert_eq!(swift_name("Swift"), "cn_Swift");
        assert_eq!(export_name("Glibc"), "cn_Glibc");
        assert_eq!(swift_name("write"), "write");
        assert_eq!(swift_name("total"), "total");
    }

    #[test]
    fn made_names_have_their_canonical_spelling() {
        assert_eq!(plain_name(&Name::User("x".into())), "x");
        assert_eq!(
            plain_name(&Name::Temp {
                prefix: TempPrefix::W,
                n: 3
            }),
            "cn_w3"
        );
        assert_eq!(
            plain_name(&Name::Temp {
                prefix: TempPrefix::T,
                n: 1
            }),
            "cn_t1"
        );
        assert_eq!(plain_name(&Name::Label(2)), "cn_l2");
    }

    #[test]
    fn public_names_are_camel_case() {
        let name = |s: &str| public_name(&Name::User(s.into()));
        assert_eq!(name("area_of"), "areaOf");
        assert_eq!(name("areaOf"), "areaOf");
        assert_eq!(name("_hidden_name"), "_hiddenName");
        assert_eq!(name("x_1"), "x_1");
    }

    #[test]
    fn string_literals_escape_the_scalars_of_section_8_3() {
        assert_eq!(string_literal("a \"b\" \\ c"), r#""a \"b\" \\ c""#);
        assert_eq!(string_literal("\n\r\t"), r#""\n\r\t""#);
        assert_eq!(string_literal("\0\u{1b}\u{7f}"), r#""\u{0}\u{1b}\u{7f}""#);
        assert_eq!(string_literal("\u{202e}\u{2066}"), r#""\u{202e}\u{2066}""#);
        assert_eq!(
            string_literal("$x 'y' é 😀 \u{80}"),
            "\"$x 'y' é 😀 \u{80}\""
        );
    }

    #[test]
    fn float_literals_follow_section_2_4() {
        assert_eq!(float_literal(0.5), "0.5");
        assert_eq!(float_literal(1.0), "1.0");
        assert_eq!(float_literal(-7.0), "-7.0");
        assert_eq!(float_literal(1e21), "1e+21");
        assert_eq!(float_literal(1e-7), "1e-7");
        assert_eq!(float_literal(1e20), "100000000000000000000.0");
        assert_eq!(float_literal(0.0), "0.0");
        assert_eq!(float_literal(-0.0), "-0.0");
        assert_eq!(float_literal(f64::NAN), "Double.nan");
        assert_eq!(float_literal(f64::INFINITY), "Double.infinity");
        assert_eq!(float_literal(f64::NEG_INFINITY), "-Double.infinity");
        assert_eq!(float_literal(5e-324), "Double(bitPattern: 0x1)");
        assert_eq!(
            float_literal(-5e-324),
            "Double(bitPattern: 0x8000000000000001)"
        );
        assert_eq!(float_literal(f64::MIN_POSITIVE), "2.2250738585072014e-308");
        assert_eq!(float_literal(f64::MAX), "1.7976931348623157e+308");
    }

    /// The table of the runtime tests: Node's text of the 285 values of the lab and 1,000 values of its generator.
    #[test]
    fn float_text_is_the_text_of_node() {
        let table = include_str!("../runtime/test/float_text.txt");
        let mut count = 0;
        for line in table.lines() {
            let (bits, text) = line.split_once(' ').expect("a line is `<bits> <text>`");
            let x = f64::from_bits(u64::from_str_radix(bits, 16).expect("16 hex digits"));
            assert_eq!(float_text(x), text, "the text of {bits}");
            count += 1;
        }
        assert_eq!(count, 1285);
        // A tie between `...937.2` and `...937.3`: the even digit wins.
        assert_eq!(
            float_text(662_936_471_232_937.0 + 0.25),
            "662936471232937.2"
        );
        assert_eq!(float_text(-1.5e-10), "-1.5e-10");
        assert_eq!(float_text(123.456), "123.456");
        assert_eq!(float_text(0.000001), "0.000001");
    }
}
