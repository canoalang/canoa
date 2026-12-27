//! The modules of Swift: those of the toolchain and of the Apple SDKs, from their interface files, and the source of the
//! packages that SwiftPM checked out.
use super::scan::{Scan, one_line};
use super::*;

/// A public declaration at the top level, or a member of a type.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Item {
    name: NativeName,
    /// The type that holds the member; empty at the top level.
    of: String,
    /// A member of the type itself: `static`, `class`, `init` or a case.
    on_type: bool,
}

const TYPES: [&str; 6] = ["struct", "class", "enum", "protocol", "actor", "typealias"];

/// The public declarations of a source or interface file.
fn parse(text: &str, path: &Path) -> Vec<Item> {
    let scan = Scan::of(text, path);
    let mut found = Vec::new();
    block(&scan, 0, scan.len(), "", false, &mut found);
    found
}

/// `open`: a declaration with no `public` is public too, as in a public extension and in a protocol.
fn block(scan: &Scan, mut at: usize, end: usize, of: &str, open: bool, found: &mut Vec<Item>) {
    let (mut public, mut hidden, mut on_type) = (false, false, false);
    let mut first = at;
    while at < end {
        let word = scan.word(at);
        match word {
            "public" | "open" if !scan.is(at + 1, b'(') => public = true,
            "private" | "fileprivate" | "internal" | "package" if !scan.is(at + 1, b'(') => {
                hidden = true
            }
            "static" => on_type = true,
            // `class func` is a member of the type.
            "class"
                if matches!(
                    scan.word(at + 1),
                    "func" | "var" | "subscript" | "final" | "override"
                ) =>
            {
                on_type = true
            }
            "func" | "var" | "let" | "case" | "init" | "extension" | "import" | "subscript"
            | "deinit" | "macro" | "associatedtype" | "operator" | "struct" | "class" | "enum"
            | "protocol" | "actor" | "typealias"
                if !scan.is(at.wrapping_sub(1), b'.') =>
            {
                // The declaration ends at its body, or at the end of its line outside brackets.
                let mut stop = at + 1;
                while stop < end
                    && !scan.is(stop, b'{')
                    && !scan.is(stop, b';')
                    && !(scan.starts_line(stop) && ends(scan, stop))
                {
                    stop = scan.skip(stop);
                }
                let body = scan.is(stop, b'{').then(|| (stop + 1, scan.close(stop)));
                let shown = !hidden && (public || open || word == "case" && !of.is_empty());
                let name = scan.word(at + 1);
                // Interface files write `Swift::Int`.
                let head = || {
                    let head = scan.head(at, stop);
                    Some(head.replace("Swift::", "").replace("Swift.", ""))
                };
                let mut add = |name: &str, token, kind, on_type| {
                    if shown && !name.is_empty() && !name.starts_with('_') {
                        found.push(Item {
                            name: NativeName {
                                name: name.into(),
                                kind,
                                detail: head(),
                                place: scan.place(first, token),
                                more: Vec::new(),
                                class: None,
                                receiver: None,
                                arguments: Vec::new(),
                            },
                            of: of.into(),
                            on_type,
                        });
                    }
                };
                match word {
                    "func" => add(name, at + 1, NativeKind::Function, on_type),
                    "macro" => add(name, at + 1, NativeKind::Function, true),
                    "var" | "let" => {
                        let kind = if of.is_empty() || on_type {
                            NativeKind::Value
                        } else {
                            NativeKind::Field
                        };
                        add(name, at + 1, kind, on_type);
                    }
                    "init" => add("init", at, NativeKind::Function, true),
                    "case" if !of.is_empty() => {
                        let mut from = at + 1;
                        while from < stop {
                            add(scan.word(from), from, NativeKind::Variant, true);
                            while from < stop && !scan.is(from, b',') {
                                from = scan.skip(from);
                            }
                            from += 1;
                        }
                    }
                    "extension" => {
                        if let Some((from, to)) = body {
                            // `extension Swift.String` and `extension Swift::String`: the last name before the constraints.
                            let mut name = at + 1;
                            while scan.is(name + 1, b'.')
                                || scan.is(name + 1, b':') && scan.is(name + 2, b':')
                            {
                                name += if scan.is(name + 1, b'.') { 2 } else { 3 };
                            }
                            block(scan, from, to, scan.word(name), public, found);
                        }
                    }
                    _ if TYPES.contains(&word) => {
                        add(name, at + 1, NativeKind::Type, true);
                        if let Some((from, to)) = body.filter(|_| shown) {
                            block(scan, from, to, name, word == "protocol", found);
                        }
                    }
                    _ => {}
                }
                at = if body.is_some() {
                    scan.skip(stop)
                } else {
                    stop
                };
                (public, hidden, on_type) = (false, false, false);
                first = at;
                continue;
            }
            _ => {}
        }
        // `#if` and its end stand on lines of their own.
        if scan.is(at, b'#') && matches!(scan.word(at + 1), "if" | "elseif" | "else" | "endif") {
            at += 1;
            while at < end && !scan.starts_line(at) {
                at += 1;
            }
            continue;
        }
        at = scan.skip(at);
    }
}

/// Whether a line that starts at this token starts a new declaration.
fn ends(scan: &Scan, at: usize) -> bool {
    !(scan.is(at, b'-')
        || scan.is(at, b'.')
        || scan.is(at, b',')
        || scan.is(at, b':')
        || scan.is(at, b'=')
        || scan.is(at, b'&'))
        && scan.word(at) != "where"
}

/// The folders that hold `<module>.swiftmodule`.
fn module_folders() -> Vec<PathBuf> {
    let home = std::env::home_dir().unwrap_or_default();
    let mut found = Vec::new();
    let mut usr = Vec::new();
    for folder in [
        home.join(".local/share/swiftly/toolchains"),
        home.join("Library/Developer/Toolchains"),
        "/Library/Developer/Toolchains".into(),
    ] {
        let mut toolchains = entries(&folder);
        toolchains.sort_by_cached_key(|(name, _)| version_key(name));
        usr.extend(
            toolchains
                .into_iter()
                .rev()
                .map(|(_, path)| path.join("usr")),
        );
    }
    usr.extend(["/usr", "/usr/share/swift/usr", "/opt/swift/usr"].map(PathBuf::from));
    let system = if cfg!(target_os = "macos") {
        "macosx"
    } else if cfg!(windows) {
        "windows"
    } else {
        "linux"
    };
    if let Some(own) = usr
        .into_iter()
        .map(|usr| usr.join("lib/swift").join(system))
        .find(|dir| dir.is_dir())
    {
        found.push(own);
    }
    let developer = std::env::var_os("DEVELOPER_DIR").map_or(
        "/Applications/Xcode.app/Contents/Developer".into(),
        PathBuf::from,
    );
    let mut sdks: Vec<_> = ["iPhoneOS", "MacOSX"]
        .map(|name| {
            developer.join(format!(
                "Platforms/{name}.platform/Developer/SDKs/{name}.sdk"
            ))
        })
        .into();
    sdks.push("/Library/Developer/CommandLineTools/SDKs/MacOSX.sdk".into());
    for sdk in sdks.into_iter().filter(|sdk| sdk.is_dir()) {
        found.push(sdk.join("usr/lib/swift"));
        found.push(sdk.join("System/Library/Frameworks"));
    }
    found
}

/// The nearest folder with a `Package.swift`.
fn package(root: &Path) -> Option<PathBuf> {
    nearest(root, &["Package.swift"])?
        .0
        .parent()
        .map(Path::to_path_buf)
}

/// The source folder of each module of the package and of the packages that it uses.
fn sources(root: &Path) -> Vec<(String, PathBuf)> {
    let Some(own) = package(root) else {
        return Vec::new();
    };
    let checkouts = entries(&own.join(".build/checkouts"))
        .into_iter()
        .map(|(_, path)| path);
    let packages = std::iter::once(own.clone()).chain(checkouts);
    packages
        .flat_map(|package| entries(&package.join("Sources")))
        .filter(|(_, path)| path.is_dir())
        .collect()
}

pub(super) fn specifiers(root: &Path) -> Vec<NativeName> {
    let mut found: Vec<_> = sources(root).into_iter().map(|(name, _)| name).collect();
    for folder in module_folders() {
        for (name, path) in entries(&folder) {
            let module = match name.strip_suffix(".framework") {
                Some(name) => path.join("Modules").is_dir().then_some(name),
                None => name.strip_suffix(".swiftmodule"),
            };
            found.extend(
                module
                    .filter(|name| !name.starts_with('_'))
                    .map(String::from),
            );
        }
    }
    let names = found.into_iter();
    names
        .map(|name| NativeName::new(name, NativeKind::Module))
        .collect()
}

/// The declarations of a module: of its interface file, or of its source.
fn items(root: &Path, files: &mut Files<Vec<Item>>, module: &str) -> Vec<Arc<Vec<Item>>> {
    if let Some((_, folder)) = sources(root).into_iter().find(|(name, _)| name == module) {
        let mut found = Vec::new();
        let mut work = vec![folder];
        while let Some(folder) = work.pop() {
            // A link to a folder can hold itself.
            let inside = crate::folder_entries(&folder).ok().flatten();
            for (path, is_folder) in inside.into_iter().flatten() {
                if is_folder {
                    work.push(path);
                } else if path.extension().is_some_and(|end| end == "swift") {
                    found.extend(files.get(&path, |path| Some(parse(&read(path)?, path))));
                }
            }
        }
        return found;
    }
    for folder in module_folders() {
        for inside in [
            folder.join(format!("{module}.swiftmodule")),
            folder.join(format!("{module}.framework/Modules/{module}.swiftmodule")),
        ] {
            let interface = entries(&inside).into_iter().find(|(name, _)| {
                name.ends_with(".swiftinterface")
                    && !name.contains(".private.")
                    && !name.contains(".package.")
            });
            if let Some((_, path)) = interface {
                return files
                    .get(&path, |path| Some(parse(&read(path)?, path)))
                    .into_iter()
                    .collect();
            }
            // Foundation of Linux has no interface file. Its library names each public type.
            let library =
                ["lib", "libswift"].map(|start| folder.join(format!("{start}{module}.so")));
            if let Some(library) = library
                .iter()
                .find(|path| inside.is_dir() && path.is_file())
            {
                let read = |path: &Path| Some(symbols(&std::fs::read(path).ok()?, module));
                return files.get(library, read).into_iter().collect();
            }
        }
    }
    Vec::new()
}

/// The types at the top level of the library of a module, from the names of their descriptors: `$s10Foundation4DataVMn`.
fn symbols(bytes: &[u8], module: &str) -> Vec<Item> {
    let mut found = Vec::new();
    for at in bytes
        .windows(3)
        .enumerate()
        .filter(|(_, three)| *three == b"\0$s")
        .map(|(at, _)| at)
    {
        let rest = &bytes[at + 3..];
        let end = rest
            .iter()
            .position(|byte| *byte == 0)
            .unwrap_or(rest.len());
        let Ok(symbol) = std::str::from_utf8(&rest[..end]) else {
            continue;
        };
        let name = identifier(symbol, &[]).and_then(|(of, rest)| {
            (of == module).then_some(())?;
            let (name, rest) = identifier(rest, &words(module))?;
            matches!(rest, "VMn" | "CMn" | "OMn" | "Mp").then_some(name)
        });
        if let Some(name) = name.filter(|name| !name.starts_with('_')) {
            found.push(Item {
                name: NativeName::new(one_line(&name), NativeKind::Type),
                of: String::new(),
                on_type: true,
            });
        }
    }
    found
}

/// The words of a name: `DispatchQueue` has `Dispatch` and `Queue`.
fn words(name: &str) -> Vec<&str> {
    let starts = name.match_indices(|c: char| c.is_ascii_uppercase());
    let starts: Vec<_> = starts.map(|(at, _)| at).collect();
    let ends = starts.iter().skip(1).copied().chain([name.len()]);
    starts
        .iter()
        .zip(ends)
        .map(|(from, to)| &name[*from..to])
        .collect()
}

/// The identifier at the start of a mangled name, and the rest. `4Data` is `Data`; `0A5Queue` starts with the first of
/// the words, whose last letter is a capital.
fn identifier<'a>(text: &'a str, words: &[&str]) -> Option<(String, &'a str)> {
    let mut name = String::new();
    let mut rest = text;
    if let Some(repeated) = text.strip_prefix('0') {
        rest = repeated;
        while let Some(letter) = rest.bytes().next().filter(u8::is_ascii_alphabetic) {
            rest = &rest[1..];
            name.push_str(words.get(usize::from(letter.to_ascii_lowercase() - b'a'))?);
            if letter.is_ascii_uppercase() {
                break;
            }
        }
    }
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let length: usize = rest[..digits].parse().ok()?;
    let end = digits.checked_add(length)?;
    name.push_str(rest.get(digits..end)?);
    Some((name, &rest[end..]))
}

/// The modules that Foundation exports again.
fn exported(module: &str) -> &[&str] {
    match module {
        "Foundation" => &[
            "Foundation",
            "FoundationEssentials",
            "FoundationInternationalization",
        ],
        "Swift" => &["Swift", "_Concurrency"],
        _ => &[],
    }
}

fn all(root: &Path, files: &mut Files<Vec<Item>>, module: &str) -> Vec<Arc<Vec<Item>>> {
    let modules = exported(module);
    let modules = if modules.is_empty() {
        &[module][..]
    } else {
        modules
    };
    modules
        .iter()
        .flat_map(|module| items(root, files, module))
        .collect()
}

pub(super) fn names(root: &Path, files: &mut Files<Vec<Item>>, module: &str) -> Vec<NativeName> {
    let found = all(root, files, module);
    let items = found.iter().flat_map(|items| items.iter());
    items
        .filter(|item| item.of.is_empty())
        .map(|item| item.name.clone())
        .collect()
}

pub(super) fn members(
    root: &Path,
    files: &mut Files<Vec<Item>>,
    module: &str,
    name: &str,
    access: Access,
) -> Vec<NativeName> {
    let found = all(root, files, module);
    let items = found.iter().flat_map(|items| items.iter());
    items
        .filter(|item| item.of == name && item.on_type == (access == Access::Type))
        .map(|item| item.name.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_interface_file_gives_the_members_of_its_extensions() {
        let text = r#"
import Swift
@frozen public struct Box<T> : Swift::Sendable where T : Swift::Sendable {
  public var count: Swift::Int { get }
  @available(*, deprecated) public subscript(x: Swift::Int) -> T { get }
}
extension Swift::String {
  @inlinable public static func make(_ x: Swift::Int = 1) -> Swift::String { "}" }
  public typealias Index = Swift::Int
}
public var limit: Swift.Int { get }
public func _hidden()
"#;
        let found = parse(text, Path::new("a.swiftinterface"));
        let shown: Vec<_> = found
            .iter()
            .map(|item| (&*item.of, &*item.name.name, item.on_type))
            .collect();
        assert_eq!(
            shown,
            [
                ("", "Box", true),
                ("Box", "count", false),
                ("String", "make", true),
                ("String", "Index", true),
                ("", "limit", false),
            ]
        );
        let head = found[2].name.detail.as_deref();
        assert_eq!(head, Some("func make(_ x: Int = 1) -> String"));
    }

    #[test]
    fn a_library_gives_the_types_of_its_module() {
        let bytes = b"\0$s8Dispatch0A5QueueCMn\0$s8Dispatch4DataVMn\0$s8Dispatch4DataV5InnerVMn\0$s5Other4NameVMn\0$s18446744073709551615A\0$s\xff\0";
        let found = symbols(bytes, "Dispatch");
        let names: Vec<_> = found.iter().map(|item| &*item.name.name).collect();
        assert_eq!(names, ["DispatchQueue", "Data"]);
    }
}
