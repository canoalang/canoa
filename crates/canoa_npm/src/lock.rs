//! The lockfile of a project. A project keeps the one that it has: npm, bun and pnpm each have their own.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::json::{Object, Value};
use crate::package::{Edge, Kind, Manifest, Package, Tables, of_project, tables};
use crate::tree::Tree;
use crate::{bun, npm, pnpm};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Npm,
    Bun,
    Pnpm,
}

impl Format {
    pub const ALL: [Self; 3] = [Self::Npm, Self::Bun, Self::Pnpm];

    pub fn file_name(self) -> &'static str {
        match self {
            Self::Npm => "package-lock.json",
            Self::Bun => "bun.lock",
            Self::Pnpm => "pnpm-lock.yaml",
        }
    }
}

/// What a lockfile says.
#[derive(Debug)]
pub struct Lock {
    pub(crate) format: Format,
    /// The dependencies that the project had when the lockfile was written.
    pub(crate) tables: Tables,
    /// The packages by folder, from npm and bun.
    pub(crate) packages: BTreeMap<String, Package>,
    /// The packages by key, from pnpm, and the key of each dependency of the project.
    pub(crate) store: HashMap<String, Package>,
    pub(crate) keys: HashMap<String, String>,
    /// The parts of the file that stay as they are: the text before and between the parts that change, and the fields.
    pub(crate) before: String,
    pub(crate) between: String,
    pub(crate) rest: Object,
    /// The setting of the lockfile that changes versions, such as `overrides`.
    pub(crate) rules: Option<&'static str>,
    /// The file has the line ends of Windows, or a mark at its start.
    has_crlf: bool,
    has_mark: bool,
}

impl Lock {
    pub fn new(format: Format) -> Self {
        Self {
            format,
            tables: Tables::new(),
            packages: BTreeMap::new(),
            store: HashMap::new(),
            keys: HashMap::new(),
            before: String::new(),
            between: String::new(),
            rest: Object::new(),
            rules: None,
            has_crlf: false,
            has_mark: false,
        }
    }

    pub fn read(format: Format, text: &str) -> Result<Self, String> {
        // Git can give a file the line ends of Windows.
        let (has_mark, has_crlf) = (text.starts_with('\u{feff}'), text.contains("\r\n"));
        let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
        if text.lines().any(|line| line.starts_with("<<<<<<< ")) {
            return Err(format!("{} has a merge conflict.", format.file_name()));
        }
        let lock = match format {
            Format::Npm => npm::read(&text),
            Format::Bun => bun::read(&text),
            Format::Pnpm => pnpm::read(&text),
        };
        let lock = lock.map_err(|error| format!("{}: {error}", format.file_name()))?;
        Ok(Self {
            has_crlf,
            has_mark,
            ..lock
        })
    }

    /// The dependencies of the project, as the lockfile has them.
    pub(crate) fn edges(&self) -> Vec<Edge> {
        let kinds = of_project(self.format);
        let edge = |((table, name), spec): (&(&'static str, String), &String)| Edge {
            name: name.clone(),
            spec: spec.clone(),
            kind: kinds
                .iter()
                .find(|(known, _)| known == table)
                .map_or(Kind::Normal, |(_, kind)| *kind),
            key: self.keys.get(name).cloned(),
            bundled: false,
        };
        self.tables.iter().map(edge).collect()
    }

    /// The dependencies of a project in the form of this lockfile.
    pub(crate) fn tables_of(&self, manifest: &Manifest) -> Tables {
        match self.format {
            Format::Npm => tables(&manifest.fields),
            Format::Bun => bun::tables_of(manifest),
            Format::Pnpm => pnpm::tables_of(manifest, self.adds_peers()),
        }
    }

    /// Whether a missing peer dependency is added. A project of pnpm can turn that off.
    pub(crate) fn adds_peers(&self) -> bool {
        let settings = self.rest.get("settings");
        settings.and_then(|settings| settings.get("autoInstallPeers")) != Some(&Value::Bool(false))
    }

    pub(crate) fn text(&self, tree: &Tree, manifest: &Manifest, folder: &str) -> String {
        let mut text = match self.format {
            Format::Npm => npm::write(self, tree, manifest, folder),
            Format::Bun => bun::write(self, tree, manifest),
            Format::Pnpm => pnpm::write(self, tree, manifest),
        };
        if self.has_crlf {
            text = text.replace('\n', "\r\n");
        }
        if self.has_mark {
            text.insert(0, '\u{feff}');
        }
        text
    }

    /// The packages that the lockfile names, to see whether a change happened.
    pub(crate) fn names(&self) -> BTreeSet<String> {
        let folders = self
            .packages
            .iter()
            .map(|(folder, package)| format!("{folder} {}", package.id()));
        folders.chain(self.store.keys().cloned()).collect()
    }
}
