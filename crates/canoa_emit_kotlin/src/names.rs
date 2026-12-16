//! The name table of Kotlin (MOD5): names, packages, file paths and string literals.

use std::fmt::Write;

use canoa_ir::{EmitOptions, Name, TempPrefix};

/// The hard keywords of Kotlin 2.2. A name that is one of them is written in backticks (MOD5).
const KEYWORDS: [&str; 28] = [
    "as",
    "break",
    "class",
    "continue",
    "do",
    "else",
    "false",
    "for",
    "fun",
    "if",
    "in",
    "interface",
    "is",
    "null",
    "object",
    "package",
    "return",
    "super",
    "this",
    "throw",
    "true",
    "try",
    "typealias",
    "typeof",
    "val",
    "var",
    "when",
    "while",
];

/// A name as Kotlin writes it: a keyword in backticks (MOD5).
pub(crate) fn ident(name: &str) -> String {
    if KEYWORDS.contains(&name) {
        format!("`{name}`")
    } else {
        name.to_owned()
    }
}

/// The canonical spelling of a name, without backticks: the part of a made name (`cn_b_<name>`,
/// `cn_get_<x>`) and the name in the trap lines of a lazy cell.
pub(crate) fn raw(name: &Name) -> String {
    match name {
        Name::User(text) => text.to_string(),
        Name::Temp { prefix, n } => {
            let letter = match prefix {
                TempPrefix::T => 't',
                TempPrefix::B => 'b',
                TempPrefix::S => 's',
                TempPrefix::I => 'i',
                TempPrefix::W => 'w',
            };
            format!("cn_{letter}{n}")
        }
        Name::Label(n) => format!("cn_l{n}"),
        Name::Made(name) => name.canonical(),
    }
}

/// A name of the IR as Kotlin writes it.
pub(crate) fn spell(name: &Name) -> String {
    let name = raw(name);
    const FIXED: &[&str] = &[
        "Any",
        "Array",
        "ArrayList",
        "Boolean",
        "Byte",
        "ByteArray",
        "Character",
        "Double",
        "Exception",
        "Float",
        "Int",
        "Integer",
        "JvmField",
        "JvmName",
        "LinkedHashMap",
        "LinkedHashSet",
        "List",
        "Long",
        "LongProgression",
        "Map",
        "Math",
        "MutableList",
        "MutableMap",
        "MutableSet",
        "Nothing",
        "Result",
        "Set",
        "Short",
        "String",
        "StringBuilder",
        "Suppress",
        "UByte",
        "UInt",
        "ULong",
        "Unit",
        "UShort",
        "java",
        "kotlin",
        "maxOf",
        "minOf",
        "mutableListOf",
        "run",
    ];
    if FIXED.contains(&name.as_str()) {
        format!("cn_{name}")
    } else {
        ident(&name)
    }
}

// spec gap: MOD5 says that a `public` function is `camelCase` on Kotlin and gives no rule for the conversion. The
// rule here: each `_` after the first character that is not `_`, and before an ASCII letter, is dropped, and the
// letter is written in upper case; every other character stays (`add_todo` is `addTodo`, `_x` and `v_2` stay).
/// The native name of a `public` function (MOD5).
pub(crate) fn camel(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut chars = name.chars().peekable();
    while let Some(c) = chars.next() {
        let next = chars.peek().copied();
        if c == '_'
            && out.chars().any(|c| c != '_')
            && let Some(letter) = next.filter(char::is_ascii_alphabetic)
        {
            out.push(letter.to_ascii_uppercase());
            chars.next();
        } else {
            out.push(c);
        }
    }
    ident(&out)
}

/// The base package of MOD5; `canoa` when the options name none.
pub(crate) fn base(options: &EmitOptions) -> &str {
    if options.native.as_deref().is_none_or(str::is_empty) {
        "canoa"
    } else {
        options.native.as_deref().unwrap_or("canoa")
    }
}

/// The parts of the path of a module: `-` becomes `_` (MOD5), with the name space of a conformance case first
/// (TEST1).
fn path_parts<'a>(module: &'a str, options: &'a EmitOptions) -> impl Iterator<Item = String> + 'a {
    options
        .namespace
        .iter()
        .flat_map(|space| space.split('/'))
        .chain(module.split('/'))
        .map(|part| part.replace('-', "_"))
}

/// The package of a module: `<base>.<path>` (MOD5), with a keyword in backticks.
pub(crate) fn package(module: &str, options: &EmitOptions) -> String {
    let mut out = base(options).to_owned();
    for part in path_parts(module, options) {
        out.push('.');
        out.push_str(&ident(&part));
    }
    out
}

/// The path `<module>.kt`, relative to the output folder (TGT5).
pub(crate) fn file_path(module: &str, options: &EmitOptions) -> String {
    let parts: Vec<String> = path_parts(module, options).collect();
    format!("{}.kt", parts.join("/"))
}

/// A Kotlin string literal of `text` (numbers-and-text, section 8.3).
pub(crate) fn string_literal(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '$' => out.push_str("\\$"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0'..='\u{1f}' | '\u{7f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => {
                write!(out, "\\u{:04x}", u32::from(c)).expect("a write into a String");
            }
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_keyword_takes_backticks() {
        assert_eq!(ident("in"), "`in`");
        assert_eq!(ident("value"), "value");
        assert_eq!(spell(&Name::User("when".into())), "`when`");
        assert_eq!(raw(&Name::User("when".into())), "when");
    }

    #[test]
    fn made_names_keep_their_numbers() {
        let temp = |prefix| raw(&Name::Temp { prefix, n: 3 });
        let all = [
            TempPrefix::T,
            TempPrefix::B,
            TempPrefix::S,
            TempPrefix::I,
            TempPrefix::W,
        ]
        .map(temp);
        assert_eq!(all, ["cn_t3", "cn_b3", "cn_s3", "cn_i3", "cn_w3"]);
        assert_eq!(spell(&Name::Label(12)), "cn_l12");
    }

    #[test]
    fn camel_case_joins_the_words() {
        let cases = [
            ("add_todo", "addTodo"),
            ("addTodo", "addTodo"),
            ("parse_json_v2", "parseJsonV2"),
            ("_hidden", "_hidden"),
            ("__a_b", "__aB"),
            ("v_2", "v_2"),
            ("a__b", "a_B"),
            ("trailing_", "trailing_"),
            ("is", "`is`"),
            ("caf\u{e9}_au", "caf\u{e9}Au"),
        ];
        for (name, native) in cases {
            assert_eq!(camel(name), native, "{name}");
        }
    }

    #[test]
    fn a_module_maps_to_a_package_and_a_file() {
        let mut options = EmitOptions::default();
        assert_eq!(package("app/todo-list", &options), "canoa.app.todo_list");
        assert_eq!(file_path("app/todo-list", &options), "app/todo_list.kt");
        assert_eq!(package("in/fun", &options), "canoa.`in`.`fun`");
        options.native = Some("org.example".into());
        options.namespace = Some("c0042".into());
        assert_eq!(package("main", &options), "org.example.c0042.main");
        assert_eq!(file_path("main", &options), "c0042/main.kt");
        assert_eq!(base(&options), "org.example");
    }

    #[test]
    fn a_string_literal_escapes_by_section_8_3() {
        let text =
            "a\"b\\c$d\ne\rf\tg\u{0}\u{1f}\u{7f}\u{202a}\u{202e}\u{2066}\u{2069}\u{e9}\u{1f600}'`";
        let expected = [
            "\"a\\\"b\\\\c\\$d\\ne\\rf\\tg",
            &["0000", "001f", "007f", "202a", "202e", "2066", "2069"]
                .map(|hex| format!("\\u{hex}"))
                .concat(),
            "\u{e9}\u{1f600}'`\"",
        ]
        .concat();
        assert_eq!(string_literal(text), expected);
        assert_eq!(string_literal(""), "\"\"");
    }
}

#[cfg(test)]
mod fixed_name_tests {
    #[test]
    fn user_names_cannot_hide_native_helpers() {
        for name in ["Math", "String", "run", "List", "java"] {
            assert_eq!(
                super::spell(&canoa_ir::Name::User(name.into())),
                format!("cn_{name}")
            );
        }
    }
}
