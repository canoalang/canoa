//! The sources of the classes of Kotlin: `src.zip` of the JDK, the stubs of the Android SDK, and the `-sources.jar`
//! that Gradle keeps for a dependency. A file of an archive is written to a cache folder, so an editor can open it.
use super::java::file_of;
use super::scan::Scan;
use super::*;

/// The class file that declares a name.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct NativeClass {
    pub(super) archive: PathBuf,
    /// `java/util/Map$Entry`.
    pub(super) name: String,
    /// The name of the source file, when the class file says it.
    pub(super) file: String,
}

/// The place of a name in the source of its class. `member` is its name in the class file.
pub(super) fn place(class: &NativeClass, member: &str, name: &NativeName) -> Option<NativePlace> {
    let (package, own) = class.name.rsplit_once('/').unwrap_or(("", &class.name));
    let file = if class.file.is_empty() {
        format!("{}.java", own.split('$').next().unwrap_or(own))
    } else {
        class.file.clone()
    };
    let (path, text) = archives(&class.archive)
        .into_iter()
        .find_map(|archive| extracted(&archive, package, &file))?;
    place_in(class, member, name, &path, &text)
}

fn place_in(
    class: &NativeClass,
    member: &str,
    name: &NativeName,
    path: &Path,
    text: &str,
) -> Option<NativePlace> {
    let (_, own) = class.name.rsplit_once('/').unwrap_or(("", &class.name));
    let mut types: Vec<_> = own.split('$').collect();
    if name.kind == NativeKind::Type && types.last() != Some(&&*name.name) {
        types.push(&name.name);
    }
    let scan = Scan::of(text, path);
    let java = path.extension().is_some_and(|kind| kind == "java");
    let (mut from, mut to, mut found) = (0, scan.len(), None);
    for name in types {
        let words = [
            "class",
            "interface",
            "enum",
            "record",
            "object",
            "typealias",
        ];
        let Some(at) = (from..to)
            .find(|at| scan.word(*at) == name && *at > 0 && words.contains(&scan.word(at - 1)))
        else {
            // The class of the functions of a file has no declaration, and neither has a companion with no name.
            continue;
        };
        found = Some(at);
        let mut open = at;
        while open < to && !scan.is(open, b'{') && !scan.is(open, b';') {
            open = scan.skip(open);
        }
        if scan.is(open, b'{') {
            (from, to) = (open + 1, scan.close(open));
        }
    }
    if name.kind != NativeKind::Type {
        let find = |from, to| {
            [member, &name.name]
                .into_iter()
                .find_map(|name| declared(&scan, from, to, name, java))
        };
        found = find(from, to).or(found);
    }
    let at = found?;
    scan.place(first(&scan, at, java), at)
}

/// The token of the name of a member that the tokens `at..to` declare, outside the bodies in it.
fn declared(scan: &Scan, mut at: usize, to: usize, name: &str, java: bool) -> Option<usize> {
    while at < to {
        let word = scan.word(at);
        if java {
            let ends = b"(;=,".iter().any(|end| scan.is(at + 1, *end));
            if word == name && ends && !scan.is(at.wrapping_sub(1), b'@') {
                return Some(at);
            }
        } else if matches!(word, "fun" | "val" | "var") {
            // `fun <T> Iterable<T>.name(`, `val <T> List<T>.name: Int`.
            let ends: &[u8] = if word == "fun" { b"({=" } else { b":={" };
            let mut end = at + 1;
            while end < to && !ends.iter().any(|mark| scan.is(end, *mark)) {
                end += 1;
            }
            if scan.word(end - 1) == name {
                return Some(end - 1);
            }
        }
        at = scan.skip(at);
    }
    None
}

/// The first token of the declaration that names the token `at`.
fn first(scan: &Scan, at: usize, java: bool) -> usize {
    let mut first = at;
    if java {
        let ends = |at| b";{}".iter().any(|end| scan.is(at, *end));
        while first > 0 && !ends(first - 1) {
            first -= 1;
            // `@SuppressWarnings({"unchecked"})`.
            if scan.is(first, b')') {
                let open = (0..first)
                    .rev()
                    .find(|at| scan.is(*at, b'(') && scan.close(*at) == first);
                first = open.unwrap_or(first);
            }
        }
        return first;
    }
    loop {
        while first > 0 && !scan.starts_line(first) {
            first -= 1;
        }
        // The annotations and the modifiers can have lines of their own.
        let mut above = first.saturating_sub(1);
        while above > 0 && !scan.starts_line(above) {
            above -= 1;
        }
        let declares = (above..first).any(|at| {
            let words = [
                "fun",
                "val",
                "var",
                "class",
                "interface",
                "object",
                "typealias",
            ];
            words.contains(&scan.word(at))
        });
        let modifier = !scan.word(above).is_empty() || scan.is(above, b'@');
        if first == 0 || scan.gap(first).contains("/*") || declares || !modifier {
            return first;
        }
        first = above;
    }
}

/// The archives that can hold the sources of an archive of classes.
fn archives(classes: &Path) -> Vec<PathBuf> {
    let folder = classes.parent().unwrap_or(classes);
    let name =
        |path: Option<&std::ffi::OsStr>| path.and_then(|name| name.to_str()).map(String::from);
    let found = match name(classes.file_name()).as_deref() {
        Some("ct.sym") => vec![folder.join("src.zip"), folder.with_file_name("src.zip")],
        Some("android.jar") => vec![folder.join("android-stubs-src.jar")],
        _ => {
            // Gradle keeps each file of a version in a folder of its own.
            let sources = format!(
                "{}-sources.jar",
                name(classes.file_stem()).unwrap_or_default()
            );
            let beside = entries(folder.parent().unwrap_or(folder)).into_iter();
            let beside = beside.map(|(_, folder)| folder.join(&sources));
            std::iter::once(folder.join(&sources))
                .chain(beside)
                .collect()
        }
    };
    found.into_iter().filter(|path| path.is_file()).collect()
}

/// The source file `file` of a package in an archive, and its copy in the cache folder.
fn extracted(archive: &Path, package: &str, file: &str) -> Option<(PathBuf, String)> {
    let (entry, bytes) = file_of(archive, package, file)?;
    let text = String::from_utf8(bytes).ok()?.replace("\r\n", "\n");
    // A name in an archive must not leave the folder.
    let inside = Path::new(&entry);
    let normal = |part| matches!(part, std::path::Component::Normal(_));
    if !inside.components().all(normal) {
        return None;
    }
    let cache = if cfg!(windows) {
        user_folder("LOCALAPPDATA", "AppData/Local")
    } else if cfg!(target_os = "macos") {
        user_folder("XDG_CACHE_HOME", "Library/Caches")
    } else {
        user_folder("XDG_CACHE_HOME", ".cache")
    };
    use std::hash::{Hash, Hasher};
    let mut hasher = std::hash::DefaultHasher::new();
    archive.hash(&mut hasher);
    let folder = format!("canoa/sources/{:016x}", hasher.finish());
    let path = cache?.join(folder).join(inside);
    std::fs::create_dir_all(path.parent()?).ok()?;
    crate::write_if_changed(&path, text.as_bytes()).ok()?;
    Some((path, text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_has_a_place_in_the_source_of_its_class() {
        let java = "package a.b;\n/** Outer. */\n@Note({\"x\"})\npublic class Outer {\n  /** Uses {@code size}. */\n  @Deprecated\n  public <T> int size(int size) { size(1); return 0; }\n  int other() { return size(2); }\n  /** In. */\n  interface In { void size(); }\n}\n";
        let kotlin = "package a.b\n\n/** One. */\npublic val one: Int = 1\nfun two() {}\n/** All. */\n@Note(\"x\")\npublic inline fun <T> Iterable<T>.sumOf(by: (T) -> Int): Int { val sum = 0; return sum }\nval <T> List<T>.last: Int get() = 0\n";
        let text = |source: &str, class: &str, member: &str, name: &str, kind| {
            let file = if source == java {
                "Outer.java"
            } else {
                "Text.kt"
            };
            let class = NativeClass {
                name: class.into(),
                file: file.into(),
                ..Default::default()
            };
            let name = NativeName::new(name, kind);
            let place = place_in(&class, member, &name, Path::new(file), source)?;
            // The comment is in front of the declaration.
            let above = source[..place.start as usize].trim_end();
            let doc = above
                .ends_with("*/")
                .then(|| &above[above.rfind("/**").unwrap()..]);
            let line = source[..place.name.0 as usize].matches('\n').count();
            Some((line, doc.unwrap_or_default().to_string()))
        };
        use NativeKind::{Field, Function, Type};
        for (source, class, member, name, kind, line, doc) in [
            (
                java,
                "a/b/Outer",
                "Outer",
                "Outer",
                Type,
                3,
                "/** Outer. */",
            ),
            (
                java,
                "a/b/Outer",
                "size",
                "size",
                Function,
                6,
                "/** Uses {@code size}. */",
            ),
            (java, "a/b/Outer$In", "size", "size", Function, 9, ""),
            (java, "a/b/Outer$In", "In", "In", Type, 9, "/** In. */"),
            // A member that the source does not have gives its type.
            (
                java,
                "a/b/Outer",
                "none",
                "none",
                Function,
                3,
                "/** Outer. */",
            ),
            (
                kotlin,
                "a/b/TextKt",
                "getOne",
                "one",
                Field,
                3,
                "/** One. */",
            ),
            (kotlin, "a/b/TextKt", "two", "two", Function, 4, ""),
            (
                kotlin,
                "a/b/TextKt",
                "sumOfInt",
                "sumOf",
                Function,
                7,
                "/** All. */",
            ),
            (kotlin, "a/b/TextKt", "getLast", "last", Field, 8, ""),
        ] {
            assert_eq!(
                text(source, class, member, name, kind),
                Some((line, doc.into())),
                "{name}"
            );
        }
        assert_eq!(text(kotlin, "a/b/TextKt", "none", "none", Function), None);
    }

    #[test]
    fn a_source_is_found_in_the_archive_beside_the_classes() {
        let folder = std::env::temp_dir().join(format!("canoa-sources-{}", std::process::id()));
        let (classes, sources) = (
            folder.join("1/lib-1.jar"),
            folder.join("2/lib-1-sources.jar"),
        );
        for path in [&classes, &sources] {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        }
        std::fs::write(&classes, b"").unwrap();
        let zip = super::super::java::tests::zip;
        let entries: [(&str, &[u8]); 3] = [
            ("commonMain/other/Text.kt", b"package other\n"),
            ("commonMain/generated/Text.kt", b"// c\npackage a.b\n"),
            ("java.base/a/b/Map.java", b"package a.b;\n"),
        ];
        std::fs::write(&sources, zip(&entries)).unwrap();
        assert_eq!(archives(&classes), [&*sources]);
        let found = |package, file| file_of(&sources, package, file).map(|(name, _)| name);
        assert_eq!(
            found("a/b", "Text.kt").as_deref(),
            Some("commonMain/generated/Text.kt")
        );
        assert_eq!(
            found("a/b", "Map.java").as_deref(),
            Some("java.base/a/b/Map.java")
        );
        assert_eq!(found("a/c", "Map.java"), None);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
