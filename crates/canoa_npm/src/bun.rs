//! `bun.lock`, the text form. The entry of a package is `["name@1.0.0", "registry", { fields }, "integrity"]`.

use std::collections::HashMap;

use crate::json::{Object, Value, relaxed, string, texts, words};
use crate::lock::{Format, Lock};
use crate::package::{Edge, Kind, Manifest, Package, TABLES, Tables, split_version, tables};
use crate::rc::PUBLIC_REGISTRY;
use crate::tree::Tree;

const PROJECT: &str = "\n  \"workspaces\": {\n    \"\": {";
const PACKAGES: &str = "\n  \"packages\": {";

pub(crate) fn read(text: &str) -> Result<Lock, String> {
    let mut file = relaxed(text).map_err(|error| format!("{error}."))?;
    let mut lock = Lock::new(Format::Bun);
    let version = file.get("lockfileVersion").and_then(Value::as_u64);
    if !version.is_some_and(|version| version <= 3) {
        return Err("the file has a version that this `canoa` does not know.".into());
    }
    if file.get("patchedDependencies").is_some() {
        return Err(
            "`canoa install` does not know `patchedDependencies`. Use bun for this project.".into(),
        );
    }
    lock.rules = ["overrides", "catalog", "catalogs", "packageExtensions"]
        .into_iter()
        .find(|key| file.contains_key(*key));
    let project = match file.get("workspaces").and_then(Value::as_object) {
        Some(all) if all.len() == 1 => all.get("").and_then(Value::as_object),
        _ => {
            return Err(
                "`canoa install` does not know workspaces yet. Use bun for this project.".into(),
            );
        }
    };
    lock.tables = tables(project.ok_or("the project is not in the file.")?);
    // The rest of the file stays as it is, so its text is cut at the two parts that change.
    let form = "the file does not have the form that bun writes.";
    let start = text.find(PROJECT).ok_or(form)?;
    let end = start + text[start..].find("\n  },\n").ok_or(form)? + "\n  },".len();
    let packages = end + text[end..].find(PACKAGES).ok_or(form)?;
    lock.before = text[..start].into();
    lock.between = text[end..packages].into();
    let Some(Value::Object(entries)) = file.remove("packages") else {
        return Err(form.into());
    };
    let lines = text[packages..]
        .lines()
        .filter_map(|line| line.strip_prefix("    \"")?.split_once("\": "));
    let lines: HashMap<&str, &str> = lines
        .map(|(path, entry)| (path, entry.trim_end_matches(',')))
        .collect();
    for (path, entry) in &entries {
        let mut package =
            package(entry).map_err(|error| format!("`{}`: {error}", path.escape_debug()))?;
        package.text = lines.get(path.as_str()).map(|entry| entry.to_string());
        lock.packages.insert(
            folder(path)
                .ok_or_else(|| format!("`{}` is no path of packages.", path.escape_debug()))?,
            package,
        );
    }
    Ok(lock)
}

/// `a/@s/b` is `node_modules/a/node_modules/@s/b`.
fn folder(path: &str) -> Option<String> {
    let mut folder = String::new();
    let mut parts = path.split('/');
    while let Some(part) = parts.next() {
        let name = if part.starts_with('@') {
            format!("{part}/{}", parts.next()?)
        } else {
            part.into()
        };
        if !crate::is_package_name(&name) {
            return None;
        }
        folder.push_str(if folder.is_empty() {
            "node_modules/"
        } else {
            "/node_modules/"
        });
        folder.push_str(&name);
    }
    Some(folder)
}

fn package(entry: &Value) -> Result<Package, String> {
    let entry = entry.as_array().map(Vec::as_slice);
    let id = entry
        .and_then(|entry| entry.first()?.as_str())
        .ok_or("the entry has no name.")?;
    let (name, version) = split_version(id);
    let Some(
        [
            _,
            Value::String(registry),
            Value::Object(info),
            Value::String(integrity),
        ],
    ) = entry
    else {
        return Err(format!(
            "`{}` does not come from a registry.",
            id.escape_debug()
        ));
    };
    let mut fields = info.clone();
    let peers: Object = words(info, "optionalPeers")
        .into_iter()
        .map(|name| {
            (
                name.into(),
                Object::from_iter([("optional".into(), true.into())]).into(),
            )
        })
        .collect();
    fields.remove("optionalPeers");
    if !peers.is_empty() {
        fields.insert("peerDependenciesMeta".into(), peers.into());
    }
    if fields.remove("bundled").is_some() {
        fields.insert("inBundle".into(), true.into());
    }
    fields.insert("resolved".into(), registry.as_str().into());
    fields.insert("integrity".into(), integrity.as_str().into());
    let mut package = Package::new(name, version, fields)?;
    package.locked = true;
    Ok(package)
}

/// Of a package for the development that is optional too, bun writes only the optional one.
pub(crate) fn tables_of(manifest: &Manifest) -> Tables {
    let all = tables(&manifest.fields);
    let is_optional = |name: &String| all.contains_key(&("optionalDependencies", name.clone()));
    let mut own = all.clone();
    own.retain(|(table, name), _| *table != "devDependencies" || !is_optional(name));
    own
}

pub(crate) fn write(lock: &Lock, tree: &Tree, manifest: &Manifest) -> String {
    let mut out = lock.before.clone();
    out.push_str(PROJECT);
    if let Some(name) = string(&manifest.fields, "name") {
        out.push_str(&format!("\n      \"name\": {},", text(name)));
    }
    let own = tables_of(manifest);
    for table in TABLES {
        let mut entries = texts(&manifest.fields, table)
            .filter(|(name, _)| own.contains_key(&(table, name.to_string())))
            .peekable();
        if entries.peek().is_some() {
            out.push_str(&format!("\n      \"{table}\": {{"));
            entries.for_each(|(name, spec)| {
                out.push_str(&format!("\n        {}: {},", text(name), text(spec)))
            });
            out.push_str("\n      },");
        }
    }
    let edges = manifest.edges(Format::Bun);
    let optional = optional_peers(&edges);
    if !optional.is_empty() {
        out.push_str("\n      \"optionalPeers\": [");
        optional
            .iter()
            .for_each(|name| out.push_str(&format!("\n        {},", text(name))));
        out.push_str("\n      ],");
    }
    let is_empty = out.ends_with(PROJECT);
    out.push_str(if is_empty { "}," } else { "\n    }," });
    out.push_str("\n  },");
    out.push_str(&lock.between);
    out.push_str(PACKAGES);
    let mut entries: Vec<(Vec<&str>, &Package)> = Vec::new();
    for (folder, package) in &tree.packages {
        entries.push((
            folder["node_modules/".len()..]
                .split("/node_modules/")
                .collect(),
            package,
        ));
    }
    // By depth, then by the folder around, then by name.
    entries.sort_by_cached_key(|(path, _)| {
        let (name, around) = path
            .split_last()
            .map_or(("", String::new()), |(name, around)| {
                (*name, around.join("/"))
            });
        (path.len(), around, name.to_string())
    });
    for (path, package) in &entries {
        out.push_str(&format!("\n    {}: ", text(&path.join("/"))));
        match &package.text {
            Some(text) => out.push_str(text),
            None => write_package(package, &mut out),
        }
        out.push_str(",\n");
    }
    if !entries.is_empty() {
        out.push_str("  ");
    }
    out.push_str("}\n}\n");
    out
}

fn text(text: &str) -> String {
    Value::from(text).to_string()
}

fn optional_peers(edges: &[Edge]) -> Vec<&str> {
    edges
        .iter()
        .filter(|edge| edge.kind == Kind::OptionalPeer)
        .map(|edge| edge.name.as_str())
        .collect()
}

fn write_package(package: &Package, out: &mut String) {
    let resolved = string(&package.fields, "resolved").unwrap_or_default();
    let resolved = if resolved.starts_with(PUBLIC_REGISTRY) {
        ""
    } else {
        resolved
    };
    out.push_str(&format!("[{}, {}, {{", text(&package.id()), text(resolved)));
    let mut fields = Vec::new();
    for (table, takes) in [
        ("dependencies", &[Kind::Normal][..]),
        ("optionalDependencies", &[Kind::Optional]),
        ("peerDependencies", &[Kind::Peer, Kind::OptionalPeer]),
    ] {
        let edges = package
            .edges
            .iter()
            .filter(|edge| takes.contains(&edge.kind));
        let entries: Vec<String> = edges
            .map(|edge| format!("{}: {}", text(&edge.name), text(&edge.spec)))
            .collect();
        if !entries.is_empty() {
            fields.push(format!("\"{table}\": {{ {} }}", entries.join(", ")));
        }
    }
    let optional: Vec<String> = optional_peers(&package.edges)
        .into_iter()
        .map(text)
        .collect();
    if !optional.is_empty() {
        fields.push(format!("\"optionalPeers\": [{}]", optional.join(", ")));
    }
    if package.is_bundled() {
        fields.push("\"bundled\": true".into());
    }
    // In the order of bun: by length, then by name.
    let os = [
        "aix", "linux", "sunos", "win32", "darwin", "android", "freebsd", "openbsd",
    ];
    let cpu = [
        "arm", "ppc", "x32", "x64", "ia32", "mips", "s390", "arm64", "ppc64", "s390x", "mipsel",
    ];
    for (key, known) in [("os", &os[..]), ("cpu", &cpu)] {
        fields.extend(
            platforms(&words(&package.fields, key), known)
                .map(|words| format!("\"{key}\": {words}")),
        );
    }
    if let [libc @ ("glibc" | "musl")] = words(&package.fields, "libc")[..] {
        fields.push(format!("\"libc\": \"{libc}\""));
    }
    if package.fields.get("hasInstallScript").is_some() {
        fields.push("\"hasInstallScript\": true".into());
    }
    if let Some(folder) = string(&package.fields, "binDir") {
        fields.push(format!("\"binDir\": {}", text(folder)));
    }
    match package.fields.get("bin") {
        Some(Value::Object(_)) => {
            let commands = texts(&package.fields, "bin")
                .map(|(name, path)| format!("{}: {}", text(name), text(path)));
            fields.push(format!(
                "\"bin\": {{ {} }}",
                commands.collect::<Vec<_>>().join(", ")
            ));
        }
        Some(Value::String(path)) => fields.push(format!("\"bin\": {}", text(path))),
        _ => {}
    }
    if !fields.is_empty() {
        out.push_str(&format!(" {} ", fields.join(", ")));
    }
    out.push_str(&format!(
        "}}, {}]",
        text(package.integrity().unwrap_or_default())
    ));
}

/// The words of `os` or `cpu` as bun writes them: the platforms that it knows, or the ones that are left out when
/// that list is shorter.
fn platforms(words: &[&str], known: &[&str]) -> Option<String> {
    if words.is_empty() || words.contains(&"any") {
        return None;
    }
    let refused = |name: &str| {
        words
            .iter()
            .any(|word| word.strip_prefix('!') == Some(name))
    };
    let only_refuses = words.iter().all(|word| word.starts_with('!'));
    let (fit, out): (Vec<&str>, Vec<&str>) = known
        .iter()
        .copied()
        .partition(|name| !refused(name) && (only_refuses || words.contains(name)));
    let names: Vec<String> = match (fit.len(), out.len()) {
        (_, 0) => return None,
        (0, _) => return Some("\"none\"".into()),
        (fits, others) if others > fits => fit.into_iter().map(text).collect(),
        _ => out
            .into_iter()
            .map(|name| text(&format!("!{name}")))
            .collect(),
    };
    Some(match &names[..] {
        [one] => one.clone(),
        all => format!("[ {}, ]", all.join(", ")),
    })
}
