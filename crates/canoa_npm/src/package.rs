//! What a `package.json` and a registry say about a package.

use std::collections::BTreeMap;

use crate::json::{Object, Value, object, string, words};
use crate::lock::Format;
use crate::semver::{Range, Version};
use crate::{is_package_name, rc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Normal,
    Dev,
    Optional,
    Peer,
    OptionalPeer,
}

/// One dependency of a package.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Edge {
    pub name: String,
    pub spec: String,
    pub kind: Kind,
    /// The package that `pnpm-lock.yaml` names for it. The other lockfiles name a package by its folder.
    pub key: Option<String>,
    /// The archive of the package has the dependency inside.
    pub bundled: bool,
}

impl Edge {
    pub fn is_peer(&self) -> bool {
        matches!(self.kind, Kind::Peer | Kind::OptionalPeer)
    }

    /// Whether a lockfile can leave the package out, for the dependency of the package in a folder.
    pub(crate) fn can_miss(&self, from: &str) -> bool {
        !matches!(self.kind, Kind::Normal | Kind::Dev)
            || (from.is_empty() && self.name == crate::tree::COMPILER)
    }

    pub fn is_optional(&self) -> bool {
        matches!(self.kind, Kind::Optional | Kind::OptionalPeer)
    }

    /// Whether a package fits the text of the dependency. For npm and bun, a package that the project has under this
    /// name counts by its version, also when its real name is another one; `by_name` is the rule of pnpm.
    pub fn fits(&self, found: &Package, by_name: bool) -> bool {
        Spec::parse(&self.name, &self.spec).is_ok_and(|spec| {
            let is_plain = !by_name && !self.spec.trim_start().starts_with("npm:");
            (is_plain || spec.package == found.name) && spec.allows(&found.version)
        })
    }
}

pub(crate) enum Wanted {
    Any,
    Range(Range),
    Tag,
}

/// The text of a dependency: `^1.0.0`, `latest`, or `npm:other@^1.0.0` for a package under another name.
pub(crate) struct Spec {
    /// The name in the registry.
    pub package: String,
    pub text: String,
    pub wanted: Wanted,
}

impl Spec {
    fn allows(&self, version: &Version) -> bool {
        match &self.wanted {
            Wanted::Range(range) => range.contains(version),
            // A tag moves. The version of the lockfile stays until somebody asks for the package again.
            Wanted::Any | Wanted::Tag => true,
        }
    }

    pub fn parse(name: &str, text: &str) -> Result<Self, String> {
        let text = text.trim();
        let (package, text) = match text.strip_prefix("npm:") {
            None => (name, text),
            Some(alias) => split_version(alias),
        };
        if !is_package_name(package) {
            return Err(format!("`{}` is no package name.", package.escape_debug()));
        }
        let is_tag = |text: &str| {
            text.bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
        };
        let wanted = match Range::parse(text) {
            Some(_) if matches!(text, "" | "*") => Wanted::Any,
            Some(range) => Wanted::Range(range),
            None if is_tag(text) => Wanted::Tag,
            None => {
                return Err(format!(
                    "`{name}` is `{}`. `canoa install` takes a version, a range or a tag of a registry.",
                    text.escape_debug()
                ));
            }
        };
        Ok(Self {
            package: package.into(),
            text: text.into(),
            wanted,
        })
    }
}

/// `name@1.0.0` or `@scope/name@1.0.0`. The version is empty when there is none.
pub(crate) fn split_version(text: &str) -> (&str, &str) {
    match text.char_indices().skip(1).find(|(_, c)| *c == '@') {
        Some((at, _)) => (&text[..at], &text[at + 1..]),
        None => (text, ""),
    }
}

/// One version of a package.
#[derive(Clone, Debug)]
pub struct Package {
    /// The name in the registry. The folder can have another one.
    pub(crate) name: String,
    pub(crate) version: Version,
    pub(crate) version_text: String,
    /// The fields that a lockfile keeps, with the names of `package-lock.json`.
    pub(crate) fields: Object,
    pub(crate) edges: Vec<Edge>,
    /// The entry in `bun.lock` as bun wrote it.
    pub(crate) text: Option<String>,
    /// The name in `pnpm-lock.yaml`: the version, and the peer dependencies that it got.
    pub(crate) key: Option<String>,
    /// It comes from the lockfile, so what is missing there is missing for a reason.
    pub(crate) locked: bool,
    pub(crate) dev: bool,
    pub(crate) optional: bool,
    pub(crate) dev_optional: bool,
    pub(crate) peer: bool,
}

impl Package {
    pub(crate) fn new(name: &str, version: &str, fields: Object) -> Result<Self, String> {
        if !is_package_name(name) {
            return Err(format!("`{}` is no package name.", name.escape_debug()));
        }
        let parsed = Version::parse(version).ok_or_else(|| {
            format!(
                "`{name}` has the version `{}`, and that is no version.",
                version.escape_debug()
            )
        })?;
        Ok(Self {
            edges: edges(&fields, &OF_PACKAGE)
                .map_err(|error| format!("The package `{name}`: {error}"))?,
            name: name.into(),
            version: parsed,
            version_text: version.into(),
            fields,
            text: None,
            key: None,
            locked: false,
            dev: false,
            optional: false,
            dev_optional: false,
            peer: false,
        })
    }

    /// The name in the registry.
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn version(&self) -> &str {
        &self.version_text
    }

    pub(crate) fn is_for_platforms(&self) -> bool {
        self.fields.contains_key("os") || self.fields.contains_key("cpu")
    }

    /// Adds what only the document of the version has.
    pub(crate) fn add_details(&mut self, text: &str) {
        let details = object(text).unwrap_or_default();
        for key in ["libc", "license"] {
            if let Some(value) = details.get(key) {
                self.fields.entry(key).or_insert_with(|| value.clone());
            }
        }
    }

    /// `name@1.0.0`.
    pub(crate) fn id(&self) -> String {
        format!("{}@{}", self.name, self.version_text)
    }

    pub fn is_optional(&self) -> bool {
        self.optional
    }

    /// `debug` names an optional peer in `peerDependenciesMeta` only. bun and pnpm count it, and npm does not.
    pub(crate) fn add_peers_of_meta(&mut self) {
        let metas = self
            .fields
            .get("peerDependenciesMeta")
            .and_then(Value::as_object);
        for (name, _) in metas.into_iter().flatten() {
            if is_optional_peer(&self.fields, name)
                && is_package_name(name)
                && !self.edges.iter().any(|edge| edge.name == *name)
            {
                self.edges.push(Edge {
                    name: name.clone(),
                    spec: "*".into(),
                    kind: Kind::OptionalPeer,
                    key: None,
                    bundled: false,
                });
            }
        }
        self.edges.sort_by(|a, b| a.name.cmp(&b.name));
    }

    pub(crate) fn set_bundled(&mut self) {
        self.fields.insert("inBundle".into(), true.into());
    }

    /// The archive of another package has it inside, so there is nothing to load.
    pub fn is_bundled(&self) -> bool {
        self.fields.get("inBundle") == Some(&Value::Bool(true))
    }

    /// The address of the archive. A lockfile leaves out the one that every registry has.
    pub fn archive(&self, settings: &rc::Rc) -> String {
        let registry = settings.registry(&self.name);
        let known = string(&self.fields, "tarball").or_else(|| string(&self.fields, "resolved"));
        match known.filter(|address| !address.is_empty()) {
            // A lockfile names the public registry, and the project can use a mirror of it.
            Some(address) => match (address.strip_prefix(rc::PUBLIC_REGISTRY))
                .or_else(|| address.strip_prefix("http://registry.npmjs.org/"))
            {
                Some(path) => format!("{registry}{path}"),
                None if address.ends_with('/') => {
                    archive_address(address, &self.name, &self.version_text)
                }
                None => address.into(),
            },
            None => archive_address(&registry, &self.name, &self.version_text),
        }
    }

    pub fn integrity(&self) -> Option<&str> {
        string(&self.fields, "integrity").filter(|integrity| !integrity.is_empty())
    }

    /// The hash of the archive, for a registry that gives none.
    pub fn set_integrity(&mut self, integrity: String) {
        self.fields.insert("integrity".into(), integrity.into());
    }

    /// The license stands in the archive and not in the short document of the registry.
    pub fn set_license(&mut self, installed: &Installed) {
        if let (false, Some(license)) = (self.locked, &installed.license) {
            self.fields
                .entry("license")
                .or_insert_with(|| license.clone().into());
        }
    }

    /// Whether the computer fits the words of `os`, `cpu` and `libc`.
    pub(crate) fn runs_on(&self, platform: &Platform) -> bool {
        let allows = |key: &str, value: Option<&str>| {
            let words = words(&self.fields, key);
            if words.is_empty() || words == ["any"] {
                return true;
            }
            let Some(value) = value else {
                return false;
            };
            let refused = words
                .iter()
                .any(|word| word.strip_prefix('!') == Some(value));
            !refused && (words.contains(&value) || words.iter().all(|word| word.starts_with('!')))
        };
        allows("os", Some(platform.os))
            && allows("cpu", Some(platform.cpu))
            && allows("libc", platform.libc)
    }
}

/// The computer that the packages are for, in the words of Node.
pub struct Platform {
    pub os: &'static str,
    pub cpu: &'static str,
    /// `glibc` or `musl` on Linux.
    pub libc: Option<&'static str>,
}

fn archive_address(registry: &str, name: &str, version: &str) -> String {
    let file = name.rsplit('/').next().unwrap_or(name);
    // A registry leaves the build out of the name of the file.
    let version = version.split('+').next().unwrap_or(version);
    format!("{registry}{name}/-/{file}-{version}.tgz")
}

fn is_optional_peer(fields: &Object, name: &str) -> bool {
    let metas = fields.get("peerDependenciesMeta");
    let meta = metas.and_then(|metas| metas.get(name));
    meta.and_then(|meta| meta.get("optional")) == Some(&Value::Bool(true))
}

/// The tables of a package, from the weakest one to the strongest one.
const OF_PACKAGE: [(&str, Kind); 3] = [
    ("peerDependencies", Kind::Peer),
    ("dependencies", Kind::Normal),
    ("optionalDependencies", Kind::Optional),
];

/// The dependencies in some tables. A name in two tables counts one time: the last table wins.
fn edges(fields: &Object, tables: &[(&str, Kind)]) -> Result<Vec<Edge>, String> {
    let mut edges = BTreeMap::new();
    for (table, kind) in tables {
        let entries = fields.get(*table).and_then(Value::as_object);
        for (name, spec) in entries.into_iter().flatten() {
            if !is_package_name(name) {
                return Err(format!("`{}` is no package name.", name.escape_debug()));
            }
            let spec = spec
                .as_str()
                .ok_or_else(|| format!("the version of `{name}` is no text."))?;
            let kind = match kind {
                Kind::Peer if is_optional_peer(fields, name) => Kind::OptionalPeer,
                kind => *kind,
            };
            let bundled = match fields.get("bundleDependencies") {
                Some(Value::Array(names)) => names.iter().any(|item| item == name),
                all => all == Some(&Value::Bool(true)),
            };
            let edge = Edge {
                name: name.into(),
                spec: spec.into(),
                kind,
                key: None,
                bundled,
            };
            edges.insert(name, edge);
        }
    }
    Ok(edges.into_values().collect())
}

/// The dependencies of a project: the name of the table and of the package, and the text of the version.
pub(crate) type Tables = BTreeMap<(&'static str, String), String>;

pub(crate) const TABLES: [&str; 4] = [
    "dependencies",
    "devDependencies",
    "optionalDependencies",
    "peerDependencies",
];

pub(crate) fn tables(project: &Object) -> Tables {
    let table = |table| {
        crate::json::texts(project, table)
            .map(move |(name, spec)| ((table, name.into()), spec.into()))
    };
    TABLES.into_iter().flat_map(table).collect()
}

/// The tables of a project, from the weakest one to the strongest one. Each tool has its own order for a name that
/// stands in two tables.
pub(crate) fn of_project(format: Format) -> [(&'static str, Kind); 4] {
    let peer = ("peerDependencies", Kind::Peer);
    let normal = ("dependencies", Kind::Normal);
    let dev = ("devDependencies", Kind::Dev);
    let optional = ("optionalDependencies", Kind::Optional);
    match format {
        Format::Npm => [peer, normal, optional, dev],
        Format::Bun => [peer, normal, dev, optional],
        Format::Pnpm => [peer, dev, normal, optional],
    }
}

/// An optional dependency can stand among the normal ones too. The registry writes it like that, and no lockfile does.
fn remove_double(fields: &mut Object) {
    if let Some(Value::Object(optional)) = fields.get("optionalDependencies").cloned()
        && let Some(Value::Object(normal)) = fields.get_mut("dependencies")
    {
        normal.retain(|name, _| !optional.contains_key(name));
        if normal.is_empty() {
            fields.remove("dependencies");
        }
    }
}

/// The `package.json` of the project.
#[derive(Clone, Debug)]
pub struct Manifest {
    pub(crate) fields: Object,
}

impl Manifest {
    pub fn read(text: &str) -> Result<Self, String> {
        let mut fields = object(text).map_err(|error| format!("package.json: {error}."))?;
        if fields
            .get("workspaces")
            .is_some_and(|value| !value.is_null())
        {
            return Err(
                "package.json: `canoa install` does not know workspaces yet. Use the package manager of the project."
                    .into(),
            );
        }
        for format in Format::ALL {
            edges(&fields, &of_project(format))
                .map_err(|error| format!("package.json: {error}"))?;
        }
        remove_double(&mut fields);
        Ok(Self { fields })
    }

    /// The dependencies as the tool of the lockfile counts them.
    pub(crate) fn edges(&self, format: Format) -> Vec<Edge> {
        let mut edges = edges(&self.fields, &of_project(format)).unwrap_or_default();
        edges.iter_mut().for_each(|edge| edge.bundled = false);
        edges
    }

    /// The table that has a package.
    pub fn table_of(&self, name: &str) -> Option<&'static str> {
        let has = |table: &&str| {
            self.fields
                .get(*table)
                .is_some_and(|table| table.get(name).is_some())
        };
        TABLES.into_iter().find(has)
    }

    /// The setting that changes the versions of dependencies of dependencies, if there is one.
    pub(crate) fn rules(&self) -> Option<&'static str> {
        let is_there =
            |object: &Object, key: &str| object.get(key).is_some_and(|value| !value.is_null());
        let pnpm = self.fields.get("pnpm").and_then(Value::as_object);
        ["overrides", "resolutions"]
            .into_iter()
            .find(|key| is_there(&self.fields, key) || pnpm.is_some_and(|pnpm| is_there(pnpm, key)))
    }
}

/// What the `package.json` of an installed package says to the installer.
#[derive(Debug, Default)]
pub struct Installed {
    name: Option<String>,
    version: Option<String>,
    /// The commands of the package: a name, and a path inside the package folder.
    pub commands: Vec<(String, String)>,
    pub has_install_script: bool,
    /// The packages that the archive has inside.
    pub bundled: Vec<String>,
    /// The names of the packages that it uses.
    pub uses: Vec<String>,
    license: Option<String>,
}

impl Installed {
    pub fn read(text: &str) -> Self {
        let Ok(fields) = object(text) else {
            return Self::default();
        };
        let name = string(&fields, "name");
        let bundled = ["bundleDependencies", "bundledDependencies"].iter();
        Self {
            commands: commands(name.unwrap_or_default(), &fields),
            has_install_script: has_install_script(&fields),
            bundled: bundled
                .flat_map(|key| words(&fields, key))
                .map(str::to_string)
                .collect(),
            uses: OF_PACKAGE
                .iter()
                .flat_map(|(table, _)| crate::json::texts(&fields, table))
                .map(|(name, _)| name.into())
                .collect(),
            license: fields.get("license").and_then(license),
            version: string(&fields, "version").map(str::to_string),
            name: name.map(str::to_string),
        }
    }

    /// The registry can write a version in another way than the archive: without a `v`, or without the build.
    pub fn is(&self, package: &Package) -> bool {
        let version = self.version.as_deref().and_then(Version::parse);
        self.name.as_ref() == Some(&package.name) && version.as_ref() == Some(&package.version)
    }
}

pub(crate) fn has_install_script(fields: &Object) -> bool {
    let scripts = fields.get("scripts").and_then(Value::as_object);
    ["preinstall", "install", "postinstall"]
        .iter()
        .any(|name| scripts.is_some_and(|scripts| scripts.contains_key(*name)))
}

pub(crate) fn license(value: &Value) -> Option<String> {
    let text = value.as_str().or_else(|| value.get("type")?.as_str())?;
    Some(text.into())
}

/// `bin`: a path with the name of the package, or names and paths. A name becomes a file of `.bin`, and a path stays
/// inside the package.
pub(crate) fn commands(name: &str, fields: &Object) -> Vec<(String, String)> {
    let one = string(fields, "bin").map(|path| (name, path));
    one.into_iter()
        .chain(crate::json::texts(fields, "bin"))
        .filter_map(|(name, path)| {
            let name = name.rsplit('/').next()?;
            let path = path.trim_start_matches("./");
            let stays = !path.contains(['\\', ':'])
                && path.split('/').all(|part| !matches!(part, "" | "." | ".."));
            (is_package_name(name) && stays).then(|| (name.into(), path.into()))
        })
        .collect()
}

/// The fields of the registry that a lockfile keeps.
const KEPT: [&str; 14] = [
    "bin",
    "bundleDependencies",
    "cpu",
    "dependencies",
    "deprecated",
    "engines",
    "funding",
    "hasInstallScript",
    "libc",
    "optionalDependencies",
    "os",
    "peerDependencies",
    "peerDependenciesMeta",
    "acceptDependencies",
];

/// No lockfile keeps an empty object or a false value.
pub(crate) fn is_kept(value: &Value) -> bool {
    match value {
        Value::Null | Value::Bool(false) => false,
        Value::String(text) => !text.is_empty(),
        Value::Array(items) => !items.is_empty(),
        Value::Object(object) => !object.is_empty(),
        _ => true,
    }
}

/// What a registry knows about one package.
#[derive(Debug)]
pub struct Metadata {
    name: String,
    /// The address of the registry, with `/` at its end.
    registry: String,
    tags: BTreeMap<String, Version>,
    versions: Vec<(Version, String, Object)>,
    /// The versions that are too young for the project.
    young: usize,
}

impl Metadata {
    /// `newest` is a time in the form of the registry (`2026-01-31T00:00:00.000Z`): a later version does not exist for
    /// this project, and neither does a version with no time. Gives `None` when the short document cannot say it.
    pub fn read(
        name: &str,
        registry: &str,
        text: &str,
        newest: Option<&str>,
        settings: &rc::Rc,
    ) -> Result<Option<Self>, String> {
        let mut document = object(text)
            .map_err(|error| format!("The registry gave no document for `{name}`: {error}."))?;
        let times = document.remove("time");
        let newest = newest.filter(|newest| {
            // Nothing in the document is younger than its last change.
            string(&document, "modified").is_none_or(|modified| modified > *newest)
        });
        if newest.is_some() && times.is_none() {
            return Ok(None);
        }
        let is_old = |version: &str| {
            newest.is_none_or(|newest| {
                let time = times
                    .as_ref()
                    .and_then(|times| times.get(version)?.as_str());
                time.is_some_and(|time| time <= newest)
                    || settings.is_exempt_from_age(name, version)
            })
        };
        let mut young = 0;
        let tags = crate::json::texts(&document, "dist-tags")
            .filter_map(|(tag, version)| Some((tag.to_string(), Version::parse(version)?)))
            .collect();
        let mut versions = Vec::new();
        if let Some(Value::Object(all)) = document.remove("versions") {
            for (text, fields) in all {
                if let (Some(version), Value::Object(fields)) = (Version::parse(&text), fields) {
                    if is_old(&text) {
                        versions.push((version, text, fields));
                    } else {
                        young += 1;
                    }
                }
            }
        }
        versions.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(Some(Self {
            name: name.into(),
            registry: registry.into(),
            tags,
            versions,
            young,
        }))
    }

    /// The version that npm takes: the tag `latest` when it fits, else the highest version that fits and is not
    /// deprecated, else the highest that fits. The version also fits the ranges of `others`.
    pub(crate) fn pick(&self, spec: &Spec, others: &[Edge]) -> Result<Package, String> {
        let others: Vec<Spec> = others
            .iter()
            .filter_map(|edge| Spec::parse(&edge.name, &edge.spec).ok())
            .collect();
        let fits_all = |version: &Version| others.iter().all(|other| other.allows(version));
        let is_deprecated = |fields: &Object| fields.contains_key("deprecated");
        let find = |version: &Version| self.versions.iter().find(|(found, ..)| found == version);
        let highest = |fits: &dyn Fn(&Version) -> bool| {
            let fitting = || {
                self.versions
                    .iter()
                    .rev()
                    .filter(|(version, ..)| fits(version) && fits_all(version))
            };
            fitting()
                .find(|(.., fields)| !is_deprecated(fields))
                .or_else(|| fitting().next())
        };
        let latest = self.tags.get("latest").filter(|version| fits_all(version));
        let of_tag = |version: &Version| {
            // The version of the tag can be too young.
            find(version).or_else(|| highest(&|other| other < version && !other.is_prerelease()))
        };
        let found = match &spec.wanted {
            Wanted::Tag => self.tags.get(&spec.text).and_then(of_tag),
            Wanted::Any => latest.and_then(of_tag).or_else(|| highest(&|_| true)),
            Wanted::Range(range) => latest
                .filter(|version| range.contains(version))
                .and_then(find)
                .filter(|(.., fields)| !is_deprecated(fields))
                .or_else(|| highest(&|version| range.contains(version))),
        };
        let Some((_, version, fields)) = found else {
            if self.versions.is_empty() {
                let old = if self.young > 0 {
                    " that is old enough for the settings of the project"
                } else {
                    ""
                };
                return Err(format!(
                    "The registry has no version of `{}`{old}.",
                    self.name
                ));
            }
            let young = match self.young {
                0 => "",
                _ => {
                    " Some versions are too young for the project: its settings want a smallest age."
                }
            };
            return Err(format!(
                "The registry has no version of `{}` that fits `{}`.{young}",
                self.name, spec.text
            ));
        };
        self.package(version, fields)
    }

    fn package(&self, version: &str, document: &Object) -> Result<Package, String> {
        let mut fields = Object::new();
        for key in KEPT {
            if let Some(value) = document.get(key).filter(|value| is_kept(value)) {
                fields.insert(key.into(), value.clone());
            }
        }
        // The old spelling of the same key.
        if let Some(value) = document
            .get("bundledDependencies")
            .filter(|value| is_kept(value))
        {
            fields
                .entry("bundleDependencies")
                .or_insert_with(|| value.clone());
        }
        if let Some(license) = document.get("license").and_then(license) {
            fields.insert("license".into(), license.into());
        }
        // The long document has the scripts, and the short one has the answer.
        if has_install_script(document) {
            fields.insert("hasInstallScript".into(), true.into());
        }
        remove_double(&mut fields);
        let archive = document.get("dist").and_then(Value::as_object);
        let Some((archive, address)) =
            archive.and_then(|archive| Some((archive, string(archive, "tarball")?)))
        else {
            return Err(format!(
                "The registry gave no archive for `{}` {version}.",
                self.name
            ));
        };
        fields.insert("resolved".into(), address.into());
        // `pnpm-lock.yaml` names an archive that is not at the usual address.
        if address != archive_address(&self.registry, &self.name, version) {
            fields.insert("tarball".into(), address.into());
        }
        let sha1 = || {
            Some(format!(
                "sha1-{}",
                rc::encode(&hex(string(archive, "shasum")?)?)
            ))
        };
        if let Some(integrity) = string(archive, "integrity")
            .map(str::to_string)
            .or_else(sha1)
        {
            fields.insert("integrity".into(), integrity.into());
        }
        Package::new(&self.name, version, fields)
    }
}

fn hex(text: &str) -> Option<Vec<u8>> {
    let digits: Option<Vec<u8>> = text
        .chars()
        .map(|c| c.to_digit(16).map(|digit| digit as u8))
        .collect();
    let digits = digits.filter(|digits| digits.len() % 2 == 0)?;
    Some(
        digits
            .chunks(2)
            .map(|pair| pair[0] << 4 | pair[1])
            .collect(),
    )
}
