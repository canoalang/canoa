//! The tree of `node_modules`: which version of each package stands in which folder.
//!
//! A program finds a package in the nearest `node_modules` above it. So a package goes into the highest folder where
//! it hides no other version from the packages below. A folder is a text such as `node_modules/a/node_modules/@s/b`,
//! and the empty text is the project.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

use crate::is_package_name;
use crate::lock::{Format, Lock};
use crate::package::{
    Edge, Kind, Manifest, Metadata, Package, Platform, Spec, Wanted, split_version,
};

/// A package that a person asks for: `words`, `words@^1.2`, `@acme/ui@next` or `short@npm:long-name@1`.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub name: String,
    spec: String,
}

impl Request {
    pub fn parse(text: &str) -> Result<Self, String> {
        let (name, spec) = split_version(text);
        if !is_package_name(name) {
            return Err(format!(
                "`{}` is no package of a registry.",
                text.escape_debug()
            ));
        }
        Spec::parse(name, spec)?;
        Ok(Self {
            name: name.into(),
            spec: spec.into(),
        })
    }
}

/// What the tree asks a registry. Each answer has the order of the question, and `None` for what is not there.
pub trait Registry {
    /// The documents of packages, with every version.
    fn documents(&mut self, names: &[String]) -> Result<Vec<Option<Metadata>>, String>;
    /// The texts of one version each, by name and version. They have fields that the document of a package leaves out.
    fn versions(&mut self, packages: &[(String, String)]) -> Result<Vec<Option<String>>, String>;
}

/// The package of this program. A template of `canoa new` names it, and a project works without it.
pub(crate) const COMPILER: &str = "canoa";

/// A wrong pair of packages can need each other in new folders without end.
const DEEPEST: usize = 40;

pub struct Tree {
    pub packages: BTreeMap<String, Package>,
    /// What the user should know, such as a peer dependency with a wrong version.
    pub warnings: Vec<String>,
    lock: Lock,
    /// The dependencies of the project.
    root: Vec<Edge>,
    documents: HashMap<String, Option<Metadata>>,
    /// The optional packages that the registry could not give.
    failed: BTreeSet<(String, String)>,
    /// Another tool chose the versions by rules that this program does not know, so every version of the lockfile is
    /// right.
    trusts: bool,
}

impl Tree {
    /// Starts with the packages of a lockfile, so that a version changes only when it has to.
    pub fn new(lock: Lock) -> Self {
        Self {
            packages: lock.packages.clone(),
            warnings: Vec::new(),
            root: Vec::new(),
            documents: HashMap::new(),
            failed: BTreeSet::new(),
            trusts: false,
            lock,
        }
    }

    /// Takes the newest version that a request allows, puts it at the top, and gives the text for `package.json`.
    pub fn request(
        &mut self,
        request: &Request,
        registry: &mut dyn Registry,
    ) -> Result<String, String> {
        let spec = Spec::parse(
            &request.name,
            if request.spec.is_empty() {
                "latest"
            } else {
                &request.spec
            },
        )?;
        self.load(vec![spec.package.clone()], registry)?;
        let package = self.pick(&spec)?;
        let version = match &spec.wanted {
            Wanted::Range(_) => spec.text.clone(),
            _ => format!("^{}", package.version()),
        };
        let text = if spec.package == request.name {
            version
        } else {
            format!("npm:{}@{version}", spec.package)
        };
        // The lockfile can have this version already, with its own dependencies.
        let key = self.lock.keys.get(&request.name);
        if key.is_none_or(|key| self.lock.store[key].id() != package.id()) {
            self.lock.keys.remove(&request.name);
            self.put(folder("", &request.name), package);
        }
        Ok(text)
    }

    /// Adds what is missing and removes what nothing needs. Gives whether the lockfile has to be written again.
    pub fn resolve(
        &mut self,
        manifest: &Manifest,
        registry: &mut dyn Registry,
    ) -> Result<bool, String> {
        self.complete(manifest, registry)?;
        if !self.has_changed(manifest) {
            return Ok(false);
        }
        self.warn();
        self.complete_details(registry)?;
        if self.lock.format == Format::Pnpm {
            // This lockfile has no folders. The next command finds them from the text, so this one does the same.
            let mut tree = Self::new(Lock::read(self.lock.format, &self.lock_text(manifest, ""))?);
            tree.complete(manifest, registry)?;
            tree.warnings.append(&mut self.warnings);
            *self = tree;
        }
        Ok(true)
    }

    /// A new package for some platforms gets its `libc`. Without it, Linux gets the packages for glibc and for musl.
    fn complete_details(&mut self, registry: &mut dyn Registry) -> Result<(), String> {
        let is_open = |package: &&mut Package| !package.locked && package.is_for_platforms();
        let mut open: Vec<_> = self.packages.values_mut().filter(is_open).collect();
        if open.is_empty() {
            return Ok(());
        }
        let names = open
            .iter()
            .map(|package| (package.name().into(), package.version().into()));
        let texts = registry.versions(&names.collect::<Vec<_>>())?;
        for (package, text) in open.iter_mut().zip(texts) {
            text.iter().for_each(|text| package.add_details(text));
        }
        Ok(())
    }

    fn complete(&mut self, manifest: &Manifest, registry: &mut dyn Registry) -> Result<(), String> {
        let file = self.lock.format.file_name();
        let tables = self.lock.tables_of(manifest);
        if let Some(rules) = manifest.rules().or(self.lock.rules) {
            if tables != self.lock.tables {
                return Err(format!(
                    "`canoa install` does not know `{rules}`, so it can install what {file} says and change nothing. \
                     Use the package manager of the project for this change."
                ));
            }
            self.trusts = true;
        }
        self.root = manifest.edges.clone();
        self.root
            .retain(|edge| !edge.is_peer() || self.lock.adds_peers());
        for i in 0..self.root.len() {
            if self.is_locked(&self.root[i]) {
                self.root[i].key = self.lock.keys.get(&self.root[i].name).cloned();
            }
        }
        loop {
            let mut open = self.open(false);
            if open.is_empty() {
                open = self.open(true);
            }
            if open.is_empty() {
                break;
            }
            if let (true, Some((from, edge))) = (
                self.trusts,
                open.iter().find(|(_, edge)| edge.key.is_none()),
            ) {
                return Err(format!(
                    "{file} has no `{}`, and {} needs it.",
                    edge.name,
                    called(from)
                ));
            }
            let mut names = BTreeSet::new();
            for (from, edge) in open.iter().filter(|(_, edge)| edge.key.is_none()) {
                let spec = Spec::parse(&edge.name, &edge.spec)
                    .map_err(|error| format!("{}: {error}", called(from)))?;
                names.insert(spec.package);
            }
            self.load(names.into_iter().collect(), registry)?;
            for (from, edge) in open {
                self.add(&from, &edge)?;
            }
        }
        let used = self.reach(|_| true);
        self.packages.retain(|folder, _| used.contains(folder));
        self.mark();
        Ok(())
    }

    fn has_changed(&self, manifest: &Manifest) -> bool {
        let names: BTreeSet<String> = self
            .packages
            .iter()
            .map(|(folder, package)| {
                package
                    .key
                    .clone()
                    .unwrap_or_else(|| format!("{folder} {}", package.id()))
            })
            .collect();
        self.lock.tables_of(manifest) != self.lock.tables || names != self.lock.names()
    }

    /// Whether the lockfile knows this dependency of the project.
    fn is_locked(&self, edge: &Edge) -> bool {
        let mut tables = self.lock.tables.iter();
        tables.any(|((_, name), spec)| *name == edge.name && *spec == edge.spec)
    }

    /// Whether the project itself depends on a package.
    pub fn is_direct(&self, name: &str) -> bool {
        self.root.iter().any(|edge| edge.name == name)
    }

    /// The text of the lockfile. `name` is the folder of the project.
    pub fn lock_text(&self, manifest: &Manifest, name: &str) -> String {
        self.lock.text(self, manifest, name)
    }

    fn load(&mut self, mut names: Vec<String>, registry: &mut dyn Registry) -> Result<(), String> {
        names.retain(|name| !self.documents.contains_key(name));
        if !names.is_empty() {
            let documents = registry.documents(&names)?;
            self.documents.extend(names.into_iter().zip(documents));
        }
        Ok(())
    }

    fn pick(&self, spec: &Spec) -> Result<Package, String> {
        match self.documents.get(&spec.package) {
            Some(Some(document)) => {
                let mut package = document.pick(spec)?;
                if self.lock.format != Format::Npm {
                    package.add_peers_of_meta();
                }
                Ok(package)
            }
            _ => Err(format!("The registry has no package `{}`.", spec.package)),
        }
    }

    fn edges(&self, folder: &str) -> &[Edge] {
        self.packages
            .get(folder)
            .map_or(&self.root, |package| &package.edges)
    }

    fn accepts(&self, edge: &Edge, found: &Package) -> bool {
        self.trusts || edge.accepts(found)
    }

    /// Whether the folder above is the last one for the dependencies of the package in `at`. In a lockfile of bun, a
    /// package that came inside another one uses nothing from outside of it.
    fn ends_bundle(&self, at: &str) -> bool {
        self.lock.format == Format::Bun && self.packages.get(at).is_some_and(Package::is_bundled)
    }

    /// The folder where the package in `from` finds the dependency.
    fn lookup(&self, from: &str, edge: &Edge) -> Option<String> {
        let mut at = from;
        let mut is_last = false;
        loop {
            let found = folder(at, &edge.name);
            if self.packages.contains_key(&found) {
                return Some(found);
            }
            if at.is_empty() || edge.bundled || is_last {
                return None;
            }
            is_last = self.ends_bundle(at);
            at = parent_folder(at);
        }
    }

    /// The dependencies of the package in a folder, and where it finds them.
    pub(crate) fn links(&self, folder: &str) -> Vec<(&Edge, Option<String>)> {
        self.edges(folder)
            .iter()
            .map(|edge| (edge, self.lookup(folder, edge)))
            .collect()
    }

    /// The dependencies that find no right package, breadth-first from the project. A peer dependency waits until the
    /// others have their place, because one of them can bring it.
    fn open(&self, peers: bool) -> Vec<(String, Edge)> {
        let mut open = Vec::new();
        self.walk(
            |_| true,
            |from, edge, found| {
                let locked = match self.packages.get(from) {
                    Some(package) => package.locked,
                    None => self.is_locked(edge),
                };
                let right = match found {
                    // A wrong peer dependency is a warning.
                    Some(found) => edge.is_peer() || self.accepts(edge, &self.packages[found]),
                    // The archive has it inside, or the lockfile is right to leave it out.
                    None => {
                        edge.key.is_none()
                            && (edge.bundled && self.lock.format != Format::Bun
                                || edge.kind == Kind::OptionalPeer
                                || (locked && edge.can_miss(from)))
                    }
                };
                let is_wanted = !edge.is_peer() || edge.key.is_some() || self.lock.adds_peers();
                if !right
                    && is_wanted
                    && edge.is_peer() == peers
                    && !self.failed.contains(&(from.into(), edge.name.clone()))
                {
                    open.push((from.to_string(), edge.clone()));
                }
            },
        );
        open
    }

    fn add(&mut self, from: &str, edge: &Edge) -> Result<(), String> {
        // A package that an earlier dependency brought can be right for this one, or stand in the place of `from`.
        if !from.is_empty() && !self.packages.contains_key(from) {
            return Ok(());
        }
        if let Some(found) = self.lookup(from, edge)
            && (edge.is_peer() || self.accepts(edge, &self.packages[&found]))
        {
            return Ok(());
        }
        let picked = match &edge.key {
            Some(key) => Ok(self.lock.store[key].clone()),
            None => Spec::parse(&edge.name, &edge.spec).and_then(|spec| self.pick(&spec)),
        };
        let mut package = match picked {
            Ok(package) => package,
            Err(_) if edge.kind == Kind::Optional || (from.is_empty() && edge.name == COMPILER) => {
                if edge.name == COMPILER {
                    self.warnings.push(format!(
                        "The registry has no version of `{COMPILER}` that is right for package.json, so the scripts of \
                         the project use the `{COMPILER}` that this computer has."
                    ));
                }
                self.failed.insert((from.into(), edge.name.clone()));
                return Ok(());
            }
            Err(error) if from.is_empty() => return Err(error),
            Err(error) => return Err(format!("{error} {} needs it.", folder_name(from))),
        };
        let place = if edge.bundled {
            package.set_bundled();
            from.into()
        } else {
            // A package shares its peer dependency with the package that uses it.
            let start = if edge.is_peer() {
                parent_folder(from)
            } else {
                from
            };
            self.place(start, &edge.name, &package)
        };
        let place = folder(&place, &edge.name);
        if place.matches("node_modules/").count() > DEEPEST {
            return Err(format!(
                "The versions of `{}` need each other without end.",
                edge.name
            ));
        }
        self.put(place, package);
        Ok(())
    }

    /// The highest folder from `start` upwards where the package hides nothing that a package below needs, and where
    /// it finds the peer dependencies that the lockfile gives to it.
    fn place(&self, start: &str, name: &str, package: &Package) -> String {
        let mut best = start;
        let mut at = start;
        let mut is_last = false;
        while !at.is_empty() && !is_last {
            is_last = self.ends_bundle(at);
            at = parent_folder(at);
            let place = folder(at, name);
            let finds_peers = |edge: &Edge| {
                let found = self.lookup(&place, edge);
                found.is_none_or(|found| edge.key.is_none() || edge.accepts(&self.packages[&found]))
            };
            if self.packages.contains_key(&place)
                || self.hides(at, name, package)
                || !package
                    .edges
                    .iter()
                    .filter(|edge| edge.is_peer())
                    .all(finds_peers)
            {
                break;
            }
            best = at;
        }
        best.into()
    }

    /// Whether a package looks for `name` from `at` or below, finds it above `at` today, and would find a wrong
    /// version in `at`.
    fn hides(&self, at: &str, name: &str, package: &Package) -> bool {
        let is_below = |folder: &str| {
            at.is_empty()
                || folder == at
                || folder
                    .strip_prefix(at)
                    .is_some_and(|rest| rest.starts_with('/'))
        };
        let edges = self
            .packages
            .iter()
            .flat_map(|(from, package)| package.edges.iter().map(move |edge| (from, edge)));
        edges
            .filter(|(from, edge)| edge.name == name && is_below(from))
            .filter(|(_, edge)| !edge.accepts(package))
            .any(|(from, edge)| match self.lookup(from, edge) {
                Some(found) => !is_below(parent_folder(&found)),
                // The lockfile has the right one, and it has no place yet.
                None => edge.key.is_some(),
            })
    }

    /// Puts a package into a folder. What stood below another version goes away.
    fn put(&mut self, place: String, package: Package) {
        let below = format!("{place}/");
        if self
            .packages
            .get(&place)
            .is_none_or(|old| old.id() != package.id() || old.key != package.key)
        {
            self.packages
                .retain(|folder, _| !folder.starts_with(&below));
        }
        self.remove_copies(&place, &package);
        self.packages.insert(place, package);
    }

    /// Removes the copies of a package below, when their users find the one in `place` without them.
    fn remove_copies(&mut self, place: &str, package: &Package) {
        let name = folder_name(place);
        let is_free = |folder: &str| {
            let mut at = parent_folder(folder);
            while at != parent_folder(place) {
                if at.is_empty() {
                    return false;
                }
                at = parent_folder(at);
                let above = self::folder(at, name);
                if above != place && self.packages.contains_key(&above) {
                    return false;
                }
            }
            let below = format!("{folder}/");
            !self
                .packages
                .keys()
                .any(|folder| folder.starts_with(&below))
        };
        let copies = self.packages.iter().filter(|(folder, copy)| {
            folder_name(folder) == name
                && *folder != place
                && copy.id() == package.id()
                && copy.key == package.key
                && !copy.is_bundled()
                && is_free(folder)
        });
        for folder in copies.map(|(folder, _)| folder.clone()).collect::<Vec<_>>() {
            self.packages.remove(&folder);
        }
    }

    /// Goes through the dependencies that `follow` takes, each package one time.
    fn walk(
        &self,
        follow: impl Fn(&Edge) -> bool,
        mut see: impl FnMut(&str, &Edge, Option<&String>),
    ) {
        let mut seen = BTreeSet::from([String::new()]);
        let mut queue = VecDeque::from([String::new()]);
        while let Some(from) = queue.pop_front() {
            for edge in self.edges(&from).iter().filter(|edge| follow(edge)) {
                let found = self.lookup(&from, edge);
                see(&from, edge, found.as_ref());
                if let Some(found) = found
                    && seen.insert(found.clone())
                {
                    queue.push_back(found);
                }
            }
        }
    }

    /// The folders that the project reaches.
    fn reach(&self, follow: impl Fn(&Edge) -> bool) -> BTreeSet<String> {
        let mut reached = BTreeSet::new();
        self.walk(follow, |_, _, found| reached.extend(found.cloned()));
        reached
    }

    /// Says for each package whether only the development, an optional or a peer dependency needs it.
    fn mark(&mut self) {
        let without = |dev: bool, optional: bool, peer: bool| {
            self.reach(|edge| {
                !(dev && edge.kind == Kind::Dev
                    || optional && edge.is_optional()
                    || peer && edge.is_peer())
            })
        };
        let (no_dev, no_optional) = (without(true, false, false), without(false, true, false));
        let (neither, no_peer) = (without(true, true, false), without(false, false, true));
        for (folder, package) in &mut self.packages {
            package.dev = !no_dev.contains(folder);
            package.optional = !no_optional.contains(folder);
            package.dev_optional = !package.dev && !package.optional && !neither.contains(folder);
            package.peer = !no_peer.contains(folder);
        }
    }

    fn warn(&mut self) {
        let mut warnings = BTreeSet::new();
        self.walk(
            |_| true,
            |from, edge, found| {
                if let Some(found) = found.map(|found| &self.packages[found])
                    && edge.is_peer()
                    && !edge.fits(found)
                {
                    let (name, spec, version) = (&edge.name, &edge.spec, found.version());
                    warnings.insert(format!(
                        "{} wants `{name}` {spec}, and the version here is {version}.",
                        called(from)
                    ));
                }
            },
        );
        self.warnings.extend(warnings);
    }

    /// The folders that a computer needs. An optional package for another platform is left out, with everything that
    /// only it needs. A package that is not optional and does not fit is an error.
    pub fn folders_for(&self, platform: &Platform) -> Result<BTreeSet<String>, String> {
        let mut wanted = BTreeSet::new();
        let mut queue = VecDeque::from([String::new()]);
        while let Some(from) = queue.pop_front() {
            for found in self.links(&from).into_iter().filter_map(|(_, found)| found) {
                let package = &self.packages[&found];
                if !package.runs_on(platform) {
                    if package.optional {
                        continue;
                    }
                    let (os, cpu) = (platform.os, platform.cpu);
                    return Err(format!(
                        "{} {} does not run on {os} {cpu}.",
                        package.name,
                        package.version()
                    ));
                }
                if wanted.insert(found.clone()) {
                    queue.push_back(found);
                }
            }
        }
        Ok(wanted)
    }
}

fn folder(parent: &str, name: &str) -> String {
    let slash = if parent.is_empty() { "" } else { "/" };
    format!("{parent}{slash}node_modules/{name}")
}

/// The folder whose `node_modules` holds this one. The empty text is the project.
pub fn parent_folder(folder: &str) -> &str {
    folder
        .rfind("/node_modules/")
        .map_or("", |at| &folder[..at])
}

/// The name of the package in a folder.
pub fn folder_name(folder: &str) -> &str {
    let start = folder
        .rfind("node_modules/")
        .map_or(0, |at| at + "node_modules/".len());
    &folder[start..]
}

fn called(folder: &str) -> &str {
    if folder.is_empty() {
        "The project"
    } else {
        folder_name(folder)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The documents of some packages: the name, the version, and the other fields.
    struct Shelf(Vec<(&'static str, &'static str, &'static str)>);

    impl Registry for Shelf {
        fn documents(&mut self, names: &[String]) -> Result<Vec<Option<Metadata>>, String> {
            let document = |name: &String| {
                let versions = self.0.iter().filter(|(package, ..)| package == name);
                let versions: Vec<_> = versions
                    .map(|(_, version, fields)| {
                        let comma = if fields.is_empty() { "" } else { "," };
                        format!(r#""{version}":{{"name":"{name}","version":"{version}","dist":{{"tarball":"https://registry.npmjs.org/{name}/-/{name}-{version}.tgz","integrity":"sha512-{name}{version}"}}{comma}{fields}}}"#)
                    })
                    .collect();
                let last = self.0.iter().rfind(|(package, ..)| package == name)?.1;
                let text = format!(
                    r#"{{"name":"{name}","dist-tags":{{"latest":"{last}"}},"versions":{{{}}}}}"#,
                    versions.join(",")
                );
                Some(Metadata::read(
                    name,
                    "https://registry.npmjs.org/",
                    &text,
                    None,
                ))
            };
            names
                .iter()
                .map(|name| document(name).transpose())
                .collect()
        }

        fn versions(
            &mut self,
            packages: &[(String, String)],
        ) -> Result<Vec<Option<String>>, String> {
            Ok(packages
                .iter()
                .map(|_| Some(r#"{"libc":["musl"]}"#.into()))
                .collect())
        }
    }

    struct Nothing;

    impl Registry for Nothing {
        fn documents(&mut self, names: &[String]) -> Result<Vec<Option<Metadata>>, String> {
            Err(format!("asked for {names:?}"))
        }
        fn versions(&mut self, _: &[(String, String)]) -> Result<Vec<Option<String>>, String> {
            Err("asked for versions".into())
        }
    }

    fn shelf() -> Shelf {
        Shelf(vec![
            ("base", "1.0.0", ""),
            ("base", "1.2.0", ""),
            ("base", "2.0.0", ""),
            ("old", "1.0.0", r#""dependencies":{"base":"^1.0.0"}"#),
            ("new", "1.0.0", r#""dependencies":{"base":"^2.0.0"}"#),
            ("plugin", "1.0.0", r#""peerDependencies":{"base":"1"}"#),
            (
                "meta",
                "1.0.0",
                r#""peerDependenciesMeta":{"base":{"optional":true}}"#,
            ),
            ("ring-a", "1.0.0", r#""dependencies":{"ring-b":"1"}"#),
            ("ring-b", "1.0.0", r#""dependencies":{"ring-a":"1"}"#),
            (
                "native",
                "1.0.0",
                r#""optionalDependencies":{"for-musl":"1","gone":"1"}"#,
            ),
            ("for-musl", "1.0.0", r#""os":["linux"],"cpu":["x64"]"#),
        ])
    }

    fn folders(tree: &Tree) -> Vec<String> {
        let short = |folder: &str| folder.replace("node_modules/", "");
        let packages = tree.packages.iter();
        packages
            .map(|(folder, package)| format!("{} {}", short(folder), package.version()))
            .collect()
    }

    /// A project without a lockfile of a tool, with some dependencies.
    fn resolve(format: Format, project: &str) -> (Tree, Manifest) {
        let manifest = Manifest::read(project).unwrap();
        let mut tree = Tree::new(Lock::new(format));
        assert!(tree.resolve(&manifest, &mut shelf()).unwrap());
        (tree, manifest)
    }

    #[test]
    fn a_package_goes_to_the_highest_folder_where_it_hides_nothing() {
        let project = |dependencies: &str| format!(r#"{{"dependencies":{{{dependencies}}}}}"#);
        for (dependencies, expected) in [
            (r#""old":"1""#, vec!["base 1.2.0", "old 1.0.0"]),
            (
                r#""new":"1","old":"1""#,
                vec!["base 2.0.0", "new 1.0.0", "old 1.0.0", "old/base 1.2.0"],
            ),
            (
                r#""base":"1.0.0","new":"1","old":"1""#,
                vec!["base 1.0.0", "new 1.0.0", "new/base 2.0.0", "old 1.0.0"],
            ),
            // The missing peer dependency comes too, and it is the one of the project.
            (r#""plugin":"1""#, vec!["base 1.2.0", "plugin 1.0.0"]),
            (r#""meta":"1""#, vec!["meta 1.0.0"]),
            (r#""ring-a":"1""#, vec!["ring-a 1.0.0", "ring-b 1.0.0"]),
            (r#""native":"1""#, vec!["for-musl 1.0.0", "native 1.0.0"]),
            (r#""short":"npm:base@1.0""#, vec!["short 1.0.0"]),
        ] {
            let (tree, _) = resolve(Format::Npm, &project(dependencies));
            assert_eq!(folders(&tree), expected, "{dependencies}");
            assert!(
                tree.warnings.is_empty(),
                "{dependencies}: {:?}",
                tree.warnings
            );
        }
        let (tree, _) = resolve(Format::Npm, &project(r#""plugin":"1","base":"2""#));
        assert_eq!(folders(&tree), ["base 2.0.0", "plugin 1.0.0"]);
        assert_eq!(
            tree.warnings,
            ["plugin wants `base` 1, and the version here is 2.0.0."]
        );
    }

    #[test]
    fn a_lockfile_reads_back_to_the_same_tree_and_text() {
        let project = r#"{"name":"app","dependencies":{"native":"1","new":"1","plugin":"1"},"devDependencies":{"old":"1"}}"#;
        let bun = "{\n  \"lockfileVersion\": 1,\n  \"workspaces\": {\n    \"\": {},\n  },\n  \"packages\": {}\n}\n";
        let pnpm = "lockfileVersion: '9.0'\n\nsettings:\n  autoInstallPeers: true\n  excludeLinksFromLockfile: false\n\nimporters:\n\n  .: {}\n";
        for (format, empty) in [
            (
                Format::Npm,
                "{\n\t\"lockfileVersion\": 3,\n\t\"packages\": {}\n}\n",
            ),
            (Format::Bun, bun),
            (Format::Pnpm, pnpm),
        ] {
            let manifest = Manifest::read(project).unwrap();
            let mut tree = Tree::new(Lock::read(format, empty).unwrap());
            assert!(tree.resolve(&manifest, &mut shelf()).unwrap(), "{format:?}");
            let text = tree.lock_text(&manifest, "app");
            let mut again = Tree::new(Lock::read(format, &text).unwrap());
            assert!(
                !again.resolve(&manifest, &mut Nothing).unwrap(),
                "{format:?}\n{text}"
            );
            assert_eq!(folders(&again), folders(&tree), "{format:?}");
            assert_eq!(again.lock_text(&manifest, "app"), text, "{format:?}");
            // The newest version is not chosen again, and a package that nobody needs goes away.
            let less = Manifest::read(r#"{"name":"app","devDependencies":{"old":"1"}}"#).unwrap();
            assert!(again.resolve(&less, &mut Nothing).unwrap(), "{format:?}");
            assert_eq!(
                folders(&again).len(),
                2,
                "{format:?}: {:?}",
                folders(&again)
            );
        }
    }

    #[test]
    fn a_platform_gets_only_its_packages() {
        let (tree, _) = resolve(Format::Npm, r#"{"dependencies":{"native":"1"}}"#);
        let count = |os, libc| {
            tree.folders_for(&Platform {
                os,
                cpu: "x64",
                libc,
            })
            .unwrap()
            .len()
        };
        assert_eq!(
            (
                count("linux", Some("musl")),
                count("linux", Some("glibc")),
                count("darwin", None)
            ),
            (2, 1, 1)
        );
        let (tree, _) = resolve(Format::Npm, r#"{"dependencies":{"for-musl":"1"}}"#);
        let error = tree
            .folders_for(&Platform {
                os: "darwin",
                cpu: "x64",
                libc: None,
            })
            .unwrap_err();
        assert!(error.contains("does not run on darwin x64"), "{error}");
    }

    #[test]
    fn rules_of_another_tool_allow_no_change() {
        let project = r#"{"dependencies":{"old":"1"},"overrides":{"base":"2"}}"#;
        let mut tree = Tree::new(Lock::new(Format::Npm));
        let error = tree
            .resolve(&Manifest::read(project).unwrap(), &mut shelf())
            .unwrap_err();
        assert!(error.contains("does not know `overrides`"), "{error}");
        let lock = r#"{"lockfileVersion":3,"packages":{"":{"dependencies":{"old":"1"}},
            "node_modules/base":{"version":"2.0.0"},"node_modules/old":{"version":"1.0.0","dependencies":{"base":"^1.0.0"}}}}"#;
        let mut tree = Tree::new(Lock::read(Format::Npm, lock).unwrap());
        assert!(
            !tree
                .resolve(&Manifest::read(project).unwrap(), &mut Nothing)
                .unwrap()
        );
        assert_eq!(folders(&tree), ["base 2.0.0", "old 1.0.0"]);
    }

    #[test]
    fn a_request_gives_the_text_for_the_manifest() {
        let mut tree = Tree::new(Lock::new(Format::Npm));
        for (request, text) in [
            ("base", "^2.0.0"),
            ("base@1", "1"),
            ("base@latest", "^2.0.0"),
            ("short@npm:base@^1.0", "npm:base@^1.0"),
            ("short@npm:base", "npm:base@^2.0.0"),
        ] {
            assert_eq!(
                tree.request(&Request::parse(request).unwrap(), &mut shelf())
                    .unwrap(),
                text,
                "{request}"
            );
        }
        for bad in [
            "",
            "../a",
            "a b",
            "@a",
            "x@file:../x",
            "x@git+ssh://h/x",
            "https://h/x.tgz",
        ] {
            assert!(Request::parse(bad).is_err(), "{bad}");
        }
    }
}
