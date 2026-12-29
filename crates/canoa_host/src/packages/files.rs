//! The hand-written files that a module imports by a relative path (interop, section 5.1, rules 4 and 7): their names as
//! modules, their paths, and the names that a file of TypeScript exports.
use super::*;

/// What the name of such a module starts with. The rest is the path below the root, with `_2f` for a `/`: a name that
/// each target reads as a module, also inside a type.
const START: &str = "cn_native_";

/// The extension of the files of a target.
fn extension(target: Target) -> &'static str {
    match target {
        Target::Ts => ".ts",
        Target::Rust => ".rs",
        Target::Swift => ".swift",
        Target::Kotlin => ".kt",
    }
}

/// `text`, a module or a type of the Canoa file `from`, with the module of each relative file in place of its path:
/// `Vec<./clock.rs::Clock>`.
pub fn native_module(from: &str, target: Target, text: &str) -> String {
    let named = |spec: &str| {
        let path = canoa_project::relative_specifier(from, spec)?;
        let mut name = String::from(START);
        for byte in path.bytes() {
            if byte.is_ascii_alphanumeric() {
                name.push(byte.into());
            } else {
                name.push_str(&format!("_{byte:02x}"));
            }
        }
        Some(name)
    };
    if target == Target::Ts {
        return named(text).unwrap_or_else(|| text.into());
    }
    let extension = extension(target);
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("./") {
        let start = rest[..at].trim_end_matches('.').len();
        let mut ends = rest[at..].match_indices(extension);
        let end = ends.find_map(|(end, _)| {
            let end = at + end + extension.len();
            let part = |c: char| c.is_alphanumeric() || c == '_';
            (!rest[end..].starts_with(part)).then_some(end)
        });
        let Some((end, name)) = end.and_then(|end| Some((end, named(&rest[start..end])?))) else {
            break;
        };
        out.push_str(&rest[..start]);
        out.push_str(&name);
        rest = &rest[end..];
    }
    out + rest
}

/// The path of such a module below the root, and what stands after its name.
pub(super) fn path(module: &str) -> Option<(String, &str)> {
    let name = module.strip_prefix(START)?;
    let part = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let (name, after) = name.split_at(name.find(|c| !part(c)).unwrap_or(name.len()));
    let mut bytes = Vec::new();
    let mut rest = name.as_bytes();
    while let [first, after @ ..] = rest {
        rest = after;
        if *first != b'_' {
            bytes.push(*first);
            continue;
        }
        let code = std::str::from_utf8(rest.get(..2)?).ok()?;
        bytes.push(u8::from_str_radix(code, 16).ok()?);
        rest = &rest[2..];
    }
    Some((String::from_utf8(bytes).ok()?, after))
}

/// The files of a target, and the folders, in the folder that `typed` names from the Canoa file.
pub(super) fn beside(file: &Path, target: Target, typed: &str) -> Vec<String> {
    let folder = typed.rfind('/').map_or("", |end| &typed[..=end]);
    let Some(own) = file.parent().filter(|_| !folder.is_empty()) else {
        return vec!["./".into(), "../".into()];
    };
    let kinds: &[&str] = match target {
        Target::Ts => &[".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs"],
        _ => &[extension(target)],
    };
    entries(&own.join(folder))
        .into_iter()
        .filter(|(name, _)| !name.starts_with('.') && name != "node_modules")
        .filter_map(|(name, path)| {
            if path.is_dir() {
                return Some(format!("{folder}{name}/"));
            }
            let generated = name.ends_with(".cn.ts") || name.ends_with(".d.ts");
            (kinds.iter().any(|kind| name.ends_with(kind)) && !generated)
                .then(|| format!("{folder}{name}"))
        })
        .collect()
}

/// The paths that `from "./file"` of an `extern fn` can have: one for the files of every target, and the folders. The
/// TypeScript file gives the spelling; without it, `change_at.rs` and `ChangeAt.swift` give `changeAt`.
pub(super) fn stems(file: &Path, typed: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    // `Target::ALL` starts with TypeScript.
    for target in Target::ALL {
        for name in beside(file, target, typed) {
            if name.ends_with('/') {
                found.push(name);
                continue;
            }
            let Some(stem) = name.strip_suffix(extension(target)) else {
                continue;
            };
            let same = |one: &String| canoa_project::find_extern_file(stem, [&**one]).is_some();
            if target == Target::Ts {
                found.push(stem.into());
            } else if !found.iter().any(same) {
                let (folder, own) = stem.split_at(stem.rfind('/').map_or(0, |at| at + 1));
                let camel = canoa_project::native_camel_name(own);
                let mut letters = camel.chars();
                let first = letters.next().into_iter().flat_map(char::to_lowercase);
                let camel = format!("{folder}{}", first.chain(letters).collect::<String>());
                // `uRLPath` is no better than `URLPath`.
                let good = canoa_project::extern_file_name(&camel, target) == name;
                found.push(if good { camel } else { stem.into() });
            }
        }
    }
    found
}

/// The file that a relative specifier of TypeScript names: `./a`, `./a.js` and `./a.ts` can be one file.
pub(super) fn typescript(path: &Path) -> Option<PathBuf> {
    let text = path.to_str()?;
    let source = text.strip_suffix("js").map(|start| format!("{start}ts"));
    let ends = ["", ".ts", ".tsx", "/index.ts"].map(|end| format!("{text}{end}"));
    let mut paths = source.into_iter().chain(ends).map(PathBuf::from);
    paths.find(|path| path.is_file())
}

/// Where the body of a function starts: a `{` in brackets, and one after `:`, is a type.
fn body(line: &str) -> usize {
    let (mut depth, mut last) = (0, ' ');
    let open = line.char_indices().find(|(_, c)| {
        let body = *c == '{' && depth == 0 && !matches!(last, ':' | '|' | '&');
        depth += i32::from(matches!(c, '(' | '{' | '[')) - i32::from(matches!(c, ')' | '}' | ']'));
        if !c.is_whitespace() {
            last = *c;
        }
        body
    });
    open.map_or(line.len(), |(at, _)| at)
}

/// The names that a file of TypeScript exports, for a project where the engine does not run.
// ponytail: a declaration starts its line with `export`, and `export *` gives nothing; the engine knows them.
pub(super) fn exports(path: &Path) -> Vec<NativeName> {
    let text = read(path).unwrap_or_default();
    let file: Arc<Path> = path.into();
    let part = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    let mut found = Vec::new();
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let start = at;
        at += line.len();
        let Some(rest) = line.strip_prefix("export ") else {
            continue;
        };
        let place = |name: &str| {
            let from = (name.as_ptr() as usize - text.as_ptr() as usize) as u32;
            Some(NativePlace {
                file: file.clone(),
                name: (from, from + name.len() as u32),
                start: start as u32,
            })
        };
        // `export { a, b as c }`, also over lines.
        let list = rest.trim_start().strip_prefix("type ").unwrap_or(rest);
        if let Some(list) = list.trim_start().strip_prefix('{') {
            let from = list.as_ptr() as usize - text.as_ptr() as usize;
            let list = text[from..].split('}').next().unwrap_or_default();
            for entry in list.split(',') {
                let name = entry.split_whitespace().last().unwrap_or_default();
                if !name.is_empty() && name != "default" && name.chars().all(part) {
                    let kind = match name.starts_with(char::is_uppercase) {
                        true => NativeKind::Type,
                        false => NativeKind::Value,
                    };
                    found.push(NativeName {
                        place: place(name),
                        ..NativeName::new(name, kind)
                    });
                }
            }
            continue;
        }
        let mut words = rest;
        let kind = loop {
            let end = words.find(|c| !part(c)).unwrap_or(words.len());
            let (word, after) = words.split_at(end);
            words = after.trim_start_matches([' ', '*']);
            match word {
                "declare" | "async" | "abstract" => {}
                // `export const enum A`.
                "const" if words.starts_with("enum ") => {}
                "function" => break Some(NativeKind::Function),
                "const" | "let" | "var" => break Some(NativeKind::Value),
                "class" | "interface" | "type" | "enum" => break Some(NativeKind::Type),
                "namespace" => break Some(NativeKind::Module),
                _ => break None,
            }
        };
        let name = &words[..words.find(|c| !part(c)).unwrap_or(words.len())];
        if let Some(kind) = kind.filter(|_| !name.is_empty()) {
            let head = match kind {
                NativeKind::Function => &rest[..body(rest)],
                _ => rest.split([';', '=', '{']).next().unwrap_or_default(),
            };
            found.push(NativeName {
                detail: Some(super::scan::one_line(head)),
                place: place(name),
                ..NativeName::new(name, kind)
            });
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_a_module_and_a_path_again() {
        let module = |target, text| native_module("src/ui/a.cn", target, text);
        for (target, spec, file, after) in [
            (Target::Rust, "./file.rs", "src/ui/file.rs", ""),
            (
                Target::Rust,
                "../my-file é.rs::Clock",
                "src/my-file é.rs",
                "::Clock",
            ),
            (
                Target::Kotlin,
                "./a_b.kt.Clock.Zone",
                "src/ui/a_b.kt",
                ".Clock.Zone",
            ),
            (Target::Ts, "./host", "src/ui/host", ""),
        ] {
            let name = module(target, spec);
            assert_eq!(path(&name), Some((file.into(), after)), "{name}");
        }
        assert_eq!(module(Target::Rust, "std::fs"), "std::fs");
        assert_eq!(module(Target::Ts, "node:fs"), "node:fs");
        assert_eq!(path("std::fs"), None);
        assert_eq!(path("cn_native_a_zz"), None);
        let list = module(Target::Rust, "Map<./a.rs::A, ./b.rs::B>");
        assert_eq!(
            list,
            "Map<cn_native_src_2fui_2fa_2ers::A, cn_native_src_2fui_2fb_2ers::B>"
        );
    }
}
