//! `Snapshot::build`, the one entry to the steps (architecture, section 12.4; TOOL2).

use std::sync::Arc;

use canoa_base::{
    Diagnostic, FileId, FxHashMap, FxHashSet, Platform, Severity, Span, Target, par_map,
};
use canoa_check::{
    DefKind, ExpectedTypes, Facts, FactsMode, FileHir, FileTypes, LocalFacts, Res, SigError,
    SigPlace, Signatures, Vis, check, fact_warnings, refine_ts_rows, sig_diagnostic, solve_facts,
};
use canoa_ir::{
    EmitOptions, FileIr, LowerOptions, ModuleMeta, NativeFile, Output, OutputFile, SourceInfo,
    SpanMap,
};
use canoa_lower::{LowerConfig, branches, caps, legalize, lower};
use canoa_syntax::Parse;

use crate::internal::{catch, declaration_error, error_types, validated};
use crate::json::map_file;
use crate::project::inside;
use crate::workspace::{
    CheckKey, FactsKey, IrKey, OutKey, ROOT, Slot, Solved, find_native, module_path,
};
use crate::{Snapshot, TargetConfig, target_name};

#[derive(Clone, PartialEq, Debug)]
pub struct Request {
    pub files: Files,
    pub goal: Goal,
    pub options: BuildOptions,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Files {
    All,
    One(FileId),
    Some(Arc<[FileId]>),
}

#[derive(Clone, PartialEq, Debug)]
pub enum Goal {
    /// Steps 1 to 3.
    Check,
    /// Steps 1 to 4 and the warnings that read facts; with recorded texts, also the API comparison (stage A).
    Facts {
        recorded: Vec<(Target, Option<Arc<str>>)>,
    },
    /// Steps 1 to 5: also the warnings and hints of step 5 and the copies (VAL9).
    Copies,
    /// Steps 1 to 7 for one target and platform; the recorded API text goes to `tool_files`.
    Emit {
        target: Target,
        platform: Option<Platform>,
        emit: EmitOptions,
    },
}

/// `probe` sets `LowerOptions::probe`. It is off unless the runner of TEST7, point 3, sets it; no command has a flag for it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BuildOptions {
    pub debug: bool,
    pub ownership: bool,
    pub facts: FactsMode,
    pub probe: bool,
}

pub struct Built {
    /// Runtime parts named by the selected emitted modules.
    pub runtime_needs: canoa_ir::RuntimeNeeds,
    /// Sorted by path, start, end, code and message (TOOL12).
    pub diagnostics: Vec<(FileId, Diagnostic)>,
    /// The requested files with the outputs of steps 1 and 3: what the editor features read.
    pub files: Vec<FileResult>,
    pub signatures: Arc<Signatures>,
    /// For `Copies`: each different IR of each lowered file, with the lowering configurations that share it;
    /// `canoa check --copies` reads `FileIr::copies` (VAL9).
    pub irs: Vec<(FileId, Vec<LowerConfig>, Arc<FileIr>)>,
    /// For `Emit`: the module files and the project files, sorted by path, relative to the output folder.
    pub outputs: Vec<OutputFile>,
    /// The outputs that are copies of hand-written native files: the workspace path and the text of each one.
    pub native_sources: FxHashMap<Box<str>, (Box<str>, Arc<str>)>,
    /// Source identity for each generated output, including root-owned project files.
    pub output_sources: FxHashMap<Box<str>, FileId>,
    /// For `Emit`: files of the tool folder `.canoa/`, relative to it (the recorded API, the span maps of Rust and Kotlin,
    /// the declaration mirror of TypeScript).
    pub tool_files: Vec<OutputFile>,
}

pub struct FileResult {
    pub file: FileId,
    pub parse: Arc<Parse>,
    pub hir: Arc<FileHir>,
    pub types: Arc<FileTypes>,
}

/// One IR of one file, with the lowering configurations that share its key.
struct Lowered<'a> {
    file: FileId,
    slot: &'a Slot,
    configs: Vec<LowerConfig>,
    key: IrKey,
    ir: Arc<FileIr>,
}

impl Snapshot {
    /// The one entry to the steps (TOOL2). It never writes a file: a client gives `Built::outputs` to
    /// `plan_writes` and the plan to the host layer.
    pub fn build(&self, request: &Request) -> Built {
        let all = !matches!(request.files, Files::One(_));
        let threads = self.project.threads;
        let mut built = Built {
            runtime_needs: Default::default(),
            diagnostics: Vec::new(),
            files: Vec::new(),
            signatures: self.signatures.clone(),
            irs: Vec::new(),
            outputs: Vec::new(),
            output_sources: FxHashMap::default(),
            native_sources: FxHashMap::default(),
            tool_files: Vec::new(),
        };
        // Point 1: the files.
        let list: Vec<(FileId, &Slot)> = match &request.files {
            Files::All | Files::Some(_) => self.unit_slots(),
            Files::One(file) => match self.slot(*file) {
                Some(slot) if !file.is_declaration() => vec![(*file, &**slot)],
                _ => Vec::new(),
            },
        };
        let diagnostics = &mut built.diagnostics;
        if all {
            diagnostics.extend(
                self.unit
                    .diagnostics
                    .iter()
                    .filter(|(file, _)| {
                        self.path(*file) == "canoa.json"
                            || self.path(*file).ends_with("/canoa.json")
                    })
                    .cloned(),
            );
        }
        if self
            .unit
            .diagnostics
            .iter()
            .any(|(_, d)| d.severity == Severity::Error && (5000..6000).contains(&d.code.0))
        {
            if all {
                diagnostics.retain(|(_, d)| (5000..6000).contains(&d.code.0));
            }
            return self.finish(built);
        }
        if let Some(panic) = &self.unit.resolve_panic {
            for &(file, slot) in &list {
                let step1 = slot.parse.errors.iter().chain(&slot.hir.diagnostics);
                diagnostics.extend(step1.map(|error| (file, error.clone())));
            }
            diagnostics.push((ROOT, panic.clone()));
            return self.finish(built);
        }

        // Points 2 and 3: step 3 and the diagnostics of steps 1 to 3.
        let types = par_map(threads, &list, |&(file, slot)| self.types(file, slot));
        let mut broken = FxHashSet::default();
        for (&(file, slot), types) in list.iter().zip(&types) {
            let start = diagnostics.len();
            self.file_diagnostics(file, slot, types, diagnostics);
            if diagnostics[start..]
                .iter()
                .any(|(_, error)| error.severity == Severity::Error)
            {
                broken.insert(file);
            }
        }
        // A name or a type of a broken module has the type `{error}` in each module that reaches it.
        let importers: Vec<_> = list
            .iter()
            .map(|&(file, _)| file)
            .filter(|&file| {
                let key = self.check_key(file);
                key.reach.iter().any(|(next, _)| broken.contains(next))
            })
            .collect();
        broken.extend(importers);
        if all {
            self.declaration_diagnostics(diagnostics);
        }
        built.files = list
            .iter()
            .zip(&types)
            .map(|(&(file, slot), types)| FileResult {
                file,
                parse: slot.parse.clone(),
                hir: slot.hir.clone(),
                types: types.clone(),
            })
            .collect();
        // Point 4.
        let debug = request.options.debug;
        let (configs, target) = match &request.goal {
            Goal::Check => return self.finish(built),
            Goal::Facts { .. } | Goal::Copies => (self.copy_configs(debug), None),
            Goal::Emit {
                target,
                platform,
                emit,
            } => {
                // Step 7 reads the platform that lowering has, the first of `canoa.json` when the request names none.
                let config = self.lower_config(*target, *platform, debug);
                let emit = EmitOptions {
                    platform: emit.platform.or(config.platform),
                    ..emit.clone()
                };
                let options = self.emit_options(*target, &emit, debug);
                (vec![config], Some((*target, options)))
            }
        };

        // Point 5: step 4 over every file of the unit, sorted by path.
        let unit_types = if all {
            types.clone()
        } else {
            par_map(threads, &self.unit_slots(), |&(file, slot)| {
                self.types(file, slot)
            })
        };
        let solved = self.solve(&unit_types, request.options.facts);
        let diagnostics = &mut built.diagnostics;
        if let Some(panic) = &solved.panic {
            diagnostics.push((ROOT, panic.clone()));
        }
        // Point 6: the warnings that read facts.
        let checked: Vec<(FileId, &Slot, &FileTypes)> = list
            .iter()
            .zip(&types)
            .map(|(&(file, slot), types)| (file, slot, &**types))
            .collect();
        let warnings = par_map(threads, &checked, |&(file, slot, types)| {
            catch(4, || {
                fact_warnings(file, types.hir(&slot.hir), types, &solved.facts)
            })
            .unwrap_or_else(|panic| vec![panic])
        });
        for (&(file, ..), warnings) in checked.iter().zip(warnings) {
            diagnostics.extend(warnings.into_iter().map(|warning| (file, warning)));
        }
        // Points 7 and 8: recorded native signatures share the step-4 facts,
        // but never lower a function body or produce generated output.
        if let Goal::Facts { recorded } = &request.goal {
            let mut failed = diagnostics
                .iter()
                .any(|(_, diagnostic)| diagnostic.severity == Severity::Error);
            if !all {
                let mut unit_diagnostics = Vec::new();
                for ((file, slot), types) in self.unit_slots().into_iter().zip(&unit_types) {
                    self.file_diagnostics(file, slot, types, &mut unit_diagnostics);
                }
                self.declaration_diagnostics(&mut unit_diagnostics);
                failed |= unit_diagnostics
                    .iter()
                    .any(|(_, diagnostic)| diagnostic.severity == Severity::Error);
            }
            if !failed {
                let mut compared = FxHashSet::default();
                for (target, previous) in recorded {
                    if !self
                        .project
                        .targets
                        .iter()
                        .any(|configured| configured.target == *target)
                        || !compared.insert(*target)
                    {
                        continue;
                    }
                    match self.api_text(*target, &solved.facts) {
                        Ok(current) => diagnostics.extend(self.compare_api(
                            *target,
                            &current,
                            previous.as_deref(),
                        )),
                        Err(panic) => {
                            diagnostics.push((ROOT, panic));
                            break;
                        }
                    }
                }
            }
            return self.finish(built);
        }

        // Points 9 and 10: step 5 for each file without an error of steps 1 to 3.
        let tests = match &request.goal {
            Goal::Emit { emit, .. } => emit.tests,
            _ => false,
        };
        let options = LowerOptions {
            ownership: request.options.ownership,
            conservative_facts: request.options.facts == FactsMode::Conservative,
            interval_proof: true,
            chain_nodes: true,
            builders: request.options.ownership,
            append_forms: false,
            primitive_lists: true,
            kotlin_inline: false,
            tests,
            probe: request.options.probe,
        };
        let lowerable: Vec<_> = checked
            .into_iter()
            .filter(|(file, _, types)| {
                !broken.contains(file)
                    && match &request.files {
                        Files::Some(files) => files.contains(file),
                        // `broken` knows only this file, and a module that it imports may have an error.
                        Files::One(_) => !self.names_untyped(types),
                        _ => true,
                    }
            })
            .collect();
        let lowered = par_map(threads, &lowerable, |&(file, slot, types)| {
            let options = LowerOptions {
                tests: options.tests && self.package_index(file) == Some(0),
                ..options
            };
            self.lower_file(file, slot, types, &configs, &options, &solved.facts)
        });
        let mut irs = Vec::new();
        for (file_irs, errors) in lowered {
            irs.extend(file_irs);
            for error in errors {
                if !built.diagnostics.contains(&error) {
                    built.diagnostics.push(error);
                }
            }
        }
        // Point 11.
        let Some((target, emit)) = target else {
            built.irs = irs
                .into_iter()
                .map(|lowered| (lowered.file, lowered.configs, lowered.ir))
                .collect();
            return self.finish(built);
        };

        // Dependency modules share the root output tree, never paths outside it.
        let mut emit = emit;
        emit.uses_async = irs.iter().any(|lowered| {
            lowered.ir.spawns
                || lowered.ir.items.iter().any(
                    |item| matches!(&item.kind, canoa_ir::ItemKind::Main(main) if main.is_async),
                )
        });
        emit.source = self.project.packages[0].source.clone();
        emit.dependencies = self
            .project
            .packages
            .iter()
            .skip(1)
            .map(|p| (p.dir.clone(), p.name.clone()))
            .collect();
        emit.native_files = self.native_files(target, &irs);
        // Point 12: step 6.
        let printed = par_map(threads, &irs, |lowered| {
            let key = OutKey {
                ir: lowered.key.clone(),
                target,
                emit: emit.clone(),
            };
            lowered
                .slot
                .out
                .get(&key, || step6(&lowered.ir, target, &emit))
        });
        let mut modules = Vec::new();
        for (lowered, output) in irs.iter().zip(&printed) {
            match &**output {
                Ok(output) => {
                    built.output_sources.extend(
                        output
                            .files
                            .iter()
                            .map(|file| (file.path.clone(), lowered.file)),
                    );
                    built.runtime_needs.0 |= output.meta.needs.0;
                    modules.push(output);
                }
                Err(panic) => built.diagnostics.push((lowered.file, panic.clone())),
            }
        }
        built.outputs = modules
            .iter()
            .flat_map(|output| output.files.iter().cloned())
            .collect();

        // Point 13: step 7, with every file and no error.
        let failed = built
            .diagnostics
            .iter()
            .any(|(_, error)| error.severity == Severity::Error);
        if all && !failed {
            let mut metas: Vec<ModuleMeta> =
                modules.iter().map(|output| output.meta.clone()).collect();
            metas.sort_by(|a, b| a.module.cmp(&b.module));
            if let Some(chosen) = &emit.chosen_tests {
                for meta in &mut metas {
                    let ModuleMeta { source, tests, .. } = meta;
                    tests.retain(|test| {
                        (chosen.iter()).any(|(file, name)| file == source && *name == test.name)
                    });
                }
            }
            let project = match catch(7, || project_files(target, &metas, &emit)) {
                Ok(files) => files,
                Err(panic) => {
                    built.diagnostics.push((ROOT, panic));
                    Vec::new()
                }
            };
            if matches!(target, Target::Rust | Target::Kotlin) {
                let module_files = modules.iter().flat_map(|output| {
                    output.files.iter().map(|file| (file, &*output.meta.source))
                });
                // A project file names `canoa.json` as its source (CD-architecture-23).
                let project_files = project.iter().map(|file| (file, "canoa.json"));
                built.tool_files = module_files
                    .chain(project_files)
                    .map(|(file, source)| OutputFile {
                        path: format!("maps/{}/{}.json", target_name(target), file.path).into(),
                        text: map_file(source, &file.map),
                        map: SpanMap::default(),
                        type_text: Vec::new(),
                    })
                    .collect();
            }
            if target == Target::Ts && !project.is_empty() {
                let records: Vec<_> = metas.iter().collect();
                match catch(7, || canoa_emit_ts::mirror(&records, &emit)) {
                    Ok(files) => built.tool_files.extend(files),
                    Err(panic) => built.diagnostics.push((ROOT, panic)),
                }
            }
            match self.api_text(target, &solved.facts) {
                Ok(text) => built.tool_files.push(OutputFile {
                    path: format!("api/{}.txt", target_name(target)).into(),
                    text,
                    map: SpanMap::default(),
                    type_text: Vec::new(),
                }),
                Err(diagnostic) => built.diagnostics.push((ROOT, diagnostic)),
            }
            built
                .output_sources
                .extend(project.iter().map(|file| (file.path.clone(), ROOT)));
            built.outputs.extend(project);
            // A generated TypeScript module imports the file where it is.
            let copies = (emit.native_files.iter()).filter(|_| target != Target::Ts);
            for file in copies {
                let text = self.natives[&file.source].clone();
                built.outputs.push(OutputFile {
                    path: file.path.clone(),
                    text: format!("{}\n{text}", canoa_ir::header_line(&file.source)),
                    map: SpanMap::default(),
                    type_text: Vec::new(),
                });
                (built.native_sources).insert(file.path.clone(), (file.source.clone(), text));
            }
        }
        self.finish(built)
    }

    /// Sorts in the order of section 5.5 (TOOL12) and keeps one of each equal pair: the union of the
    /// lists of several builds shows each diagnostic one time (CD-architecture-33).
    pub fn sort_diagnostics(&self, list: &mut Vec<(FileId, Diagnostic)>) {
        fn key<'a>(
            snapshot: &'a Snapshot,
            (file, error): &'a (FileId, Diagnostic),
        ) -> impl Ord + 'a {
            (
                snapshot.path(*file),
                error.span.start,
                error.span.end,
                error.code,
                error.message.as_str(),
            )
        }
        list.sort_by(|a, b| key(self, a).cmp(&key(self, b)));
        let mut out: Vec<(FileId, Diagnostic)> = Vec::with_capacity(list.len());
        let mut run = 0;
        for item in list.drain(..) {
            if out
                .last()
                .is_some_and(|last| key(self, last) != key(self, &item))
            {
                run = out.len();
            }
            if !out[run..].contains(&item) {
                out.push(item);
            }
        }
        *list = out;
    }

    fn finish(&self, mut built: Built) -> Built {
        // W2 and `filter-length` are for the owner of the code: a dependency gives none (CD-ownership-45).
        built.diagnostics.retain(|(file, diagnostic)| {
            !matches!(diagnostic.code.0, 3102 | 9007) || self.package_index(*file) == Some(0)
        });
        // The user of a name can stand in another program (proposal B-06, section 4.3).
        built.diagnostics.retain(|(file, diagnostic)| {
            let name = || diagnostic.message.split('`').nth(1).unwrap_or_default();
            !matches!(diagnostic.code.0, 9002 | 9005 | 9006)
                || !(self.unit.used.get(file)).is_some_and(|names| names.contains(name()))
        });
        // Syntax diagnostics are cached without a file id. Bind their edits and labels
        // when publishing the build, without changing the cached parse.
        for (file, diagnostic) in &mut built.diagnostics {
            for label in &mut diagnostic.labels {
                if label.file == canoa_syntax::THIS_FILE {
                    label.file = *file;
                }
            }
            for edit in diagnostic.fixes.iter_mut().flat_map(|fix| &mut fix.edits) {
                if edit.file == canoa_syntax::THIS_FILE {
                    edit.file = *file;
                }
            }
        }
        self.sort_diagnostics(&mut built.diagnostics);
        built.outputs.sort_by(|a, b| a.path.cmp(&b.path));
        built.tool_files.sort_by(|a, b| a.path.cmp(&b.path));
        built
    }

    /// The hand-written files that `irs` import or name on `target`, with their places in the output (FFI4).
    fn native_files(&self, target: Target, irs: &[Lowered<'_>]) -> Vec<NativeFile> {
        let sources: std::collections::BTreeSet<String> = irs
            .iter()
            .flat_map(|lowered| {
                let imports = lowered.ir.foreign_imports.iter();
                let path = |spec: &str| canoa_ir::relative_specifier(&lowered.ir.source.file, spec);
                let imports = imports
                    .filter(|import| import.target == target)
                    .filter_map(move |import| path(&import.spec))
                    .filter(|source| self.natives.contains_key(source.as_str()));
                let items = lowered.ir.items.iter();
                let named = items.filter_map(move |item| match &item.kind {
                    canoa_ir::ItemKind::Fn(func) => {
                        find_native(&self.natives, &path(&func.native_file(target)?)?)
                            .map(String::from)
                    }
                    _ => None,
                });
                imports.chain(named)
            })
            .collect();
        let extension = target.extension();
        let mut names = FxHashSet::default();
        sources
            .into_iter()
            .map(|source| {
                let package = (self.project.packages.iter().enumerate())
                    .filter(|(_, package)| inside(&source, &package.source))
                    .max_by_key(|(_, package)| package.source.len());
                let (index, package) = package.expect("a native file is in a source folder");
                let local = source[package.source.len()..].trim_start_matches('/');
                let local = local
                    .strip_suffix(&format!(".{extension}"))
                    .unwrap_or(local);
                let owner = if index == 0 { "" } else { &package.name };
                // One flat name: the file names of a Swift module are unique, and so are the Rust modules of a crate root.
                let base: String = format!(
                    "cn_native_{owner}{}{local}",
                    if index == 0 { "" } else { "_" }
                )
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                .collect();
                // `Change-At.rs` is a module, and rustc wants one in snake case.
                let base = match target {
                    Target::Rust => canoa_base::native_snake_name(&base),
                    _ => base,
                };
                let mut name = base.clone();
                let mut count = 1;
                while !names.insert(name.clone()) {
                    count += 1;
                    name = format!("{base}_{count}");
                }
                NativeFile {
                    path: format!("{name}.{extension}").into(),
                    module: match target {
                        Target::Rust => name.into(),
                        Target::Kotlin => kotlin_package(&self.natives[source.as_str()]).into(),
                        _ => "".into(),
                    },
                    source: source.into(),
                }
            })
            .collect()
    }

    pub(crate) fn unit_slots(&self) -> Vec<(FileId, &Slot)> {
        self.unit
            .files
            .iter()
            .filter_map(|&file| Some((file, &**self.slot(file)?)))
            .collect()
    }

    fn check_key(&self, file: FileId) -> CheckKey {
        self.keys
            .get(file.0 as usize)
            .cloned()
            .flatten()
            .unwrap_or_else(|| CheckKey {
                project: self.project_gen,
                entry: self.signatures.entry == Some(file),
                imports: Arc::from([]),
                reach: Arc::from([]),
            })
    }

    /// Step 3 of one file through its cell.
    pub(crate) fn types(&self, file: FileId, slot: &Slot) -> Arc<FileTypes> {
        slot.types.get(&self.check_key(file), || {
            catch(3, || {
                check(file, &slot.hir, &self.signatures, &self.project.configs)
            })
            .unwrap_or_else(|panic| error_types(&slot.hir, panic))
        })
    }

    /// The expected types of a file of `built`, for the editor at `place`; `None` after a panic.
    pub fn expected_types(
        &self,
        built: &Built,
        file: &FileResult,
        place: Span,
    ) -> Option<ExpectedTypes> {
        catch(3, || {
            let configs = &self.project.configs;
            canoa_check::expected_types(file.file, &file.hir, &built.signatures, configs, place)
        })
        .ok()
    }

    /// The diagnostics of steps 1 to 3 of one file (section 3.4).
    fn file_diagnostics(
        &self,
        file: FileId,
        slot: &Slot,
        types: &FileTypes,
        out: &mut Vec<(FileId, Diagnostic)>,
    ) {
        let first = out.len();
        let step1 = slot.parse.errors.iter().chain(&slot.hir.diagnostics);
        out.extend(step1.map(|error| (file, error.clone())));
        out.extend(
            self.unit
                .diagnostics
                .iter()
                .filter(|(at, _)| *at == file)
                .cloned(),
        );
        out.extend(
            self.step2_errors(file)
                .map(|error| (file, self.sig_diagnostic(error))),
        );
        out.extend(types.diagnostics.iter().map(|error| (file, error.clone())));
        // A file that is not UTF-8 has no text.
        if slot.hir.text.is_empty() {
            return;
        }
        for (_, diagnostic) in &mut out[first..] {
            self.import_row(file, &slot.hir, diagnostic);
        }
        let hir = types.hir(&slot.hir);
        refine_ts_rows(file, hir, types, &self.signatures, out, first);
    }

    /// The errors of steps 1 and 2 of the ten declaration files, as CN0003 (section 16, point 7).
    fn declaration_diagnostics(&self, out: &mut Vec<(FileId, Diagnostic)>) {
        for file in (0..FileId::DECLARATION_FILES).map(FileId) {
            let Some(slot) = self.slot(file) else {
                continue;
            };
            let step1 = slot
                .parse
                .errors
                .iter()
                .chain(&slot.hir.diagnostics)
                .cloned();
            let step2 = self
                .step2_errors(file)
                .map(|error| self.sig_diagnostic(error));
            out.extend(
                step1
                    .chain(step2)
                    .map(|error| (file, declaration_error(&error))),
            );
        }
    }

    /// Step 2 owns import diagnostics; the graph only supplies targets.
    fn step2_errors(&self, file: FileId) -> impl Iterator<Item = &SigError> {
        self.signatures
            .errors
            .iter()
            .filter(move |error| place_file(error.at) == file)
    }

    fn sig_diagnostic(&self, error: &SigError) -> Diagnostic {
        let hir_of = |file: FileId| {
            self.slot(file)
                .map(|slot| &*slot.hir)
                .expect("a place of step 2 names a file with a slot")
        };
        catch(2, || sig_diagnostic(error, hir_of)).unwrap_or_else(|panic| panic)
    }

    /// Step 4 through the facts cell of the workspace.
    pub(crate) fn solve(&self, unit_types: &[Arc<FileTypes>], mode: FactsMode) -> Arc<Solved> {
        let locals = self.unit.files.iter().zip(unit_types);
        let key = FactsKey {
            mode,
            locals: locals
                .map(|(&file, types)| (file, types.local_facts.clone()))
                .collect(),
        };
        self.facts.get(&key, || {
            let files: Vec<(FileId, &LocalFacts)> = key
                .locals
                .iter()
                .map(|(file, local)| (*file, &**local))
                .collect();
            match catch(4, || {
                canoa_base::fault("facts");
                solve_facts(&files, mode)
            }) {
                Ok(facts) => Solved { facts, panic: None },
                Err(panic) => Solved {
                    facts: Facts::default(),
                    panic: Some(panic),
                },
            }
        })
    }

    /// Whether a body names an exported binding that has the error `export-needs-type`: no lowering has its type.
    fn names_untyped(&self, types: &FileTypes) -> bool {
        types.bodies.iter().any(|(_, body)| {
            body.res.iter().any(|(_, res)| {
                matches!(res, Some(Res::Def(def)) if self.signatures.defs.get(def).is_some_and(|sig| {
                    sig.vis != Vis::Private
                        && matches!(sig.kind, DefKind::Const(None) | DefKind::Let(None))
                }))
            })
        })
    }

    /// Step 5 of one file for each lowering configuration: one IR for each different lowering key.
    fn lower_file<'a>(
        &self,
        file: FileId,
        slot: &'a Slot,
        types: &FileTypes,
        configs: &[LowerConfig],
        options: &LowerOptions,
        facts: &Facts,
    ) -> (Vec<Lowered<'a>>, Vec<(FileId, Diagnostic)>) {
        let mut errors = Vec::new();
        let reexports = self.signatures.reexports.get(&file);
        let view = match catch(5, || {
            facts.view(&types.local_facts, reexports.map_or(&[], Vec::as_slice))
        }) {
            Ok(view) => view,
            Err(panic) => return (Vec::new(), vec![(file, panic)]),
        };
        let check = self.check_key(file);
        let mut groups: Vec<(Vec<LowerConfig>, IrKey)> = Vec::new();
        for config in configs {
            let branches = match catch(5, || {
                branches(types.hir(&slot.hir), types, &self.signatures, config)
            }) {
                Ok(branches) => branches,
                Err(panic) => {
                    errors.push((file, panic));
                    continue;
                }
            };
            let key = IrKey {
                check: check.clone(),
                branches,
                options: *options,
                facts: view.clone(),
            };
            match groups.iter_mut().find(|(_, other)| *other == key) {
                Some((configs, _)) => configs.push(*config),
                None => groups.push((vec![*config], key)),
            }
        }
        let module = self.module(file, slot);
        let mut irs = Vec::new();
        for (configs, key) in groups {
            let ir = slot.ir.get(&key, || {
                let lowered = || {
                    validated(lower(
                        file,
                        &module,
                        types.hir(&slot.hir),
                        types,
                        &self.signatures,
                        &key.facts,
                        &key.branches,
                        &key.options,
                    ))
                };
                catch(5, lowered).map(|mut ir| {
                    // spec gap: `lower` gets no workspace path, and the header line of PRJ6 and the
                    // position comments of TOOL11 read `FileIr::source`. `build` fills it.
                    ir.source = SourceInfo {
                        file: slot.path.clone(),
                        line_starts: line_starts(&slot.text),
                    };
                    Arc::new(ir)
                })
            });
            match &*ir {
                Ok(ir) => {
                    errors.extend(ir.warnings.iter().map(|warning| (file, warning.clone())));
                    irs.push(Lowered {
                        file,
                        slot,
                        configs,
                        key,
                        ir: ir.clone(),
                    });
                }
                Err(panic) => errors.push((file, panic.clone())),
            }
        }
        (irs, errors)
    }

    pub(crate) fn module(&self, file: FileId, slot: &Slot) -> Box<str> {
        let source = self
            .project
            .packages
            .first()
            .map_or("", |package| &package.source);
        self.unit
            .modules
            .get(&file)
            .cloned()
            .unwrap_or_else(|| module_path(&slot.path, source))
    }

    fn target(&self, target: Target) -> Option<&TargetConfig> {
        self.project
            .targets
            .iter()
            .find(|config| config.target == target)
    }

    /// Section 11.1, point 1: on TypeScript the target, the platform and `debug`; on Kotlin the target, the
    /// platform of `canoa.json` and `debug`; on Swift and Rust the target only.
    fn lower_config(&self, target: Target, platform: Option<Platform>, debug: bool) -> LowerConfig {
        match target {
            Target::Rust | Target::Swift => LowerConfig {
                target,
                platform: None,
                debug: None,
            },
            Target::Ts | Target::Kotlin => LowerConfig {
                target,
                platform: platform.or_else(|| self.target(target)?.platforms.first().copied()),
                debug: Some(debug),
            },
        }
    }

    /// Point 9: one configuration for each configured target and, on TypeScript and Kotlin, for each of
    /// its platforms, in the order of `Configs`.
    fn copy_configs(&self, debug: bool) -> Vec<LowerConfig> {
        let mut list = Vec::new();
        for target in Target::ALL {
            let Some(config) = self.target(target) else {
                continue;
            };
            match target {
                Target::Rust | Target::Swift => list.push(self.lower_config(target, None, debug)),
                Target::Ts | Target::Kotlin => {
                    let mut platforms = config.platforms.clone();
                    platforms.sort();
                    list.extend(
                        platforms
                            .into_iter()
                            .map(|platform| self.lower_config(target, Some(platform), debug)),
                    );
                }
            }
        }
        list
    }

    /// Point 12: `debug` only on Kotlin (section 11.3), and the base package of MOD5 only on Kotlin.
    fn emit_options(&self, target: Target, emit: &EmitOptions, debug: bool) -> EmitOptions {
        EmitOptions {
            debug: target == Target::Kotlin && debug,
            native: self.target(target).and_then(|config| config.native.clone()),
            platform: if matches!(target, Target::Ts | Target::Kotlin) {
                emit.platform
            } else {
                None
            },
            ..emit.clone()
        }
    }
}

/// The package that a Kotlin file declares; empty for the default package. Only comments and annotations of the file
/// come before it.
fn kotlin_package(text: &str) -> String {
    let mut rest = text;
    let mut depth = 0;
    while let Some(next) = rest.chars().next() {
        if rest.starts_with("/*") {
            depth += 1;
            rest = &rest[2..];
        } else if depth > 0 && rest.starts_with("*/") {
            depth -= 1;
            rest = &rest[2..];
        } else if depth > 0 || next.is_whitespace() || next == ';' {
            rest = &rest[next.len_utf8()..];
        } else if rest.starts_with("//") || next == '@' || rest.starts_with("#!") {
            // ponytail: an annotation of the file takes one line; read its brackets when a file needs more.
            rest = rest.split_once('\n').map_or("", |(_, rest)| rest);
        } else {
            let line = rest.lines().next().unwrap_or("");
            let name = line
                .strip_prefix("package")
                .filter(|name| name.starts_with([' ', '\t']));
            let end = |name: &str| {
                name.find("//")
                    .into_iter()
                    .chain(name.find("/*"))
                    .chain(name.find(';'))
                    .min()
            };
            return name
                .map(|name| name[..end(name).unwrap_or(name.len())].trim().to_string())
                .unwrap_or_default();
        }
    }
    String::new()
}

fn place_file(place: SigPlace) -> FileId {
    match place {
        SigPlace::Import(file, _)
        | SigPlace::ImportName(file, _, _)
        | SigPlace::ImportLocal(file, _, _)
        | SigPlace::Test(file, _)
        | SigPlace::File(file) => file,
        SigPlace::Decl(def, _) => def.file,
    }
}

fn line_starts(text: &str) -> Vec<u32> {
    std::iter::once(0)
        .chain(text.match_indices('\n').map(|(i, _)| i as u32 + 1))
        .collect()
}

fn emit_module(target: Target, ir: &FileIr, options: &EmitOptions) -> Output {
    match target {
        Target::Ts => canoa_emit_ts::emit(ir, options),
        Target::Rust => canoa_emit_rust::emit(ir, options),
        Target::Swift => canoa_emit_swift::emit(ir, options),
        Target::Kotlin => canoa_emit_kotlin::emit(ir, options),
    }
}

fn project_files(target: Target, modules: &[ModuleMeta], options: &EmitOptions) -> Vec<OutputFile> {
    match target {
        Target::Ts => canoa_emit_ts::project_files(modules, options),
        Target::Rust => canoa_emit_rust::project_files(modules, options),
        Target::Swift => canoa_emit_swift::project_files(modules, options),
        Target::Kotlin => canoa_emit_kotlin::project_files(modules, options),
    }
}

fn step6(ir: &FileIr, target: Target, emit: &EmitOptions) -> Result<Output, Diagnostic> {
    let own = caps(target);
    let caps = canoa_lower::Caps {
        unused_private_items: own.unused_private_items || emit.unused_items,
        ..*own
    };
    let legal = catch(6, || validated(legalize(ir, &caps)))?;
    catch(6, || emit_module(target, &legal, emit))
}

#[cfg(test)]
mod tests {
    use canoa_base::Span;
    use expect_test::expect;

    use super::*;
    use crate::Workspace;
    use canoa_base::Code;

    fn request(goal: Goal) -> Request {
        Request {
            files: Files::All,
            goal,
            options: BuildOptions {
                debug: true,
                ownership: true,
                facts: FactsMode::Inferred,
                probe: false,
            },
        }
    }

    #[test]
    fn project_errors_reach_the_build_and_the_order_is_the_order_of_paths() {
        let mut workspace = Workspace::new(2);
        workspace.set_text("canoa.json", Arc::from(r#"{"targets": {}, "extra": 1}"#));
        workspace.set_text("src/main.cn", Arc::from("export fn main() {}\n"));
        let snapshot = workspace.snapshot();
        let built = snapshot.build(&request(Goal::Check));
        let unknown = (ROOT, Code(5003), Span::new(16, 23));
        assert!(
            built
                .diagnostics
                .iter()
                .any(|(file, error)| (*file, error.code, error.span) == unknown)
        );
        let mut list = vec![
            (
                FileId(11),
                Diagnostic::new(Code(2001), Span::new(4, 5), "b"),
            ),
            (ROOT, Diagnostic::new(Code(5002), Span::new(9, 9), "a")),
            (
                FileId(11),
                Diagnostic::new(Code(2001), Span::new(4, 5), "b"),
            ),
            (
                FileId(11),
                Diagnostic::new(Code(2001), Span::new(1, 9), "c"),
            ),
        ];
        snapshot.sort_diagnostics(&mut list);
        let shown: Vec<String> = list
            .iter()
            .map(|(file, error)| format!("{} {}", file.0, error.message))
            .collect();
        expect![[r#"["10 a", "11 c", "11 b"]"#]].assert_eq(&format!("{shown:?}"));
    }

    #[test]
    fn lowering_configurations_follow_the_goal() {
        let mut workspace = Workspace::new(1);
        workspace.set_text(
            "canoa.json",
            Arc::from(r#"{"targets": {"kotlin": {"platform": "jvm", "package": "dev.app"}, "rust": {}, "ts": {"platform": "browser"}}}"#),
        );
        let snapshot = workspace.snapshot();
        expect![[r#"
            [
                LowerConfig {
                    target: Ts,
                    platform: Some(
                        Browser,
                    ),
                    debug: Some(
                        false,
                    ),
                },
                LowerConfig {
                    target: Ts,
                    platform: Some(
                        Node,
                    ),
                    debug: Some(
                        false,
                    ),
                },
                LowerConfig {
                    target: Rust,
                    platform: None,
                    debug: None,
                },
                LowerConfig {
                    target: Kotlin,
                    platform: Some(
                        Jvm,
                    ),
                    debug: Some(
                        false,
                    ),
                },
            ]
        "#]]
        .assert_debug_eq(&snapshot.copy_configs(false));
        let config = snapshot.lower_config(Target::Kotlin, None, true);
        assert_eq!(config.platform, Some(Platform::Jvm));
        let emit = snapshot.emit_options(Target::Kotlin, &EmitOptions::default(), true);
        assert!(emit.debug && emit.native.as_deref() == Some("dev.app"));
        let emit = snapshot.emit_options(Target::Ts, &EmitOptions::default(), true);
        assert!(!emit.debug && emit.native.is_none());
        assert_eq!(line_starts("a\nb\n"), [0, 2, 4]);
    }

    /// `targets.kotlin.platform` reaches step 7: the part `platform` of the Kotlin runtime (kotlin.md 12.1, rule 4).
    #[test]
    fn the_platform_of_canoa_json_chooses_cn_android() {
        for (platform, value) in [("jvm", "false"), ("android", "true")] {
            let mut workspace = Workspace::new(2);
            workspace.set_text(
                "canoa.json",
                Arc::from(format!(
                    r#"{{"targets": {{"kotlin": {{"platform": "{platform}", "package": "dev.app"}}}}}}"#
                )),
            );
            workspace.set_text(
                "src/main.cn",
                Arc::from("export fn twice(x: float): float {\n  return x * 2.0\n}\n"),
            );
            let built = workspace.snapshot().build(&request(Goal::Emit {
                target: Target::Kotlin,
                platform: None,
                emit: EmitOptions::default(),
            }));
            assert_eq!(built.diagnostics, Vec::new());
            let runtime = built
                .outputs
                .iter()
                .find(|file| &*file.path == "cn_rt.kt")
                .expect("the runtime");
            assert!(
                runtime
                    .text
                    .contains(&format!("const val CN_ANDROID: Boolean = {value}\n")),
                "{platform}"
            );
        }
    }

    #[test]
    fn a_program_of_m1_builds_on_four_targets() {
        let mut workspace = Workspace::new(2);
        workspace.set_text(
            "canoa.json",
            Arc::from(
                r#"{"main": "main.cn", "targets": {"ts": {"platform": "node"}, "rust": {}, "swift": {"module": "AppCore"}, "kotlin": {"platform": "jvm", "package": "dev.app"}}}"#,
            ),
        );
        workspace.set_text(
            "src/main.cn",
            Arc::from("export fn main() {\n  let total = 0\n  for (const i of 0..<5) {\n    total += i\n  }\n  print(`total: ${total}`)\n}\n"),
        );
        let snapshot = workspace.snapshot();
        let check = snapshot.build(&request(Goal::Check));
        assert_eq!(check.diagnostics, Vec::new());
        for target in Target::ALL {
            let built = snapshot.build(&request(Goal::Emit {
                target,
                platform: None,
                emit: EmitOptions::default(),
            }));
            assert_eq!(built.diagnostics, Vec::new(), "{target:?}");
            assert!(!built.outputs.is_empty(), "{target:?}");
            assert!(
                built
                    .outputs
                    .iter()
                    .all(|file| file.text.starts_with("// Generated by canoa from "))
            );
        }
        let copies = snapshot.build(&request(Goal::Copies));
        assert_eq!(
            copies.irs.len(),
            1,
            "a file without `#if` is lowered one time"
        );
    }
    #[test]
    fn structural_match_hir_reaches_all_target_emission() {
        let mut workspace = Workspace::new(2);
        workspace.set_text("canoa.json", Arc::from(
            r#"{"main":"main.cn","targets":{"ts":{"platform":"node"},"rust":{},"swift":{"module":"AppCore"},"kotlin":{"platform":"jvm","package":"dev.app"}}}"#,
        ));
        workspace.set_text("src/main.cn", Arc::from(
            "export fn main() { match ([true, 1]) { [flag, n] if (flag) => print(n), _ => { print(0) } } }",
        ));
        let snapshot = workspace.snapshot();
        for target in Target::ALL {
            let built = snapshot.build(&request(Goal::Emit {
                target,
                platform: None,
                emit: EmitOptions::default(),
            }));
            assert!(
                built.diagnostics.is_empty(),
                "{target:?}: {:?}",
                built.diagnostics
            );
            assert!(!built.outputs.is_empty(), "{target:?}: matching must emit");
        }
    }

    #[test]
    #[cfg(debug_assertions)]
    fn a_broken_ir_gives_cn0001_and_no_output() {
        let mut workspace = Workspace::new(1);
        workspace.set_text(
            "canoa.json",
            Arc::from(r#"{"targets":{"ts":{"platform":"node"},"rust":{},"swift":{"module":"AppCore"},"kotlin":{"platform":"jvm","package":"dev.app"}}}"#),
        );
        let source = "export fn f(n: int) { const x = n + 1\nprint(x) }";
        workspace.set_text("src/main.cn", Arc::from(source));
        let built = workspace.snapshot().build(&request(Goal::Copies));
        let good = &built.irs[0].2;
        // Without its declaration, the printers would write a name that does not exist.
        let mut broken = FileIr::clone(good);
        let function = broken
            .items
            .iter_mut()
            .find_map(|item| match &mut item.kind {
                canoa_ir::ItemKind::Fn(function) => Some(function),
                _ => None,
            });
        function.expect("the function").body.stmts.remove(0);
        let error = catch(5, || validated(broken.clone())).expect_err("step 5");
        assert_eq!(error.code, Code(1));
        assert!(
            error
                .message
                .starts_with("The compiler failed in step 5: V4"),
            "{}",
            error.message
        );
        for target in Target::ALL {
            let emit = EmitOptions::default();
            assert!(step6(good, target, &emit).is_ok(), "{target:?}");
            let error = step6(&broken, target, &emit)
                .map(|_| ())
                .expect_err("step 6");
            assert_eq!(error.code, Code(1), "{target:?}");
            assert!(
                error
                    .message
                    .starts_with("The compiler failed in step 6: V4"),
                "{}",
                error.message
            );
        }
    }

    #[test]
    fn a_subset_checks_the_unit_and_emits_only_selected_modules() {
        let mut workspace = Workspace::new(2);
        workspace.set_text(
            "canoa.json",
            Arc::from(r#"{"targets":{"ts":{"platform":"node"}}}"#),
        );
        let selected = workspace.set_text("src/a.cn", Arc::from("export fn a(): int { return 1 }"));
        workspace.set_text("src/b.cn", Arc::from("export fn b(): int { return 2 }"));
        workspace.set_text(
            "src/bad.cn",
            Arc::from("export fn bad(): int { return true }"),
        );
        let snapshot = workspace.snapshot();
        let mut request = request(Goal::Emit {
            target: Target::Ts,
            platform: None,
            emit: EmitOptions::default(),
        });
        request.files = Files::Some(Arc::from([selected]));
        let built = snapshot.build(&request);
        assert_eq!(built.files.len(), 3);
        assert!(
            built
                .diagnostics
                .iter()
                .any(|(_, error)| error.code == Code(2121))
        );
        assert_eq!(
            built
                .outputs
                .iter()
                .map(|file| file.path.as_ref())
                .collect::<Vec<_>>(),
            ["src/a.cn.ts"]
        );
    }

    /// `rust:./x.rs` and its two sisters: the copy in the output, the import that reaches it, and the errors of a path.
    #[test]
    fn native_files_go_into_the_output_with_their_module() {
        let mut workspace = Workspace::new(1);
        let targets = r#""targets": {"rust": {}, "swift": {"module": "App"}, "kotlin": {"platform": "jvm", "package": "app"}}"#;
        workspace.set_text(
            "canoa.json",
            Arc::from(format!(
                r#"{{"dependencies": {{"lib": "deps/lib"}}, {targets}}}"#
            )),
        );
        workspace.set_text(
            "deps/lib/canoa.json",
            Arc::from(format!(r#"{{"name": "lib", {targets}}}"#)),
        );
        let source = "import { one } from \"rust:./one.rs\"\nimport \"swift:./One.swift\"\nimport { one } from \"kotlin:./One.kt\"\nexport extern fn first(): int { rust`one()` swift`one()` kotlin`one()` }\n";
        workspace.set_text("deps/lib/src/a.cn", Arc::from(source));
        workspace.set_text("src/b/c.cn", Arc::from(source.replace("first", "second")));
        let main = workspace.set_text(
            "src/main.cn",
            Arc::from("import { first } from \"lib/a\"\nimport { second } from \"./b/c\"\nexport fn main() { print(first() + second()) }\n"),
        );
        let snapshot = workspace.snapshot();
        let paths = snapshot.native_paths();
        assert_eq!(paths.len(), 6, "{paths:?}");
        let missing = snapshot.build(&request(Goal::Check)).diagnostics;
        assert_eq!(
            missing.iter().filter(|(_, d)| d.code == Code(2201)).count(),
            6
        );

        let natives: crate::Natives = (paths.iter())
            .map(|path| {
                let text = if path.ends_with(".kt") {
                    "/* package no */ package a.b // c\n"
                } else {
                    "//! x\n"
                };
                (path.as_str().into(), Arc::from(text))
            })
            .collect();
        workspace.set_natives(natives);
        let snapshot = workspace.snapshot();
        for (target, names, import) in [
            (
                Target::Rust,
                ["cn_native_b_one.rs", "cn_native_lib_one.rs"],
                "use crate::cn_native_b_one::one;",
            ),
            (
                Target::Swift,
                ["cn_native_b_One.swift", "cn_native_lib_One.swift"],
                "",
            ),
            (
                Target::Kotlin,
                ["cn_native_b_One.kt", "cn_native_lib_One.kt"],
                "import a.b.one\n",
            ),
        ] {
            let built = snapshot.build(&request(Goal::Emit {
                target,
                platform: None,
                emit: EmitOptions::default(),
            }));
            assert_eq!(built.diagnostics, Vec::new());
            let copies = built
                .outputs
                .iter()
                .filter(|file| file.path.starts_with("cn_native"));
            assert_eq!(
                copies.clone().map(|file| &*file.path).collect::<Vec<_>>(),
                names
            );
            for file in copies {
                assert!(canoa_ir::is_header_line(file.text.lines().next().unwrap()));
            }
            let module = (built.outputs.iter())
                .find(|file| file.text.contains("econd()"))
                .unwrap();
            assert!(module.text.contains(import), "{}", module.text);
            assert!(
                !module.text.to_lowercase().contains("./one"),
                "{}",
                module.text
            );
        }

        // The file form of an `extern fn`, in the root package and in a dependency, names the same files.
        let source = "export extern fn first(): int from \"./one\"\n";
        workspace.set_text("deps/lib/src/a.cn", Arc::from(source));
        workspace.set_text("src/b/c.cn", Arc::from(source.replace("first", "second")));
        let snapshot = workspace.snapshot();
        for (target, call) in [
            (Target::Rust, "crate::cn_native_b_one::second()"),
            (Target::Swift, "cnIntIn(second())"),
            (Target::Kotlin, "import a.b.second as cn_h_second"),
        ] {
            let built = snapshot.build(&request(Goal::Emit {
                target,
                platform: None,
                emit: EmitOptions::default(),
            }));
            assert_eq!(built.diagnostics, Vec::new());
            let copies = (built.outputs.iter()).filter(|file| file.path.starts_with("cn_native"));
            assert_eq!(copies.count(), 2);
            assert!(built.outputs.iter().any(|file| file.text.contains(call)));
        }

        workspace.set_text(
            "src/main.cn",
            Arc::from("import { x } from \"rust:../x.rs\"\nexport fn main() {}\n"),
        );
        let found = workspace
            .snapshot()
            .build(&request(Goal::Check))
            .diagnostics;
        assert!(
            found
                .iter()
                .any(|(file, d)| *file == main && d.code == Code(2202)),
            "{found:?}"
        );
    }

    /// The file of an `extern fn` in any spelling: two modules that spell it in two ways share one copy.
    #[test]
    fn an_extern_file_has_any_spelling() {
        let mut workspace = Workspace::new(1);
        workspace.set_text(
            "canoa.json",
            Arc::from(r#"{"targets": {"ts": {"platform": "node"}, "rust": {}, "swift": {"module": "App"}, "kotlin": {"platform": "jvm", "package": "app"}}}"#),
        );
        workspace.set_text(
            "src/a.cn",
            Arc::from("export extern fn first(): int from \"./change at\"\n"),
        );
        workspace.set_text(
            "src/main.cn",
            Arc::from("import { first } from \"./a\"\nextern fn second(): int from \"./ChangeAt\"\nexport fn main() { print(first() + second()) }\n"),
        );
        workspace.set_natives(
            [
                "src/CHANGEAT.ts",
                "src/Change-At.rs",
                "src/change_at.swift",
                "src/changeat.kt",
            ]
            .map(|path| (path.into(), Arc::from("package a")))
            .into(),
        );
        for (target, copy, call) in [
            (Target::Ts, None, "/CHANGEAT."),
            (
                Target::Rust,
                Some("cn_native_change_at.rs"),
                "crate::cn_native_change_at::second()",
            ),
            (Target::Swift, Some("cn_native_change_at.swift"), "second()"),
            (
                Target::Kotlin,
                Some("cn_native_changeat.kt"),
                "import a.second as cn_h_second",
            ),
        ] {
            let built = workspace.snapshot().build(&request(Goal::Emit {
                target,
                platform: None,
                emit: EmitOptions::default(),
            }));
            assert_eq!(built.diagnostics, Vec::new());
            let paths = built.outputs.iter().map(|file| &*file.path);
            let copies: Vec<_> = paths.filter(|path| path.starts_with("cn_native")).collect();
            assert_eq!(copies, Vec::from_iter(copy));
            let calls = |file: &OutputFile| file.text.contains(call);
            assert!(built.outputs.iter().any(calls), "{:?}", built.outputs);
        }
    }

    #[test]
    fn two_native_paths_with_one_flat_name_stay_two_files() {
        let mut workspace = Workspace::new(1);
        workspace.set_text("canoa.json", Arc::from(r#"{"targets": {"rust": {}}}"#));
        workspace.set_text(
            "src/main.cn",
            Arc::from("import { x } from \"rust:./a_b.rs\"\nimport { y } from \"rust:./a/b.rs\"\nextern fn z(): int { rust`x() + y()` }\nexport fn main() { print(z()) }\n"),
        );
        workspace.set_natives(
            ["src/a_b.rs", "src/a/b.rs"]
                .map(|path| (path.into(), Arc::from("")))
                .into(),
        );
        let built = workspace.snapshot().build(&request(Goal::Emit {
            target: Target::Rust,
            platform: None,
            emit: EmitOptions::default(),
        }));
        let paths: Vec<_> = built.outputs.iter().map(|file| &*file.path).collect();
        assert!(
            paths.contains(&"cn_native_a_b.rs") && paths.contains(&"cn_native_a_b_2.rs"),
            "{paths:?}"
        );
    }

    #[test]
    fn the_package_of_a_kotlin_file_is_read_after_its_comments() {
        for (text, package) in [
            ("package a.b\n", "a.b"),
            (
                "#!/usr/bin/env kotlin\n// package no\n@file:Suppress(\"x\")\n\npackage a.b; import c\n",
                "a.b",
            ),
            ("/* a /* package no */ */ package a /* b */\n", "a"),
            ("fun packageName() = 1\npackage no\n", ""),
            ("", ""),
        ] {
            assert_eq!(kotlin_package(text), package, "{text}");
        }
    }
}
