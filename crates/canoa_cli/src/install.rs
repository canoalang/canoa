//! `canoa install` and `canoa remove` (TOOL14): the packages of the npm registry, without Node. The project keeps the
//! lockfile that it has, from npm, bun or pnpm.

use super::*;
use canoa_host::{Client, ModulesLock, Outcome};
use canoa_npm::{Format, Lock, Manifest, Metadata, Registry, Request as Wanted, Tree, covers};
use canoa_project::{is_package_name, json_entry, json_key, set_json_entry};

const PACKAGE: &str = "package.json";
const CONFIG: &str = "canoa.json";
const EMPTY: &str = "{\n  \"private\": true\n}\n";

pub(super) fn add(
    cwd: &Path,
    packages: &[String],
    dev: bool,
    frozen: bool,
    report: &mut Report,
) -> Result<(), Failure> {
    let wanted = packages
        .iter()
        .map(|text| Wanted::parse(text))
        .collect::<Result<Vec<_>, _>>();
    let wanted = wanted.map_err(usage)?;
    let mut project = Project::open(cwd, frozen)?;
    if project.old.is_none() && wanted.is_empty() {
        report.next_steps = format!("There is no {PACKAGE}, so there is nothing to install.\n");
        return Ok(());
    }
    if let Some(text) = &project.config {
        // A package can be Canoa code, and then this file gets its folder.
        set_json_entry(text, "dependencies", "a", Some("a"))
            .map_err(|error| format!("{CONFIG}: {error}"))?;
    }
    let clock = Stopwatch::start();
    let versions = project.tree.request(&wanted, &mut &project.client)?;
    for (request, version) in wanted.iter().zip(versions) {
        let manifest = Manifest::read(&project.package)?;
        // A package stays in its table. A peer dependency is for the users of the project.
        let old = manifest
            .table_of(&request.name)
            .filter(|table| *table != "peerDependencies");
        let table = if dev {
            "devDependencies"
        } else {
            old.unwrap_or("dependencies")
        };
        if let Some(old) = old.filter(|old| *old != table) {
            project.set(old, &request.name, None)?;
        }
        project.set(table, &request.name, Some(&version))?;
    }
    let summary = project.finish(clock, report)?;
    let mut lines = String::new();
    let mut config = project.config.clone();
    for request in &wanted {
        let name = &request.name;
        let folder = format!("node_modules/{name}");
        if let Some(package) = project.tree.packages.get(&folder) {
            let _ = writeln!(lines, "+ {name} {}", package.version());
        }
        let (Some(text), Some(theirs)) = (&config, read(&project.root.join(&folder).join(CONFIG))?)
        else {
            continue;
        };
        let Some(import) = json_entry(&theirs, None, "name") else {
            report.notes.push((
                None,
                format!("The {CONFIG} of `{name}` has no `name`, so Canoa code cannot use it."),
            ));
            continue;
        };
        if !is_package_name(&import) || json_entry(text, None, "name").as_ref() == Some(&import) {
            report.notes.push((
                None,
                format!("The {CONFIG} of `{name}` has the name `{import}`, and this project cannot import it."),
            ));
            continue;
        }
        let path = format!("./{folder}");
        match json_entry(text, Some("dependencies"), &import) {
            Some(old) if old != path => report.notes.push((
                None,
                format!("{CONFIG} has `{import}` from `{old}` already, and `{name}` does not replace it."),
            )),
            Some(_) => {}
            None => {
                config = Some(set_json_entry(text, "dependencies", &import, Some(&path)).map_err(|error| format!("{CONFIG}: {error}"))?);
                let _ = writeln!(lines, "  {CONFIG}: `{import}` is `{path}`");
            }
        }
    }
    project.write_config(config)?;
    report.next_steps = lines + &summary;
    Ok(())
}

pub(super) fn remove(cwd: &Path, packages: &[String], report: &mut Report) -> Result<(), Failure> {
    let mut project = Project::open(cwd, false)?;
    let clock = Stopwatch::start();
    let mut config = project.config.clone();
    let mut names = String::new();
    for name in packages {
        let mut is_there = false;
        while let Some(table) = Manifest::read(&project.package)?.table_of(name) {
            project.set(table, name, None)?;
            is_there = true;
        }
        if !is_there {
            return Err(usage(format!("`{name}` is no dependency in {PACKAGE}.")));
        }
        let _ = writeln!(names, "- {name}");
        let path = format!("./node_modules/{name}");
        while let Some(text) = &config
            && let Some(import) = json_key(text, "dependencies", &path)
        {
            config = Some(
                set_json_entry(text, "dependencies", &import, None)
                    .map_err(|error| format!("{CONFIG}: {error}"))?,
            );
        }
    }
    let summary = project.finish(clock, report)?;
    project.write_config(config)?;
    report.next_steps = names + &summary;
    Ok(())
}

/// The files of a project, as they were and as they get.
struct Project {
    root: PathBuf,
    /// The text of `package.json` on the disk, and the new one.
    old: Option<Arc<str>>,
    package: String,
    config: Option<String>,
    format: Format,
    lock: Option<Arc<str>>,
    tree: Tree,
    client: Client,
    frozen: bool,
    /// No other run changes the project until this one is at its end.
    guard: Option<ModulesLock>,
}

impl Project {
    fn open(cwd: &Path, frozen: bool) -> Result<Self, Failure> {
        let mut found = None;
        for folder in cwd.ancestors() {
            let texts = (read(&folder.join(PACKAGE))?, read(&folder.join(CONFIG))?);
            if texts.0.is_some() || texts.1.is_some() {
                found = Some((folder, texts));
                break;
            }
        }
        let Some((root, (old, config))) = found else {
            return Err(Failure {
                kind: "no-project",
                message: format!(
                    "No {CONFIG} and no {PACKAGE} were found in `{}` or a folder above it. Run `canoa init` here, or `canoa new <dir> --template <name>`.",
                    cwd.display()
                ),
            });
        };
        refuse_member(root)?;
        let (format, lock) = find_lock(root, old.as_deref().unwrap_or(EMPTY))?;
        if frozen && lock.is_none() && old.is_some() {
            return Err(usage(
                "`--frozen-lockfile` needs a lockfile, and the project has none.",
            ));
        }
        let known = match &lock {
            Some(text) => Lock::read(format, text)?,
            None => Lock::new(format),
        };
        let settings = canoa_host::npm_settings(root, format == Format::Pnpm).map_err(host)?;
        let legacy_peers = format == Format::Npm && settings.has_legacy_peers();
        Ok(Self {
            client: Client::new(settings)?,
            tree: Tree::new(known, legacy_peers),
            package: old.as_deref().unwrap_or(EMPTY).into(),
            config: config.map(|text| text.to_string()),
            root: root.into(),
            old,
            format,
            lock,
            frozen,
            guard: None,
        })
    }

    /// Changes a dependency in the new text of `package.json`.
    fn set(&mut self, table: &str, name: &str, version: Option<&str>) -> Result<(), Failure> {
        self.package = set_json_entry(&self.package, table, name, version)
            .map_err(|error| format!("{PACKAGE}: {error}"))?;
        Ok(())
    }

    /// Waits for the other runs in this project. The work of this one is wrong when they changed a file.
    fn reserve(&mut self) -> Result<(), Failure> {
        self.guard = Some(canoa_host::lock_modules(&self.root).map_err(host)?);
        for (name, old) in [
            (PACKAGE, self.old.as_deref()),
            (CONFIG, self.config.as_deref()),
            (self.format.file_name(), self.lock.as_deref()),
        ] {
            if read(&self.root.join(name))?.as_deref() != old {
                return Err(format!(
                    "Another program changed {name} at the same time. Run the command again."
                )
                .into());
            }
        }
        Ok(())
    }

    /// Finds the versions, gives `node_modules` the packages, and then writes the lockfile and `package.json`. Gives
    /// the line that says what happened.
    fn finish(&mut self, clock: Stopwatch, report: &mut Report) -> Result<String, Failure> {
        let file = self.format.file_name();
        let manifest = Manifest::read(&self.package)?;
        let stale =
            format!("{file} is not up to date with {PACKAGE}, and `--frozen-lockfile` keeps it.");
        let (mut frozen, mut client) = (Frozen(&stale), &self.client);
        let registry: &mut dyn Registry = if self.frozen {
            &mut frozen
        } else {
            &mut client
        };
        let has_changed = self.tree.resolve(&manifest, registry)?;
        if self.frozen && has_changed {
            return Err(stale.into());
        }
        report.timings.push(("resolve".into(), clock.elapsed()));
        let clock = Stopwatch::start();
        let outcome = if self.tree.packages.is_empty() && !self.root.join("node_modules").exists() {
            Outcome::default()
        } else {
            self.reserve()?;
            self.client.install(&self.root, &mut self.tree)?
        };
        report.timings.push(("install".into(), clock.elapsed()));
        if has_changed {
            let folder = self.root.file_name().unwrap_or_default().to_string_lossy();
            let text = self.tree.lock_text(&manifest, &folder);
            write(&self.root.join(file), self.lock.as_deref(), &text)?;
        }
        if self.old.as_deref() != Some(&self.package) {
            write(&self.root.join(PACKAGE), self.old.as_deref(), &self.package)?;
        }
        report.written = outcome.added;
        report.removed = outcome.removed;
        report
            .notes
            .extend(self.tree.warnings.drain(..).map(|warning| (None, warning)));
        if !outcome.scripts.is_empty() {
            let message = "`canoa install` runs no script of a package. These packages ask for one, and some work without it:";
            report
                .notes
                .push((None, format!("{message} {}.", outcome.scripts.join(", "))));
        }
        let count = |count: usize| {
            format!(
                "{count} {}",
                if count == 1 { "package" } else { "packages" }
            )
        };
        Ok(match (outcome.added, outcome.removed) {
            (0, 0) => format!("{} in node_modules, no change\n", count(outcome.kept)),
            (added, 0) => format!("{} installed\n", count(added)),
            (0, removed) => format!("{} removed\n", count(removed)),
            (added, removed) => format!("{} installed, {removed} removed\n", count(added)),
        })
    }

    fn write_config(&self, text: Option<String>) -> Result<(), Failure> {
        match (&self.config, text) {
            (Some(old), Some(new)) if *old != new => {
                write(&self.root.join(CONFIG), Some(old), &new)
            }
            _ => Ok(()),
        }
    }
}

/// The registry of `--frozen-lockfile`: a question means that the lockfile is not complete.
struct Frozen<'a>(&'a str);

impl Registry for Frozen<'_> {
    fn documents(&mut self, _: &[String]) -> Result<Vec<Option<Metadata>>, String> {
        Err(self.0.into())
    }
    fn versions(&mut self, _: &[(String, String)]) -> Result<Vec<Option<String>>, String> {
        Err(self.0.into())
    }
}

/// The one lockfile of the project. Without one, the project gets the file of npm, which every tool can read.
fn find_lock(root: &Path, package: &str) -> Result<(Format, Option<Arc<str>>), Failure> {
    let mut names = Vec::new();
    let mut found = None;
    for format in Format::ALL {
        if let Some(text) = read(&root.join(format.file_name()))? {
            names.push(format.file_name());
            found = Some((format, Some(text)));
        }
    }
    for name in ["npm-shrinkwrap.json", "yarn.lock", "bun.lockb"] {
        let is_old = name == "bun.lockb" && names.contains(&Format::Bun.file_name());
        if !is_old && canoa_host::path_exists(&root.join(name)).map_err(host)? {
            names.push(name);
        }
    }
    match (names.as_slice(), found) {
        ([_, _, ..], _) => Err(usage(format!(
            "The project has more than one lockfile: {}. Remove the ones that nobody uses.",
            names.join(", ")
        ))),
        ([_], Some(found)) => Ok(found),
        (["bun.lockb"], None) => Err(usage(
            "`canoa install` reads the text form of the lockfile of bun. Run `bun install --save-text-lockfile` one time, and remove bun.lockb.",
        )),
        ([name, ..], None) => Err(usage(format!(
            "`canoa install` does not know {name}. It knows package-lock.json, bun.lock and pnpm-lock.yaml."
        ))),
        ([], _) => {
            let manager = json_entry(package, None, "packageManager").unwrap_or_default();
            let manager = manager.split('@').next().unwrap_or_default();
            if !matches!(manager, "" | "npm") {
                return Err(usage(format!(
                    "{PACKAGE} names `{manager}` as the package manager, and the project has no lockfile yet. Run `{manager} install` one time."
                )));
            }
            Ok((Format::Npm, None))
        }
    }
}

/// The packages of a workspace have one lockfile together, above their folders.
fn refuse_member(root: &Path) -> Result<(), Failure> {
    for above in root.ancestors().skip(1) {
        let package = read(&above.join(PACKAGE))?.unwrap_or_default();
        let workspace = read(&above.join("pnpm-workspace.yaml"))?.unwrap_or_default();
        if covers(&package, &workspace, &relative(above, root)) {
            return Err(usage(format!(
                "This folder belongs to the workspace in `{}`, and `canoa install` does not know workspaces yet. Use the package manager of the workspace.",
                above.display()
            )));
        }
    }
    Ok(())
}

fn read(path: &Path) -> Result<Option<Arc<str>>, Failure> {
    canoa_host::read_text(path).map_err(host)
}

/// Writes a file of the user, and only over the text that this command has read.
fn write(path: &Path, old: Option<&str>, new: &str) -> Result<(), Failure> {
    let is_written = match old {
        // A link stays a link.
        Some(old) => canoa_host::canonical_path(path)
            .and_then(|real| canoa_host::replace_source(real.as_deref().unwrap_or(path), old, new))
            .map(|_| true),
        None => canoa_host::create_file(path, new.as_bytes()),
    };
    if is_written.map_err(host)? {
        return Ok(());
    }
    Err(format!(
        "`{}` is new, and another program wrote it. Run the command again.",
        path.display()
    )
    .into())
}

fn host(error: HostError) -> Failure {
    error.to_string().into()
}

fn usage(message: impl Into<String>) -> Failure {
    Failure {
        kind: "usage",
        message: message.into(),
    }
}
