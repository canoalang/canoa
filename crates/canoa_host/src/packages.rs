//! The names of native packages, for completion (editors and LSP, section 3.18): it reads the files that the package
//! tools of each target left on the disk, and starts no program.
mod java;
mod kotlin;
mod rust;
mod scan;
mod swift;
mod ts;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use canoa_project::Target;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum NativeKind {
    Module,
    Type,
    Function,
    Value,
    Field,
    Variant,
}

/// A name of a native package.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NativeName {
    pub name: String,
    pub kind: NativeKind,
    /// The head of the declaration, on one line.
    pub detail: Option<String>,
    pub place: Option<NativePlace>,
}

/// Where a source file declares a name.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NativePlace {
    pub file: Arc<Path>,
    /// The start and the end of the name.
    pub name: (u32, u32),
    /// The offset after the comments of the declaration.
    start: u32,
}

impl NativeName {
    fn new(name: impl Into<String>, kind: NativeKind) -> Self {
        NativeName {
            name: name.into(),
            kind,
            detail: None,
            place: None,
        }
    }

    /// The text of the comments `///` or of the comment `/** … */` before the declaration.
    pub fn doc(&self) -> String {
        let text = (self.place.as_ref()).and_then(|place| Some((read(&place.file)?, place.start)));
        let above = text
            .as_ref()
            .and_then(|(text, at)| text.get(..*at as usize));
        let above = above.unwrap_or_default().trim_end();
        let lines: Vec<_> = if above.ends_with("*/") {
            let block = above
                .rfind("/*")
                .map_or("", |at| &above[at..above.len() - 2]);
            let lines = block.strip_prefix("/**").unwrap_or_default().lines();
            lines
                .map(|line| line.trim().trim_start_matches('*').trim())
                .collect()
        } else {
            let lines = above.lines().rev();
            let lines = lines.map_while(|line| line.trim().strip_prefix("///"));
            let lines: Vec<_> = lines.collect();
            let lines = lines.into_iter().rev();
            lines
                .map(|line| line.strip_prefix(' ').unwrap_or(line))
                .collect()
        };
        lines.join("\n").trim().into()
    }
}

/// What a raw text writes before a member name.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Access {
    /// The type itself: `HashMap::`, `File.`.
    Type,
    /// A value of the type.
    Value,
}

/// The readers of the packages, with the files that they read.
#[derive(Default)]
pub struct Packages {
    rust: Files<rust::Module>,
    swift: Files<Vec<swift::Item>>,
    archives: Files<java::Archive>,
    /// The archives of a Kotlin project.
    jars: Recent<PathBuf>,
    preludes: [Recent<NativeName>; 4],
}

impl Packages {
    /// The module specifiers that can follow `typed`, without the prefix of the target. `root` is the folder of
    /// `canoa.json`, and `file` the Canoa file.
    pub fn specifiers(
        &mut self,
        root: &Path,
        file: &Path,
        target: Target,
        typed: &str,
    ) -> Vec<NativeName> {
        sorted(match target {
            Target::Ts => ts::specifiers(root, file, typed),
            Target::Rust => rust::Cargo::new(root, &mut self.rust).specifiers(typed),
            Target::Swift => swift::specifiers(root),
            Target::Kotlin => {
                kotlin::Classes::new(root, &mut self.archives, &mut self.jars).packages()
            }
        })
    }

    /// The names of a module; nothing for TypeScript, whose compiler gives them.
    pub fn names(&mut self, root: &Path, target: Target, module: &str) -> Vec<NativeName> {
        sorted(match target {
            Target::Ts => Vec::new(),
            Target::Rust => rust::Cargo::new(root, &mut self.rust).names(module),
            Target::Swift => swift::names(root, &mut self.swift, module),
            Target::Kotlin => {
                kotlin::Classes::new(root, &mut self.archives, &mut self.jars).names(module)
            }
        })
    }

    /// The names that every file of the target has with no import.
    pub fn prelude(&mut self, root: &Path, target: Target) -> Vec<NativeName> {
        let mut preludes = std::mem::take(&mut self.preludes);
        let names = preludes[target as usize].get(root, || {
            let modules: &[&str] = match target {
                Target::Ts => return sorted(ts::globals(root)),
                Target::Rust => &["std::prelude::v1"],
                Target::Swift => &["Swift"],
                Target::Kotlin => &["kotlin", "kotlin.collections", "kotlin.io", "kotlin.text"],
            };
            let modules = modules.iter();
            sorted(
                modules
                    .flat_map(|module| self.names(root, target, module))
                    .collect(),
            )
        });
        self.preludes = preludes;
        names
    }

    /// The source file of a module, for the targets whose packages have one.
    pub fn module_file(&mut self, root: &Path, target: Target, module: &str) -> Option<PathBuf> {
        match target {
            Target::Rust => rust::Cargo::new(root, &mut self.rust).source(module),
            _ => None,
        }
    }

    /// The members of the type `name` of a module.
    pub fn members(
        &mut self,
        root: &Path,
        target: Target,
        module: &str,
        name: &str,
        access: Access,
    ) -> Vec<NativeName> {
        sorted(match target {
            Target::Ts => Vec::new(),
            Target::Rust => rust::Cargo::new(root, &mut self.rust).members(module, name, access),
            Target::Swift => swift::members(root, &mut self.swift, module, name, access),
            Target::Kotlin => kotlin::Classes::new(root, &mut self.archives, &mut self.jars)
                .members(module, name, access),
        })
    }
}

/// One item for each name, in the order of the names.
fn sorted(mut names: Vec<NativeName>) -> Vec<NativeName> {
    names.sort_by(|a, b| {
        let key = |name: &NativeName| (name.kind, name.detail.is_none());
        a.name.cmp(&b.name).then_with(|| key(a).cmp(&key(b)))
    });
    names.dedup_by(|a, b| a.name == b.name);
    names
}

/// What many files gave for a project. It is read again after some seconds, so that a list that opens at each key does not
/// read them all.
struct Recent<T>(Option<(PathBuf, crate::Stopwatch, Vec<T>)>);

impl<T> Default for Recent<T> {
    fn default() -> Self {
        Recent(None)
    }
}

impl<T: Clone> Recent<T> {
    fn get(&mut self, root: &Path, read: impl FnOnce() -> Vec<T>) -> Vec<T> {
        const LIMIT: std::time::Duration = std::time::Duration::from_secs(10);
        if let Some((of, read, found)) = &self.0
            && of == root
            && read.elapsed() < LIMIT
        {
            return found.clone();
        }
        let found = read();
        self.0 = Some((root.into(), crate::Stopwatch::start(), found.clone()));
        found
    }
}

/// What was read from each file, until the file changes.
struct Files<T>(HashMap<PathBuf, (Option<SystemTime>, Option<Arc<T>>)>);

impl<T> Default for Files<T> {
    fn default() -> Self {
        Files(HashMap::new())
    }
}

impl<T> Files<T> {
    /// `None` when there is no file, or when `read` cannot read it.
    fn get(&mut self, path: &Path, read: impl FnOnce(&Path) -> Option<T>) -> Option<Arc<T>> {
        let changed = std::fs::metadata(path)
            .ok()
            .filter(|data| data.is_file())
            .and_then(|data| data.modified().ok());
        if let Some((known, value)) = self.0.get(path)
            && *known == changed
        {
            return value.clone();
        }
        let value = changed.and_then(|_| read(path)).map(Arc::new);
        self.0.insert(path.into(), (changed, value.clone()));
        value
    }
}

fn read(path: &Path) -> Option<Arc<str>> {
    crate::read_text(path).ok().flatten()
}

/// The entries of a folder, by name; none when there is no folder.
fn entries(path: &Path) -> Vec<(String, PathBuf)> {
    let entries = crate::folder_entries(path).ok().flatten();
    entries
        .into_iter()
        .flatten()
        .filter_map(|(path, _)| Some((path.file_name()?.to_str()?.to_string(), path)))
        .collect()
}

/// The nearest file with one of the names at or above a folder.
fn nearest(root: &Path, names: &[&str]) -> Option<(PathBuf, Arc<str>)> {
    root.ancestors().find_map(|dir| {
        names.iter().find_map(|name| {
            let path = dir.join(name);
            read(&path).map(|text| (path, text))
        })
    })
}

/// A folder of the user, from its variable or below the home folder.
fn user_folder(variable: &str, below: &str) -> Option<PathBuf> {
    let set = std::env::var_os(variable).filter(|value| !value.is_empty());
    set.map(PathBuf::from)
        .or_else(|| Some(std::env::home_dir()?.join(below)))
}

/// The numbers of a version, for its order; a version before a release comes before it.
fn version_key(version: &str) -> (Vec<u64>, bool) {
    let core = version.split(['-', '+']).next().unwrap_or(version);
    let numbers = core.split('.').map(|part| part.parse().unwrap_or(0));
    (numbers.collect(), !version.contains('-'))
}

#[cfg(test)]
mod tests;
