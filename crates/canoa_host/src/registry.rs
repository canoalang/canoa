//! The network and the disk of `canoa install` (TOOL14): the documents and the archives of a registry of npm, and the
//! folder `node_modules`. The one module that imports `ureq`, `rustls`, `ring` and `flate2`.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use canoa_npm::{
    Installed, Metadata, Package, Platform, Rc, Registry, Tree, archive_files, encode, folder_name,
    parent_folder,
};
use ring::digest::{SHA1_FOR_LEGACY_USE_ONLY, SHA256, SHA384, SHA512, digest};
use ureq::http::header::{ACCEPT, AUTHORIZATION};

use crate::{HostError, io, lock_tool_folder, read_text};

/// The requests that run at the same time.
const REQUESTS: usize = 16;
/// The largest answer, and the largest archive after it is unpacked.
const LARGEST: u64 = 1 << 30;
/// A small archive with this size is fine. A larger one is not more than so many times larger than its packed form.
const SMALL: u64 = 1 << 26;
const MOST_PACKED: u64 = 100;
/// The folder of this program in `node_modules`: a lock, and the packages that are not complete yet.
const OWN: &str = ".canoa";

/// The settings of the user and of the project. The project wins. A project of pnpm has more of them.
pub fn npm_settings(project: &Path, is_pnpm: bool) -> Result<Rc, HostError> {
    let variable = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
    let user = variable("NPM_CONFIG_USERCONFIG").map(PathBuf::from);
    let user = user.or_else(|| Some(std::env::home_dir()?.join(".npmrc")));
    let mut texts = Vec::new();
    for path in user.into_iter().chain([project.join(".npmrc")]) {
        texts.extend(read_text(&path)?);
    }
    if let Some(registry) =
        variable("NPM_CONFIG_REGISTRY").or_else(|| variable("npm_config_registry"))
    {
        texts.push(format!("registry={registry}").into());
    }
    let mut settings = Rc::read(
        &texts.iter().map(|text| &**text).collect::<Vec<_>>(),
        variable,
    );
    if is_pnpm {
        let workspace = read_text(&project.join("pnpm-workspace.yaml"))?;
        settings.add_pnpm(&workspace.unwrap_or_default());
    }
    Ok(settings)
}

/// While this value lives, another run of this program in the same project waits.
pub struct ModulesLock {
    _file: File,
}

/// Waits for another run of this program in the same project.
pub fn lock_modules(project: &Path) -> Result<ModulesLock, HostError> {
    let own = project.join("node_modules").join(OWN);
    // This folder is ours, so a link in its place is a mistake or a trap.
    if own.is_symlink() {
        remove(&own)?;
    }
    if own.join(".lock").is_symlink() {
        remove(&own.join(".lock"))?;
    }
    let _file = lock_tool_folder(&own)?;
    Ok(ModulesLock { _file })
}

/// A client of the registries that the settings name.
pub struct Client {
    agent: ureq::Agent,
    settings: Rc,
    /// A version that is younger does not exist for the project.
    newest: Option<String>,
}

/// What an installation did.
#[derive(Debug, Default)]
pub struct Outcome {
    /// The packages that were there and are right.
    pub kept: usize,
    pub added: usize,
    pub removed: usize,
    /// The packages that ask for a script at their installation. No script runs.
    pub scripts: Vec<String>,
}

/// A package that is complete in the folder of new packages.
struct Fetched {
    place: PathBuf,
    installed: Installed,
    integrity: Option<String>,
}

impl Client {
    pub fn new(settings: Rc) -> Result<Self, String> {
        let newest = settings.min_release_age()?.map(|seconds| {
            let age = chrono::TimeDelta::try_seconds(seconds as i64);
            let newest = age.and_then(|age| chrono::Utc::now().checked_sub_signed(age));
            newest
                .unwrap_or_default()
                .format("%Y-%m-%dT%H:%M:%S%.3fZ")
                .to_string()
        });
        #[expect(
            deprecated,
            reason = "ring has no key exchange that resists a quantum computer, and it builds everywhere (TOOL14)"
        )]
        let provider = rustls::crypto::ring::default_provider();
        let tls = ureq::tls::TlsConfig::builder()
            .unversioned_rustls_crypto_provider(Arc::new(provider))
            .build();
        let config = ureq::Agent::config_builder()
            .tls_config(tls)
            .user_agent(concat!("canoa/", env!("CARGO_PKG_VERSION")))
            .max_idle_connections(REQUESTS)
            .max_idle_connections_per_host(REQUESTS)
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_recv_response(Some(Duration::from_secs(60)))
            .timeout_per_read(Some(Duration::from_secs(60)))
            .build();
        Ok(Self {
            agent: config.into(),
            settings,
            newest,
        })
    }

    /// The bytes of an address, or `None` when there is nothing. `registry` is the one that the settings name for the
    /// package: only a registry with `http:` gets a request that everybody can read.
    fn get(&self, address: &str, registry: &str, accept: &str) -> Result<Option<Vec<u8>>, String> {
        let shown = shown(address);
        let mut tries = 0;
        loop {
            let https_only = !registry.starts_with("http://");
            let mut request = self
                .agent
                .get(address)
                .config()
                .https_only(https_only)
                .build()
                .header(ACCEPT, accept);
            if let Some(authorization) = self.settings.authorization(address) {
                request = request.header(AUTHORIZATION, authorization);
            }
            let answer = request.call().and_then(|mut answer| {
                answer.body_mut().with_config().limit(LARGEST).read_to_vec()
            });
            let error = match answer {
                Ok(bytes) => return Ok(Some(bytes)),
                Err(ureq::Error::StatusCode(404)) => return Ok(None),
                Err(ureq::Error::StatusCode(status @ (401 | 403))) => {
                    return Err(format!(
                        "{shown}: the registry says {status}. Check the token in `.npmrc`."
                    ));
                }
                Err(error) => error,
            };
            let can_pass = match &error {
                ureq::Error::StatusCode(status) => *status == 429 || *status >= 500,
                ureq::Error::Io(_) | ureq::Error::Timeout(_) | ureq::Error::ConnectionFailed => {
                    true
                }
                _ => false,
            };
            tries += 1;
            if !can_pass || tries == 3 {
                return Err(format!("{shown}: {error}."));
            }
            std::thread::sleep(Duration::from_millis(400 << tries));
        }
    }

    /// Gives `node_modules` the packages of the tree that this computer needs. Every archive is complete and has the
    /// right hash before the first folder changes. The caller holds the lock of [`lock_modules`].
    pub fn install(&self, project: &Path, tree: &mut Tree) -> Result<Outcome, String> {
        let wanted = tree.folders_for(&platform())?;
        let new = project.join("node_modules").join(OWN).join("new");
        crate::fresh_folder(&new).map_err(text)?;

        let mut outcome = Outcome::default();
        let mut present = BTreeMap::new();
        let mut missing = Vec::new();
        for folder in &wanted {
            let package = &tree.packages[folder];
            let around_is_new = missing.iter().any(|new: &String| is_inside(folder, new));
            match read_installed(project, folder) {
                Some(installed) if installed.is(package) && !around_is_new => {
                    present.insert(folder.clone(), installed);
                }
                _ if tree.is_in_archive(folder) => {}
                _ => missing.push(folder.clone()),
            }
        }
        outcome.kept = present.len();
        let fetched = parallel(&missing, |i, folder| {
            self.fetch(&tree.packages[folder], new.join(i.to_string()))
        })?;

        // From here on the folder changes.
        remove_others(project, "", &wanted, &HashSet::new(), &mut outcome.removed).map_err(text)?;
        for (folder, fetched) in missing.iter().zip(fetched) {
            let place = project.join(folder);
            clear_way(project, folder).map_err(text)?;
            std::fs::rename(&fetched.place, &place).map_err(|error| text(io(&place, error)))?;
            let package = tree
                .packages
                .get_mut(folder)
                .expect("the folder comes from the tree");
            package.set_license(&fetched.installed);
            if let Some(integrity) = fetched.integrity {
                package.set_integrity(integrity);
            }
            if fetched.installed.has_install_script || place.join("binding.gyp").exists() {
                outcome
                    .scripts
                    .push(format!("{}@{}", package.name(), package.version()));
            }
            present.insert(folder.clone(), fetched.installed);
        }
        outcome.added = missing.len();
        outcome.scripts.sort();
        outcome.scripts.dedup();
        write_commands(project, &present, |name| tree.is_direct(name)).map_err(text)?;
        crate::fresh_folder(&new).map_err(text)?;
        Ok(outcome)
    }

    /// Loads one archive, checks it, and unpacks it into a new folder.
    fn fetch(&self, package: &Package, place: PathBuf) -> Result<Fetched, String> {
        let what = format!("{} {}", package.name(), package.version());
        let address = package.archive(&self.settings);
        let registry = self.settings.registry(package.name());
        let archive = self.get(&address, &registry, "*/*")?;
        let archive = archive.ok_or_else(|| {
            format!(
                "{what}: the registry does not have the archive {}.",
                shown(&address)
            )
        })?;
        let integrity = match package.integrity() {
            Some(integrity) => {
                check(&archive, integrity).map_err(|error| format!("{what}: {error}"))?;
                None
            }
            None => Some(format!(
                "sha512-{}",
                encode(digest(&SHA512, &archive).as_ref())
            )),
        };
        let mut tar = Vec::new();
        let most = (archive.len() as u64 * MOST_PACKED).clamp(SMALL, LARGEST);
        flate2::read::MultiGzDecoder::new(&archive[..])
            .take(most)
            .read_to_end(&mut tar)
            .map_err(|error| format!("{what}: the archive is damaged: {error}."))?;
        if tar.len() as u64 == most {
            return Err(format!(
                "{what}: the archive is too large after it is unpacked."
            ));
        }
        let files = archive_files(&tar).map_err(|error| format!("{what}: {error}"))?;
        let mut folders = HashSet::new();
        let mut installed = None;
        for file in &files {
            let path = place.join(&file.path);
            if let Some(folder) = path.parent().filter(|folder| !folders.contains(*folder)) {
                std::fs::create_dir_all(folder).map_err(|error| text(io(folder, error)))?;
                folders.insert(folder.to_path_buf());
            }
            std::fs::write(&path, file.bytes).map_err(|error| text(io(&path, error)))?;
            if file.executable {
                make_executable(&path).map_err(text)?;
            }
            if file.path == "package.json" {
                installed = Some(Installed::read(&String::from_utf8_lossy(file.bytes)));
            }
        }
        let installed =
            installed.ok_or_else(|| format!("{what}: the archive has no package.json."))?;
        for (_, path) in &installed.commands {
            repair_first_line(&place.join(path)).map_err(text)?;
        }
        Ok(Fetched {
            place,
            installed,
            integrity,
        })
    }
}

impl Registry for &Client {
    fn documents(&mut self, names: &[String]) -> Result<Vec<Option<Metadata>>, String> {
        parallel(names, |_, name| {
            let registry = self.settings.registry(name);
            let newest = self.newest.as_deref();
            let address = format!("{registry}{}", name.replace('/', "%2f"));
            // Only the long document has the times of all versions.
            for accept in [
                "application/vnd.npm.install-v1+json; q=1.0, application/json; q=0.8",
                "application/json",
            ] {
                let Some(bytes) = self.get(&address, &registry, accept)? else {
                    return Ok(None);
                };
                let text = String::from_utf8_lossy(&bytes);
                let document = Metadata::read(name, &registry, &text, newest, &self.settings)?;
                if document.is_some() {
                    return Ok(document);
                }
            }
            Err(format!(
                "The registry does not say how old the versions of `{name}` are, and the project wants a smallest age."
            ))
        })
    }

    fn versions(&mut self, packages: &[(String, String)]) -> Result<Vec<Option<String>>, String> {
        parallel(packages, |_, (name, version)| {
            let registry = self.settings.registry(name);
            let address = format!("{registry}{}/{version}", name.replace('/', "%2f"));
            // Not every registry has this address, and the packages are right without it.
            let bytes = self
                .get(&address, &registry, "application/json")
                .ok()
                .flatten();
            Ok(bytes.map(|bytes| String::from_utf8_lossy(&bytes).into_owned()))
        })
    }
}

fn text(error: HostError) -> String {
    error.to_string()
}

/// Runs the work for each item on some threads, and gives the results in the order of the items. After an error no
/// new work starts.
fn parallel<T: Sync, R: Send>(
    items: &[T],
    work: impl Fn(usize, &T) -> Result<R, String> + Sync,
) -> Result<Vec<R>, String> {
    let next = AtomicUsize::new(0);
    let run = || {
        let mut done = Vec::new();
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(i) else {
                return Ok(done);
            };
            match work(i, item) {
                Ok(result) => done.push((i, result)),
                Err(error) => {
                    next.store(items.len(), Ordering::Relaxed);
                    return Err(error);
                }
            }
        }
    };
    let mut done = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..REQUESTS.min(items.len()))
            .map(|_| scope.spawn(run))
            .collect();
        let mut done = Vec::new();
        for thread in threads {
            done.extend(
                thread
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))?,
            );
        }
        Ok::<_, String>(done)
    })?;
    done.sort_by_key(|(i, _)| *i);
    Ok(done.into_iter().map(|(_, result)| result).collect())
}

/// Compares an archive with the strongest hash of `sha512-… sha1-…`.
fn check(archive: &[u8], integrity: &str) -> Result<(), String> {
    for (name, algorithm) in [
        ("sha512-", &SHA512),
        ("sha384-", &SHA384),
        ("sha256-", &SHA256),
        ("sha1-", &SHA1_FOR_LEGACY_USE_ONLY),
    ] {
        let mut hashes = integrity
            .split_whitespace()
            .filter_map(|hash| hash.strip_prefix(name))
            .peekable();
        if hashes.peek().is_none() {
            continue;
        }
        let found = encode(digest(algorithm, archive).as_ref());
        // Text after `?` is an option of the hash, and no option has a meaning today.
        if hashes.any(|hash| hash.split('?').next() == Some(&found)) {
            return Ok(());
        }
        return Err(format!(
            "the archive has another content than expected: its hash is {name}{found}."
        ));
    }
    Err(format!(
        "no hash in `{}` is a known one.",
        integrity.escape_debug()
    ))
}

/// An address for a message, without a password and without the part that can have a token.
fn shown(address: &str) -> String {
    let address = address.split(['?', '#']).next().unwrap_or(address);
    let (scheme, rest) = address.split_once("://").unwrap_or(("", address));
    let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let host = host.rsplit('@').next().unwrap_or(host);
    format!("{scheme}://{host}{path}")
}

/// Linux takes the line end of Windows in `#!/usr/bin/env node` for a part of the name.
fn repair_first_line(path: &Path) -> Result<(), HostError> {
    let Ok(bytes) = std::fs::read(path) else {
        return Ok(());
    };
    let end = bytes.iter().position(|byte| *byte == b'\n').unwrap_or(0);
    if !bytes.starts_with(b"#!") || end == 0 || bytes[end - 1] != b'\r' {
        return Ok(());
    }
    let repaired = [&bytes[..end - 1], &bytes[end..]].concat();
    std::fs::write(path, repaired).map_err(|error| io(path, error))
}

fn is_inside(folder: &str, around: &str) -> bool {
    folder
        .strip_prefix(around)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// The package in a folder of the project. A link on the way is the work of another tool, and nothing is read behind it.
fn read_installed(project: &Path, folder: &str) -> Option<Installed> {
    let mut path = project.to_path_buf();
    for part in folder.split('/') {
        path.push(part);
        if !is_real(project, &path) {
            return None;
        }
    }
    let text = std::fs::read(path.join("package.json")).ok()?;
    Some(Installed::read(&String::from_utf8_lossy(&text)))
}

/// Whether a path is a folder and no link. The user can put `node_modules` itself on another disk.
fn is_real(project: &Path, path: &Path) -> bool {
    path == project.join("node_modules")
        || std::fs::symlink_metadata(path).is_ok_and(|place| place.is_dir())
}

/// Removes a file, a link, or a folder with everything in it. Nothing behind a link changes.
fn remove(path: &Path) -> Result<(), HostError> {
    let kind = match std::fs::symlink_metadata(path) {
        Ok(metadata) => metadata.file_type(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(io(path, error)),
    };
    let done = if kind.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        // A link to a folder is a folder for Windows.
        std::fs::remove_file(path).or_else(|error| std::fs::remove_dir(path).map_err(|_| error))
    };
    done.map_err(|error| io(path, error))
}

/// Makes the place of a package free, and its folder of `node_modules` or of the scope a real one.
fn clear_way(project: &Path, folder: &str) -> Result<(), HostError> {
    let mut path = project.to_path_buf();
    let (around, _) = folder.rsplit_once('/').unwrap_or_default();
    for part in around.split('/') {
        path.push(part);
        if !is_real(project, &path) {
            remove(&path)?;
        }
    }
    std::fs::create_dir_all(&path).map_err(|error| io(&path, error))?;
    remove(&project.join(folder))
}

/// Removes the packages that are not in the tree, in `node_modules` of a folder and below. The files of pnpm say how
/// its links stand, and the lockfile that npm hides there names the versions; both are wrong after a change.
fn remove_others(
    project: &Path,
    around: &str,
    wanted: &BTreeSet<String>,
    kept: &HashSet<String>,
    removed: &mut usize,
) -> Result<(), HostError> {
    let modules = if around.is_empty() {
        "node_modules".into()
    } else {
        format!("{around}/node_modules")
    };
    let place = project.join(&modules);
    if !is_real(project, &place) {
        return remove(&place);
    }
    let mut names = Vec::new();
    for (path, is_folder) in crate::folder_entries(&place)?.unwrap_or_default() {
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if name.starts_with('.') {
            if around.is_empty()
                && (name.starts_with(".pnpm")
                    || matches!(
                        name,
                        ".modules.yaml" | ".package-lock.json" | ".package-map.json"
                    ))
            {
                remove(&path)?;
            }
        } else if name.starts_with('@') && is_folder {
            let inside = crate::folder_entries(&path)?.unwrap_or_default();
            let inside = inside
                .iter()
                .filter_map(|(path, _)| path.file_name()?.to_str());
            names.extend(inside.map(|inside| format!("{name}/{inside}")));
        } else {
            names.push(name.to_string());
        }
    }
    let mut kept = kept.clone();
    if !around.is_empty() {
        kept.extend(bundled(project, around));
    }
    let mut is_empty = true;
    for name in names {
        let folder = format!("{modules}/{name}");
        let path = project.join(&folder);
        if wanted.contains(&folder) {
            is_empty = false;
            // A link goes away when its package comes.
            if is_real(project, &path) {
                remove_others(project, &folder, wanted, &kept, removed)?;
            }
        } else if kept.contains(&folder) {
            is_empty = false;
        } else if path.is_dir() || path.is_symlink() {
            remove(&path)?;
            *removed += 1;
            if let Some((scope, _)) = name.split_once('/') {
                // Fails while the scope has other packages.
                let _ = std::fs::remove_dir(place.join(scope));
            }
        }
    }
    if is_empty && !around.is_empty() {
        remove(&place.join(".bin"))?;
        let _ = std::fs::remove_dir(&place);
    }
    Ok(())
}

/// The folders below a package that came in its archive: the packages that it names, and the ones that these use.
fn bundled(project: &Path, around: &str) -> HashSet<String> {
    let mut found = HashSet::new();
    let names = read_installed(project, around).unwrap_or_default().bundled;
    let mut open = vec![(around.to_string(), names)];
    while let Some((from, names)) = open.pop() {
        // The names come from the archive.
        for name in names
            .into_iter()
            .filter(|name| canoa_npm::is_package_name(name))
        {
            let mut at = Some(from.as_str());
            while let Some(above) = at {
                let folder = format!("{above}/node_modules/{name}");
                if let Some(inside) = read_installed(project, &folder) {
                    if found.insert(folder.clone()) {
                        open.push((folder, inside.uses));
                    }
                    break;
                }
                at = above.rsplit_once("/node_modules/").map(|(above, _)| above);
                at = at.filter(|above| above.len() >= around.len());
            }
        }
    }
    found
}

/// Writes `.bin` of every `node_modules` again: the commands of the packages in it. A dependency of the project wins
/// over another package with the same command.
fn write_commands(
    project: &Path,
    present: &BTreeMap<String, Installed>,
    is_direct: impl Fn(&str) -> bool,
) -> Result<(), HostError> {
    let mut folders: BTreeMap<&str, BTreeMap<&str, (bool, String)>> = BTreeMap::new();
    folders.insert("", BTreeMap::new());
    for (folder, installed) in present {
        let around = parent_folder(folder);
        let name = folder_name(folder);
        let wins = around.is_empty() && is_direct(name);
        let commands = folders.entry(around).or_default();
        for (command, path) in &installed.commands {
            let target = format!("{name}/{path}");
            if !project.join(folder).join(path).is_file() {
                continue;
            }
            match commands.get(command.as_str()) {
                Some((old_wins, _)) if *old_wins || !wins => {}
                _ => {
                    commands.insert(command, (wins, target));
                }
            }
        }
    }
    for (around, commands) in folders {
        let modules = project.join(around).join("node_modules");
        let bin = modules.join(".bin");
        if !is_real(project, &bin) {
            remove(&bin)?;
        }
        let links: BTreeMap<&str, &str> = commands
            .iter()
            .map(|(name, (_, target))| (*name, target.as_str()))
            .collect();
        write_links(&modules, &bin, &links)?;
    }
    Ok(())
}

#[cfg(unix)]
fn write_links(modules: &Path, bin: &Path, links: &BTreeMap<&str, &str>) -> Result<(), HostError> {
    for (path, _) in crate::folder_entries(bin)?.unwrap_or_default() {
        let name = path.file_name().and_then(|name| name.to_str());
        let right = name
            .and_then(|name| links.get(name))
            .map(|target| Path::new("..").join(target));
        if right.is_none() || std::fs::read_link(&path).ok() != right {
            remove(&path)?;
        }
    }
    if links.is_empty() {
        let _ = std::fs::remove_dir(bin);
        return Ok(());
    }
    if std::fs::symlink_metadata(bin).is_ok_and(|place| !place.is_dir()) {
        remove(bin)?;
    }
    std::fs::create_dir_all(bin).map_err(|error| io(bin, error))?;
    for (name, target) in links {
        let link = bin.join(name);
        if !link.is_symlink() {
            std::os::unix::fs::symlink(Path::new("..").join(target), &link)
                .map_err(|error| io(&link, error))?;
        }
        make_executable(&modules.join(target))?;
    }
    Ok(())
}

/// Windows starts no file by its first line, so a small script starts the program that the line names.
#[cfg(not(unix))]
fn write_links(modules: &Path, bin: &Path, links: &BTreeMap<&str, &str>) -> Result<(), HostError> {
    remove(bin)?;
    if links.is_empty() {
        return Ok(());
    }
    for (name, target) in links {
        let start = std::fs::read(modules.join(target)).unwrap_or_default();
        let line = String::from_utf8_lossy(
            start
                .split(|byte| *byte == b'\n')
                .next()
                .unwrap_or_default(),
        )
        .into_owned();
        let program = line.strip_prefix("#!").map(|line| {
            line.trim()
                .replace("/usr/bin/env -S ", "")
                .replace("/usr/bin/env ", "")
        });
        let program =
            program.map(|program| program.rsplit('/').next().unwrap_or("node").to_string());
        let program = program.unwrap_or_else(|| {
            if target.ends_with(".exe") {
                String::new()
            } else {
                "node".into()
            }
        });
        let cmd = format!(
            "@{program} \"%~dp0\\..\\{}\" %*\r\n",
            target.replace('/', "\\")
        );
        let sh = format!("#!/bin/sh\nexec {program} \"$(dirname \"$0\")/../{target}\" \"$@\"\n");
        crate::create_file(&bin.join(format!("{name}.cmd")), cmd.as_bytes())?;
        crate::create_file(&bin.join(name), sh.as_bytes())?;
    }
    Ok(())
}

fn make_executable(path: &Path) -> Result<(), HostError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(path)
            .map_err(|error| io(path, error))?
            .permissions()
            .mode();
        if mode & 0o111 != 0o111 {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode | 0o755))
                .map_err(|error| io(path, error))?;
        }
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

/// This computer in the words of Node.
fn platform() -> Platform {
    let os = match std::env::consts::OS {
        "macos" => "darwin",
        "windows" => "win32",
        os => os,
    };
    let cpu = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        "x86" => "ia32",
        cpu => cpu,
    };
    // The program can be built with musl and run on a system with glibc, so the system answers.
    let has_musl = || {
        let entries = std::fs::read_dir("/lib").into_iter().flatten().flatten();
        entries
            .into_iter()
            .any(|entry| entry.file_name().to_string_lossy().starts_with("ld-musl-"))
    };
    let has_glibc = || {
        ["/lib64", "/lib", "/usr/lib64", "/usr/lib"]
            .iter()
            .any(|folder| {
                let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
                entries
                    .into_iter()
                    .any(|entry| entry.file_name().to_string_lossy().starts_with("ld-linux"))
            })
    };
    let libc = (os == "linux").then(|| {
        if has_musl() && !has_glibc() {
            "musl"
        } else {
            "glibc"
        }
    });
    Platform { os, cpu, libc }
}
