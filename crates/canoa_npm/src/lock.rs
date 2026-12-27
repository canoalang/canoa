//! The lockfile of a project. A project keeps the one that it has: npm, bun and pnpm each have their own.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::json::{Object, Value};
use crate::package::{Manifest, Package, Tables, tables};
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
        }
    }

    pub fn read(format: Format, text: &str) -> Result<Self, String> {
        // Git can give a file the line ends of Windows.
        let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
        if text.lines().any(|line| line.starts_with("<<<<<<< ")) {
            return Err(format!("{} has a merge conflict.", format.file_name()));
        }
        let lock = match format {
            Format::Npm => npm::read(&text),
            Format::Bun => bun::read(&text),
            Format::Pnpm => pnpm::read(&text),
        };
        lock.map_err(|error| format!("{}: {error}", format.file_name()))
    }

    /// The dependencies of a project in the form of this lockfile.
    pub(crate) fn tables_of(&self, manifest: &Manifest) -> Tables {
        match self.format {
            Format::Npm | Format::Bun => tables(&manifest.fields),
            Format::Pnpm => pnpm::tables_of(manifest, self.adds_peers()),
        }
    }

    /// Whether a missing peer dependency is added. A project of pnpm can turn that off.
    pub(crate) fn adds_peers(&self) -> bool {
        let settings = self.rest.get("settings");
        settings.and_then(|settings| settings.get("autoInstallPeers")) != Some(&Value::Bool(false))
    }

    pub(crate) fn text(&self, tree: &Tree, manifest: &Manifest, folder: &str) -> String {
        match self.format {
            Format::Npm => npm::write(self, tree, manifest, folder),
            Format::Bun => bun::write(self, tree, manifest),
            Format::Pnpm => pnpm::write(self, tree, manifest),
        }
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
