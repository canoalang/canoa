//! The keys of `canoa.json` that M1 reads (PRJ1), their errors (CN5xxx), the configurations of the
//! build unit (architecture, section 5.4), and the workspace paths of section 1.

use canoa_base::{Code, Configs, Configuration, Diagnostic, Platform, Span, Target};

use crate::TargetConfig;
use crate::json::{Entry, Json, Value, parse_jsonc};

/// What the root `canoa.json` says, with its diagnostics.
pub(crate) struct ProjectFile {
    pub name: Box<str>,
    /// The source folder, as a workspace path.
    pub source: Box<str>,
    /// The workspace path of the entry module (MOD3) and the span of the value `main`.
    pub main: Option<(Box<str>, Span)>,
    pub targets: Vec<TargetConfig>,
    pub diagnostics: Vec<Diagnostic>,
}

// spec gap: the default of `src` "depends on the ecosystem" (PRJ1, PRJ2), and M1 knows no ecosystem.
// The default is `src`, the folder of the Vite, Node and Cargo rows of PRJ2.
const DEFAULT_SOURCE: &str = "src";

/// The systems of Swift and Rust (`language/interop.md`, section 7.2): the platforms of their configurations.
const SYSTEMS: [Platform; 5] = [
    Platform::Ios,
    Platform::Macos,
    Platform::Linux,
    Platform::Windows,
    Platform::OtherSystem,
];

pub fn target_name(target: Target) -> &'static str {
    match target {
        Target::Ts => "ts",
        Target::Rust => "rust",
        Target::Swift => "swift",
        Target::Kotlin => "kotlin",
    }
}

pub fn target_by_name(name: &str) -> Option<Target> {
    Target::ALL.into_iter().find(|&t| target_name(t) == name)
}

/// Reads the root `canoa.json`. Never fails: a key with an error keeps its default.
pub(crate) fn read_project(text: &str) -> ProjectFile {
    let mut file = ProjectFile {
        name: "".into(),
        source: DEFAULT_SOURCE.into(),
        main: None,
        targets: Vec::new(),
        diagnostics: Vec::new(),
    };
    let root = match parse_jsonc(text) {
        Ok(root) => root,
        Err(error) => {
            file.diagnostics.push(error);
            return file;
        }
    };
    let errors = &mut file.diagnostics;
    let Value::Object(entries) = &root.value else {
        errors.push(bad_value(&root, "The project file must hold one object."));
        return file;
    };
    // spec gap: PRJ1 does not say whether `targets` is required. A package without it builds and
    // promises nothing and has no configuration to check against, so it is required.
    let mut has_targets = false;
    let mut main = None;
    for entry in entries {
        match entry.key.as_str() {
            "name" => {
                if let Some(name) = string(entry, errors) {
                    file.name = name.into();
                }
            }
            "src" => {
                if let Some(path) = string(entry, errors) {
                    match join("", path).filter(|path| inside(path, "")) {
                        Some(path) => file.source = path.into(),
                        None => errors.push(bad_value(
                            &entry.value,
                            "`src` must be a folder inside the folder of `canoa.json`.",
                        )),
                    }
                }
            }
            "main" => {
                if let Some(path) = string(entry, errors) {
                    main = Some((path, entry.value.span));
                }
            }
            // spec gap: packages and dependencies are step M4 (ROAD). M1 accepts the key of PRJ1 and reads nothing from it.
            "dependencies" => {}
            "targets" => {
                has_targets = true;
                read_targets(&entry.value, &mut file.targets, errors);
            }
            _ => errors.push(unknown_key(
                entry,
                "`name`, `src`, `main`, `dependencies` and `targets`",
            )),
        }
    }
    if !has_targets {
        errors.push(missing_key(&root, "The key `targets` is missing."));
    }
    if let Some((path, span)) = main {
        match join(&file.source, path).filter(|path| inside(path, &file.source)) {
            Some(path) => file.main = Some((path.into(), span)),
            None => errors.push(Diagnostic::new(
                Code(5005),
                span,
                "`main` leaves the source folder.",
            )),
        }
    }
    file
}

fn read_targets(json: &Json, targets: &mut Vec<TargetConfig>, errors: &mut Vec<Diagnostic>) {
    let Value::Object(entries) = &json.value else {
        errors.push(bad_value(json, "`targets` must be an object."));
        return;
    };
    for entry in entries {
        let Some(target) = target_by_name(&entry.key) else {
            errors.push(Diagnostic {
                notes: vec!["The targets are `ts`, `rust`, `swift` and `kotlin`.".into()],
                ..Diagnostic::new(
                    Code(5002),
                    entry.key_span,
                    format!("Unknown target `{}`.", entry.key),
                )
            });
            continue;
        };
        if let Some(config) = read_target(target, &entry.value, errors) {
            // A repeated target: the last one counts, at the place of the first.
            match targets.iter_mut().find(|config| config.target == target) {
                Some(old) => *old = config,
                None => targets.push(config),
            }
        }
    }
}

/// `None` when a required key is missing or wrong: such a target has no configuration.
fn read_target(target: Target, json: &Json, errors: &mut Vec<Diagnostic>) -> Option<TargetConfig> {
    let name = target_name(target);
    let Value::Object(entries) = &json.value else {
        errors.push(bad_value(
            json,
            &format!("`targets.{name}` must be an object."),
        ));
        return None;
    };
    let mut config = TargetConfig {
        target,
        out: None,
        platforms: Vec::new(),
        package: None,
    };
    let (keys, platforms): (&str, &[(&str, Platform)]) = match target {
        Target::Ts => (
            "`platform`, `serverPlatform` and `out`",
            &[
                ("browser", Platform::Browser),
                ("node", Platform::Node),
                ("bun", Platform::Bun),
                ("deno", Platform::Deno),
            ],
        ),
        Target::Rust => ("`out`", &[]),
        Target::Swift => ("`module` and `out`", &[]),
        Target::Kotlin => (
            "`package`, `platform` and `out`",
            &[("android", Platform::Android), ("jvm", Platform::Jvm)],
        ),
    };
    let mut platform = None;
    let mut server = None;
    let mut platform_ok = true;
    for entry in entries {
        match (target, entry.key.as_str()) {
            (_, "out") => {
                if let Some(path) = string(entry, errors) {
                    match join("", path) {
                        Some(path) => config.out = Some(path.into()),
                        None => {
                            errors.push(bad_value(&entry.value, "`out` must be a relative path."))
                        }
                    }
                }
            }
            (Target::Ts | Target::Kotlin, "platform") => {
                platform_ok = false;
                if let Some(value) = string(entry, errors) {
                    match platforms.iter().find(|(name, _)| *name == value) {
                        Some(&(_, p)) => (platform, platform_ok) = (Some(p), true),
                        None => errors.push(bad_value(
                            &entry.value,
                            &format!("`platform` of `{name}` must be {}.", choices(platforms)),
                        )),
                    }
                }
            }
            (Target::Ts, "serverPlatform") => {
                if let Some(value) = string(entry, errors) {
                    match platforms[1..].iter().find(|(name, _)| *name == value) {
                        Some(&(_, p)) => server = Some(p),
                        None => errors.push(bad_value(
                            &entry.value,
                            &format!("`serverPlatform` must be {}.", choices(&platforms[1..])),
                        )),
                    }
                }
            }
            (Target::Swift, "module") => {
                if let Some(value) = string(entry, errors)
                    && !is_identifier(value)
                {
                    errors.push(bad_value(
                        &entry.value,
                        "`module` must be a Swift module name.",
                    ));
                }
            }
            (Target::Kotlin, "package") => {
                if let Some(value) = string(entry, errors) {
                    if value.split('.').all(is_identifier) {
                        config.package = Some(value.into());
                    } else {
                        errors.push(bad_value(
                            &entry.value,
                            "`package` must be a Kotlin package name.",
                        ));
                    }
                }
            }
            _ => errors.push(unknown_key(entry, keys)),
        }
    }
    config.platforms = match target {
        Target::Rust | Target::Swift => SYSTEMS.to_vec(),
        Target::Ts | Target::Kotlin => {
            let Some(platform) = platform else {
                if platform_ok {
                    errors.push(missing_key(
                        json,
                        &format!("The target `{name}` needs the key `platform`."),
                    ));
                }
                return None;
            };
            // The first platform is `platform` of `canoa.json`, which `canoa build` builds for.
            let mut list = vec![platform];
            if target == Target::Ts {
                let server = server.unwrap_or(Platform::Node);
                if server != platform {
                    list.push(server);
                }
            }
            list
        }
    };
    Some(config)
}

/// The configurations of the build unit, in the order of CD-architecture-10: target, platform, then
/// `debug = false` before `debug = true`.
pub(crate) fn configs(targets: &[TargetConfig]) -> Configs {
    let mut list = Vec::new();
    for target in Target::ALL {
        let Some(config) = targets.iter().find(|config| config.target == target) else {
            continue;
        };
        let mut platforms = config.platforms.clone();
        platforms.sort();
        for platform in platforms {
            for debug in [false, true] {
                list.push(Configuration {
                    target,
                    platform,
                    debug,
                });
            }
        }
    }
    Configs { list }
}

fn string<'a>(entry: &'a Entry, errors: &mut Vec<Diagnostic>) -> Option<&'a str> {
    match &entry.value.value {
        Value::String(value) => Some(value),
        _ => {
            errors.push(bad_value(
                &entry.value,
                &format!("`{}` must be a string.", entry.key),
            ));
            None
        }
    }
}

fn unknown_key(entry: &Entry, keys: &str) -> Diagnostic {
    Diagnostic {
        notes: vec![format!("The keys here are {keys}.")],
        ..Diagnostic::new(
            Code(5002),
            entry.key_span,
            format!("Unknown key `{}`.", entry.key),
        )
    }
}

fn bad_value(json: &Json, message: &str) -> Diagnostic {
    Diagnostic::new(Code(5003), json.span, message)
}

/// At the `{` of the object that lacks the key.
fn missing_key(object: &Json, message: &str) -> Diagnostic {
    let at = object.span.start;
    Diagnostic::new(Code(5004), Span::new(at, at + 1), message)
}

fn choices(list: &[(&str, Platform)]) -> String {
    let names: Vec<String> = list.iter().map(|(name, _)| format!("`{name}`")).collect();
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} or {last}", rest.join(", ")),
        _ => names.concat(),
    }
}

fn is_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// `base` joined with the relative path `path`, with `/`, without `.` and empty parts, and with each
/// `..` taken against the part before it. A `..` that goes above the root stays. `None` for an absolute path.
pub(crate) fn join(base: &str, path: &str) -> Option<String> {
    if path.starts_with(['/', '\\']) || path.as_bytes().get(1) == Some(&b':') {
        return None;
    }
    let mut parts: Vec<&str> = base.split('/').filter(|part| !part.is_empty()).collect();
    for part in path.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// Whether the workspace path `path` is the folder `folder` or lies below it; `""` is the root.
pub(crate) fn inside(path: &str, folder: &str) -> bool {
    if path == ".." || path.starts_with("../") {
        return false;
    }
    folder.is_empty()
        || path == folder
        || path
            .strip_prefix(folder)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// The folder of a workspace path: `src/api` for `src/api/user.cn`, `""` for `main.cn`.
pub(crate) fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

pub(crate) fn is_source(path: &str) -> bool {
    path.ends_with(".cn") || path.ends_with(".canoa")
}

/// The files that a path in the source folder names, with or without its extension (ID2): `.cn` first.
pub(crate) fn candidates(path: &str) -> Vec<String> {
    if is_source(path) {
        vec![path.to_string()]
    } else {
        vec![format!("{path}.cn"), format!("{path}.canoa")]
    }
}

#[cfg(test)]
mod tests {
    use expect_test::{Expect, expect};

    use super::*;

    fn check(text: &str, expect: Expect) {
        let file = read_project(text);
        let mut out = format!(
            "name {:?}, source {:?}, main {:?}\n",
            file.name, file.source, file.main
        );
        for config in &file.targets {
            out += &format!(
                "{}: out {:?}, platforms {:?}, package {:?}\n",
                target_name(config.target),
                config.out,
                config.platforms,
                config.package
            );
        }
        for error in &file.diagnostics {
            let (start, end) = (error.span.start as usize, error.span.end as usize);
            out += &format!(
                "{} at {:?}: {}\n",
                error.code,
                &text[start..end],
                error.message
            );
            for note in &error.notes {
                out += &format!("  note: {note}\n");
            }
        }
        expect.assert_eq(&out);
    }

    #[test]
    fn the_sample_of_prj1_reads_with_its_comments() {
        check(
            r#"{
  "name": "web",                               // the name that dependents import
  "src": "./src/",                             /* default by ecosystem */
  "main": "main.cn",                           // only for a program
  "dependencies": { "shared": "../shared" },
  "targets": {
    "ts":     { "platform": "browser", "serverPlatform": "node", "out": "src" },
    "rust":   { "out": "native/../gen/rust" },
    "swift":  { "module": "AppCore" },
    "kotlin": { "package": "dev.example.app", "platform": "android" }
  }
}"#,
            expect![[r#"
                name "web", source "src", main Some(("src/main.cn", Span { start: 168, end: 177 }))
                ts: out Some("src"), platforms [Browser, Node], package None
                rust: out Some("gen/rust"), platforms [Ios, Macos, Linux, Windows, OtherSystem], package None
                swift: out None, platforms [Ios, Macos, Linux, Windows, OtherSystem], package None
                kotlin: out None, platforms [Android], package Some("dev.example.app")
            "#]],
        );
    }

    #[test]
    fn unknown_keys_and_bad_values_are_errors() {
        check(
            r#"{
  "name": 1,
  "sources": "src",
  "src": "../elsewhere",
  "main": "../main.cn",
  "targets": {
    "ts": { "platform": "web", "serverPlatform": "browser", "strict": true },
    "go": {},
    "swift": { "module": "App Core", "out": "/abs" },
    "kotlin": { "package": "dev.1x" }
  }
}"#,
            expect![[r#"
                name "", source "src", main None
                swift: out None, platforms [Ios, Macos, Linux, Windows, OtherSystem], package None
                CN5003 at "1": `name` must be a string.
                CN5002 at "\"sources\"": Unknown key `sources`.
                  note: The keys here are `name`, `src`, `main`, `dependencies` and `targets`.
                CN5003 at "\"../elsewhere\"": `src` must be a folder inside the folder of `canoa.json`.
                CN5003 at "\"web\"": `platform` of `ts` must be `browser`, `node`, `bun` or `deno`.
                CN5003 at "\"browser\"": `serverPlatform` must be `node`, `bun` or `deno`.
                CN5002 at "\"strict\"": Unknown key `strict`.
                  note: The keys here are `platform`, `serverPlatform` and `out`.
                CN5002 at "\"go\"": Unknown target `go`.
                  note: The targets are `ts`, `rust`, `swift` and `kotlin`.
                CN5003 at "\"App Core\"": `module` must be a Swift module name.
                CN5003 at "\"/abs\"": `out` must be a relative path.
                CN5003 at "\"dev.1x\"": `package` must be a Kotlin package name.
                CN5004 at "{": The target `kotlin` needs the key `platform`.
                CN5005 at "\"../main.cn\"": `main` leaves the source folder.
            "#]],
        );
    }

    #[test]
    fn a_file_without_targets_or_object_is_an_error() {
        check(
            "// nothing\n{}",
            expect![[r#"
                name "", source "src", main None
                CN5004 at "{": The key `targets` is missing.
            "#]],
        );
        check(
            "[1]",
            expect![[r#"
                name "", source "src", main None
                CN5003 at "[1]": The project file must hold one object.
            "#]],
        );
        check(
            r#"{"targets": {"ts": {"platform": "node"}, "ts": {"platform": "deno"}, "rust": 3}}"#,
            expect![[r#"
                name "", source "src", main None
                ts: out None, platforms [Deno, Node], package None
                CN5003 at "3": `targets.rust` must be an object.
            "#]],
        );
    }

    #[test]
    fn configurations_follow_target_platform_and_mode() {
        let file = read_project(
            r#"{"targets": {"kotlin": {"platform": "jvm"}, "ts": {"platform": "browser"}, "swift": {}}}"#,
        );
        let list: Vec<String> = configs(&file.targets)
            .list
            .iter()
            .map(|c| format!("{} {:?} {}", target_name(c.target), c.platform, c.debug))
            .collect();
        expect![[r#"
            ts Browser false
            ts Browser true
            ts Node false
            ts Node true
            swift Ios false
            swift Ios true
            swift Macos false
            swift Macos true
            swift Linux false
            swift Linux true
            swift Windows false
            swift Windows true
            swift OtherSystem false
            swift OtherSystem true
            kotlin Jvm false
            kotlin Jvm true"#]]
        .assert_eq(&list.join("\n"));
    }

    #[test]
    fn paths_join_and_stay_inside() {
        assert_eq!(
            join("src", "./api/../util.cn").as_deref(),
            Some("src/util.cn")
        );
        assert_eq!(join("src/api", "../../x").as_deref(), Some("x"));
        assert_eq!(join("", "../gen").as_deref(), Some("../gen"));
        assert_eq!(join("", "/abs"), None);
        assert_eq!(join("", "C:/abs"), None);
        assert!(inside("src/a.cn", "src") && inside("src", "src") && inside("a.cn", ""));
        assert!(!inside("srcx/a.cn", "src") && !inside("../a.cn", "") && !inside("x", "src"));
        assert_eq!(parent("src/api/user.cn"), "src/api");
        assert_eq!(parent("main.cn"), "");
        assert_eq!(candidates("src/util"), ["src/util.cn", "src/util.canoa"]);
        assert_eq!(candidates("src/util.canoa"), ["src/util.canoa"]);
        assert_eq!(target_by_name("kotlin"), Some(Target::Kotlin));
        assert_eq!(target_by_name("go"), None);
    }
}
