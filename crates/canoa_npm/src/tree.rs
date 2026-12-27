//! The tree of `node_modules`: which version of each package stands in which folder.
//!
//! A program finds a package in the nearest `node_modules` above it. So a package goes into the highest folder where
//! it hides no other version from the packages below. A folder is a text such as `node_modules/a/node_modules/@s/b`,
//! and the empty text is the project.
//!
//! What the lockfile says about its own packages is right, also when another tool chose a version by a rule that this
//! program does not have. Only a dependency that is new, or that lost its package, gets a version here.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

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
/// Each round gives a version to at least one dependency, and one round goes one step down from the project.
const MOST_ROUNDS: usize = 2000;

pub struct Tree {
    pub packages: BTreeMap<String, Package>,
    /// What the user should know, such as a peer dependency with a wrong version.
    pub warnings: Vec<String>,
    lock: Lock,
    /// The dependencies of the project.
    root: Vec<Edge>,
    documents: HashMap<String, Option<Metadata>>,
    /// The optional packages that the registry could not give, and the peer dependencies that nothing can satisfy:
    /// the folder of the package that asks, and the name.
    given_up: BTreeSet<(String, String)>,
    /// The packages of the lockfile that only an optional peer dependency names. The other tool left them there.
    left_over: BTreeSet<String>,
    /// Whether a missing peer dependency is added, and a wrong one is an error where npm has one.
    adds_peers: bool,
}

impl Tree {
    /// Starts with the packages of a lockfile, so that a version changes only when it has to. With `legacy_peers`, the
    /// setting `legacy-peer-deps` of npm, peer dependencies are the work of the user.
    pub fn new(lock: Lock, legacy_peers: bool) -> Self {
        let mut tree = Self {
            packages: lock.packages.clone(),
            warnings: Vec::new(),
            root: lock.edges(),
            documents: HashMap::new(),
            given_up: BTreeSet::new(),
            left_over: BTreeSet::new(),
            adds_peers: lock.adds_peers() && !legacy_peers,
            lock,
        };
        let needed = tree.reach(|edge, _| edge.kind != Kind::OptionalPeer);
        let folders = tree.packages.keys();
        tree.left_over = folders
            .filter(|folder| !needed.contains(*folder))
            .cloned()
            .collect();
        tree
    }

    /// Takes the newest version that each request allows, puts it at the top, and gives the texts for `package.json`.
    pub fn request(
        &mut self,
        requests: &[Request],
        registry: &mut dyn Registry,
    ) -> Result<Vec<String>, String> {
        let specs = requests
            .iter()
            .map(|request| Spec::parse(&request.name, &request.spec))
            .collect::<Result<Vec<_>, _>>()?;
        self.load(
            specs.iter().map(|spec| spec.package.clone()).collect(),
            registry,
        )?;
        let picked = specs.iter().map(|spec| self.pick(spec, &[]));
        let mut packages = picked.collect::<Result<Vec<_>, _>>()?;
        // Without a wish for a version, the other packages of the project say which one is right: the plugins of eslint
        // can want an older one than the newest.
        for i in 0..requests.len() {
            let name = &requests[i].name;
            let own = self.root.iter().filter_map(|edge| self.direct(&edge.name));
            let own = own.filter(|(name, _)| requests.iter().all(|other| other.name != *name));
            let peers: Vec<Edge> = own
                .map(|(_, package)| package)
                .chain(&packages)
                .flat_map(|package| &package.edges)
                .filter(|edge| edge.is_peer() && edge.name == *name)
                .cloned()
                .collect();
            if matches!(specs[i].wanted, Wanted::Any)
                && let Ok(package) = self.pick(&specs[i], &peers)
            {
                packages[i] = package;
            }
        }
        let mut texts = Vec::new();
        for ((request, spec), package) in requests.iter().zip(specs).zip(packages) {
            let version = match &spec.wanted {
                Wanted::Range(_) => spec.text.clone(),
                _ => format!("^{}", package.version()),
            };
            texts.push(if spec.package == request.name {
                version
            } else {
                format!("npm:{}@{version}", spec.package)
            });
            // The lockfile can have this version already, with its own dependencies.
            let old = self.direct(&request.name);
            if old.is_none_or(|(_, old)| old.id() != package.id()) {
                self.lock.keys.remove(&request.name);
                self.put(folder("", &request.name), package);
            }
        }
        Ok(texts)
    }

    /// The package that the lockfile gives to a dependency of the project.
    fn direct<'a>(&'a self, name: &'a str) -> Option<(&'a str, &'a Package)> {
        let package = match self.lock.keys.get(name) {
            Some(key) => self.lock.store.get(key),
            None => self.packages.get(&folder("", name)),
        };
        Some((name, package?))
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
            let lock = Lock::read(self.lock.format, &self.lock_text(manifest, ""))?;
            let mut tree = Self::new(lock, !self.adds_peers);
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
        let rules = manifest.rules().or(self.lock.rules);
        if let Some(rules) = rules
            && self.lock.tables_of(manifest) != self.lock.tables
        {
            return Err(format!(
                "`canoa install` does not know `{rules}`, so it can install what {file} says and change nothing. \
                 Use the package manager of the project for this change."
            ));
        }
        self.root = manifest.edges(self.lock.format);
        let adds_peers = self.adds_peers;
        self.root.retain(|edge| !edge.is_peer() || adds_peers);
        for i in 0..self.root.len() {
            if self.is_locked(&self.root[i]) {
                self.root[i].key = self.lock.keys.get(&self.root[i].name).cloned();
            }
        }
        for round in 0.. {
            let open = self.open();
            if open.is_empty() {
                break;
            }
            if let (true, Some((from, edge))) = (
                rules.is_some(),
                open.iter().find(|(_, edge)| edge.key.is_none()),
            ) {
                return Err(format!(
                    "{file} has no right `{}`, and {} needs it.",
                    edge.name,
                    called(from)
                ));
            }
            if round == MOST_ROUNDS {
                return Err(without_end(&open[0].1.name));
            }
            let mut names = BTreeSet::new();
            for (from, edge) in open.iter().filter(|(_, edge)| edge.key.is_none()) {
                let spec = Spec::parse(&edge.name, &edge.spec)
                    .map_err(|error| format!("{}: {error}", called(from)))?;
                names.insert(spec.package);
            }
            self.load(names.into_iter().collect(), registry)?;
            for (from, edge) in open {
                if edge.is_peer() && !from.is_empty() {
                    self.add_peer(&from, &edge)?;
                } else {
                    self.add(&from, &edge, &mut Vec::new())?;
                }
            }
        }
        let used = self
            .reach(|edge, found| edge.kind != Kind::OptionalPeer || self.left_over.contains(found));
        self.packages.retain(|folder, _| used.contains(folder));
        self.mark();
        Ok(())
    }

    /// A lockfile with packages that nothing needs stays as it is until the project changes.
    fn has_changed(&self, manifest: &Manifest) -> bool {
        let known = self.lock.names();
        let mut names = self.packages.iter().map(|(folder, package)| {
            let key = package.key.clone();
            key.unwrap_or_else(|| format!("{folder} {}", package.id()))
        });
        self.lock.tables_of(manifest) != self.lock.tables
            || names.any(|name| !known.contains(&name))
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

    /// The version for a dependency that also fits the other ones. A version of the lockfile comes before a new one.
    fn choose(&self, edge: &Edge, others: &[Edge]) -> Result<Package, String> {
        if let Some(key) = &edge.key {
            return Ok(self.lock.store[key].clone());
        }
        let spec = Spec::parse(&edge.name, &edge.spec)?;
        let fits = |package: &&Package| {
            package.name == spec.package
                && !package.is_bundled()
                && others
                    .iter()
                    .chain([edge])
                    .all(|edge| self.accepts(edge, package))
        };
        // A package of pnpm with peer dependencies, also below it, belongs to its place.
        let is_free = |package: &&Package| {
            let key = package.key.as_deref().unwrap_or_default();
            !key.contains('(') && !package.edges.iter().any(Edge::is_peer)
        };
        let store = self.lock.store.values().filter(is_free);
        let locked = self.lock.packages.values().chain(store).filter(fits);
        match locked.max_by(|a, b| a.version.cmp(&b.version)) {
            Some(package) => Ok(package.clone()),
            None => self.pick(&spec, others),
        }
    }

    fn pick(&self, spec: &Spec, others: &[Edge]) -> Result<Package, String> {
        let Some(Some(document)) = self.documents.get(&spec.package) else {
            return Err(format!("The registry has no package `{}`.", spec.package));
        };
        let mut package = document.pick(spec, others)?;
        if self.lock.format != Format::Npm {
            package.add_peers_of_meta();
        }
        Ok(package)
    }

    fn edges(&self, folder: &str) -> &[Edge] {
        self.packages
            .get(folder)
            .map_or(&self.root, |package| &package.edges)
    }

    fn accepts(&self, edge: &Edge, found: &Package) -> bool {
        let is_key = edge.key.is_some() && found.key == edge.key;
        // The project can give a new version to a peer dependency of a package that stays.
        let is_free = edge.key.is_none() || (edge.is_peer() && found.key.is_none());
        is_key || (is_free && edge.fits(found, self.lock.format == Format::Pnpm))
    }

    /// Whether the lockfile itself gives the package in `found` to a dependency.
    fn is_from_lock(&self, from: &str, edge: &Edge, found: &str) -> bool {
        let stays = |folder: &str| {
            let old = self.lock.packages.get(folder);
            old.is_some_and(|old| {
                self.packages[folder].locked && self.packages[folder].id() == old.id()
            })
        };
        let is_known = if from.is_empty() {
            self.is_locked(edge)
        } else {
            stays(from)
        };
        is_known
            && stays(found)
            && lookup(&self.lock.packages, self.lock.format, from, edge).as_deref() == Some(found)
    }

    /// Whether the dependency needs no work.
    fn is_right(&self, from: &str, edge: &Edge, found: Option<&str>) -> bool {
        if self.given_up.contains(&(from.into(), edge.name.clone())) {
            return true;
        }
        let Some(found) = found else {
            let is_locked = match self.packages.get(from) {
                Some(package) => package.locked,
                None => self.is_locked(edge),
            };
            // The archive has it inside, or the lockfile is right to leave it out.
            return edge.key.is_none()
                && (edge.bundled && self.lock.format != Format::Bun
                    || edge.kind == Kind::OptionalPeer
                    || (is_locked && edge.can_miss(from)))
                || (edge.is_peer() && edge.key.is_none() && !self.adds_peers);
        };
        // The lockfile of pnpm has no folders, so it says about an optional peer dependency only that there is none.
        let is_none = edge.kind == Kind::OptionalPeer
            && edge.key.is_none()
            && self.lock.format == Format::Pnpm
            && self
                .packages
                .get(from)
                .is_some_and(|package| package.locked);
        self.accepts(edge, &self.packages[found])
            || self.is_from_lock(from, edge, found)
            || is_none
            || (edge.is_peer() && edge.key.is_none() && !self.adds_peers)
    }

    /// The folder where the package in `from` finds the dependency.
    fn lookup(&self, from: &str, edge: &Edge) -> Option<String> {
        lookup(&self.packages, self.lock.format, from, edge)
    }

    /// The dependencies of the package in a folder, and where it finds them.
    pub(crate) fn links(&self, folder: &str) -> Vec<(&Edge, Option<String>)> {
        self.edges(folder)
            .iter()
            .map(|edge| (edge, self.lookup(folder, edge)))
            .collect()
    }

    /// The dependencies that need work, breadth-first from the project. The peer dependencies of a package come as soon
    /// as the packages next to it have their places, because the packages below have to leave them their place.
    fn open(&self) -> Vec<(String, Edge)> {
        let mut open = Vec::new();
        let mut peers = Vec::new();
        self.walk(
            |_, _| true,
            |from, edge, found| {
                if !self.is_right(from, edge, found) {
                    let is_next_to_it = edge.is_peer() && !from.is_empty();
                    let open = if is_next_to_it { &mut peers } else { &mut open };
                    open.push((from.to_string(), edge.clone()));
                }
            },
        );
        let around: HashSet<&str> = open.iter().map(|(from, _)| from.as_str()).collect();
        peers.retain(|(from, _)| !around.contains(parent_folder(from)));
        if peers.is_empty() { open } else { peers }
    }

    /// Gives a dependency a package. `around` has the names that wait for this one, in the same folder.
    fn add(&mut self, from: &str, edge: &Edge, around: &mut Vec<String>) -> Result<(), String> {
        // A package that an earlier dependency brought can be right for this one, or stand in the place of `from`.
        let is_there = from.is_empty() || self.packages.contains_key(from);
        if !is_there || self.is_right(from, edge, self.lookup(from, edge).as_deref()) {
            return Ok(());
        }
        let mut package = match self.choose(edge, &[]) {
            Ok(package) => package,
            Err(_) if edge.kind == Kind::Optional || (from.is_empty() && edge.name == COMPILER) => {
                if edge.name == COMPILER {
                    self.warnings.push(format!(
                        "The registry has no version of `{COMPILER}` that is right for package.json, so the scripts of \
                         the project use the `{COMPILER}` that this computer has."
                    ));
                }
                self.given_up.insert((from.into(), edge.name.clone()));
                return Ok(());
            }
            Err(error) if from.is_empty() => return Err(error),
            Err(error) => return Err(format!("{error} {} needs it.", folder_name(from))),
        };
        // A package shares its peer dependencies with the package that uses it, so these come first.
        around.push(edge.name.clone());
        for peer in package.edges.iter().filter(|edge| edge.is_peer()) {
            let own = self.edges(from).iter().find(|own| own.name == peer.name);
            if let Some(own) = own.filter(|own| self.is_loaded(own)).cloned()
                && !around.contains(&own.name)
            {
                self.add(from, &own, around)?;
            }
        }
        around.pop();
        let place = if edge.bundled {
            package.set_bundled();
            from.into()
        } else {
            self.place(from, &edge.name, &package)
        };
        self.put_new(folder(&place, &edge.name), package)
    }

    /// Whether [`Tree::add`] can give a package to a dependency that is no peer.
    fn is_loaded(&self, edge: &Edge) -> bool {
        !edge.is_peer()
            && (edge.key.is_some()
                || Spec::parse(&edge.name, &edge.spec)
                    .is_ok_and(|spec| self.documents.contains_key(&spec.package)))
    }

    /// Gives a peer dependency a package next to the package in `from` or above. The version there has to be right for
    /// everybody who shares it, so it can change. A package that can have its own version gets one below.
    fn add_peer(&mut self, from: &str, edge: &Edge) -> Result<(), String> {
        let found = self.lookup(from, edge);
        if !self.packages.contains_key(from) || self.is_right(from, edge, found.as_deref()) {
            return Ok(());
        }
        // A package with the same peer dependency gets it from above too.
        let mut next = parent_folder(from);
        let shares =
            |at: &str| (self.edges(at).iter()).any(|own| own.name == edge.name && own.is_peer());
        while !next.is_empty() && shares(next) {
            next = parent_folder(next);
        }
        let above = found.as_deref().map(parent_folder);
        let mut error = None;
        for at in [Some(next), above.filter(|above| *above != next)]
            .into_iter()
            .flatten()
        {
            let (fixed, free) = self.seekers(at, &edge.name);
            let all: Vec<Edge> = fixed.iter().chain(&free).cloned().collect();
            let package = self
                .choose(edge, &all)
                .or_else(|_| self.choose(edge, &fixed));
            let package = match package {
                Ok(package) if fixed.iter().all(|other| self.accepts(other, &package)) => package,
                Ok(_) => continue,
                Err(reason) => {
                    error.get_or_insert(reason);
                    continue;
                }
            };
            let at = if self.packages.contains_key(&folder(at, &edge.name)) {
                at.to_string()
            } else {
                self.place(at, &edge.name, &package)
            };
            return self.put_new(folder(&at, &edge.name), package);
        }
        let is_direct = parent_folder(from).is_empty() && self.is_direct(folder_name(from));
        match (found, error) {
            (Some(found), _) if is_direct && self.lock.format == Format::Npm => Err(format!(
                "{} wants `{}` {}, and the project has {}. npm takes no such pair. Choose other versions, or write \
                 `legacy-peer-deps=true` into .npmrc.",
                called(from),
                edge.name,
                edge.spec,
                self.packages[&found].version()
            )),
            (None, Some(error)) => Err(format!("{error} {} needs it.", called(from))),
            _ => {
                self.given_up.insert((from.into(), edge.name.clone()));
                Ok(())
            }
        }
    }

    /// The dependencies that would find a package `name` in the folder `at`. The first ones cannot have another
    /// version: they belong to the package in `at`, or they are peer dependencies of the packages next to `name`.
    fn seekers(&self, at: &str, name: &str) -> (Vec<Edge>, Vec<Edge>) {
        let (mut fixed, mut free) = (Vec::new(), Vec::new());
        let place = folder(at, name);
        let folders = self.packages.keys().map(String::as_str);
        for from in folders.chain([""]).filter(|from| is_at_or_below(from, at)) {
            for edge in self.edges(from).iter().filter(|edge| edge.name == name) {
                let found = self.lookup(from, edge);
                let is_below =
                    |found: &String| *found != place && is_at_or_below(parent_folder(found), at);
                if found.as_ref().is_some_and(is_below)
                    || self.given_up.contains(&(from.into(), name.into()))
                    || (edge.kind == Kind::OptionalPeer
                        && found.is_none()
                        && self.lock.format != Format::Npm)
                {
                    continue;
                }
                // What was wrong before stays wrong, and it cannot forbid a version.
                let is_wrong = |found: &String| !self.accepts(edge, &self.packages[found]);
                let is_old = found
                    .as_ref()
                    .is_some_and(|found| is_wrong(found) && self.is_from_lock(from, edge, found));
                if from == at || (edge.is_peer() && parent_folder(from) == at) {
                    fixed.extend((!is_old).then(|| edge.clone()));
                } else {
                    free.push(edge.clone());
                }
            }
        }
        (fixed, free)
    }

    /// The highest folder from `from` upwards where the package hides nothing that a package below needs, and where it
    /// finds its peer dependencies.
    fn place(&self, from: &str, name: &str, package: &Package) -> String {
        let mut best = from;
        let mut at = from;
        let mut is_last = false;
        while !at.is_empty() && !is_last {
            is_last = ends_bundle(&self.packages, self.lock.format, at);
            at = parent_folder(at);
            // The archive that brings some packages brings the ones that they need too, and bun keeps them there.
            is_last |= self.lock.format == Format::Bun
                && !at.is_empty()
                && self.edges(at).iter().any(|edge| edge.bundled);
            if self.packages.contains_key(&folder(at, name))
                || self.hides(at, name, package)
                || !self.shares_peers(from, &folder(at, name), package)
            {
                break;
            }
            best = at;
        }
        best.into()
    }

    /// Whether the package finds in `place` the peer dependencies that the package in `from` has, and no wrong ones.
    fn shares_peers(&self, from: &str, place: &str, package: &Package) -> bool {
        let mut peers = package.edges.iter().filter(|edge| edge.is_peer());
        peers.all(|peer| {
            let found = self.lookup(place, peer);
            let own = self.edges(from).iter().find(|own| own.name == peer.name);
            let shared = own.and_then(|own| self.lookup(from, own));
            match shared.filter(|shared| self.accepts(peer, &self.packages[shared])) {
                Some(shared) => found == Some(shared),
                None => found.is_none_or(|found| self.accepts(peer, &self.packages[&found])),
            }
        })
    }

    /// Whether a package looks for `name` from `at` or below, finds it above `at` today, and would find a wrong
    /// version in `at`.
    fn hides(&self, at: &str, name: &str, package: &Package) -> bool {
        let edges = self
            .packages
            .iter()
            .flat_map(|(from, package)| package.edges.iter().map(move |edge| (from, edge)));
        edges
            .filter(|(from, edge)| edge.name == name && is_at_or_below(from, at))
            .filter(|(_, edge)| !self.accepts(edge, package))
            .any(|(from, edge)| match self.lookup(from, edge) {
                Some(found) => !is_at_or_below(parent_folder(&found), at),
                // The lockfile has the right one, and it has no place yet. A peer dependency can only look upwards,
                // so npm keeps the place for the right one.
                None => edge.key.is_some() || (edge.is_peer() && self.lock.format != Format::Bun),
            })
    }

    fn put_new(&mut self, place: String, package: Package) -> Result<(), String> {
        if place.matches("node_modules/").count() > DEEPEST {
            return Err(without_end(folder_name(&place)));
        }
        self.put(place, package);
        Ok(())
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
                && (copy.edges.iter().filter(|edge| edge.is_peer()))
                    .all(|peer| self.lookup(folder, peer) == self.lookup(place, peer))
        });
        for folder in copies.map(|(folder, _)| folder.clone()).collect::<Vec<_>>() {
            self.packages.remove(&folder);
        }
    }

    /// Goes through the dependencies and to the packages that `follow` takes, each package one time.
    fn walk(
        &self,
        follow: impl Fn(&Edge, &str) -> bool,
        mut see: impl FnMut(&str, &Edge, Option<&str>),
    ) {
        let mut seen = BTreeSet::from([String::new()]);
        let mut queue = VecDeque::from([String::new()]);
        while let Some(from) = queue.pop_front() {
            for edge in self.edges(&from) {
                let found = self.lookup(&from, edge);
                see(&from, edge, found.as_deref());
                if let Some(found) = found.filter(|found| follow(edge, found))
                    && seen.insert(found.clone())
                {
                    queue.push_back(found);
                }
            }
        }
    }

    /// The folders that the project reaches.
    fn reach(&self, follow: impl Fn(&Edge, &str) -> bool) -> BTreeSet<String> {
        let mut reached = BTreeSet::new();
        self.walk(&follow, |_, edge, found| {
            reached.extend(
                found
                    .filter(|found| follow(edge, found))
                    .map(str::to_string),
            )
        });
        reached
    }

    /// Says for each package whether only the development, an optional or a peer dependency needs it.
    fn mark(&mut self) {
        let without = |dev: bool, optional: bool, peer: bool| {
            self.reach(|edge, _| {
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

    /// Says which peer dependencies have a wrong version since this change.
    fn warn(&mut self) {
        let mut warnings = BTreeSet::new();
        self.walk(
            |_, _| true,
            |from, edge, found| {
                if let Some(found) = found
                    && edge.is_peer()
                    && !edge.fits(&self.packages[found], self.lock.format == Format::Pnpm)
                    && !self.is_from_lock(from, edge, found)
                {
                    let (name, spec) = (&edge.name, &edge.spec);
                    let version = self.packages[found].version();
                    warnings.insert(format!(
                        "{} wants `{name}` {spec}, and the version here is {version}.",
                        called(from)
                    ));
                }
            },
        );
        self.warnings.extend(warnings);
    }

    /// Whether the archive of a package above has the package inside, so there is nothing to load. npm says the same
    /// about a package that the project itself wants to have in its archive.
    pub fn is_in_archive(&self, folder: &str) -> bool {
        let has_bundle = |around: &str| {
            let around = self.packages.get(around);
            self.lock.format == Format::Bun
                || around.is_some_and(|around| around.fields.contains_key("bundleDependencies"))
        };
        let mut around = parent_folder(folder);
        while !around.is_empty() && !has_bundle(around) {
            around = parent_folder(around);
        }
        self.packages[folder].is_bundled() && !around.is_empty()
    }

    /// The folders that a computer needs. An optional package for another platform is left out, and so is one that needs
    /// such a package, with everything that only they need. A package that is not optional and does not fit is an
    /// error.
    pub fn folders_for(&self, platform: &Platform) -> Result<BTreeSet<String>, String> {
        let mut useless: BTreeSet<&String> = (self.packages.iter())
            .filter(|(_, package)| !package.runs_on(platform))
            .map(|(folder, _)| folder)
            .collect();
        loop {
            let needs_one = |folder: &str| {
                let mut links = self.links(folder).into_iter();
                links.any(|(edge, found)| {
                    edge.kind == Kind::Normal && found.is_some_and(|found| useless.contains(&found))
                })
            };
            let more: Vec<_> = (self.packages.keys())
                .filter(|folder| {
                    !useless.contains(folder) && !useless.is_empty() && needs_one(folder)
                })
                .collect();
            if more.is_empty() {
                break;
            }
            useless.extend(more);
        }
        let mut wanted = BTreeSet::new();
        let mut queue = VecDeque::from([String::new()]);
        while let Some(from) = queue.pop_front() {
            for found in self.links(&from).into_iter().filter_map(|(_, found)| found) {
                let package = &self.packages[&found];
                if package.optional && useless.contains(&found) {
                    continue;
                }
                if !package.runs_on(platform) {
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

/// The folder where the package in `from` finds a dependency.
fn lookup(
    packages: &BTreeMap<String, Package>,
    format: Format,
    from: &str,
    edge: &Edge,
) -> Option<String> {
    let mut at = from;
    let mut is_last = false;
    loop {
        let found = folder(at, &edge.name);
        if packages.contains_key(&found) {
            return Some(found);
        }
        if at.is_empty() || edge.bundled || is_last {
            return None;
        }
        is_last = ends_bundle(packages, format, at);
        at = parent_folder(at);
    }
}

/// Whether the folder above is the last one for the dependencies of the package in `at`. In a lockfile of bun, a
/// package that came inside another one uses nothing from outside of it.
fn ends_bundle(packages: &BTreeMap<String, Package>, format: Format, at: &str) -> bool {
    format == Format::Bun && packages.get(at).is_some_and(Package::is_bundled)
}

/// Whether a folder is the one in `at` or stands in its `node_modules`.
fn is_at_or_below(folder: &str, at: &str) -> bool {
    let rest = folder.strip_prefix(at);
    at.is_empty() || rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

fn without_end(name: &str) -> String {
    format!("The versions of `{name}` need each other without end.")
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
                let settings = crate::Rc::default();
                Metadata::read(name, "https://registry.npmjs.org/", &text, None, &settings).unwrap()
            };
            Ok(names.iter().map(document).collect())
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

    /// The lockfile of a project of pnpm without dependencies.
    const PNPM: &str = "lockfileVersion: '9.0'\n\nsettings:\n  autoInstallPeers: true\n  excludeLinksFromLockfile: false\n\nimporters:\n\n  .: {}\n";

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
        let mut tree = Tree::new(Lock::new(format), false);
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
        // The project has another version than its package wants. Only npm refuses it.
        let conflict = Manifest::read(&project(r#""plugin":"1","base":"2""#)).unwrap();
        for (lock, legacy_peers) in [
            (Lock::new(Format::Npm), true),
            (Lock::new(Format::Bun), false),
            (Lock::read(Format::Pnpm, PNPM).unwrap(), false),
        ] {
            let mut tree = Tree::new(lock, legacy_peers);
            tree.resolve(&conflict, &mut shelf()).unwrap();
            assert_eq!(folders(&tree), ["base 2.0.0", "plugin 1.0.0"]);
            assert_eq!(
                tree.warnings,
                ["plugin wants `base` 1, and the version here is 2.0.0."]
            );
        }
        let mut tree = Tree::new(Lock::new(Format::Npm), false);
        let error = tree.resolve(&conflict, &mut shelf()).unwrap_err();
        assert!(error.contains("npm takes no such pair"), "{error}");
    }

    #[test]
    fn a_lockfile_reads_back_to_the_same_tree_and_text() {
        let project = r#"{"name":"app","dependencies":{"native":"1","new":"1","plugin":"1"},"devDependencies":{"old":"1"}}"#;
        let bun = "{\n  \"lockfileVersion\": 1,\n  \"workspaces\": {\n    \"\": {},\n  },\n  \"packages\": {}\n}\n";
        for (format, empty) in [
            (
                Format::Npm,
                "{\n\t\"lockfileVersion\": 3,\n\t\"packages\": {}\n}\n",
            ),
            (Format::Bun, bun),
            (Format::Pnpm, PNPM),
        ] {
            let manifest = Manifest::read(project).unwrap();
            let mut tree = Tree::new(Lock::read(format, empty).unwrap(), false);
            assert!(tree.resolve(&manifest, &mut shelf()).unwrap(), "{format:?}");
            let text = tree.lock_text(&manifest, "app");
            let mut again = Tree::new(Lock::read(format, &text).unwrap(), false);
            assert!(
                !again.resolve(&manifest, &mut Nothing).unwrap(),
                "{format:?}\n{text}"
            );
            assert_eq!(folders(&again), folders(&tree), "{format:?}");
            assert_eq!(again.lock_text(&manifest, "app"), text, "{format:?}");
            // Git can give the file the line ends of Windows, and they stay.
            let windows = format!("\u{feff}{}", text.replace('\n', "\r\n"));
            let mut same = Tree::new(Lock::read(format, &windows).unwrap(), false);
            assert!(
                !same.resolve(&manifest, &mut Nothing).unwrap(),
                "{format:?}"
            );
            assert_eq!(same.lock_text(&manifest, "app"), windows, "{format:?}");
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

    /// The names of the packages in a new lockfile of pnpm.
    fn keys(shelf: &mut Shelf, project: &str) -> Vec<String> {
        let mut tree = Tree::new(Lock::read(Format::Pnpm, PNPM).unwrap(), false);
        tree.resolve(&Manifest::read(project).unwrap(), shelf)
            .unwrap();
        let mut keys: Vec<String> = tree.lock.store.into_keys().collect();
        keys.sort();
        keys
    }

    #[test]
    fn the_name_of_a_package_of_pnpm_has_its_peer_dependencies() {
        // The packages want each other.
        let mut circle = Shelf(vec![
            ("a", "1.0.0", r#""peerDependencies":{"b":"1"}"#),
            ("b", "1.0.0", r#""peerDependencies":{"a":"1"}"#),
        ]);
        let found = keys(&mut circle, r#"{"dependencies":{"a":"1","b":"1"}}"#);
        assert_eq!(found, ["a@1.0.0(b@1.0.0)", "b@1.0.0(a@1.0.0)"]);
        // Each one has the names of all before it, so the text would double with each package.
        let names: Vec<&'static str> = (0..40).map(|i| &*format!("p{i:02}").leak()).collect();
        let chain = (0..40).map(|i| {
            let peers: Vec<_> = names[..i]
                .iter()
                .map(|name| format!(r#""{name}":"1""#))
                .collect();
            let fields = format!(r#""peerDependencies":{{{}}}"#, peers.join(","));
            (names[i], "1.0.0", &*fields.leak())
        });
        let found = keys(
            &mut Shelf(chain.collect()),
            r#"{"dependencies":{"p39":"1"}}"#,
        );
        assert_eq!(found.len(), 40);
        assert_eq!(found[2], "p02@1.0.0(p00@1.0.0)(p01@1.0.0(p00@1.0.0))");
        assert!(found.iter().all(|key| key.len() < 1100));
        assert_eq!(found[39].len(), "p39@1.0.0()".len() + 32);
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
        let mut tree = Tree::new(Lock::new(Format::Npm), false);
        let error = tree
            .resolve(&Manifest::read(project).unwrap(), &mut shelf())
            .unwrap_err();
        assert!(error.contains("does not know `overrides`"), "{error}");
        let lock = r#"{"lockfileVersion":3,"packages":{"":{"dependencies":{"old":"1"}},
            "node_modules/base":{"version":"2.0.0"},"node_modules/old":{"version":"1.0.0","dependencies":{"base":"^1.0.0"}}}}"#;
        let mut tree = Tree::new(Lock::read(Format::Npm, lock).unwrap(), false);
        assert!(
            !tree
                .resolve(&Manifest::read(project).unwrap(), &mut Nothing)
                .unwrap()
        );
        assert_eq!(folders(&tree), ["base 2.0.0", "old 1.0.0"]);
    }

    #[test]
    fn a_request_gives_the_text_for_the_manifest() {
        let mut tree = Tree::new(Lock::new(Format::Npm), false);
        for (request, text) in [
            ("base", "^2.0.0"),
            ("base@1", "1"),
            ("base@latest", "^2.0.0"),
            ("short@npm:base@^1.0", "npm:base@^1.0"),
            ("short@npm:base", "npm:base@^2.0.0"),
        ] {
            let requests = [Request::parse(request).unwrap()];
            let texts = tree.request(&requests, &mut shelf()).unwrap();
            assert_eq!(texts, [text], "{request}");
        }
        // The plugin wants an older version than the newest, and a wish of the user comes first.
        for (base, text) in [
            ("base", "^1.2.0"),
            ("base@latest", "^2.0.0"),
            ("base@2", "2"),
        ] {
            let requests = [base, "plugin"].map(|request| Request::parse(request).unwrap());
            let mut tree = Tree::new(Lock::new(Format::Npm), false);
            let texts = tree.request(&requests, &mut shelf()).unwrap();
            assert_eq!(texts, [text, "^1.0.0"], "{base}");
        }
        let (mut tree, _) = resolve(Format::Npm, r#"{"dependencies":{"plugin":"1"}}"#);
        let texts = tree.request(&[Request::parse("base").unwrap()], &mut shelf());
        assert_eq!(texts.unwrap(), ["^1.2.0"]);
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
