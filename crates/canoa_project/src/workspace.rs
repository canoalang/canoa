//! The project model, slots, the workspace and its snapshots (architecture, sections 12.2 and 12.3).

use std::sync::Arc;

use canoa_base::{
    Code, Configs, Diagnostic, FileId, FxHashMap, FxHashSet, Label, Platform, Span, Target,
};
use canoa_check::{
    DeclKind, Facts, FactsMode, FactsView, FileHir, FileTypes, ImportTarget, LocalFacts,
    NativePath, ResolveInput, Signatures, check_extern_files, declaration_files, extern_file_path,
    resolve,
};
use canoa_ir::{EmitOptions, FileIr, LowerOptions, Output};
use canoa_lower::Branch;
use canoa_syntax::Parse;

use crate::internal::{catch, step1};
use crate::project::{ProjectFile, candidates, configs, inside, join, parent, read_project};
use crate::{Memo, MemoSet};

/// The project model, from the `canoa.json` files (PRJ1).
pub struct Project {
    /// The root package first, then each dependency (PRJ4).
    pub packages: Vec<Package>,
    /// Referenced manifests the host has not supplied yet, in discovery order.
    pub pending_manifests: Vec<Box<str>>,
    pub targets: Vec<TargetConfig>,
    /// The backends of server functions of the root `canoa.json` (proposal B-06).
    pub backends: Vec<crate::project::BackendConfig>,
    pub default_backend: Option<Box<str>>,
    /// The build unit of this workspace.
    pub side: crate::place::Side,
    pub configs: Configs,
    /// The thread count of `par_map`.
    pub threads: usize,
}

/// `dir`: the folder of the `canoa.json` of the package; `source`: its source folder (PRJ1). Both are workspace paths.
pub struct Package {
    pub name: Box<str>,
    pub dir: Box<str>,
    pub source: Box<str>,
    pub main: Option<(Box<str>, Span)>,
    pub deps: Vec<(Box<str>, usize)>,
}

/// One target of the root `canoa.json`, in the order of the file (PRJ1).
#[derive(Clone)]
pub struct TargetConfig {
    pub target: Target,
    /// `out` of PRJ1, as a workspace path; `None` gives the default place of PRJ2.
    pub out: Option<Box<str>>,
    /// The platforms of the configurations of the target (section 5.4). On TypeScript and Kotlin the
    /// first is `platform` of `canoa.json`, then `serverPlatform` when it differs; on Swift and Rust the
    /// five systems of `language/interop.md`, section 7.2.
    pub platforms: Vec<Platform>,
    /// Swift module or Kotlin base package from the root project.
    pub native: Option<Box<str>>,
}

/// One slot for each source file (TOOL1). `set_text` makes `parse` and `hir`; the rest is made on demand.
pub struct Slot {
    pub path: Box<str>,
    pub text: Arc<str>,
    pub parse: Arc<Parse>,
    pub hir: Arc<FileHir>,
    /// Grows when the new summary is not `==` to the summary of the slot that this one replaced.
    pub summary_gen: u64,
    /// `text` is the valid prefix of a file that is not UTF-8 (`set_not_utf8`).
    not_utf8: bool,
    /// A panic of `check` gives the fallback of section 16 with the CN0001 in its diagnostics.
    pub(crate) types: Memo<CheckKey, FileTypes>,
    /// `Err` is the CN0001 of a panic in step 5.
    pub(crate) ir: MemoSet<IrKey, Result<Arc<FileIr>, Diagnostic>>,
    /// `Err` is the CN0001 of a panic in step 6.
    pub(crate) out: MemoSet<OutKey, Result<Output, Diagnostic>>,
}

/// The texts of the hand-written native files that a module imports by a relative path (FFI4), by workspace path.
pub type Natives = std::collections::BTreeMap<Box<str>, Arc<str>>;

/// The id of the root `canoa.json`, reserved by `Workspace::new`: a diagnostic of the project and the
/// CN0001 of a project step always have a file (section 16, CD-architecture-29).
pub const ROOT: FileId = FileId(FileId::DECLARATION_FILES);
const ROOT_PATH: &str = "canoa.json";
/// The prelude files: the reach of every file holds them (section 12.3).
const PRELUDE: [FileId; 4] = [FileId(0), FileId(1), FileId(2), FileId(3)];

/// Mutable, owned by one thread.
#[derive(Clone)]
pub struct Workspace {
    slots: Vec<Option<Arc<Slot>>>,
    ids: Arc<FxHashMap<Box<str>, FileId>>,
    /// The path of each id.
    paths: Arc<Vec<Box<str>>>,
    projects: Arc<FxHashMap<FileId, Arc<str>>>,
    natives: Arc<Natives>,
    project: Arc<Project>,
    root_folder: Box<str>,
    project_file: ProjectFile,
    /// The build unit. For a backend, its target and its `main` stand for those of the root package.
    side: crate::place::Side,
    /// The key `main` of the root package.
    callers_main: Option<Box<str>>,
    /// The source texts as the files have them, when the workspace builds a unit.
    raw: std::collections::BTreeMap<Box<str>, Arc<str>>,
    raw_changed: bool,
    place_errors: Vec<(FileId, Diagnostic)>,
    place_used: FxHashMap<FileId, std::collections::HashSet<Box<str>>>,
    project_errors: Vec<(FileId, Diagnostic)>,
    project_gen: u64,
    missing_folders: Vec<Box<str>>,
    /// The build files next to each `canoa.json`, by the path of the `canoa.json`.
    build_files: FxHashMap<Box<str>, Vec<&'static str>>,
    next_gen: u64,
    signatures: Arc<Signatures>,
    keys: Arc<[Option<CheckKey>]>,
    facts: Arc<Memo<FactsKey, Solved>>,
    unit: Arc<Unit>,
    /// A text changed since the last snapshot.
    changed: bool,
    /// A `canoa.json` changed: parse the project again.
    project_changed: bool,
    /// A summary or the set of files changed: run step 2 again.
    summaries_changed: bool,
    last: Option<Arc<Snapshot>>,
}

/// The result of step 4 in the facts cell: the CN0001 of a panic stays with its fallback (section 16).
pub(crate) struct Solved {
    pub facts: Facts,
    pub panic: Option<Diagnostic>,
}

/// The build unit as `snapshot` finds it: its files, their module paths, and the errors that need paths.
#[derive(Default)]
pub(crate) struct Unit {
    /// The source files in the source folder of the root package, sorted by workspace path.
    pub files: Vec<FileId>,
    /// The module path of each file of the unit (MOD5): its path in the source folder without the extension.
    pub modules: FxHashMap<FileId, Box<str>>,
    /// `bad-module-name` and `same-module-name` on the files, and the errors of `canoa.json` on `ROOT`.
    pub diagnostics: Vec<(FileId, Diagnostic)>,
    /// The names of each file that code of another program uses.
    pub used: FxHashMap<FileId, std::collections::HashSet<Box<str>>>,
    /// The CN0001 of step 2: `build` then ends after the diagnostics of step 1 (section 16).
    pub resolve_panic: Option<Diagnostic>,
}

impl Workspace {
    /// Host-provided root path, used only for textual package identities and default name.
    /// Chooses the build unit (proposal B-06). Call it before the first text.
    pub fn set_side(&mut self, side: crate::place::Side) {
        self.side = side;
        self.project_changed = true;
        self.changed = true;
        self.last = None;
    }

    /// The snapshot of the sources with no build unit: its lines are those of the files. The unit of
    /// the workspace stays.
    pub fn whole(&mut self) -> Arc<Snapshot> {
        let side = std::mem::take(&mut self.side);
        for (path, text) in self.raw.clone() {
            let file = self.id(&path);
            self.set_placed(file, &path, text);
        }
        self.place_errors.clear();
        self.place_used.clear();
        self.project_changed = true;
        self.changed = true;
        let snapshot = self.snapshot();
        self.set_side(side);
        snapshot
    }

    pub fn set_root_folder(&mut self, path: &str) {
        if self.root_folder.as_ref() != path {
            self.root_folder = path.into();
            self.changed = true;
            self.project_changed = true;
        }
    }

    /// An independent mutable workspace sharing immutable cached slots.
    pub fn fork(&self) -> Self {
        self.clone()
    }

    /// Parses the ten declaration files and gives them the ids 0 to 9; the root `canoa.json` gets the id 10.
    pub fn new(threads: usize) -> Workspace {
        let mut workspace = Workspace {
            slots: Vec::new(),
            ids: Arc::default(),
            paths: Arc::default(),
            projects: Arc::default(),
            natives: Arc::default(),
            project: Arc::new(Project {
                packages: Vec::new(),
                pending_manifests: Vec::new(),
                targets: Vec::new(),
                backends: Vec::new(),
                default_backend: None,
                side: Default::default(),
                configs: Configs::default(),
                threads: threads.max(1),
            }),
            root_folder: "".into(),
            project_file: read_project("", &[]),
            side: Default::default(),
            raw: Default::default(),
            raw_changed: false,
            callers_main: None,
            place_errors: Vec::new(),
            place_used: FxHashMap::default(),
            project_errors: Vec::new(),
            project_gen: 0,
            missing_folders: Vec::new(),
            build_files: FxHashMap::default(),
            next_gen: 0,
            signatures: Arc::default(),
            keys: Arc::from([]),
            facts: Arc::default(),
            unit: Arc::default(),
            changed: true,
            project_changed: true,
            summaries_changed: true,
            last: None,
        };
        for (path, text) in declaration_files() {
            let file = workspace.id(path);
            let (parse, hir) = step1(file, text);
            workspace.put(file, path, Arc::from(*text), parse, hir, false);
        }
        workspace.id(ROOT_PATH);
        workspace
    }

    /// Sets the text of a source file or of a `canoa.json`. For a source file it runs step 1 on that file only.
    /// The build unit is the source files below the source folder of the root `canoa.json` (`src`, PRJ1).
    pub fn set_text(&mut self, path: &str, text: Arc<str>) -> FileId {
        let file = self.id(path);
        if file.is_declaration() {
            return file;
        }
        if is_project(path) {
            if self.projects.get(&file) != Some(&text) {
                Arc::make_mut(&mut self.projects).insert(file, text);
                self.project_changed = true;
                self.changed = true;
            }
            return file;
        }
        if self.side != crate::place::Side::Whole {
            // The compiler reads the text that `snapshot` places for the unit.
            if self.raw.get(path) != Some(&text) {
                self.raw.insert(path.into(), text);
                self.raw_changed = true;
                self.changed = true;
            }
            return file;
        }
        self.set_placed(file, path, text);
        file
    }

    fn set_placed(&mut self, file: FileId, path: &str, text: Arc<str>) {
        if let Some(slot) = &self.slots[file.0 as usize]
            && !slot.not_utf8
            && slot.text == text
        {
            return;
        }
        let (parse, hir) = step1(file, &text);
        self.put(file, path, text, parse, hir, false);
    }

    /// Places the texts of the files for the build unit.
    fn place(&mut self) {
        let (texts, errors, used) = crate::place::place_all(
            &self.project,
            &self.side,
            self.callers_main.as_deref(),
            &self.raw,
        );
        for (path, text) in texts {
            let file = self.id(&path);
            self.set_placed(file, &path, text);
        }
        self.place_errors = errors
            .into_iter()
            .map(|(path, error)| (self.id(&path), error))
            .collect();
        self.place_used = (used.into_iter())
            .map(|(path, names)| (self.id(&path), names))
            .collect();
    }

    /// A source file whose bytes are not UTF-8: `prefix` is the valid text before the first bad byte.
    pub fn set_not_utf8(&mut self, path: &str, prefix: Arc<str>) -> FileId {
        let file = self.id(path);
        if file.is_declaration() {
            return file;
        }
        // The pass has no text to place for this file.
        if self.raw.remove(path).is_some() {
            self.raw_changed = true;
        }
        if let Some(slot) = &self.slots[file.0 as usize]
            && slot.not_utf8
            && slot.text == prefix
        {
            return file;
        }
        let (parse, mut hir) = step1(file, "");
        let at = prefix.len() as u32;
        hir.diagnostics.push(Diagnostic::new(
            Code(1001),
            Span::new(at, at),
            "This file is not UTF-8 text.",
        ));
        self.put(file, path, prefix, parse, hir, true);
        file
    }

    /// Missing source folders reported by the host; a client that reads no folder leaves this empty.
    pub fn set_missing_folders(&mut self, mut folders: Vec<Box<str>>) {
        folders.sort();
        folders.dedup();
        if self.missing_folders != folders {
            self.missing_folders = folders;
            self.project_changed = true;
            self.changed = true;
        }
    }

    /// The files of `BUILD_FILES` in the folder of a `canoa.json`, as the host finds them.
    pub fn set_build_files(&mut self, manifest: &str, files: Vec<&'static str>) {
        if self
            .build_files
            .get(manifest)
            .map_or(&[][..], |files| files)
            != files
        {
            self.build_files.insert(manifest.into(), files);
            self.project_changed = true;
            self.changed = true;
        }
    }

    /// The files of `Snapshot::native_paths` that the host finds. An import of any other one is `module-not-found`.
    pub fn set_natives(&mut self, natives: Natives) {
        if *self.natives != natives {
            self.natives = Arc::new(natives);
            self.summaries_changed = true;
            self.changed = true;
        }
    }

    /// The id stays reserved for the path; the slot becomes empty.
    pub fn remove(&mut self, path: &str) {
        let Some(&file) = self.ids.get(path) else {
            return;
        };
        if file.is_declaration() {
            return;
        }
        if self.raw.remove(path).is_some() {
            self.raw_changed = true;
        }
        if self.projects.contains_key(&file) {
            Arc::make_mut(&mut self.projects).remove(&file);
            self.project_changed = true;
            self.changed = true;
        }
        if self.slots[file.0 as usize].take().is_some() {
            self.summaries_changed = true;
            self.changed = true;
        }
    }

    /// Runs step 2 again when a summary, an import target or the project model changed. Cheap when nothing changed.
    pub fn snapshot(&mut self) -> Arc<Snapshot> {
        if !self.changed
            && let Some(last) = &self.last
        {
            return last.clone();
        }
        if self.project_changed {
            let text = self
                .projects
                .get(&ROOT)
                .cloned()
                .unwrap_or_else(|| Arc::from(""));
            let build_files = self.build_files.get(ROOT_PATH);
            self.project_file = read_project(&text, build_files.map_or(&[], |files| files));
            let backends = self.project_file.backends.clone();
            let main = self.project_file.main.as_ref();
            self.callers_main = main.map(|(path, _)| path.clone());
            if let crate::place::Side::Backend(name) = &self.side
                && let Some(backend) = backends.iter().find(|backend| &backend.name == name)
            {
                self.project_file.targets = vec![backend.target.clone()];
                self.project_file.main = backend.main.clone();
            }
            let manifests = self
                .projects
                .iter()
                .map(|(&id, text)| (self.paths[id.0 as usize].clone(), (id, text.clone())))
                .collect();
            let graph = crate::packages::build(
                &self.project_file,
                &manifests,
                &self.build_files,
                &self.root_folder,
            );
            self.project_errors = graph.diagnostics;
            self.project = Arc::new(Project {
                packages: graph.packages,
                pending_manifests: graph.pending,
                configs: configs(&self.project_file.targets),
                targets: self.project_file.targets.clone(),
                backends,
                default_backend: self.project_file.default_backend.clone(),
                side: self.side.clone(),
                threads: self.project.threads,
            });
            self.project_gen += 1;
        }
        if self.side != crate::place::Side::Whole && (self.project_changed || self.raw_changed) {
            self.place();
        }
        self.raw_changed = false;
        if self.project_changed || self.summaries_changed {
            self.find_unit();
        }
        let snapshot = Arc::new(Snapshot {
            project: self.project.clone(),
            project_gen: self.project_gen,
            slots: Arc::from(self.slots.as_slice()),
            paths: self.ids.clone(),
            signatures: self.signatures.clone(),
            keys: self.keys.clone(),
            facts: self.facts.clone(),
            names: self.paths.clone(),
            projects: self.projects.clone(),
            natives: self.natives.clone(),
            unit: self.unit.clone(),
        });
        self.changed = false;
        self.project_changed = false;
        self.summaries_changed = false;
        self.last = Some(snapshot.clone());
        snapshot
    }

    fn id(&mut self, path: &str) -> FileId {
        if let Some(&file) = self.ids.get(path) {
            return file;
        }
        let file = FileId(self.slots.len() as u32);
        self.slots.push(None);
        Arc::make_mut(&mut self.paths).push(path.into());
        Arc::make_mut(&mut self.ids).insert(path.into(), file);
        file
    }

    fn put(
        &mut self,
        file: FileId,
        path: &str,
        text: Arc<str>,
        parse: Parse,
        hir: FileHir,
        not_utf8: bool,
    ) {
        let old = self.slots[file.0 as usize].take();
        let summary_gen = match old {
            Some(old) if old.hir.summary == hir.summary => old.summary_gen,
            _ => {
                self.next_gen += 1;
                self.summaries_changed = true;
                self.next_gen
            }
        };
        self.slots[file.0 as usize] = Some(Arc::new(Slot {
            path: path.into(),
            text,
            parse: Arc::new(parse),
            hir: Arc::new(hir),
            summary_gen,
            not_utf8,
            types: Memo::new(),
            ir: MemoSet::new(),
            out: MemoSet::new(),
        }));
        self.changed = true;
    }

    /// Point 3 of `snapshot` (section 12.2): the import targets, the keys, and step 2.
    fn find_unit(&mut self) {
        let source = self.project_file.source.clone();
        let slot = |file: FileId| self.slots[file.0 as usize].as_deref();
        let mut files: Vec<FileId> = (ROOT.0 + 1..self.slots.len() as u32)
            .map(FileId)
            .filter(|&file| {
                slot(file).is_some_and(|slot| owner(&self.project.packages, &slot.path).is_some())
            })
            .collect();
        files.sort_by(|a, b| self.paths[a.0 as usize].cmp(&self.paths[b.0 as usize]));
        let by_path: FxHashMap<&str, FileId> = files
            .iter()
            .map(|&file| (&*self.paths[file.0 as usize], file))
            .collect();

        let mut diagnostics = self.project_errors.clone();
        diagnostics.extend(self.place_errors.iter().cloned());
        let mut modules = FxHashMap::default();
        let mut by_module: FxHashMap<Box<str>, FileId> = FxHashMap::default();
        let mut by_native: FxHashMap<String, FileId> = FxHashMap::default();
        for &file in &files {
            let path = &*self.paths[file.0 as usize];
            let (package_id, package) = owner(&self.project.packages, path).unwrap();
            let local = module_path(path, &package.source);
            let module = if package_id == 0 {
                local
            } else {
                format!("{}/{}", package.name, local).into()
            };
            if let Some(message) = bad_module_name(&module, path) {
                diagnostics.push((file, Diagnostic::new(Code(2205), Span::default(), message)));
            }
            if let Some(&other) = by_native.get(&module.replace('-', "_"))
                && by_module.get(&module) != Some(&other)
            {
                let other_path = &self.paths[other.0 as usize];
                diagnostics.push((
                    file,
                    Diagnostic::new(
                        Code(2205),
                        Span::default(),
                        format!(
                            "`{other_path}` and `{path}` are one module after `-` becomes `_`."
                        ),
                    ),
                ));
            }
            by_module.entry(module.clone()).or_insert(file);
            by_native.entry(module.replace('-', "_")).or_insert(file);
            modules.insert(file, module);
        }

        // Dependency namespaces cannot shadow top-level modules or folders.
        for (package_index, package) in self.project.packages.iter().enumerate() {
            let manifest = join(&package.dir, "canoa.json").unwrap();
            let Some(&manifest_file) = self.ids.get(manifest.as_str()) else {
                continue;
            };
            let Some(text) = self.projects.get(&manifest_file) else {
                continue;
            };
            let parsed = read_project(text, &[]);
            let mut names = FxHashSet::default();
            for (key, first) in &package.deps {
                let mut pending = vec![*first];
                let mut seen = FxHashSet::default();
                while let Some(index) = pending.pop() {
                    if !seen.insert(index) {
                        continue;
                    }
                    let target = &self.project.packages[index];
                    let name = target.name.replace('-', "_");
                    if names.insert(name.clone())
                        && let Some(&file) = files.iter().find(|&&file| {
                            let path = &self.paths[file.0 as usize];
                            owner(&self.project.packages, path)
                                .is_some_and(|(index, _)| index == package_index)
                                && module_path(path, &package.source)
                                    .split('/')
                                    .next()
                                    .is_some_and(|part| part.replace('-', "_") == name)
                        })
                    {
                        let span = parsed
                            .dependencies
                            .iter()
                            .find(|d| &d.name == key)
                            .map_or(Span::default(), |d| d.key_span);
                        let mut error = Diagnostic::new(
                            Code(5109),
                            span,
                            format!(
                                "Module namespace `{name}` collides with dependency package `{}`.",
                                target.name
                            ),
                        );
                        error.labels.push(Label {
                            file,
                            span: Span::default(),
                            message: "This module uses the dependency namespace.".into(),
                        });
                        diagnostics.push((manifest_file, error));
                    }
                    pending.extend(target.deps.iter().map(|(_, index)| *index));
                }
            }
        }
        // Point 3.1: the import target of every import of the declaration files and the unit.
        let mut imports: Vec<Option<Arc<[ImportTarget]>>> = vec![None; self.slots.len()];
        let resolved: Vec<FileId> = (0..FileId::DECLARATION_FILES)
            .map(FileId)
            .chain(files.iter().copied())
            .collect();
        for &file in &resolved {
            let Some(slot) = slot(file) else { continue };
            let targets = slot.hir.summary.imports.iter().map(|import| {
                match native_import(&slot.path, &import.spec, &self.project.packages) {
                    Some(None) => ImportTarget::LeavesSource,
                    Some(Some(path)) if !self.natives.contains_key(path.as_str()) => {
                        ImportTarget::Missing
                    }
                    _ => package_import(&slot.path, &import.spec, &self.project.packages, &by_path),
                }
            });
            imports[file.0 as usize] = Some(targets.collect());
        }

        let missing_source = self.missing_folders.contains(&source)
            && !files.iter().any(|&file| {
                owner(&self.project.packages, &self.paths[file.0 as usize])
                    .is_some_and(|(index, _)| index == 0)
            });
        if missing_source {
            diagnostics.push((
                ROOT,
                Diagnostic::new(
                    Code(5103),
                    self.project_file.source_span,
                    format!(
                        "The source folder `{}` does not exist.",
                        if source.is_empty() { "." } else { &source }
                    ),
                ),
            ));
        }
        for (index, package) in self.project.packages.iter().enumerate().skip(1) {
            if self.missing_folders.contains(&package.source)
                && !files.iter().any(|&file| {
                    owner(&self.project.packages, &self.paths[file.0 as usize])
                        .is_some_and(|(owner, _)| owner == index)
                })
            {
                let path = join(&package.dir, "canoa.json").unwrap();
                if let Some(&file) = self.ids.get(path.as_str())
                    && let Some(text) = self.projects.get(&file)
                {
                    let parsed = read_project(text, &[]);
                    diagnostics.push((
                        file,
                        Diagnostic::new(
                            Code(5103),
                            parsed.source_span,
                            format!("The source folder `{}` does not exist.", package.source),
                        ),
                    ));
                }
            }
        }
        // The entry module of `main` (MOD3; `language/execution.md`, section 10).
        // After an error in `canoa.json` the command reads no source file, so there is none to look for.
        let unread = files.is_empty()
            && diagnostics
                .iter()
                .any(|(_, d)| d.severity == canoa_base::Severity::Error);
        if let Some((main, span)) = &self.project_file.main
            && !missing_source
            && !unread
        {
            let found = candidates(main)
                .into_iter()
                .find_map(|path| Some((*by_path.get(path.as_str())?, path)));
            match found {
                None => diagnostics.push((
                    ROOT,
                    Diagnostic::new(
                        Code(5102),
                        *span,
                        format!("`main` names `{main}`, and the source folder has no such file."),
                    ),
                )),
                Some((file, path)) => {
                    let declares_main = slot(file).is_some_and(|slot| {
                        slot.hir.summary.decls.iter().any(|decl| {
                            &*decl.name == "main"
                                && decl.owner.is_none()
                                && matches!(decl.kind, DeclKind::Fn(_))
                        })
                    });
                    if !declares_main
                        && slot(file).is_some_and(|slot| slot.hir.syntax_errors.is_empty())
                    {
                        // The message of MOD3 (`language/execution.md`, section 3.1).
                        let mut diagnostic = Diagnostic::new(
                            Code(5104),
                            *span,
                            format!(
                                "The entry module `{path}` has no `export fn main()`. Add one, or remove `\"main\"` from `canoa.json` to build a library."
                            ),
                        );
                        diagnostic.labels.push(Label {
                            file,
                            span: Span::default(),
                            message: String::new(),
                        });
                        diagnostics.push((ROOT, diagnostic));
                    }
                }
            }
        }

        // Point 3.2: the reach of every file and its check key (section 12.3).
        let mut keys = vec![None; self.slots.len()];
        for &file in &files {
            let mut seen: FxHashSet<FileId> = FxHashSet::default();
            let mut reach = Vec::new();
            let mut stack: Vec<FileId> = PRELUDE.to_vec();
            stack.extend(modules_of(&imports[file.0 as usize]));
            while let Some(next) = stack.pop() {
                if seen.insert(next) {
                    reach.push(next);
                    stack.extend(modules_of(&imports[next.0 as usize]));
                }
            }
            reach.sort();
            keys[file.0 as usize] = Some(CheckKey {
                project: self.project_gen,
                entry: false,
                imports: imports[file.0 as usize]
                    .clone()
                    .unwrap_or_else(|| Arc::from([])),
                reach: reach
                    .iter()
                    .map(|&next| (next, slot(next).map_or(0, |slot| slot.summary_gen)))
                    .collect(),
            });
        }

        let entry_path = self
            .project_file
            .main
            .as_ref()
            .map(|(path, _)| path.as_ref().to_owned())
            .or_else(|| {
                [
                    join(&source, "main.cn").unwrap(),
                    join(&source, "main.canoa").unwrap(),
                ]
                .into_iter()
                .find(|path| by_path.contains_key(path.as_str()))
            });
        // Point 3.3: step 2, on the declaration files in id order, then the unit in path order.
        let inputs: Vec<ResolveInput<'_>> = resolved
            .iter()
            .filter_map(|&file| {
                Some(ResolveInput {
                    file,
                    path: &slot(file)?.path,
                    entry: entry_path.as_deref() == Some(slot(file)?.path.as_ref()),
                    twin: slot(file)?
                        .path
                        .strip_suffix(".cn")
                        .and_then(|base| by_path.get(format!("{base}.canoa").as_str()).copied()),
                    summary: &slot(file)?.hir.summary,
                    imports: imports[file.0 as usize].as_deref().unwrap_or(&[]),
                })
            })
            .collect();
        let (mut signatures, resolve_panic) = match catch(2, || {
            canoa_base::fault("resolve");
            resolve(&inputs, &self.project.configs)
        }) {
            Ok(signatures) => (signatures, None),
            Err(panic) => (Signatures::default(), Some(panic)),
        };
        for package in 0..self.project.packages.len() {
            let summaries: Vec<_> = inputs
                .iter()
                .filter(|input| {
                    owner(&self.project.packages, input.path)
                        .is_some_and(|(index, _)| index == package)
                })
                .map(|input| (input.file, input.summary))
                .collect();
            signatures
                .errors
                .extend(canoa_check::check_test_names(&summaries));
        }
        for input in &inputs {
            let find = |spec: &str| match native_path(input.path, spec, &self.project.packages) {
                Some(Some(path)) => match find_native(&self.natives, &path) {
                    Some(_) => NativePath::Found,
                    None => NativePath::Missing(path),
                },
                _ => NativePath::LeavesSource,
            };
            let configs = &self.project.configs;
            let errors = check_extern_files(input.file, input.summary, configs, find);
            signatures.errors.extend(errors);
        }
        signatures.modules = modules
            .iter()
            .map(|(&file, module)| (file, (module.clone(), self.paths[file.0 as usize].clone())))
            .collect();
        signatures.swift_imports = inputs
            .iter()
            .map(|input| {
                let swift = input.summary.imports.iter().filter_map(|import| {
                    match canoa_check::foreign_specifier(&import.spec) {
                        Some((Target::Swift, module))
                            if import.cfg == canoa_base::CfgExpr::True
                                && !module.starts_with('.') =>
                        {
                            Some(Box::from(module))
                        }
                        _ => None,
                    }
                });
                (input.file, swift.collect())
            })
            .collect();
        for &file in &files {
            if let Some(key) = keys[file.0 as usize].as_mut() {
                key.entry = signatures.entry == Some(file);
            }
        }
        self.signatures = Arc::new(signatures);
        self.keys = keys.into();
        self.unit = Arc::new(Unit {
            files,
            modules,
            diagnostics,
            used: self.place_used.clone(),
            resolve_panic,
        });
    }
}

fn is_project(path: &str) -> bool {
    path == ROOT_PATH || path.ends_with("/canoa.json")
}

fn modules_of(imports: &Option<Arc<[ImportTarget]>>) -> impl Iterator<Item = FileId> + '_ {
    imports
        .iter()
        .flat_map(|imports| imports.iter())
        .filter_map(|target| match target {
            ImportTarget::Module(file) => Some(*file),
            _ => None,
        })
}

/// The module path (MOD5): the path in the source folder without the extension, `api/user` for `src/api/user.cn`.
pub(crate) fn module_path(path: &str, source: &str) -> Box<str> {
    let path = if source.is_empty() {
        path
    } else {
        path.strip_prefix(source)
            .and_then(|rest| rest.strip_prefix('/'))
            .unwrap_or(path)
    };
    let path = path
        .strip_suffix(".cn")
        .or_else(|| path.strip_suffix(".canoa"))
        .unwrap_or(path);
    path.into()
}

/// The rules of MOD5 on one module path: each part matches `[A-Za-z_][A-Za-z0-9_-]*`, is not a word that
/// Rust cannot escape, and does not start with the reserved prefix of ID3 after `-` becomes `_`.
/// The message names the file at `path`.
fn bad_module_name(module: &str, path: &str) -> Option<String> {
    let legal = |part: &str| {
        let mut chars = part.chars();
        chars
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            && !matches!(part, "self" | "super" | "crate" | "Self")
    };
    let reserved = |part: &str| {
        let part = part.replace('-', "_");
        let bytes = part.as_bytes();
        part.starts_with("cn_")
            || ((part.starts_with("cn") || part.starts_with("Cn"))
                && bytes.get(2).is_some_and(u8::is_ascii_uppercase))
    };
    let parts = || module.split('/');
    if !parts().all(legal) {
        Some(format!("`{path}` is not a legal module name."))
    } else if parts().any(reserved) {
        Some(format!(
            "`{path}` starts with a reserved prefix: `cn_`, or `Cn` or `cn` and an upper-case letter."
        ))
    } else {
        None
    }
}

fn owner<'a>(packages: &'a [Package], path: &str) -> Option<(usize, &'a Package)> {
    packages
        .iter()
        .enumerate()
        .filter(|(_, p)| inside(path, &p.source))
        .max_by_key(|(_, p)| p.source.len())
}

/// The workspace path of the native file that `spec` names in the module at `from`: `None` when `spec` names no such
/// file, and `Some(None)` when the file is outside the source folder. A `ts:` file stays with `tsc`: the generated
/// module imports it where it is.
fn native_import(from: &str, spec: &str, packages: &[Package]) -> Option<Option<String>> {
    let (target, rest) = canoa_check::foreign_specifier(spec)?;
    if target == Target::Ts {
        return None;
    }
    native_path(from, rest, packages)
}

/// The workspace path of the hand-written file that the relative `spec` names in the module at `from`, as in
/// `native_import`.
fn native_path(from: &str, spec: &str, packages: &[Package]) -> Option<Option<String>> {
    let path = canoa_ir::relative_specifier(from, spec)?;
    let source = &owner(packages, from)
        .map_or(&packages[0], |(_, p)| p)
        .source;
    Some(inside(&path, source).then_some(path))
}

/// The path in `natives` of the file that an `extern fn` names with `path`, in any spelling (interop, section 3.11).
pub(crate) fn find_native<'a>(natives: &'a Natives, path: &str) -> Option<&'a str> {
    canoa_base::find_extern_file(path, natives.keys().map(|path| &**path))
}

/// The file that an import names, when it is one of `files`.
pub(crate) fn imported(
    from: &str,
    spec: &str,
    packages: &[Package],
    files: &FxHashMap<&str, FileId>,
) -> Option<FileId> {
    match package_import(from, spec, packages, files) {
        ImportTarget::Module(file) => Some(file),
        _ => None,
    }
}

fn package_import(
    from: &str,
    spec: &str,
    packages: &[Package],
    files: &FxHashMap<&str, FileId>,
) -> ImportTarget {
    let package = owner(packages, from)
        .map(|(_, p)| p)
        .unwrap_or(&packages[0]);
    if spec.contains(':') || spec.starts_with('.') {
        return import_target(from, spec, &package.source, files);
    }
    let Some((name, rest)) = spec.split_once('/') else {
        return ImportTarget::Missing;
    };
    let Some((_, index)) = package.deps.iter().find(|(key, _)| key.as_ref() == name) else {
        return ImportTarget::Missing;
    };
    let source = &packages[*index].source;
    let from = join(source, "__import.cn").unwrap();
    import_target(&from, &format!("./{rest}"), source, files)
}

/// Where the import `spec` of the file at `from` leads (section 12.2, point 3.1), with the error of
/// `language/types-and-checking.md`, section 3.5, point 5, when it leads nowhere.
fn import_target(
    from: &str,
    spec: &str,
    source: &str,
    files: &FxHashMap<&str, FileId>,
) -> ImportTarget {
    if let Some(name) = spec.strip_prefix("std:") {
        let path = format!("canoa:std/{name}.canoa");
        return declaration_files()
            .iter()
            .position(|(file, _)| *file == path)
            .map_or(ImportTarget::Missing, |i| {
                ImportTarget::Module(FileId(i as u32))
            });
    }
    if let Some((target, rest)) = canoa_check::foreign_specifier(spec) {
        return ImportTarget::Foreign {
            target,
            spec: rest.into(),
        };
    }
    // Relative imports stay inside the importing package source folder.
    if !(spec == "." || spec == ".." || spec.starts_with("./") || spec.starts_with("../")) {
        return ImportTarget::Missing;
    }
    let Some(path) = join(parent(from), spec).filter(|path| inside(path, source)) else {
        return ImportTarget::LeavesSource;
    };
    if !crate::project::is_source(&path) {
        let cn = files.get(format!("{path}.cn").as_str());
        let canoa = files.get(format!("{path}.canoa").as_str());
        if let (Some(&cn), Some(&canoa)) = (cn, canoa) {
            return ImportTarget::Ambiguous { cn, canoa };
        }
    }
    candidates(&path)
        .iter()
        .find_map(|path| files.get(path.as_str()))
        .map_or(ImportTarget::Missing, |&file| ImportTarget::Module(file))
}

/// Immutable for its readers: every value it gives is a function of the inputs it was made from.
pub struct Snapshot {
    pub(crate) project: Arc<Project>,
    pub(crate) project_gen: u64,
    pub(crate) slots: Arc<[Option<Arc<Slot>>]>,
    paths: Arc<FxHashMap<Box<str>, FileId>>,
    pub(crate) signatures: Arc<Signatures>,
    pub(crate) keys: Arc<[Option<CheckKey>]>,
    pub(crate) facts: Arc<Memo<FactsKey, Solved>>,
    /// The path of each id.
    names: Arc<Vec<Box<str>>>,
    /// The texts of the `canoa.json` files.
    projects: Arc<FxHashMap<FileId, Arc<str>>>,
    pub(crate) natives: Arc<Natives>,
    pub(crate) unit: Arc<Unit>,
}

impl Snapshot {
    /// Index of the package owning this source in the current build unit.
    pub fn package_index(&self, file: FileId) -> Option<usize> {
        owner(&self.project.packages, self.path(file)).map(|(index, _)| index)
    }

    /// The native files that the modules import by a relative path or name in an `extern fn`, for
    /// `Workspace::set_natives`.
    pub fn native_paths(&self) -> std::collections::BTreeSet<String> {
        let mut paths = self.native_imports();
        paths.extend(self.extern_files());
        paths
    }

    /// The part of `native_paths` that imports name. The file has exactly this path.
    pub fn native_imports(&self) -> std::collections::BTreeSet<String> {
        (self.unit.files.iter())
            .filter_map(|&file| self.slot(file))
            .flat_map(|slot| {
                let imports = slot.hir.summary.imports.iter();
                let packages = &self.project.packages;
                imports.filter_map(|import| native_import(&slot.path, &import.spec, packages)?)
            })
            .collect()
    }

    /// The part of `native_paths` that `extern fn`s name, also for TypeScript. The host can give the file with another
    /// spelling of its name (`canoa_base::find_extern_file`).
    pub fn extern_files(&self) -> std::collections::BTreeSet<String> {
        (self.unit.files.iter())
            .filter_map(|&file| self.slot(file))
            .flat_map(|slot| {
                let packages = &self.project.packages;
                slot.hir.summary.decls.iter().flat_map(move |declaration| {
                    let (inline, file) = match &declaration.kind {
                        DeclKind::ExternFn {
                            inline,
                            file: Some(file),
                            ..
                        } if extern_file_path(file) => (&inline[..], &**file),
                        _ => (&Target::ALL[..], ""),
                    };
                    Target::ALL
                        .into_iter()
                        .filter(|target| !inline.contains(target))
                        .filter_map(move |target| {
                            let spec = canoa_base::extern_file_name(file, target);
                            native_path(&slot.path, &spec, packages)?
                        })
                })
            })
            .collect()
    }

    /// Compiler-resolved target of an import in source summary order.
    pub fn import_target(&self, file: FileId, index: usize) -> Option<&ImportTarget> {
        self.keys.get(file.0 as usize)?.as_ref()?.imports.get(index)
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    /// The values that the memos of a file made and the kept values that they gave since the file's last
    /// `set_text`, for steps 3, 5 and 6 (architecture, section 12.5).
    pub fn memo_counts(&self, file: FileId) -> Option<[crate::Counts; 3]> {
        let slot = self.slots.get(file.0 as usize)?.as_ref()?;
        Some([slot.types.counts(), slot.ir.counts(), slot.out.counts()])
    }

    /// The solves of step 4 since the workspace was made, and the kept solutions that it gave.
    pub fn facts_counts(&self) -> crate::Counts {
        self.facts.counts()
    }

    pub fn signatures(&self) -> &Signatures {
        &self.signatures
    }

    /// Source files of the root package, in path order, for syntax-only clients.
    pub fn source_files(&self) -> &[FileId] {
        &self.unit.files
    }

    /// The cached lossless parse, without invoking type checking or lowering.
    pub fn parse(&self, file: FileId) -> Option<Arc<Parse>> {
        self.slot(file)
            .filter(|slot| !slot.not_utf8 && !slot.hir.diagnostics.iter().any(|d| d.code.0 == 1))
            .map(|slot| slot.parse.clone())
    }

    /// Syntax failures, including invalid UTF-8 and a failed parse step, for syntax-only tools.
    pub fn syntax_diagnostics(&self, file: FileId) -> Vec<Diagnostic> {
        let Some(slot) = self.slot(file) else {
            return Vec::new();
        };
        slot.parse
            .errors
            .iter()
            .chain(
                slot.hir
                    .diagnostics
                    .iter()
                    .filter(|d| slot.not_utf8 || d.code.0 == 1),
            )
            .cloned()
            .map(|mut diagnostic| {
                for edit in diagnostic.fixes.iter_mut().flat_map(|fix| &mut fix.edits) {
                    if edit.file == canoa_syntax::THIS_FILE {
                        edit.file = file;
                    }
                }
                for label in &mut diagnostic.labels {
                    if label.file == canoa_syntax::THIS_FILE {
                        label.file = file;
                    }
                }
                diagnostic
            })
            .collect()
    }

    // spec gap: clients must stop on configuration errors before build, but the snapshot API names no accessor.
    pub fn project_diagnostics(&self) -> Vec<(FileId, Diagnostic)> {
        self.unit
            .diagnostics
            .iter()
            .filter(|(_, diagnostic)| (5000..6000).contains(&diagnostic.code.0))
            .cloned()
            .collect()
    }

    /// The CN0001 of a panic in step 2, on the root `canoa.json` (section 16, rule 2); `build`
    /// reports it too.
    pub fn resolve_panic(&self) -> Option<(FileId, Diagnostic)> {
        self.unit.resolve_panic.clone().map(|panic| (ROOT, panic))
    }

    pub fn file(&self, path: &str) -> Option<FileId> {
        self.paths.get(path).copied()
    }

    /// The workspace path of a file: a source file, a declaration file (`canoa:prelude/core.canoa`) or a `canoa.json`.
    pub fn path(&self, file: FileId) -> &str {
        self.names.get(file.0 as usize).map_or("", |path| path)
    }

    /// The text of a file, for the line index of a client and the snippets of the human form.
    pub fn text(&self, file: FileId) -> Arc<str> {
        if let Some(slot) = self.slot(file) {
            return slot.text.clone();
        }
        self.projects
            .get(&file)
            .cloned()
            .unwrap_or_else(|| Arc::from(""))
    }

    /// The cached semantic source representation for editor navigation.
    pub fn hir(&self, file: FileId) -> Option<Arc<FileHir>> {
        self.slot(file).map(|slot| slot.hir.clone())
    }

    pub(crate) fn slot(&self, file: FileId) -> Option<&Arc<Slot>> {
        self.slots.get(file.0 as usize)?.as_ref()
    }
}

/// What step 3 of one file reads besides its own slot: the project model, where its imports lead,
/// and the summary generation of every file that its imports reach.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct CheckKey {
    pub project: u64,
    pub imports: Arc<[ImportTarget]>,
    pub reach: Arc<[(FileId, u64)]>,
    pub entry: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct IrKey {
    pub check: CheckKey,
    pub branches: Vec<Branch>,
    pub options: LowerOptions,
    pub facts: FactsView,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct OutKey {
    pub ir: IrKey,
    pub target: Target,
    pub emit: EmitOptions,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct FactsKey {
    pub mode: FactsMode,
    pub locals: Vec<(FileId, Arc<LocalFacts>)>,
}

#[cfg(test)]
mod tests {
    use canoa_check::SigPlace;
    use expect_test::expect;

    use super::*;

    fn workspace(files: &[(&str, &str)]) -> Workspace {
        let mut workspace = Workspace::new(2);
        for (path, text) in files {
            workspace.set_text(path, Arc::from(*text));
        }
        workspace
    }

    #[test]
    fn syntax_tools_reject_invalid_encoding_and_bind_edits_to_the_source() {
        let mut workspace = Workspace::new(1);
        let file = workspace.set_not_utf8("src/broken.cn", Arc::from("fn f() {}"));
        let snapshot = workspace.snapshot();
        assert!(snapshot.parse(file).is_none());
        assert_eq!(snapshot.syntax_diagnostics(file)[0].code, Code(1001));
        workspace.set_text("src/broken.cn", Arc::from("fn f(){var x=1}"));
        let snapshot = workspace.snapshot();
        assert!(snapshot.parse(file).unwrap().has_errors());
        let diagnostics = snapshot.syntax_diagnostics(file);
        let edits: Vec<_> = diagnostics
            .iter()
            .flat_map(|d| &d.fixes)
            .flat_map(|fix| &fix.edits)
            .collect();
        assert!(!edits.is_empty());
        assert!(edits.iter().all(|edit| edit.file == file));
    }

    fn show(snapshot: &Snapshot) -> String {
        let unit = &snapshot.unit;
        let mut out = String::new();
        for file in &unit.files {
            out += &format!("{} = {}\n", snapshot.path(*file), unit.modules[file]);
        }
        for (file, error) in &unit.diagnostics {
            out += &format!(
                "{} {}: {}\n",
                snapshot.path(*file),
                error.code,
                error.message
            );
        }
        for error in &snapshot.signatures.errors {
            let (file, place) = match error.at {
                SigPlace::Import(file, index)
                | SigPlace::ImportName(file, index, _)
                | SigPlace::ImportLocal(file, index, _) => (file, format!(" import {index}")),
                SigPlace::File(file) | SigPlace::Test(file, _) => (file, String::new()),
                SigPlace::Decl(def, _) => (def.file, String::new()),
            };
            if file.is_declaration() {
                continue;
            }
            out += &format!(
                "{}{place} {}: {}\n",
                snapshot.path(file),
                error.diagnostic.code,
                error.diagnostic.message
            );
        }
        out
    }

    #[test]
    fn ids_paths_and_texts() {
        let mut workspace = workspace(&[
            ("canoa.json", "{\"targets\": {}}"),
            ("src/main.cn", "fn main() {}"),
        ]);
        let snapshot = workspace.snapshot();
        assert_eq!(snapshot.path(FileId(0)), "canoa:prelude/core.canoa");
        assert_eq!(snapshot.path(FileId(9)), "canoa:std/http.canoa");
        assert_eq!(snapshot.file("canoa.json"), Some(ROOT));
        assert_eq!(snapshot.file("src/main.cn"), Some(FileId(11)));
        assert_eq!(&*snapshot.text(ROOT), "{\"targets\": {}}");
        assert_eq!(&*snapshot.text(FileId(11)), "fn main() {}");
        assert_eq!(snapshot.path(FileId(99)), "");
        assert_eq!(&*snapshot.text(FileId(99)), "");
        // Nothing changed: the same snapshot.
        assert!(Arc::ptr_eq(&snapshot, &workspace.snapshot()));
        workspace.set_text("src/main.cn", Arc::from("fn main() {}"));
        assert!(Arc::ptr_eq(&snapshot, &workspace.snapshot()));
        workspace.remove("src/main.cn");
        let after = workspace.snapshot();
        assert!(after.slot(FileId(11)).is_none() && snapshot.slot(FileId(11)).is_some());
        assert_eq!(after.file("src/main.cn"), Some(FileId(11)));
    }

    #[test]
    fn a_file_that_is_not_utf8_is_an_empty_module_with_one_error() {
        let mut workspace = workspace(&[("canoa.json", "{\"targets\": {}}")]);
        let file = workspace.set_not_utf8("src/main.cn", Arc::from("ab\ncd"));
        let snapshot = workspace.snapshot();
        let slot = snapshot.slot(file).expect("a slot");
        assert_eq!(&*slot.text, "ab\ncd");
        let error = slot.hir.diagnostics.last().expect("an error");
        assert_eq!((error.code, error.span), (Code(1001), Span::new(5, 5)));
    }

    #[test]
    fn modules_imports_and_their_errors() {
        let snapshot = workspace(&[
            (
                "canoa.json",
                r#"{"main": "app.cn", "targets": {"ts": {"platform": "node"}}}"#,
            ),
            ("src/main.cn", "import { a } from \"./util\"\n"),
            ("src/util.cn", ""),
            ("src/util.canoa", ""),
            ("src/my-mod.cn", ""),
            ("src/my_mod.cn", ""),
            ("src/2fa/x.cn", ""),
            ("src/cn-rt/x.cn", ""),
            ("src/a.b.cn", ""),
            ("lib/outside.cn", ""),
        ])
        .snapshot();
        expect![[r#"
            src/2fa/x.cn = 2fa/x
            src/a.b.cn = a.b
            src/cn-rt/x.cn = cn-rt/x
            src/main.cn = main
            src/my-mod.cn = my-mod
            src/my_mod.cn = my_mod
            src/util.canoa = util
            src/util.cn = util
            src/2fa/x.cn CN2205: `src/2fa/x.cn` is not a legal module name.
            src/a.b.cn CN2205: `src/a.b.cn` is not a legal module name.
            src/cn-rt/x.cn CN2205: `src/cn-rt/x.cn` starts with a reserved prefix: `cn_`, or `Cn` or `cn` and an upper-case letter.
            src/my_mod.cn CN2205: `src/my-mod.cn` and `src/my_mod.cn` are one module after `-` becomes `_`.
            canoa.json CN5102: `main` names `src/app.cn`, and the source folder has no such file.
            src/util.cn CN2200: `src/util.cn` and `src/util.canoa` name one module.
        "#]]
        .assert_eq(&show(&snapshot));
    }

    #[test]
    fn an_entry_module_without_main_is_an_error() {
        let snapshot = workspace(&[
            (
                "canoa.json",
                r#"{"main": "util.cn", "targets": {"ts": {"platform": "node"}}}"#,
            ),
            ("src/util.cn", "export fn f() {}\n"),
        ])
        .snapshot();
        expect![[r#"
            src/util.cn = util
            canoa.json CN5104: The entry module `src/util.cn` has no `export fn main()`. Add one, or remove `"main"` from `canoa.json` to build a library.
        "#]]
        .assert_eq(&show(&snapshot));
    }

    #[test]
    fn a_side_places_the_server_functions() {
        use crate::place::Side;
        let config = r#"{ "name": "shop", "main": "main.cn", "targets": { "ts": { "platform": "node" } },
            "backends": { "api": { "target": "rust", "transport": "shop/bus", "main": "api.cn" } },
            "defaultBackend": "api" }"#;
        let files = [
            (
                "src/bus.cn",
                "export fn expose<I, O>(at: int, run: async (input: I) => O) {}\nexport async fn invoke<I, O>(at: int, input: I): O {\n  trap(\"none\")\n}\n",
            ),
            (
                "src/orders.cn",
                "export server async fn total(a: int): int {\n  return a + 41\n}\n",
            ),
            ("src/api.cn", "export async fn main() {}\n"),
            ("src/main.cn", "export async fn main() {}\n"),
        ];
        for (side, kept, entry) in [
            (Side::Whole, true, false),
            (Side::Callers, false, false),
            (Side::Backend("api".into()), true, true),
        ] {
            let mut workspace = Workspace::new(1);
            workspace.set_side(side.clone());
            workspace.set_text("canoa.json", config.into());
            for (path, text) in files {
                workspace.set_text(path, text.into());
            }
            let snapshot = workspace.snapshot();
            let text = |path: &str| snapshot.text(snapshot.file(path).expect("a file"));
            assert_eq!(snapshot.project_diagnostics(), [], "{side:?}");
            assert_eq!(text("src/orders.cn").contains("a + 41"), kept, "{side:?}");
            assert_eq!(
                text("src/orders.cn").contains("canoaInvoke0("),
                !kept,
                "{side:?}"
            );
            assert_eq!(
                text("src/api.cn").contains("canoaExposeAll();"),
                entry,
                "{side:?}"
            );
            assert_eq!(snapshot.project_diagnostics(), [], "{side:?}");
            // A change of one file places it again.
            workspace.set_text(
                "src/orders.cn",
                "export fn plain(): int {\n  return 2\n}\n".into(),
            );
            let snapshot = workspace.snapshot();
            let file = snapshot.file("src/orders.cn").expect("a file");
            // Nothing that the backend runs calls it.
            assert_eq!(snapshot.text(file).contains("return 2"), !entry, "{side:?}");
            let entry = snapshot.text(snapshot.file("src/api.cn").expect("a file"));
            assert!(!entry.contains("canoaExposeAll"));
        }
    }

    #[test]
    fn a_unit_that_leaves_canoa_json_is_an_error() {
        let config = |backends: &str| {
            format!(
                r#"{{ "name": "shop", "targets": {{ "ts": {{ "platform": "node" }} }}, "backends": {{ {backends} }} }}"#
            )
        };
        let api = r#""api": { "target": "ts", "platform": "node", "transport": "shop/bus", "main": "api.cn" }"#;
        let mut workspace = Workspace::new(1);
        workspace.set_side(crate::Side::Backend("api".into()));
        workspace.set_text("canoa.json", config(api).into());
        workspace.set_text(
            "src/bus.cn",
            "export fn expose() {}\nexport fn invoke() {}\n".into(),
        );
        workspace.set_text("src/api.cn", "export fn main() {}\n".into());
        assert_eq!(workspace.snapshot().project_diagnostics(), []);
        workspace.set_text("canoa.json", config("").into());
        let errors = workspace.snapshot().project_diagnostics();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].1.message.contains("does not give it"));
    }

    #[test]
    fn a_server_function_without_a_backend_is_an_error_of_a_build() {
        let mut workspace = Workspace::new(1);
        workspace.set_side(crate::place::Side::Callers);
        workspace.set_text("canoa.json", r#"{ "targets": { "rust": {} } }"#.into());
        let source = "server async fn f(): int {\n  return 1\n}\n";
        let file = workspace.set_text("src/a.cn", source.into());
        let snapshot = workspace.snapshot();
        let errors = snapshot.project_diagnostics();
        assert_eq!(errors.len(), 1);
        assert_eq!((errors[0].0, errors[0].1.code), (file, Code(5114)));
        // The file stays as it is, so that the line of the error is the line of the source.
        assert_eq!(&*snapshot.text(file), source);
    }

    #[test]
    fn import_targets() {
        let files = [
            ("src/main.cn", FileId(11)),
            ("src/api/user.canoa", FileId(12)),
        ];
        let files: FxHashMap<&str, FileId> = files.into_iter().collect();
        let target =
            |from: &str, spec: &str| format!("{:?}", import_target(from, spec, "src", &files));
        let out = [
            target("src/main.cn", "./api/user"),
            target("src/api/user.canoa", "../main.cn"),
            target("src/main.cn", "./api/user.cn"),
            target("src/main.cn", "../outside"),
            target("src/main.cn", "std:json"),
            target("src/main.cn", "std:yaml"),
            target("src/main.cn", "ts:node:fs"),
            target("src/main.cn", "swift:Foundation"),
            target("src/main.cn", "shared/todo"),
        ];
        expect![[r#"
            Module(FileId(12))
            Module(FileId(11))
            Missing
            LeavesSource
            Module(FileId(4))
            Missing
            Foreign { target: Ts, spec: "node:fs" }
            Foreign { target: Swift, spec: "Foundation" }
            Missing"#]]
        .assert_eq(&out.join("\n"));
    }

    #[test]
    fn module_paths_drop_the_source_folder_and_the_extension() {
        assert_eq!(&*module_path("src/api/user.cn", "src"), "api/user");
        assert_eq!(&*module_path("main.canoa", ""), "main");
        let bad = |module| bad_module_name(module, "x.cn").is_some();
        assert!(!bad("api/user_2") && !bad("Cnx") && !bad("cn"));
        assert!(bad("self") && bad("cnMain") && bad("api/CnFoo") && bad("a/") && bad("x y"));
    }
    #[test]
    fn missing_source_folders_and_entry_checks_follow_each_snapshot() {
        let mut workspace = Workspace::new(1);
        workspace.set_text(
            "canoa.json",
            Arc::from(r#"{"src":"src","main":"main.cn","targets":{"ts":{"platform":"node"}}}"#),
        );
        workspace.set_missing_folders(vec!["src".into()]);
        let missing = workspace.snapshot();
        assert_eq!(
            missing
                .project_diagnostics()
                .iter()
                .map(|(_, d)| d.code)
                .collect::<Vec<_>>(),
            [Code(5103)]
        );
        workspace.set_missing_folders(Vec::new());
        assert_eq!(
            workspace
                .snapshot()
                .project_diagnostics()
                .iter()
                .map(|(_, d)| d.code)
                .collect::<Vec<_>>(),
            [Code(5102)]
        );
        let file = workspace.set_text("src/main.cn", Arc::from("export fn helper() {}"));
        assert_eq!(
            workspace
                .snapshot()
                .project_diagnostics()
                .iter()
                .map(|(_, d)| d.code)
                .collect::<Vec<_>>(),
            [Code(5104)]
        );
        workspace.set_text("src/main.cn", Arc::from("export fn main() {}"));
        let present = workspace.snapshot();
        assert!(present.project_diagnostics().is_empty());
        assert_eq!(present.signatures().entry, Some(file));
        workspace.remove("src/main.cn");
        assert_eq!(
            workspace
                .snapshot()
                .project_diagnostics()
                .iter()
                .map(|(_, d)| d.code)
                .collect::<Vec<_>>(),
            [Code(5102)]
        );
    }

    #[test]
    fn a_twin_is_ambiguous_only_for_an_extensionless_import() {
        let files = [("src/util.cn", FileId(11)), ("src/util.canoa", FileId(12))]
            .into_iter()
            .collect();
        assert!(matches!(
            import_target("src/main.cn", "./util", "src", &files),
            ImportTarget::Ambiguous {
                cn: FileId(11),
                canoa: FileId(12)
            }
        ));
        assert_eq!(
            import_target("src/main.cn", "./util.cn", "src", &files),
            ImportTarget::Module(FileId(11))
        );
        assert_eq!(
            import_target("src/main.cn", "./util.canoa", "src", &files),
            ImportTarget::Module(FileId(12))
        );
    }
}
