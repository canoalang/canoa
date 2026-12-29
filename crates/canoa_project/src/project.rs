//! The keys of `canoa.json` that M1 reads (PRJ1), their errors (CN5xxx), the configurations of the
//! build unit (architecture, section 5.4), and the workspace paths of section 1.

use canoa_base::{Code, Configs, Configuration, Diagnostic, Platform, Span, Target};

use crate::TargetConfig;
use crate::json::{Entry, Json, Value, parse_jsonc};

/// What the root `canoa.json` says, with its diagnostics.
#[derive(Clone)]
pub(crate) struct Dependency {
    pub name: Box<str>,
    pub path: Box<str>,
    pub key_span: Span,
    pub value_span: Span,
}

/// Parsed package manifest, before dependency graph validation.
#[derive(Clone)]
pub(crate) struct ProjectFile {
    pub name: Box<str>,
    /// The source folder, as a workspace path.
    pub source: Box<str>,
    pub source_span: Span,
    /// The workspace path of the entry module (MOD3) and the span of the value `main`.
    pub main: Option<(Box<str>, Span)>,
    pub dependencies: Vec<Dependency>,
    pub targets: Vec<TargetConfig>,
    /// The backends of server functions (proposal B-06), in the order of the file.
    pub backends: Vec<BackendConfig>,
    pub default_backend: Option<Box<str>>,
    pub diagnostics: Vec<Diagnostic>,
}

/// One backend of `canoa.json`: a build unit of its own, with the module that carries its calls.
#[derive(Clone)]
pub struct BackendConfig {
    pub name: Box<str>,
    /// The target with its `out`.
    pub target: TargetConfig,
    /// The module of `transport`, as an import names it.
    pub transport: Box<str>,
    /// The entry module, as a workspace path.
    pub main: Option<(Box<str>, Span)>,
    /// Path patterns, as workspace paths.
    pub include: Vec<Box<str>>,
    pub options: Vec<(Box<str>, Box<str>)>,
}

/// The files of a package folder that choose the default of `src` (cli-and-projects, section 5.4, rule 3).
pub const BUILD_FILES: [&str; 3] = ["Package.swift", "build.gradle.kts", "build.gradle"];

fn default_source(targets: &[TargetConfig], build_files: &[&str]) -> Box<str> {
    let swift = targets.iter().find(|config| config.target == Target::Swift);
    match swift.and_then(|config| config.native.as_ref()) {
        Some(module) if build_files.contains(&"Package.swift") => {
            format!("Sources/{module}/canoa").into()
        }
        _ if build_files
            .iter()
            .any(|file| file.starts_with("build.gradle")) =>
        {
            "src/main/canoa".into()
        }
        _ => "src".into(),
    }
}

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

/// Reads a `canoa.json` with the build files next to it. Never fails: a key with an error keeps its default.
pub(crate) fn read_project(text: &str, build_files: &[&str]) -> ProjectFile {
    let mut file = ProjectFile {
        name: "".into(),
        source: "src".into(),
        source_span: Span::default(),
        main: None,
        dependencies: Vec::new(),
        targets: Vec::new(),
        backends: Vec::new(),
        default_backend: None,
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
        errors.push(value_error(&root, "canoa.json", "an object", false));
        return file;
    };
    duplicate_keys(&root, "canoa.json", errors);
    let mut has_targets = false;
    let mut source = None;
    let mut main = None;
    let mut default_backend = None;
    for entry in entries {
        match entry.key.as_str() {
            "name" => {
                if let Some(name) = string(entry, errors) {
                    if is_package_name(name) {
                        file.name = name.into();
                    } else {
                        errors.push(named_value(&entry.value, "name", "a package name", "A package name matches `[A-Za-z_][A-Za-z0-9_-]*`, has at most 64 characters, and is not a reserved name or prefix."));
                    }
                }
            }
            "src" => {
                file.source_span = entry.value.span;
                if let Some(path) = string(entry, errors)
                    && let Some(path) = checked_path(entry, path, true, errors)
                {
                    source = Some(path.into());
                }
            }
            "main" => {
                if let Some(path) = string(entry, errors) {
                    main = Some((path, entry.value.span));
                }
            }
            "dependencies" => {
                if let Value::Object(entries) = &entry.value.value {
                    for dependency in entries {
                        if !is_package_name(&dependency.key) {
                            errors.push(Diagnostic::new(
                                Code(5004),
                                dependency.key_span,
                                "A dependency key must be a package name.",
                            ));
                            continue;
                        }
                        if let Some(path) = string(dependency, errors)
                            && let Some(path) = checked_path(dependency, path, false, errors)
                        {
                            file.dependencies.push(Dependency {
                                name: dependency.key.as_str().into(),
                                path: path.into(),
                                key_span: dependency.key_span,
                                value_span: dependency.value.span,
                            });
                        }
                    }
                } else {
                    errors.push(value_error(
                        &entry.value,
                        "dependencies",
                        "an object",
                        false,
                    ));
                }
            }
            "targets" => {
                has_targets = true;
                read_targets(&entry.value, &mut file.targets, errors);
            }
            "backends" => {
                if let Value::Object(entries) = &entry.value.value {
                    for backend in entries {
                        if !is_identifier(&backend.key) {
                            errors.push(named_value(
                                &backend.value,
                                "backends",
                                "an identifier as the name of a backend",
                                "The name of a backend matches `[A-Za-z_][A-Za-z0-9_]*`.",
                            ));
                            continue;
                        }
                        if let Some(config) = read_backend(text, backend, errors) {
                            file.backends.retain(|old| old.name != config.name);
                            file.backends.push(config);
                        }
                    }
                } else {
                    errors.push(value_error(&entry.value, "backends", "an object", false));
                }
            }
            "defaultBackend" => {
                if let Some(name) = string(entry, errors) {
                    default_backend = Some((name, entry.value.span));
                }
            }
            _ => errors.push(unknown_key(
                entry,
                "canoa.json",
                "`name`, `src`, `main`, `dependencies`, `targets`, `backends`, `defaultBackend`",
            )),
        }
    }
    if !has_targets {
        errors.push(missing_key(
            Span::default(),
            "canoa.json",
            "targets",
            "an object",
        ));
    }
    file.source = source.unwrap_or_else(|| default_source(&file.targets, build_files));
    if let Some((name, span)) = default_backend {
        if file.backends.iter().any(|backend| &*backend.name == name) {
            file.default_backend = Some(name.into());
        } else {
            errors.push(Diagnostic::new(
                Code(5004),
                span,
                format!("`defaultBackend` names a backend of `backends`, and `{name}` is none."),
            ));
        }
    }
    // Two units never write to one folder.
    for (at, backend) in file.backends.iter().enumerate() {
        let Some(out) = &backend.target.out else {
            continue;
        };
        let targets = file.targets.iter().map(|target| &target.out);
        let earlier = file.backends[..at].iter().map(|other| &other.target.out);
        if targets
            .chain(earlier)
            .any(|other| other.as_ref() == Some(out))
        {
            errors.push(Diagnostic::new(
                Code(5004),
                Span::default(),
                format!(
                    "The backend `{}` writes to `{out}`, and so does another target or backend. Give each one its own `out`.",
                    backend.name
                ),
            ));
        }
    }
    for backend in &mut file.backends {
        if let Some((path, span)) = backend.main.take() {
            match join(&file.source, &path).filter(|path| is_source(path) && inside(path, &file.source)) {
                Some(path) => backend.main = Some((path.into(), span)),
                None => errors.push(Diagnostic::new(
                    Code(5101),
                    span,
                    format!("`main` of the backend `{}` names a `.cn` or `.canoa` file in the source folder `{}`.", backend.name, file.source),
                )),
            }
        }
    }
    if let Some((path, span)) = main {
        if join("", path).is_none() {
            errors.push(Diagnostic::new(
                Code(5006),
                span,
                "`main` must be a relative path with `/`.",
            ));
            return file;
        }
        if !is_source(path) {
            errors.push(Diagnostic::new(
                Code(5004),
                span,
                format!("`main` takes a file name that ends in `.cn` or `.canoa`, and `{path}` is given."),
            ));
            return file;
        }
        match join(&file.source, path).filter(|path| inside(path, &file.source)) {
            Some(path) => file.main = Some((path.into(), span)),
            None => errors.push(Diagnostic::new(
                Code(5101),
                span,
                format!(
                    "`main` names a file outside the source folder `{}`.",
                    file.source
                ),
            )),
        }
    }
    file
}

fn read_targets(json: &Json, targets: &mut Vec<TargetConfig>, errors: &mut Vec<Diagnostic>) {
    let Value::Object(entries) = &json.value else {
        errors.push(value_error(json, "targets", "an object", false));
        return;
    };
    if entries.is_empty() {
        errors.push(value_error(json, "targets", "at least one target", true));
    }
    for entry in entries {
        let Some(target) = target_by_name(&entry.key) else {
            errors.push(unknown_key(
                entry,
                "targets",
                "`ts`, `rust`, `swift`, `kotlin`",
            ));
            continue;
        };
        if let Some(config) = read_target(target, &entry.value, entry.key_span, &[], errors) {
            // A repeated target: the last one counts, at the place of the first.
            match targets.iter_mut().find(|config| config.target == target) {
                Some(old) => *old = config,
                None => targets.push(config),
            }
        }
    }
}

/// The keys of a backend that are not keys of its target.
const BACKEND_KEYS: [&str; 5] = ["target", "transport", "main", "include", "options"];

/// One entry of `backends`. Its other keys are the keys of its target, as in `targets`.
fn read_backend(text: &str, entry: &Entry, errors: &mut Vec<Diagnostic>) -> Option<BackendConfig> {
    let object = format!("backends.{}", entry.key);
    let Value::Object(entries) = &entry.value.value else {
        errors.push(value_error(&entry.value, &object, "an object", false));
        return None;
    };
    let mut target = None;
    let mut transport = None;
    let mut main = None;
    let mut include = Vec::new();
    let mut options = Vec::new();
    for key in entries {
        match key.key.as_str() {
            "target" => {
                if let Some(name) = string(key, errors) {
                    target = target_by_name(name);
                    if target.is_none() {
                        errors.push(value_error(
                            &key.value,
                            "target",
                            "one of `ts`, `rust`, `swift`, `kotlin`",
                            true,
                        ));
                    }
                }
            }
            "transport" => transport = string(key, errors),
            "main" => main = string(key, errors).map(|path| (Box::from(path), key.value.span)),
            "include" => {
                let source = &text[key.value.span.start as usize..key.value.span.end as usize];
                match serde_json::from_str::<Vec<String>>(source) {
                    Ok(patterns) => {
                        for pattern in patterns {
                            if let Some(path) = checked_path(key, &pattern, false, errors) {
                                include.push(path.into());
                            }
                        }
                    }
                    Err(_) => errors.push(value_error(
                        &key.value,
                        "include",
                        "an array of path patterns",
                        false,
                    )),
                }
            }
            "options" => {
                if let Value::Object(entries) = &key.value.value {
                    for option in entries {
                        if let Some(value) = string(option, errors) {
                            options.push((option.key.as_str().into(), value.into()));
                        }
                    }
                } else {
                    errors.push(value_error(
                        &key.value,
                        "options",
                        "an object of strings",
                        false,
                    ));
                }
            }
            _ => {}
        }
    }
    let Some(transport) = transport else {
        if !entries.iter().any(|key| key.key == "transport") {
            errors.push(missing_key(
                entry.key_span,
                &object,
                "transport",
                "a module, as an import names it",
            ));
        }
        return None;
    };
    let Some(target) = target else {
        if !entries.iter().any(|key| key.key == "target") {
            errors.push(missing_key(
                entry.key_span,
                &object,
                "target",
                "one of `ts`, `rust`, `swift`, `kotlin`",
            ));
        }
        return None;
    };
    let target = read_target(target, &entry.value, entry.key_span, &BACKEND_KEYS, errors)?;
    Some(BackendConfig {
        name: entry.key.as_str().into(),
        target,
        transport: transport.into(),
        main,
        include,
        options,
    })
}

/// `None` when a required key is missing or wrong: such a target has no configuration. `skip` holds
/// the keys of the object that belong to something else.
fn read_target(
    target: Target,
    json: &Json,
    object_span: Span,
    skip: &[&str],
    errors: &mut Vec<Diagnostic>,
) -> Option<TargetConfig> {
    let name = target_name(target);
    let Value::Object(entries) = &json.value else {
        errors.push(value_error(
            json,
            &format!("targets.{name}"),
            "an object",
            false,
        ));
        return None;
    };
    let mut config = TargetConfig {
        target,
        out: None,
        platforms: Vec::new(),
        native: None,
    };
    let (keys, platforms): (&str, &[(&str, Platform)]) = match target {
        Target::Ts => (
            "`platform`, `serverPlatform`, `out`",
            &[
                ("browser", Platform::Browser),
                ("node", Platform::Node),
                ("bun", Platform::Bun),
                ("deno", Platform::Deno),
            ],
        ),
        Target::Rust => ("`out`", &[]),
        Target::Swift => ("`module`, `out`", &[]),
        Target::Kotlin => (
            "`package`, `platform`, `out`",
            &[("android", Platform::Android), ("jvm", Platform::Jvm)],
        ),
    };
    let mut platform = None;
    let mut server = None;
    let mut platform_ok = true;
    for entry in entries {
        if skip.contains(&entry.key.as_str()) {
            continue;
        }
        match (target, entry.key.as_str()) {
            (_, "out") => {
                if let Some(path) = string(entry, errors)
                    && let Some(path) = checked_path(entry, path, false, errors)
                {
                    config.out = Some(path.into());
                }
            }
            (Target::Ts | Target::Kotlin, "platform") => {
                platform_ok = false;
                if let Some(value) =
                    string_as(entry, &format!("one of {}", choices(platforms)), errors)
                {
                    match platforms.iter().find(|(name, _)| *name == value) {
                        Some(&(_, p)) => (platform, platform_ok) = (Some(p), true),
                        None => errors.push(value_error(
                            &entry.value,
                            "platform",
                            &format!("one of {}", choices(platforms)),
                            true,
                        )),
                    }
                }
            }
            (Target::Ts, "serverPlatform") => {
                if let Some(value) = string_as(
                    entry,
                    &format!("one of {}", choices(&platforms[1..])),
                    errors,
                ) {
                    match platforms[1..].iter().find(|(name, _)| *name == value) {
                        Some(&(_, p)) => server = Some(p),
                        None => errors.push(value_error(
                            &entry.value,
                            "serverPlatform",
                            &format!("one of {}", choices(&platforms[1..])),
                            true,
                        )),
                    }
                }
            }
            (Target::Swift, "module") => {
                if let Some(value) = string(entry, errors) {
                    if is_identifier(value) {
                        config.native = Some(value.into());
                    } else {
                        errors.push(named_value(
                            &entry.value,
                            "module",
                            "a Swift identifier",
                            "A Swift identifier matches `[A-Za-z_][A-Za-z0-9_]*`.",
                        ));
                    }
                }
            }
            (Target::Kotlin, "package") => {
                if let Some(value) = string(entry, errors) {
                    let mut parts = value.split('.');
                    let first = parts.next().unwrap_or("");
                    if !matches!(first, "java" | "kotlin")
                        && value
                            .split('.')
                            .all(|part| is_identifier(part) && !kotlin_keyword(part))
                    {
                        config.native = Some(value.into());
                    } else {
                        errors.push(named_value(&entry.value, "package", "a Kotlin package name", "A Kotlin package name is parts that match `[A-Za-z_][A-Za-z0-9_]*`, joined by `.`; no part is a hard keyword of Kotlin, and the first part is not `java` or `kotlin`."));
                    }
                }
            }
            _ => errors.push(unknown_key(entry, &format!("targets.{name}"), keys)),
        }
    }
    if matches!(target, Target::Swift | Target::Kotlin) && config.native.is_none() {
        let key = if target == Target::Swift {
            "module"
        } else {
            "package"
        };
        if !entries.iter().any(|entry| entry.key == key) {
            errors.push(missing_key(
                object_span,
                &format!("targets.{name}"),
                key,
                "a string",
            ));
        }
    }
    config.platforms = match target {
        Target::Rust | Target::Swift => SYSTEMS.to_vec(),
        Target::Ts | Target::Kotlin => {
            let Some(platform) = platform else {
                if platform_ok {
                    errors.push(missing_key(
                        object_span,
                        &format!("targets.{name}"),
                        "platform",
                        &format!("one of {}", choices(platforms)),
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

fn checked_path(
    entry: &Entry,
    path: &str,
    source: bool,
    errors: &mut Vec<Diagnostic>,
) -> Option<String> {
    let normalized = join("", path);
    let message = match &normalized {
        None => Some(format!("`{}` must be a relative path with `/`.", entry.key)),
        Some(path) if source && !inside(path, "") => {
            Some("`src` must stay inside the package folder.".into())
        }
        Some(path) if tool_path(path) => {
            Some(format!("`{}` cannot be inside `.canoa/`.", entry.key))
        }
        Some(path) if source && path.split('/').any(|part| part == "node_modules") => {
            Some("`src` cannot be inside `node_modules`.".into())
        }
        _ => None,
    };
    if let Some(message) = message {
        errors.push(Diagnostic::new(Code(5006), entry.value.span, message));
        None
    } else {
        normalized
    }
}

fn string<'a>(entry: &'a Entry, errors: &mut Vec<Diagnostic>) -> Option<&'a str> {
    let expected = if matches!(entry.key.as_str(), "src" | "out" | "main") {
        "a path string"
    } else {
        "a string"
    };
    string_as(entry, expected, errors)
}

fn string_as<'a>(
    entry: &'a Entry,
    expected: &str,
    errors: &mut Vec<Diagnostic>,
) -> Option<&'a str> {
    match &entry.value.value {
        Value::String(value) => Some(value),
        _ => {
            errors.push(value_error(&entry.value, &entry.key, expected, false));
            None
        }
    }
}

fn unknown_key(entry: &Entry, object: &str, keys: &str) -> Diagnostic {
    Diagnostic::new(
        Code(5003),
        entry.key_span,
        format!(
            "`{object}` has no key `{}`. Its keys are {keys}.",
            entry.key
        ),
    )
}

fn value_error(json: &Json, key: &str, expected: &str, literal: bool) -> Diagnostic {
    let found = match &json.value {
        Value::String(value) if literal => format!("`{value}`"),
        Value::Object(entries) if literal && entries.is_empty() => "`{}`".into(),
        Value::String(_) => "a string".into(),
        Value::Object(_) => "an object".into(),
        Value::Other(kind) => (*kind).into(),
    };
    Diagnostic::new(
        Code(5004),
        json.span,
        format!("`{key}` takes {expected}, and {found} is given."),
    )
}

fn named_value(json: &Json, key: &str, expected: &str, rule: &str) -> Diagnostic {
    let mut diagnostic = value_error(json, key, expected, true);
    diagnostic.notes.push(rule.into());
    diagnostic
}

fn missing_key(span: Span, object: &str, key: &str, values: &str) -> Diagnostic {
    Diagnostic::new(
        Code(5005),
        span,
        format!("`{object}` needs the key `{key}`: {values}."),
    )
}

fn choices(list: &[(&str, Platform)]) -> String {
    list.iter()
        .map(|(name, _)| format!("`{name}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn duplicate_keys(json: &Json, object: &str, errors: &mut Vec<Diagnostic>) {
    if let Value::Object(entries) = &json.value {
        let mut seen = std::collections::HashSet::new();
        for entry in entries {
            if !seen.insert(&entry.key) {
                errors.push(Diagnostic::new(
                    Code(5004),
                    entry.key_span,
                    format!("`{object}` has the key `{}` two times.", entry.key),
                ));
            }
            let child = if object == "canoa.json" {
                entry.key.clone()
            } else {
                format!("{object}.{}", entry.key)
            };
            duplicate_keys(&entry.value, &child, errors);
        }
    }
}

fn tool_path(path: &str) -> bool {
    path == ".canoa" || path.starts_with(".canoa/")
}

/// Whether a package can have this name, also as a key of `dependencies`.
pub fn is_package_name(name: &str) -> bool {
    let normalized = name.replace('-', "_");
    let bytes = normalized.as_bytes();
    !name.is_empty()
        && name.len() <= 64
        && is_identifier(&normalized)
        && !matches!(name, "std" | "self" | "super" | "crate" | "Self")
        && !normalized.starts_with("cn_")
        && !normalized.starts_with("Cn")
        && !(matches!(bytes.get(..2), Some(b"cn"))
            && bytes.get(2).is_some_and(u8::is_ascii_uppercase))
}

pub(crate) fn kotlin_keyword(word: &str) -> bool {
    matches!(
        word,
        "as" | "break"
            | "class"
            | "continue"
            | "do"
            | "else"
            | "false"
            | "for"
            | "fun"
            | "if"
            | "in"
            | "interface"
            | "is"
            | "null"
            | "object"
            | "package"
            | "return"
            | "super"
            | "this"
            | "throw"
            | "true"
            | "try"
            | "typealias"
            | "typeof"
            | "val"
            | "var"
            | "when"
            | "while"
    )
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
    if path.is_empty()
        || path.starts_with('/')
        || path.contains('\\')
        || (path.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
            && path.as_bytes().get(1) == Some(&b':'))
    {
        return None;
    }
    let mut parts: Vec<&str> = base.split('/').filter(|part| !part.is_empty()).collect();
    for part in path.split('/') {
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
    (folder.is_empty() && path != ".." && !path.starts_with("../"))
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
        let file = read_project(text, &[]);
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
                config.native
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
                swift: out None, platforms [Ios, Macos, Linux, Windows, OtherSystem], package Some("AppCore")
                kotlin: out None, platforms [Android], package Some("dev.example.app")
            "#]],
        );
    }

    #[test]
    fn backends_read_with_their_target() {
        let text = r#"{
            "targets": { "ts": { "platform": "browser" } },
            "backends": {
                "web": { "target": "rust", "transport": "remo/rpc", "main": "server.cn", "out": "gen/web" },
                "billing": {
                    "target": "ts", "platform": "node", "transport": "remo/rpc",
                    "include": ["src/billing/**"], "options": { "url": "env:BILLING" }
                }
            },
            "defaultBackend": "web"
        }"#;
        let file = read_project(text, &[]);
        assert!(file.diagnostics.is_empty(), "{:?}", file.diagnostics);
        assert_eq!(file.default_backend.as_deref(), Some("web"));
        let [web, billing] = &file.backends[..] else {
            panic!("two backends")
        };
        assert_eq!(
            (&*web.name, web.target.target, &*web.transport),
            ("web", Target::Rust, "remo/rpc")
        );
        assert_eq!(web.target.out.as_deref(), Some("gen/web"));
        assert_eq!(
            web.main.as_ref().map(|main| &*main.0),
            Some("src/server.cn")
        );
        assert_eq!(billing.target.platforms, [Platform::Node]);
        assert_eq!(billing.include, ["src/billing/**".into()]);
        assert_eq!(billing.options, [("url".into(), "env:BILLING".into())]);
    }

    #[test]
    fn two_units_never_write_to_one_folder() {
        let file = read_project(
            r#"{ "targets": { "ts": { "platform": "node", "out": "gen" } },
  "backends": { "api": { "target": "rust", "transport": "p/bus", "out": "gen" } } }"#,
            &[],
        );
        assert_eq!(file.diagnostics.len(), 1);
        assert!(file.diagnostics[0].message.contains("its own `out`"));
    }

    #[test]
    fn a_backend_needs_a_target_and_a_transport() {
        let errors = |text: &str| -> Vec<String> {
            let file = read_project(text, &[]);
            file.diagnostics
                .iter()
                .map(|error| error.message.clone())
                .collect()
        };
        let targets = r#""targets": { "rust": {} }"#;
        let missing = errors(&format!(
            r#"{{ {targets}, "backends": {{ "web": {{ "target": "rust" }} }} }}"#
        ));
        assert!(
            missing.len() == 1 && missing[0].contains("transport"),
            "{missing:?}"
        );
        let missing = errors(&format!(
            r#"{{ {targets}, "backends": {{ "web": {{ "transport": "a/b" }} }} }}"#
        ));
        assert!(
            missing.len() == 1 && missing[0].contains("target"),
            "{missing:?}"
        );
        let unknown = errors(&format!(r#"{{ {targets}, "defaultBackend": "api" }}"#));
        assert!(
            unknown.len() == 1 && unknown[0].contains("`api` is none"),
            "{unknown:?}"
        );
        let extra = errors(&format!(
            r#"{{ {targets}, "backends": {{ "web": {{ "target": "rust", "transport": "a/b", "port": "1" }} }} }}"#
        ));
        assert_eq!(extra.len(), 1, "{extra:?}");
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
                CN5004 at "1": `name` takes a string, and a number is given.
                CN5003 at "\"sources\"": `canoa.json` has no key `sources`. Its keys are `name`, `src`, `main`, `dependencies`, `targets`, `backends`, `defaultBackend`.
                CN5006 at "\"../elsewhere\"": `src` must stay inside the package folder.
                CN5004 at "\"web\"": `platform` takes one of `browser`, `node`, `bun`, `deno`, and `web` is given.
                CN5004 at "\"browser\"": `serverPlatform` takes one of `node`, `bun`, `deno`, and `browser` is given.
                CN5003 at "\"strict\"": `targets.ts` has no key `strict`. Its keys are `platform`, `serverPlatform`, `out`.
                CN5003 at "\"go\"": `targets` has no key `go`. Its keys are `ts`, `rust`, `swift`, `kotlin`.
                CN5004 at "\"App Core\"": `module` takes a Swift identifier, and `App Core` is given.
                  note: A Swift identifier matches `[A-Za-z_][A-Za-z0-9_]*`.
                CN5006 at "\"/abs\"": `out` must be a relative path with `/`.
                CN5004 at "\"dev.1x\"": `package` takes a Kotlin package name, and `dev.1x` is given.
                  note: A Kotlin package name is parts that match `[A-Za-z_][A-Za-z0-9_]*`, joined by `.`; no part is a hard keyword of Kotlin, and the first part is not `java` or `kotlin`.
                CN5005 at "\"kotlin\"": `targets.kotlin` needs the key `platform`: one of `android`, `jvm`.
                CN5101 at "\"../main.cn\"": `main` names a file outside the source folder `src`.
            "#]],
        );
    }

    #[test]
    fn a_file_without_targets_or_object_is_an_error() {
        check(
            "// nothing\n{}",
            expect![[r#"
                name "", source "src", main None
                CN5005 at "": `canoa.json` needs the key `targets`: an object.
            "#]],
        );
        check(
            "[1]",
            expect![[r#"
                name "", source "src", main None
                CN5004 at "[1]": `canoa.json` takes an object, and an array is given.
            "#]],
        );
        check(
            r#"{"targets": {"ts": {"platform": "node"}, "ts": {"platform": "deno"}, "rust": 3}}"#,
            expect![[r#"
                name "", source "src", main None
                ts: out None, platforms [Deno, Node], package None
                CN5004 at "\"ts\"": `targets` has the key `ts` two times.
                CN5004 at "3": `targets.rust` takes an object, and a number is given.
            "#]],
        );
    }

    #[test]
    fn configurations_follow_target_platform_and_mode() {
        let file = read_project(
            r#"{"targets": {"kotlin": {"platform": "jvm"}, "ts": {"platform": "browser"}, "swift": {}}}"#,
            &[],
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
    #[test]
    fn configuration_boundaries_use_the_final_diagnostic_rows() {
        for (text, code) in [
            (r#"{"targets":{}}"#, 5004),
            (r#"{"name":"bad.name","targets":{"rust":{}}}"#, 5004),
            (r#"{"name":"Cncore","targets":{"rust":{}}}"#, 5004),
            (r#"{"main":"","targets":{"rust":{}}}"#, 5006),
            (r#"{"targets":{"ts":{"platform":true}}}"#, 5004),
            (
                r#"{"src":"../elsewhere","targets":{"ts":{"platform":"node"}}}"#,
                5006,
            ),
            (
                r#"{"src":".canoa/src","targets":{"ts":{"platform":"node"}}}"#,
                5006,
            ),
            (
                r#"{"src":"src\\part","targets":{"ts":{"platform":"node"}}}"#,
                5006,
            ),
            (
                r#"{"main":"main","targets":{"ts":{"platform":"node"}}}"#,
                5004,
            ),
            (
                r#"{"main":"C:main.cn","targets":{"ts":{"platform":"node"}}}"#,
                5006,
            ),
            (r#"{"targets":{"swift":{}}}"#, 5005),
            (
                r#"{"targets":{"kotlin":{"platform":"jvm","package":"dev.in"}}}"#,
                5004,
            ),
            (
                r#"{"targets":{"ts":{"platform":"node","platform":"bun"}}}"#,
                5004,
            ),
            (
                r#"{"targets":{"ts":{"platform":"node","out":"a/../.canoa/out"}}}"#,
                5006,
            ),
        ] {
            let file = read_project(text, &[]);
            assert_eq!(file.diagnostics.len(), 1, "{text}: {:?}", file.diagnostics);
            assert_eq!(file.diagnostics[0].code, Code(code), "{text}");
        }
        let valid = read_project(
            "\u{feff}{\"targets\":{\"swift\":{\"module\":\"AppCore\"}}}",
            &[],
        );
        assert!(valid.diagnostics.is_empty(), "{:?}", valid.diagnostics);
        assert_eq!(valid.targets[0].native.as_deref(), Some("AppCore"));
    }

    #[test]
    fn the_build_files_choose_the_default_of_src() {
        let both = r#"{"targets":{"swift":{"module":"AppCore"},"kotlin":{"platform":"jvm"}}}"#;
        let kotlin = r#"{"targets":{"kotlin":{"platform":"jvm"}}}"#;
        let written = r#"{"src":"code","targets":{"swift":{"module":"AppCore"}}}"#;
        for (text, files, source) in [
            (
                both,
                &["Package.swift", "build.gradle"][..],
                "Sources/AppCore/canoa",
            ),
            (both, &["build.gradle.kts"], "src/main/canoa"),
            (both, &[], "src"),
            (kotlin, &["Package.swift"], "src"),
            (written, &["Package.swift"], "code"),
        ] {
            assert_eq!(
                &*read_project(text, files).source,
                source,
                "{text} {files:?}"
            );
        }
    }
}

/// Resolve dot components without filesystem access; leading relative parents are preserved.
pub fn normalize_path(path: &std::path::Path) -> std::path::PathBuf {
    use std::path::Component;
    let mut output = std::path::PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(output.components().next_back(), Some(Component::Normal(_))) {
                    output.pop();
                } else if !output.has_root() {
                    output.push("..");
                }
            }
            part => output.push(part.as_os_str()),
        }
    }
    output
}

/// Relative text between folders on one root, or the target itself on different roots.
pub fn relative_path(from: &std::path::Path, to: &std::path::Path) -> String {
    let from = normalize_path(from);
    let to = normalize_path(to);
    let a: Vec<_> = from.components().collect();
    let b: Vec<_> = to.components().collect();
    let same = a.iter().zip(&b).take_while(|(a, b)| a == b).count();
    if same == 0
        && (from.has_root()
            || to.has_root()
            || matches!(a.first(), Some(std::path::Component::Prefix(_)))
            || matches!(b.first(), Some(std::path::Component::Prefix(_))))
    {
        return to.to_string_lossy().replace('\\', "/");
    }
    std::iter::repeat_n("..".to_string(), a.len() - same)
        .chain(
            b[same..]
                .iter()
                .map(|part| part.as_os_str().to_string_lossy().into_owned()),
        )
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(test)]
mod native_paths_tests {
    use super::*;
    use std::path::Path;
    #[test]
    fn textual_paths_preserve_relative_parents_and_sibling_identity() {
        assert_eq!(
            normalize_path(Path::new("../../shared/./src/../api")),
            Path::new("../../shared/api")
        );
        assert_eq!(
            relative_path(
                Path::new("/workspace/app"),
                Path::new("/workspace/shared/src/api.cn")
            ),
            "../shared/src/api.cn"
        );
        assert_eq!(
            relative_path(Path::new("src"), Path::new("lib/api.cn")),
            "../lib/api.cn"
        );
        assert_eq!(
            relative_path(
                Path::new("/workspace/app"),
                Path::new("/workspace/app/../app")
            ),
            ""
        );
    }
}

/// Explicit root name before the host-folder default is applied.
pub fn written_project_name(text: &str) -> Option<Box<str>> {
    let name = read_project(text, &[]).name;
    (!name.is_empty()).then_some(name)
}
