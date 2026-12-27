//! `pnpm-lock.yaml`, version 9. It names a package by its version and by the peer dependencies that it got, such as
//! `react-dom@19.0.0(react@19.0.0)`, and it says for each dependency which of these packages is the one.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use ring::digest::{SHA256, digest};

use crate::json::{Object, Value, string, texts};
use crate::lock::{Format, Lock};
use crate::package::{Edge, Kind, Manifest, Package, Tables, split_version, tables};
use crate::tree::Tree;
use crate::yaml;

const TOP: [&str; 13] = [
    "lockfileVersion",
    "settings",
    "catalogs",
    "overrides",
    "packageExtensionsChecksum",
    "pnpmfileChecksum",
    "untrackedPnpmfileReadPackageHook",
    "ignoredOptionalDependencies",
    "patchedDependencies",
    "importers",
    "packages",
    "snapshots",
    "time",
];

const ORDER: [&str; 14] = [
    "resolution",
    "engines",
    "cpu",
    "os",
    "libc",
    "deprecated",
    "hasBin",
    "peerDependencies",
    "peerDependenciesMeta",
    "dependencies",
    "optionalDependencies",
    "transitivePeerDependencies",
    "optional",
    "bundledDependencies",
];

/// The fields of a package that go into the file as they are.
const FIELDS: [&str; 7] = [
    "engines",
    "cpu",
    "os",
    "libc",
    "deprecated",
    "hasBin",
    "bundledDependencies",
];

pub(crate) fn read(text: &str) -> Result<Lock, String> {
    let mut lock = Lock::new(Format::Pnpm);
    // A first document can have the version of pnpm itself. It stays as it is.
    let main = match text
        .strip_prefix("---\n")
        .and_then(|rest| rest.find("\n---\n"))
    {
        Some(at) => at + "---\n\n---\n".len(),
        None => 0,
    };
    lock.before = text[..main].into();
    let mut file = yaml::read(text[main..].trim_start_matches("---\n"))?;
    if string(&file, "lockfileVersion") != Some("9.0") {
        return Err("`canoa install` knows the version 9.0 of the file. Run `pnpm install` with a newer pnpm.".into());
    }
    if let Some(key) = file
        .keys()
        .find(|key| !TOP.contains(&key.as_str()) || *key == "patchedDependencies")
    {
        return Err(format!(
            "`canoa install` does not know `{key}`. Use pnpm for this project."
        ));
    }
    lock.rules = [
        "overrides",
        "catalogs",
        "packageExtensionsChecksum",
        "pnpmfileChecksum",
        "ignoredOptionalDependencies",
    ]
    .into_iter()
    .find(|key| file.contains_key(*key));
    let mut take = |key: &str| match file.remove(key) {
        Some(Value::Object(object)) => object,
        _ => Object::new(),
    };
    let (projects, infos, snapshots) = (take("importers"), take("packages"), take("snapshots"));
    lock.rest = file;
    if projects.keys().any(|path| path != ".") {
        return Err(
            "`canoa install` does not know workspaces yet. Use pnpm for this project.".into(),
        );
    }
    if let Some(project) = projects.get(".").and_then(Value::as_object) {
        for (table, entries) in project {
            let Some(table) = GROUPS.into_iter().find(|name| name == table) else {
                if table == "dependenciesMeta" {
                    continue;
                }
                return Err(format!(
                    "`canoa install` does not know `{}` of the project.",
                    table.escape_debug()
                ));
            };
            for (name, entry) in entries.as_object().into_iter().flatten() {
                let text = |key: &str| entry.get(key).and_then(Value::as_str);
                let (spec, version) = text("specifier")
                    .zip(text("version"))
                    .ok_or(format!("`{name}` has no version."))?;
                lock.tables.insert((table, name.clone()), spec.into());
                lock.keys.insert(name.clone(), key(name, version)?);
            }
        }
    }
    for (key, snapshot) in snapshots {
        let id = key.split('(').next().unwrap_or(&key);
        let info = infos
            .get(id)
            .and_then(Value::as_object)
            .ok_or(format!("`{id}` is not under `packages`."))?;
        let package = package(&key, id, info, &snapshot)
            .map_err(|error| format!("`{}`: {error}", key.escape_debug()))?;
        lock.store.insert(key, package);
    }
    let missing = lock.keys.values().chain(
        lock.store
            .values()
            .flat_map(|package| package.edges.iter().filter_map(|edge| edge.key.as_ref())),
    );
    if let Some(key) = missing
        .into_iter()
        .find(|key| !lock.store.contains_key(*key))
    {
        return Err(format!(
            "`{}` is not under `snapshots`.",
            key.escape_debug()
        ));
    }
    Ok(lock)
}

const GROUPS: [&str; 3] = ["dependencies", "devDependencies", "optionalDependencies"];

/// `1.0.0(b@2.0.0)` is a version of the package with the name, and `c@1.0.0` is another package under this name.
fn key(name: &str, version: &str) -> Result<String, String> {
    let is_whole = version.starts_with('@')
        || version
            .split(['(', ':'])
            .next()
            .is_some_and(|start| start.contains('@'));
    let key = if is_whole {
        version.into()
    } else {
        format!("{name}@{version}")
    };
    let id = key.split('(').next().unwrap_or(&key);
    if version.starts_with("link:") || split_version(id).1.contains([':', '/']) {
        return Err(format!(
            "`{name}` comes from `{}` and not from a registry.",
            version.escape_debug()
        ));
    }
    Ok(key)
}

fn package(whole: &str, id: &str, info: &Object, snapshot: &Value) -> Result<Package, String> {
    let (name, version) = split_version(id);
    let mut fields = Object::new();
    for (key, value) in info {
        match key.as_str() {
            "resolution" => {
                let resolution = value.as_object().ok_or("`resolution` is no object.")?;
                if let Some(key) = resolution
                    .keys()
                    .find(|key| !matches!(key.as_str(), "integrity" | "tarball"))
                {
                    return Err(format!(
                        "it does not come from a registry: it has `{}`.",
                        key.escape_debug()
                    ));
                }
                fields.extend(resolution.clone());
            }
            "peerDependencies" | "peerDependenciesMeta" => {
                fields.insert(key.clone(), value.clone());
            }
            key if FIELDS.contains(&key) => {
                fields.insert(key.into(), value.clone());
            }
            key => {
                return Err(format!(
                    "`canoa install` does not know `{}`.",
                    key.escape_debug()
                ));
            }
        }
    }
    let snapshot = snapshot.as_object().ok_or("the entry is no object.")?;
    if let Some(names) = snapshot.get("transitivePeerDependencies") {
        fields.insert("transitivePeerDependencies".into(), names.clone());
    }
    // The tables of the snapshot have versions, and the peer dependencies have ranges.
    let mut package = Package::new(name, version, fields)?;
    for table in ["dependencies", "optionalDependencies"] {
        for (name, version) in texts(snapshot, table) {
            let key = key(name, version)?;
            if !crate::is_package_name(name) {
                return Err(format!("`{}` is no package name.", name.escape_debug()));
            }
            if let Some(peer) = package.edges.iter_mut().find(|edge| edge.name == name) {
                peer.key = Some(key);
                continue;
            }
            let kind = if table == "dependencies" {
                Kind::Normal
            } else {
                Kind::Optional
            };
            let spec = format!("npm:{}", key.split('(').next().unwrap_or(&key));
            package.edges.push(Edge {
                name: name.into(),
                spec,
                kind,
                key: Some(key),
                bundled: false,
            });
        }
    }
    package.key = Some(whole.into());
    package.locked = true;
    Ok(package)
}

/// The tables of `package.json` as pnpm sees them: one table for each name, and the peer dependencies of the project
/// among the normal ones when pnpm adds them.
pub(crate) fn tables_of(manifest: &Manifest, adds_peers: bool) -> Tables {
    let mut names: BTreeMap<String, (&'static str, String)> = BTreeMap::new();
    let all = tables(&manifest.fields);
    let mut take = |from: &str, to: &'static str| {
        for ((table, name), spec) in &all {
            if *table == from {
                names.insert(name.clone(), (to, spec.clone()));
            }
        }
    };
    if adds_peers {
        take("peerDependencies", "dependencies");
    }
    take("devDependencies", "devDependencies");
    take("dependencies", "dependencies");
    take("optionalDependencies", "optionalDependencies");
    names
        .into_iter()
        .map(|(name, (table, spec))| ((table, name), spec))
        .collect()
}

/// A package of the tree and what it says in the file.
struct Entry {
    key: String,
    /// The names of the peer dependencies that the packages below it want from outside.
    from_below: BTreeSet<String>,
}

pub(crate) fn write(lock: &Lock, tree: &Tree, manifest: &Manifest) -> String {
    let entries = entries(tree);
    let version = |name: &str, folder: &str| {
        let key = &entries[folder].key;
        let own = key
            .strip_prefix(name)
            .and_then(|rest| rest.strip_prefix('@'));
        Value::from(own.unwrap_or(key))
    };
    let mut project = Object::new();
    for ((table, name), spec) in lock.tables_of(manifest) {
        let Some(folder) = tree
            .packages
            .contains_key(&format!("node_modules/{name}"))
            .then(|| format!("node_modules/{name}"))
        else {
            continue;
        };
        let entry = Object::from_iter([
            ("specifier".into(), spec.into()),
            ("version".into(), version(&name, &folder)),
        ]);
        let table = project.entry(table).or_insert_with(|| Object::new().into());
        table
            .as_object_mut()
            .map(|table| table.insert(name, entry.into()));
    }
    if let Some(meta) = manifest.fields.get("dependenciesMeta") {
        project.insert("dependenciesMeta".into(), meta.clone());
    }
    let mut infos = Object::new();
    let mut snapshots = Object::new();
    for (folder, package) in &tree.packages {
        let entry = &entries[folder.as_str()];
        infos.insert(package.id(), info(package).into());
        let mut snapshot = Object::new();
        for (edge, found) in links_of(tree, folder) {
            let Some(found) = found else { continue };
            let table = if edge.is_optional() {
                "optionalDependencies"
            } else {
                "dependencies"
            };
            let table = snapshot
                .entry(table)
                .or_insert_with(|| Object::new().into());
            table
                .as_object_mut()
                .map(|table| table.insert(edge.name.clone(), version(&edge.name, &found)));
        }
        if package.key.as_ref() == Some(&entry.key) {
            let names = package.fields.get("transitivePeerDependencies");
            snapshot
                .extend(names.map(|names| ("transitivePeerDependencies".into(), names.clone())));
        } else if !entry.from_below.is_empty() {
            let names: Vec<Value> = entry
                .from_below
                .iter()
                .map(|name| name.as_str().into())
                .collect();
            snapshot.insert("transitivePeerDependencies".into(), names.into());
        }
        // The same package can stand in two folders. It is optional when every one of them is.
        let others = snapshots
            .get(&entry.key)
            .is_none_or(|old: &Value| old.get("optional").is_some());
        if package.optional && others {
            snapshot.insert("optional".into(), true.into());
        }
        snapshots.insert(entry.key.clone(), snapshot.into());
    }
    let mut file = lock.rest.clone();
    let projects = Object::from_iter([(".".into(), project.into())]);
    file.extend([("importers".into(), projects.into())]);
    file.insert("packages".into(), infos.into());
    file.insert("snapshots".into(), snapshots.into());
    let mut out = lock.before.clone();
    for (i, key) in TOP
        .iter()
        .filter(|key| file.contains_key(**key))
        .enumerate()
    {
        out.push_str(if i > 0 { "\n" } else { "" });
        let value = &file[*key];
        match value.as_object() {
            // An empty line stands around each package.
            Some(entries)
                if matches!(*key, "importers" | "packages" | "snapshots")
                    && !entries.is_empty() =>
            {
                out.push_str(&format!("{key}:\n"));
                for (name, entry) in entries {
                    out.push('\n');
                    yaml::write(
                        &Object::from_iter([(name.clone(), entry.clone())]),
                        &ORDER,
                        1,
                        &mut out,
                    );
                }
            }
            _ => yaml::write(
                &Object::from_iter([(key.to_string(), value.clone())]),
                &ORDER,
                0,
                &mut out,
            ),
        }
    }
    out
}

fn info(package: &Package) -> Object {
    let mut info = Object::new();
    let field = |key: &str| {
        package
            .fields
            .get(key)
            .map(|value| (key.to_string(), value.clone()))
    };
    info.insert(
        "resolution".into(),
        Object::from_iter(["integrity", "tarball"].into_iter().filter_map(field)).into(),
    );
    info.extend(FIELDS.into_iter().filter_map(field));
    if !package.locked {
        // The words of the registry in the form of pnpm.
        for key in ["cpu", "os", "libc"] {
            if let Some(Value::String(word)) = info.get(key) {
                let words = vec![Value::from(word.as_str())];
                info.insert(key.into(), words.into());
            }
        }
        if package.fields.contains_key("bin") {
            info.insert("hasBin".into(), true.into());
        }
        if let Some((_, names)) = field("bundleDependencies") {
            info.insert("bundledDependencies".into(), names);
        }
        if !info.get("engines").is_none_or(Value::is_object) {
            info.remove("engines");
        }
    }
    let mut peers = Object::new();
    let mut metas = Object::new();
    for edge in package.edges.iter().filter(|edge| edge.is_peer()) {
        peers.insert(edge.name.clone(), edge.spec.clone().into());
        if edge.kind == Kind::OptionalPeer {
            metas.insert(
                edge.name.clone(),
                Object::from_iter([("optional".into(), true.into())]).into(),
            );
        }
    }
    for (key, entries) in [("peerDependencies", peers), ("peerDependenciesMeta", metas)] {
        if !entries.is_empty() {
            info.insert(key.into(), entries.into());
        }
    }
    info
}

/// What a package finds. A peer dependency that the lockfile left out stays out, also when a folder above has it.
fn links_of<'a>(tree: &'a Tree, folder: &str) -> Vec<(&'a Edge, Option<String>)> {
    let locked = tree.packages[folder].locked;
    let links = tree.links(folder).into_iter();
    links
        .map(|(edge, found)| (edge, found.filter(|_| !locked || edge.key.is_some())))
        .collect()
}

/// The key of every package. A package of the lockfile keeps its key while its dependencies are the same.
fn entries(tree: &Tree) -> HashMap<&str, Entry> {
    // The folder that a link names, with the life of the tree.
    let known = |found: Option<String>| {
        tree.packages
            .get_key_value(&found?)
            .map(|(folder, _)| folder.as_str())
    };
    let known_links = |folder| {
        links_of(tree, folder)
            .into_iter()
            .map(|(edge, found)| (edge, known(found)))
            .collect()
    };
    let links: BTreeMap<&str, Vec<(&Edge, Option<&str>)>> = tree
        .packages
        .keys()
        .map(|folder| (folder.as_str(), known_links(folder)))
        .collect();
    let mut kept: BTreeMap<&str, &str> = BTreeMap::new();
    kept.extend(
        tree.packages
            .iter()
            .filter_map(|(folder, package)| Some((folder.as_str(), package.key.as_deref()?))),
    );
    loop {
        let changed: Vec<&str> = (kept.keys().copied())
            .filter(|folder| {
                links[folder].iter().any(|(edge, found)| {
                    edge.key.as_deref() != found.and_then(|found| kept.get(found).copied())
                })
            })
            .collect();
        if changed.is_empty() {
            break;
        }
        kept.retain(|folder, _| !changed.contains(folder));
    }
    // The peer dependencies that a package gets from above, for itself and for the packages below it.
    let mut outside: Outside = BTreeMap::new();
    for (folder, links) in &links {
        let peers = links.iter().filter(|(edge, _)| edge.is_peer());
        outside.insert(
            folder,
            peers
                .map(|(edge, found)| (edge.name.as_str(), *found))
                .collect(),
        );
    }
    loop {
        let mut more = Vec::new();
        for (folder, links) in &links {
            let own = links.iter().filter(|(edge, _)| !edge.is_peer());
            for below in own.clone().filter_map(|(_, found)| *found) {
                for (name, found) in &outside[below] {
                    let is_here = *found == Some(*folder)
                        || own
                            .clone()
                            .any(|(edge, own)| edge.name == *name && own == found);
                    if !is_here && !outside[folder].contains_key(name) {
                        more.push((*folder, *name, *found));
                    }
                }
            }
        }
        if more.is_empty() {
            break;
        }
        for (folder, name, found) in more {
            outside.entry(folder).or_default().insert(name, found);
        }
    }
    let keys = keys(tree, &kept, &outside);
    let from_below = |folder: &str| {
        let own = |name: &&str| {
            links[folder]
                .iter()
                .any(|(edge, _)| edge.is_peer() && edge.name == *name)
        };
        outside[folder]
            .keys()
            .filter(|name| !own(name))
            .map(|name| name.to_string())
            .collect()
    };
    keys.into_iter()
        .map(|(folder, key)| {
            (
                folder,
                Entry {
                    from_below: from_below(folder),
                    key,
                },
            )
        })
        .collect()
}

/// The peer dependencies that a package gets from above, by name, and the folders where it finds them.
type Outside<'a> = BTreeMap<&'a str, BTreeMap<&'a str, Option<&'a str>>>;

/// The key of a package: its own name and version, and the keys of the packages that it gets from above. Packages that
/// get each other from above have only the name and version of the other one.
fn keys<'a>(
    tree: &Tree,
    kept: &BTreeMap<&'a str, &str>,
    outside: &Outside<'a>,
) -> HashMap<&'a str, String> {
    let peers = |folder: &str| outside[folder].values().copied().flatten();
    let above = |folder: &'a str| {
        let mut above = HashSet::new();
        let mut next: Vec<&str> = peers(folder).collect();
        while let Some(folder) = next.pop() {
            if above.insert(folder) {
                next.extend(peers(folder));
            }
        }
        above
    };
    let above: HashMap<&str, HashSet<&str>> = outside
        .keys()
        .map(|folder| (*folder, above(folder)))
        .collect();
    // With itself, a package has more above it than each of its peer dependencies has, so the smallest set comes first.
    // Only the packages of a circle have sets of one size, and they do not wait for each other.
    let mut folders: Vec<&str> = outside.keys().copied().collect();
    folders
        .sort_by_key(|folder| above[folder].len() + usize::from(!above[folder].contains(folder)));
    let mut keys: HashMap<&str, String> = HashMap::new();
    for folder in folders {
        let key = match kept.get(folder) {
            Some(key) => key.to_string(),
            None => {
                let name = |peer: &str| match above[peer].contains(folder) {
                    true => tree.packages[peer].id(),
                    false => keys[peer].clone(),
                };
                let names: BTreeSet<String> = peers(folder).map(name).collect();
                tree.packages[folder].id() + &suffix(names)
            }
        };
        keys.insert(folder, key);
    }
    keys
}

/// The end of a key. pnpm writes the hash of a long one.
fn suffix(names: BTreeSet<String>) -> String {
    let mut names = names.into_iter().collect::<Vec<_>>().join(")(");
    if names.len() > 1000 {
        let hash = digest(&SHA256, names.as_bytes());
        names = hash.as_ref()[..16]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
    }
    match names.as_str() {
        "" => names,
        _ => format!("({names})"),
    }
}
