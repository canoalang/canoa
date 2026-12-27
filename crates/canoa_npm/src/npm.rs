//! `package-lock.json`, versions 2 and 3.

use std::cmp::Ordering;

use crate::json::{Object, Value, object, string};
use crate::lock::{Format, Lock};
use crate::package::{Manifest, Package, commands, has_install_script, is_kept, license, tables};
use crate::tree::{Tree, folder_name};

/// The fields that this program writes from its own answer.
const FLAGS: [&str; 5] = ["dev", "optional", "devOptional", "peer", "extraneous"];

pub(crate) fn read(text: &str) -> Result<Lock, String> {
    let mut file = object(text).map_err(|error| format!("{error}."))?;
    let Some(Value::Object(entries)) = file.remove("packages") else {
        return Err(
            "the file has the form of npm 6. Run `npm install` one time with a newer npm.".into(),
        );
    };
    let mut lock = Lock::new(Format::Npm);
    // npm keeps the indent of the file.
    let line = text.lines().nth(1).unwrap_or_default();
    lock.before = line[..line.len() - line.trim_start().len()].into();
    for (folder, entry) in entries {
        let Value::Object(mut entry) = entry else {
            return Err(format!("`{}` is no object.", folder.escape_debug()));
        };
        if folder.is_empty() {
            lock.tables = tables(&entry);
            continue;
        }
        if entry.get("link") == Some(&Value::Bool(true)) || !folder.starts_with("node_modules/") {
            return Err(format!(
                "`{}` is a folder of the project. `canoa install` does not know workspaces and links yet.",
                folder.escape_debug()
            ));
        }
        if !folder["node_modules/".len()..]
            .split("/node_modules/")
            .all(crate::is_package_name)
        {
            return Err(format!(
                "`{}` is no folder of a package.",
                folder.escape_debug()
            ));
        }
        FLAGS.iter().for_each(|flag| drop(entry.remove(*flag)));
        let alias = entry.remove("name");
        let name = alias
            .as_ref()
            .and_then(Value::as_str)
            .unwrap_or(folder_name(&folder));
        let version = entry.remove("version");
        let version = version.as_ref().and_then(Value::as_str).unwrap_or_default();
        let from = string(&entry, "resolved").unwrap_or("https:");
        if !from.starts_with("https:") && !from.starts_with("http:") {
            return Err(format!(
                "`{name}` comes from `{}` and not from a registry.",
                from.escape_debug()
            ));
        }
        let mut package = Package::new(name, version, entry)?;
        package.locked = true;
        lock.packages.insert(folder, package);
    }
    Ok(lock)
}

pub(crate) fn write(lock: &Lock, tree: &Tree, manifest: &Manifest, folder: &str) -> String {
    let project = &manifest.fields;
    let mut file = Object::new();
    // A project with no name has the name of its folder.
    file.insert(
        "name".into(),
        string(project, "name").unwrap_or(folder).into(),
    );
    file.extend(
        project
            .get("version")
            .map(|version| ("version".into(), version.clone())),
    );
    file.insert("lockfileVersion".into(), 3.into());
    file.insert("requires".into(), true.into());
    let mut entries = Object::new();
    entries.insert(String::new(), project_entry(project).into());
    for (folder, package) in &tree.packages {
        let mut entry = package.fields.clone();
        for key in ["tarball", "hasBin"] {
            entry.remove(key);
        }
        if folder_name(folder) != package.name {
            entry.insert("name".into(), package.name.clone().into());
        }
        entry.insert("version".into(), package.version_text.clone().into());
        if !package.locked {
            tidy(&mut entry, &package.name);
        }
        for (flag, on) in [
            ("dev", package.dev),
            ("optional", package.optional),
            ("devOptional", package.dev_optional),
            ("peer", package.peer),
        ] {
            if on {
                entry.insert(flag.into(), true.into());
            }
        }
        entries.insert(folder.clone(), entry.into());
    }
    file.insert("packages".into(), entries.into());
    let mut out = String::new();
    let indent = if lock.before.is_empty() {
        "  "
    } else {
        &lock.before
    };
    write_value(&file.into(), "\n", indent, &mut out);
    out.push('\n');
    out
}

fn project_entry(project: &Object) -> Object {
    const KEYS: [&str; 15] = [
        "name",
        "version",
        "bin",
        "bundleDependencies",
        "cpu",
        "dependencies",
        "devDependencies",
        "engines",
        "funding",
        "libc",
        "license",
        "optionalDependencies",
        "os",
        "peerDependencies",
        "peerDependenciesMeta",
    ];
    let kept = |key: &str| {
        project
            .get(key)
            .filter(|value| is_kept(value))
            .map(|value| (key.into(), value.clone()))
    };
    let mut entry: Object = KEYS.into_iter().filter_map(kept).collect();
    if has_install_script(project) {
        entry.insert("hasInstallScript".into(), true.into());
    }
    tidy(&mut entry, string(project, "name").unwrap_or_default());
    entry
}

/// The form that npm gives to the fields of a `package.json`.
fn tidy(entry: &mut Object, name: &str) {
    let commands = commands(name, entry);
    entry.remove("bin");
    if !commands.is_empty() {
        let commands: Object = commands
            .into_iter()
            .map(|(name, path)| (name, path.into()))
            .collect();
        entry.insert("bin".into(), commands.into());
    }
    if let Some(value) = entry.remove("license") {
        entry.extend(license(&value).map(|license| ("license".into(), license.into())));
    }
    if let Some(funding) = entry.get_mut("funding") {
        let one = |value: &mut Value| {
            if let Value::String(url) = value {
                *value = Object::from_iter([("url".into(), url.as_str().into())]).into();
            }
        };
        match funding {
            Value::Array(all) => all.iter_mut().for_each(one),
            value => one(value),
        }
    }
}

const FIRST: [&str; 8] = [
    "name",
    "version",
    "lockfileVersion",
    "resolved",
    "integrity",
    "requires",
    "packages",
    "dependencies",
];

/// The form of `json-stringify-nice`: an object after every other value, then [`FIRST`], then the name. `end` is a
/// line end and the space before the last line of the value.
fn write_value(value: &Value, end: &str, indent: &str, out: &mut String) {
    let line = &format!("{end}{indent}");
    match value {
        Value::Object(object) if !object.is_empty() => {
            let mut entries: Vec<_> = object.iter().collect();
            let place = |key: &str| {
                FIRST
                    .iter()
                    .position(|first| *first == key)
                    .unwrap_or(FIRST.len())
            };
            entries.sort_by(|(a, x), (b, y)| {
                (x.is_object().cmp(&y.is_object()))
                    .then_with(|| place(a).cmp(&place(b)))
                    .then_with(|| compare(a, b))
            });
            out.push('{');
            for (i, (key, value)) in entries.into_iter().enumerate() {
                out.push_str(if i > 0 { "," } else { "" });
                out.push_str(line);
                out.push_str(&Value::from(key.as_str()).to_string());
                out.push_str(": ");
                write_value(value, line, indent, out);
            }
            out.push_str(end);
            out.push('}');
        }
        Value::Array(items) if !items.is_empty() => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                out.push_str(if i > 0 { "," } else { "" });
                out.push_str(line);
                write_value(item, line, indent, out);
            }
            out.push_str(end);
            out.push(']');
        }
        value => out.push_str(&value.to_string()),
    }
}

/// `localeCompare` of JavaScript for the characters of package names: punctuation, digits, letters; then a small
/// letter before its capital.
fn compare(a: &str, b: &str) -> Ordering {
    let weight = |c: char| match "_-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$".find(c) {
        Some(at) => (0, at as u32),
        None if c.is_ascii_digit() => (1, u32::from(c)),
        None => (2, u32::from(c.to_ascii_lowercase())),
    };
    (a.chars().map(weight).cmp(b.chars().map(weight))).then_with(|| b.cmp(a))
}
