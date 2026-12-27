//! The sources of the classes of Kotlin: `src.zip` of the JDK, the stubs of the Android SDK, and the `-sources.jar`
//! that Gradle keeps for a dependency. A file of an archive is written to a cache folder, so an editor can open it.
use super::java::files_of;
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
    // `use` of `kotlin` has its class in the folder `kotlin/jdk7`.
    let end = JDK.iter().find_map(|end| package.strip_suffix(end));
    let package = end.map_or(package, |package| package.trim_end_matches('/'));
    let file = if class.file.is_empty() {
        format!("{}.java", own.split('$').next().unwrap_or(own))
    } else {
        class.file.clone()
    };
    let mut other = None;
    for archive in archives(&class.archive) {
        for (entry, text) in files_of(&archive, package, &file).unwrap_or_default() {
            let Some(path) = copy_path(&archive, &entry) else {
                continue;
            };
            let Some((place, exact)) = place_in(class, member, name, &path, &text) else {
                continue;
            };
            if exact {
                return copy(&path, &text).then_some(place);
            }
            other = other.or(Some((place, path, text)));
        }
    }
    let (place, path, text) = other?;
    copy(&path, &text).then_some(place)
}

/// The declarations of a class: its head, its members, and those of its companion object. The functions of a file have
/// no head.
pub(super) struct Outline {
    /// `java/util/Map$Entry`.
    pub class: String,
    /// `companion object`, with its name.
    pub object: String,
    pub head: Option<String>,
    pub members: Vec<NativeName>,
    pub companion: Vec<NativeName>,
}

/// The class whose outline has a class: `BuildersKt` for its part `BuildersKt__LaunchKt`, and that of a companion object.
pub(super) fn whole(class: &str) -> &str {
    let own = class.trim_end_matches("$Companion");
    let short = own.rfind('/').map_or(0, |at| at + 1);
    match own[short..]
        .find("__")
        .filter(|at| *at > 0 && own.ends_with("Kt"))
    {
        Some(at) => &own[..short + at],
        None => own,
    }
}

/// Writes the declarations of a class to the cache folder, and gives the place of a name in them.
pub(super) fn outline(
    class: &NativeClass,
    outline: &Outline,
    name: &NativeName,
) -> Option<NativePlace> {
    let (text, at) = outline_text(class, outline, name)?;
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let length = text[at..].find(|c| !word(c)).unwrap_or(0);
    let own = &*outline.class;
    let path = copy_path(&class.archive, &format!("{}.kt", own.replace('$', ".")))?;
    let start = u32::try_from(at).ok()?;
    copy(&path, &text).then(|| NativePlace {
        file: path.into(),
        name: (start, start + length as u32),
        start: 0,
    })
}

/// The text of the declarations, and the offset of the name in it.
fn outline_text(
    class: &NativeClass,
    outline: &Outline,
    name: &NativeName,
) -> Option<(String, usize)> {
    let own = &*outline.class;
    let (package, short) = own.rsplit_once('/').unwrap_or(("", own));
    let archive = class.archive.file_name()?.to_string_lossy();
    let mut text = format!(
        "// Canoa wrote these declarations from {archive}: this computer does not have the source of the library.\n"
    );
    if !package.is_empty() {
        text.push_str(&format!("package {}\n", package.replace('/', ".")));
    }
    text.push('\n');
    let (mut exact, mut near) = (None, None);
    let mut write = |text: &mut String, indent: &str, one: &NativeName| {
        let detail = one.detail.as_deref().unwrap_or(&one.name);
        let known = ["fun ", "suspend ", "val ", "var ", "typealias "];
        let known = known.iter().any(|word| detail.starts_with(word));
        let line = format!("{indent}{}{detail}\n", if known { "" } else { "val " });
        if one.name == name.name {
            let ends =
                |end: usize| !line[end..].starts_with(|c: char| c.is_alphanumeric() || c == '_');
            let mut places = line.match_indices(&*one.name).map(|(at, _)| at);
            let at =
                places.find(|at| line[..*at].ends_with([' ', '.']) && ends(at + one.name.len()));
            let place = at.map(|at| text.len() + at);
            near = near.or(place);
            if one.detail == name.detail {
                exact = exact.or(place);
            }
        }
        text.push_str(&line);
    };
    let mut of_type = None;
    let indent = if let Some(head) = &outline.head {
        let last = short.rsplit('$').next().unwrap_or(short);
        of_type = Some(text.len() + head.len() - last.len());
        text.push_str(&format!("{head} {{\n"));
        "    "
    } else {
        ""
    };
    for one in &outline.members {
        write(&mut text, indent, one);
    }
    if !outline.companion.is_empty() {
        text.push_str("\n    ");
        if class.name != outline.class
            || outline.object.ends_with(&format!(" {}", name.name))
            || name.name == "Companion"
        {
            of_type = Some(text.len());
        }
        text.push_str(&format!("{} {{\n", outline.object));
        for one in &outline.companion {
            write(&mut text, "        ", one);
        }
        text.push_str("    }\n");
    }
    if outline.head.is_some() {
        text.push_str("}\n");
    }
    let at = match name.kind {
        NativeKind::Type => of_type.or(exact).or(near)?,
        _ => exact.or(near).or(of_type)?,
    };
    Some((text, at))
}

/// The place in the text of one file, and whether it is the name and not only the type that holds it.
fn place_in(
    class: &NativeClass,
    member: &str,
    name: &NativeName,
    path: &Path,
    text: &str,
) -> Option<(NativePlace, bool)> {
    let (_, own) = class.name.rsplit_once('/').unwrap_or(("", &class.name));
    let mut types: Vec<_> = own.split('$').collect();
    if name.kind == NativeKind::Type && types.last() != Some(&&*name.name) {
        types.push(&name.name);
    }
    let scan = Scan::of(text, path);
    let java = path.extension().is_some_and(|kind| kind == "java");
    let (mut from, mut to, mut found) = (0, scan.len(), None);
    // The head of the type, where a class of Kotlin can have properties.
    let mut head = 0..0;
    for name in types {
        let is_type = |at: &usize| {
            let words = [
                "class",
                "interface",
                "enum",
                "record",
                "object",
                "typealias",
            ];
            let before = scan.word(at.wrapping_sub(1));
            scan.word(*at) == name && words.contains(&before)
                || name == "Companion" && scan.word(*at) == "object" && before == "companion"
        };
        // Not a type inside another one, which can have the same name.
        let mut level = std::iter::successors(Some(from), |at| Some(scan.skip(*at)));
        let Some(at) = level.by_ref().take_while(|at| *at < to).find(is_type) else {
            // The class of the functions of a file has no declaration.
            continue;
        };
        found = Some(at);
        let mut open = at + 1;
        // A class of Kotlin can have no body, and then the next declaration follows.
        let declares = |at| {
            let words = [
                "class",
                "fun",
                "val",
                "var",
                "interface",
                "object",
                "typealias",
            ];
            !java && words.contains(&scan.word(at))
        };
        while open < to && !scan.is(open, b'{') && !scan.is(open, b';') && !declares(open) {
            open = scan.skip(open);
        }
        head = at..open.min(to);
        (from, to) = if open < to && scan.is(open, b'{') {
            (open + 1, scan.close(open))
        } else {
            (open, open)
        };
    }
    let place = |at: usize| scan.place(first(&scan, at, java), at);
    if name.kind == NativeKind::Type {
        return Some((place(found?)?, true));
    }
    let names = [member, &name.name];
    let of = name.receiver.as_ref();
    let of = of.and_then(|ty| ty.rsplit(['/', '$']).next());
    // `Iterable<Int>.sum` is another function than `Iterable<Byte>.sum`.
    let items = name.arguments.iter();
    let items = items.filter_map(|item| item.trim_end_matches('?').rsplit(['/', '$']).next());
    let items: Vec<_> = items.filter(|item| !item.is_empty()).collect();
    let own = names
        .into_iter()
        .find_map(|one| declared(&scan, from, to, one, of, &items, java));
    let own = own.or_else(|| {
        head.into_iter().find(|at| {
            matches!(scan.word(at.wrapping_sub(1)), "val" | "var")
                && names.contains(&scan.word(*at))
        })
    });
    let own = own.or_else(|| {
        if java {
            return None;
        }
        let level = || {
            std::iter::successors(Some(from), |at| Some(scan.skip(*at))).take_while(|at| *at < to)
        };
        // A constant of an enum, or one of the companion object, whose field is in the outer class.
        let is_enum = found.is_some_and(|at| at > 1 && scan.word(at - 2) == "enum");
        let constant = level().find(|at| {
            is_enum
                && names.contains(&scan.word(*at))
                && (scan.starts_line(*at) || b"{,)".iter().any(|mark| scan.is(at - 1, *mark)))
        });
        constant.or_else(|| {
            let companion = level().find(|at| scan.word(*at) == "companion")?;
            // `companion object` can have no body.
            let ends = |at: &usize| {
                let words = [
                    "class",
                    "fun",
                    "val",
                    "var",
                    "interface",
                    "object",
                    "typealias",
                ];
                scan.is(*at, b';') || words.contains(&scan.word(*at))
            };
            let mut head = (companion + 2..to).take_while(|at| !ends(at));
            let open = head.find(|at| scan.is(*at, b'{'))?;
            let mut names = names.into_iter();
            names.find_map(|one| declared(&scan, open + 1, scan.close(open), one, None, &[], java))
        })
    });
    match own {
        Some(at) => {
            // The extension `Collection<T>.containsAll` is not the member of `Collection`.
            let extension = !java && at > 0 && scan.is(at - 1, b'.');
            Some((place(at)?, extension == name.receiver.is_some()))
        }
        // The comment of the type says nothing about the member.
        None => {
            let place = place(found?)?;
            Some((NativePlace { start: 0, ..place }, false))
        }
    }
}

/// The token of the name of a member that the tokens `at..to` declare, outside the bodies in it. `of`: the type that an
/// extension has; another one with the name counts when none is like it.
fn declared(
    scan: &Scan,
    mut at: usize,
    to: usize,
    name: &str,
    of: Option<&str>,
    items: &[&str],
    java: bool,
) -> Option<usize> {
    let (mut near, mut other) = (None, None);
    while at < to {
        let word = scan.word(at);
        if java {
            // The value of a field can call a method with this name.
            if scan.is(at, b'=') {
                while at < to && !scan.is(at, b';') && !scan.is(at, b',') {
                    at = scan.skip(at);
                }
                continue;
            }
            let ends = b"(;=,".iter().any(|end| scan.is(at + 1, *end));
            if word == name && ends && !scan.is(at.wrapping_sub(1), b'@') {
                // `ArrayList` has a private `add` before the one that a program calls.
                if !(first(scan, at, java)..at).any(|at| scan.word(at) == "private") {
                    return Some(at);
                }
                near = near.or(Some(at));
            }
        } else if matches!(word, "fun" | "val" | "var") {
            // The head of a declaration is short.
            let to = to.min(at + 100);
            // `fun <T> Iterable<T>.name(, `val <T : Any> List<T>.name: Int`, `fun (() -> Unit).name(`.
            let mut end = at + 1;
            if scan.is(end, b'<') {
                let mut depth = 0;
                while end < to {
                    depth += i32::from(scan.is(end, b'<'));
                    depth -= i32::from(scan.is(end, b'>') && !scan.is(end - 1, b'-'));
                    end += 1;
                    if depth == 0 {
                        break;
                    }
                }
            }
            if scan.is(end, b'(') {
                end = scan.skip(end);
            }
            let ends: &[u8] = if word == "fun" { b"({=" } else { b":={" };
            while end < to && !ends.iter().any(|mark| scan.is(end, *mark)) {
                end += 1;
            }
            if scan.word(end - 1) == name {
                let dot = scan.is(end - 2, b'.');
                let words = (at + 1..end - 1).map(|at| scan.word(at));
                let words: Vec<_> = words.collect();
                // The receiver of `fun <T> T.run()` is any value.
                let short = scan.word(end - 3);
                let any = short.len() == 1 && short.starts_with(|c: char| c.is_uppercase());
                let like = match of {
                    Some("Any" | "Comparable") if dot && any => true,
                    Some(of) => {
                        dot && words.contains(&of) && items.iter().all(|item| words.contains(item))
                    }
                    None => !dot,
                };
                // A deprecated declaration can stand before the one with the same name.
                let head = first(scan, end - 1, java)..at;
                let old = head.into_iter().any(|at| scan.word(at) == "Deprecated");
                if like && !old {
                    return Some(end - 1);
                }
                if dot == of.is_some() {
                    near = near.or(Some(end - 1));
                }
                other = other.or(Some(end - 1));
            }
        }
        at = scan.skip(at);
    }
    near.or(other)
}

/// The first token of the declaration that names the token `at`.
fn first(scan: &Scan, at: usize, java: bool) -> usize {
    let mut first = at;
    if java {
        // `@SuppressWarnings({"unchecked"})` has braces in its brackets.
        let mut depth = 0;
        while first > 0 {
            depth += i32::from(scan.is(first - 1, b')'));
            depth -= i32::from(scan.is(first - 1, b'('));
            if depth < 0 || depth == 0 && b";{}".iter().any(|end| scan.is(first - 1, *end)) {
                break;
            }
            first -= 1;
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
            let mut found: Vec<_> = std::iter::once(folder.join(&sources))
                .chain(beside)
                .collect();
            if sources.starts_with("kotlin-stdlib-") {
                found.extend(libraries());
            }
            found
        }
    };
    found.into_iter().filter(|path| path.is_file()).collect()
}

/// The sources of the Kotlin library that a compiler of Kotlin has: the one of the user, and that of an IDE.
fn libraries() -> impl Iterator<Item = PathBuf> {
    let home = std::env::home_dir().unwrap_or_default();
    let name = if cfg!(windows) {
        "kotlinc.bat"
    } else {
        "kotlinc"
    };
    let paths = std::env::var_os("PATH").unwrap_or_default();
    let compilers: Vec<_> = std::env::split_paths(&paths)
        .filter_map(|folder| std::fs::canonicalize(folder.join(name)).ok())
        .filter_map(|path| Some(path.parent()?.parent()?.to_path_buf()))
        .chain([home.join(".sdkman/candidates/kotlin/current")])
        .collect();
    let programs = [
        home.join(".local/share/JetBrains/Toolbox/apps"),
        home.join("AppData/Local/Programs"),
        home.join("Applications"),
        "/Applications".into(),
        "/opt".into(),
        "C:\\Program Files\\JetBrains".into(),
    ];
    let programs = programs.into_iter().flat_map(|folder| entries(&folder));
    let programs = programs.flat_map(|(_, program)| {
        ["plugins", "Contents/plugins"].map(|plugins| program.join(plugins).join("Kotlin/kotlinc"))
    });
    let compilers = compilers.into_iter().chain(programs);
    compilers.map(|compiler| compiler.join("lib/kotlin-stdlib-sources.jar"))
}

/// The path of the copy of a file of an archive.
fn copy_path(archive: &Path, entry: &str) -> Option<PathBuf> {
    // A name in an archive must not leave the folder.
    let inside = Path::new(entry);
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
    Some(cache?.join(folder).join(inside))
}

fn copy(path: &Path, text: &str) -> bool {
    let folder = path.parent().map(std::fs::create_dir_all);
    folder.is_some_and(|made| made.is_ok())
        && crate::write_if_changed(path, text.as_bytes()).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_has_a_place_in_the_source_of_its_class() {
        let java = "package a.b;\n/** Outer. */\n@Note({\"x\"})\npublic class Outer {\n  int c = size(4); /* a/* */   /** Uses {@code size}. */\n  @Deprecated\n  public <T> int size(int size) { size(1); return 0; }\n  int a = size(3), b;\n  private void put(int a) {}\n  void put() {}\n  /** In. */\n  interface In { void size(); }\n}\n";
        let kotlin = "package a.b\n\n/** One. */\npublic val one: Int = 1\nfun two() {}\n/** All. */\n@Note(\"x\")\npublic inline fun <T> Iterable<T>.sumOf(by: (T) -> Int): Int { val sum = 0; return sum }\nval <T> List<T>.last: Int get() = 0\n/** C. */\nclass A(val x: Int)\nclass B\n@Note\ninternal constructor(val z: Int) : C {\n  class D { companion object }; val y = 1\n  companion object {\n    const val MOST = 1; /** Of. */\n    fun of() {}\n  }\n}\nval <T : Any> T.kind: Int get() = 0\nfun <T> (suspend () -> T).start(a: Int) {}\nenum class E(val n: Int) {\n  /** U. */\n  UP(1), DOWN(2);\n}\nenum class F { ONE, TWO }\nclass G { companion object; class H { val go = 1 } }\n@Deprecated(\"x\")\nfun old(a: Int) {}\nfun old() {}\nfun <T> run(b: () -> T): T = b()\nfun <T, R> T.run(b: T.() -> R): R = b()\n";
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
            let (place, _) = place_in(&class, member, &name, Path::new(file), source)?;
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
            (java, "a/b/Outer$In", "size", "size", Function, 11, ""),
            (java, "a/b/Outer$In", "In", "In", Type, 11, "/** In. */"),
            // A member that the source does not have gives its type.
            (java, "a/b/Outer", "none", "none", Function, 3, ""),
            (java, "a/b/Outer", "b", "b", Field, 7, ""),
            (java, "a/b/Outer", "put", "put", Function, 9, ""),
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
            (kotlin, "a/b/A", "getX", "x", Field, 10, "/** C. */"),
            (kotlin, "a/b/A", "getY", "y", Field, 10, ""),
            (
                kotlin,
                "a/b/B$Companion",
                "of",
                "of",
                Function,
                17,
                "/** Of. */",
            ),
            (kotlin, "a/b/TextKt", "getKind", "kind", Field, 20, ""),
            (kotlin, "a/b/TextKt", "start", "start", Function, 21, ""),
            (kotlin, "a/b/B", "MOST", "MOST", Field, 16, ""),
            (kotlin, "a/b/E", "UP", "UP", Field, 24, "/** U. */"),
            (kotlin, "a/b/F", "ONE", "ONE", Field, 26, ""),
            (kotlin, "a/b/G", "go", "go", Field, 27, ""),
            (kotlin, "a/b/TextKt", "old", "old", Function, 30, ""),
            (kotlin, "a/b/TextKt", "run", "run", Function, 31, ""),
            (kotlin, "a/b/E", "DOWN", "DOWN", Field, 24, "/** U. */"),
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
    fn a_class_with_no_source_has_a_file_with_its_declarations() {
        let class = NativeClass {
            archive: std::env::temp_dir().join("canoa-outline/lib-1.jar"),
            name: "a/b/Map$Entry".into(),
            file: String::new(),
        };
        let one = |name: &str, detail: &str, kind| NativeName {
            detail: Some(detail.into()),
            ..NativeName::new(name, kind)
        };
        use NativeKind::{Field, Function, Type};
        let of = |name: &NativeName| {
            let outline = Outline {
                class: class.name.clone(),
                object: "companion object".into(),
                head: Some("interface Entry".into()),
                members: vec![
                    one("get", "fun get(target: Int): Int", Function),
                    one("get", "fun get(get: Long): Int", Function),
                ],
                companion: vec![one("LAST", "LAST: Int", Field)],
            };
            let place = outline_text(&class, &outline, name);
            let (text, at) = place.unwrap();
            let before = &text[..at];
            let line = before.rsplit('\n').next().unwrap().len();
            (before.matches('\n').count(), line, text)
        };
        let (line, column, text) = of(&one("get", "fun get(get: Long): Int", Function));
        assert_eq!((line, column), (5, 8));
        assert_eq!(
            text,
            "// Canoa wrote these declarations from lib-1.jar: this computer does not have the source of the library.\npackage a.b\n\ninterface Entry {\n    fun get(target: Int): Int\n    fun get(get: Long): Int\n\n    companion object {\n        val LAST: Int\n    }\n}\n"
        );
        let place = |name, detail, kind| {
            let (line, column, _) = of(&one(name, detail, kind));
            (line, column)
        };
        assert_eq!(place("Entry", "a.b.Map.Entry", Type), (3, 10));
        assert_eq!(place("LAST", "LAST: Int", Field), (8, 12));
        assert_eq!(place("Companion", "a.b.Map.Entry.Companion", Type), (7, 4));
        for (class, expected) in [
            ("a/AKt__BKt", "a/AKt"),
            ("a__b/A$Companion", "a__b/A"),
            ("a/A__B", "a/A__B"),
        ] {
            assert_eq!(whole(class), expected);
        }
        // A name that the outline does not have opens its class.
        assert_eq!(place("none", "fun none()", Function), (3, 10));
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
        let found = |package, file| {
            let files = files_of(&sources, package, file)?;
            files.into_iter().map(|(name, _)| name).next()
        };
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
