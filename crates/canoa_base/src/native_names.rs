//! Fixed native names shared by checking and printing (MOD5).

/// Swift names used by printed declarations and native entry files (target 3.4 L1).
pub const SWIFT_STANDARD_NAMES: &[&str] = &[
    "Any",
    "AnyObject",
    "Array",
    "Bool",
    "CaseIterable",
    "Character",
    "CommandLine",
    "Double",
    "Equatable",
    "Error",
    "Float",
    "Hashable",
    "Hasher",
    "Int",
    "Int8",
    "Int16",
    "Int32",
    "Int64",
    "MainActor",
    "Never",
    "Optional",
    "Protocol",
    "Result",
    "Sendable",
    "String",
    "Substring",
    "Swift",
    "Task",
    "Type",
    "UInt",
    "UInt8",
    "UInt16",
    "UInt32",
    "UInt64",
    "Unicode",
    "Void",
    "exit",
    "hashValue",
];

/// Swift names used by the shared runtime (target 3.4 L2).
pub const SWIFT_RUNTIME_NAMES: &[&str] = &[
    "Android",
    "ArraySlice",
    "CLOCK_MONOTONIC",
    "CLOCK_REALTIME",
    "CnResult",
    "CnVoid",
    "Darwin",
    "Glibc",
    "IteratorProtocol",
    "Musl",
    "ObjectIdentifier",
    "Self",
    "Sequence",
    "UTF8",
    "UnsafeBufferPointer",
    "UnsafeMutableBufferPointer",
    "UnsafeMutablePointer",
    "UnsafeMutableRawBufferPointer",
    "UnsafeRawBufferPointer",
    "UnsafeRawPointer",
    "_Concurrency",
    "clock_gettime",
    "clockid_t",
    "fatalError",
    "getenv",
    "isKnownUniquelyReferenced",
    "timespec",
    "withUnsafeMutableBytes",
];

/// The hard keywords of Kotlin 2.2, and the soft ones that start a longer type in the place of a type. A name that is
/// one of them is written in backticks (MOD5).
pub const KOTLIN_KEYWORDS: &[&str] = &[
    "as",
    "break",
    "class",
    "continue",
    "do",
    "dynamic",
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
    "suspend",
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

/// Kotlin names used by printed code and runtime (target 3.5).
pub const KOTLIN_STANDARD_NAMES: &[&str] = &[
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

/// Whether a member function of this name meets a member of `Any`, of `java.lang.Object` or, in an `enum class`, a
/// member or a static member of `java.lang.Enum` (target 5.4).
pub fn kotlin_member_reserved(name: &str, enum_class: bool) -> bool {
    matches!(
        name,
        "equals"
            | "finalize"
            | "getClass"
            | "hashCode"
            | "notify"
            | "notifyAll"
            | "toString"
            | "wait"
    ) || enum_class
        && matches!(
            name,
            "clone"
                | "compareTo"
                | "describeConstable"
                | "getDeclaringClass"
                | "name"
                | "ordinal"
                | "entries"
                | "valueOf"
                | "values"
        )
}

/// Whether a variant of this name meets the companion object of its type or, in an `enum class`, a member of
/// `java.lang.Enum` (target 5.2).
pub fn kotlin_variant_reserved(name: &str, enum_class: bool) -> bool {
    name == "Companion" || enum_class && matches!(name, "entries" | "name" | "ordinal")
}

/// MOD5 public function spelling shared by native printers and collision checking.
/// Underscores before ASCII letters become camel case; leading and numeric underscores stay.
pub fn native_camel_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut chars = name.chars().peekable();
    let mut word = false;
    while let Some(character) = chars.next() {
        if character == '_'
            && word
            && let Some(next) = chars.peek().copied().filter(char::is_ascii_alphabetic)
        {
            out.push(next.to_ascii_uppercase());
            chars.next();
        } else {
            out.push(character);
            word |= character != '_';
        }
    }
    out
}

/// MOD5 Rust public function spelling; an acronym stays one word (`isOK` is `is_ok`).
pub fn native_snake_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut chars = name.chars().peekable();
    let mut previous: Option<char> = None;
    while let Some(character) = chars.next() {
        if character.is_uppercase() {
            if previous.is_some_and(|prior| {
                prior != '_'
                    && (prior.is_lowercase()
                        || prior.is_numeric()
                        || (prior.is_uppercase()
                            && chars.peek().is_some_and(|next| next.is_lowercase())))
            }) {
                out.push('_');
            }
            out.extend(character.to_lowercase());
        } else {
            out.push(character);
        }
        previous = Some(character);
    }
    out
}

/// The native name of a `public` function, field or variable (MOD5).
pub fn native_member_name(name: &str, target: crate::Target) -> String {
    if target == crate::Target::Rust {
        native_snake_name(name)
    } else {
        native_camel_name(name)
    }
}

/// The file that `from "./changeAt"` of an `extern fn` names for a target, with the file name that the language uses:
/// `change_at.rs`, `ChangeAt.swift` and `ChangeAt.kt`. TypeScript has no one style, so it takes the written name (FFI2).
pub fn extern_file_name(path: &str, target: crate::Target) -> String {
    let (folder, name) = path.split_at(path.rfind('/').map_or(0, |at| at + 1));
    let name = match target {
        crate::Target::Ts => name.to_string(),
        crate::Target::Rust => native_snake_name(&name.replace(['-', ' '], "_")),
        crate::Target::Swift | crate::Target::Kotlin => name
            .split(['-', '_', ' '])
            .flat_map(|word| {
                let mut letters = word.chars();
                let first = letters.next().into_iter().flat_map(char::to_uppercase);
                first.chain(letters)
            })
            .collect(),
    };
    format!("{folder}{name}.{}", target.extension())
}

/// The one of `files` that the path of `extern_file_name` names: the file with that path, else the first file of the same
/// folder whose name differs only in upper case, `_`, `-` and spaces (FFI2).
pub fn find_extern_file<'a>(
    path: &str,
    files: impl IntoIterator<Item = &'a str>,
) -> Option<&'a str> {
    let plain = |path: &str| {
        let (folder, name) = path.split_at(path.rfind('/').map_or(0, |at| at + 1));
        let letters = name.chars().filter(|c| !matches!(c, '_' | '-' | ' '));
        format!(
            "{folder}{}",
            letters.flat_map(char::to_lowercase).collect::<String>()
        )
    };
    let wanted = plain(path);
    let mut other = None;
    for file in files {
        if file == path {
            return Some(file);
        }
        if other.is_none() && plain(file) == wanted {
            other = Some(file);
        }
    }
    other
}

/// The Rust name of a top-level `const` or `let`, in every visibility (CD-rust-3).
pub fn rust_state_name(name: &str) -> String {
    native_snake_name(name).to_uppercase()
}

/// The type and trait names of the Rust prelude that the generated code uses (MOD5).
pub const RUST_PRELUDE_TYPES: [&str; 20] = [
    "Option",
    "Result",
    "String",
    "Vec",
    "Box",
    "Clone",
    "Copy",
    "PartialEq",
    "Eq",
    "Fn",
    "FnMut",
    "FnOnce",
    "Drop",
    "Default",
    "Iterator",
    "IntoIterator",
    "ToString",
    "Send",
    "Sync",
    "Sized",
];

#[cfg(test)]
mod native_names_tests {
    use super::*;

    #[test]
    fn a_file_has_the_style_of_its_language() {
        use crate::Target;
        for (path, names) in [
            (
                "./file",
                ["./file.ts", "./file.rs", "./File.swift", "./File.kt"],
            ),
            (
                "../myApp/changeAt",
                [
                    "../myApp/changeAt.ts",
                    "../myApp/change_at.rs",
                    "../myApp/ChangeAt.swift",
                    "../myApp/ChangeAt.kt",
                ],
            ),
            (
                "./change-at",
                [
                    "./change-at.ts",
                    "./change_at.rs",
                    "./ChangeAt.swift",
                    "./ChangeAt.kt",
                ],
            ),
            (
                "./ChangeAt",
                [
                    "./ChangeAt.ts",
                    "./change_at.rs",
                    "./ChangeAt.swift",
                    "./ChangeAt.kt",
                ],
            ),
        ] {
            assert_eq!(
                Target::ALL.map(|target| super::extern_file_name(path, target)),
                names
            );
        }
    }

    #[test]
    fn a_file_is_found_in_any_spelling() {
        let names = [
            "changeAt",
            "ChangeAt",
            "change_at",
            "Change_at",
            "change-at",
            "change at",
            "CHANGEAT",
        ];
        for target in crate::Target::ALL {
            for written in names {
                let wanted = extern_file_name(&format!("a/{written}"), target);
                for name in names {
                    let file = format!("a/{name}.{}", target.extension());
                    let found = find_extern_file(&wanted, ["a/b.rs", "b/changeAt.rs", &file]);
                    assert_eq!(found, Some(&*file), "{wanted}");
                }
            }
        }
        let files = ["changeAt.rs", "change_at.rs"];
        assert_eq!(find_extern_file("change_at.rs", files), Some(files[1]));
        assert_eq!(find_extern_file("changeat.rs", files), Some(files[0]));
        assert_eq!(find_extern_file("change_at.kt", files), None);
    }

    #[test]
    fn public_names_keep_acronyms_and_underscore_boundaries_consistent() {
        for (source, camel, snake) in [
            ("add_todo", "addTodo", "add_todo"),
            ("_x", "_x", "_x"),
            ("v_2", "v_2", "v_2"),
            ("x_", "x_", "x_"),
            ("a__b", "a_B", "a__b"),
            ("isOK", "isOK", "is_ok"),
            ("isOk", "isOk", "is_ok"),
            ("URLPath", "URLPath", "url_path"),
        ] {
            assert_eq!(native_camel_name(source), camel);
            assert_eq!(native_snake_name(source), snake);
        }
    }
}
