//! A persistent workspace and event-driven build rounds (CLI 4.5).

use super::*;
use std::collections::BTreeSet;

pub(super) fn run(args: &Args, cwd: &Path) -> Out {
    match serve(args, cwd) {
        Ok(code) => Out {
            code,
            stdout: String::new(),
            stderr: String::new(),
        },
        Err(failure) => failure_output("watch", args.json, failure),
    }
}

fn serve(args: &Args, cwd: &Path) -> Result<u8, Failure> {
    let mut report = Report::default();
    let (root, text) = find_root(cwd)?;
    let workspace = load(&root, text, side(args), &mut report, Stopwatch::start())?;
    let mut state = State {
        root,
        workspace,
        known: BTreeSet::new(),
        retry: false,
    };
    let snapshot = state.workspace.snapshot();
    state.known.extend(
        snapshot
            .source_files()
            .iter()
            .map(|&file| snapshot.path(file).to_string()),
    );
    state.known.extend(
        snapshot
            .project()
            .packages
            .iter()
            .map(|p| workspace_path(Path::new(""), &Path::new(&*p.dir).join("canoa.json"))),
    );
    // Invalid manifest syntax/value errors stop the common start. Missing source folders can recover.
    if snapshot
        .project_diagnostics()
        .iter()
        .any(|(_, d)| d.severity == Severity::Error && (5000..5100).contains(&d.code.0))
    {
        report.snapshot = Some(snapshot.clone());
        report.diagnostics = snapshot.project_diagnostics();
        return Ok(write_out(&render_report(args, "watch", report))
            .err()
            .unwrap_or(2));
    }
    if let Command::Watch {
        target, out_dir, ..
    } = &args.command
    {
        out_folders(
            snapshot.project(),
            &state.root,
            cwd,
            *target,
            out_dir.as_deref(),
        )
        .map_err(|message| Failure {
            kind: "usage",
            message,
        })?;
    }
    canoa_host::watch_interrupts().map_err(host)?;
    let (mut deep, mut flat) = state.roots()?;
    let mut watcher = canoa_host::Watch::new(&deep, &flat).map_err(host)?;
    // Catch edits between the initial read and watcher registration, without losing unchanged slots.
    state.refresh_all()?;
    let roots = state.roots()?;
    if roots != (deep.clone(), flat.clone()) {
        watcher.set_roots(&roots.0, &roots.1).map_err(host)?;
        (deep, flat) = roots;
        state.refresh_all()?;
    }
    if let Err(code) = state.round(args, cwd, report) {
        return Ok(code);
    }
    while let Some(paths) = watcher.next_changes().map_err(host)? {
        let before = state.workspace.snapshot();
        let mut report = Report::default();
        let clock = Stopwatch::start();
        let refreshed = state.refresh(&paths).and_then(|relevant| {
            if !relevant {
                return Ok(false);
            }
            let roots = state.roots()?;
            if roots != (deep.clone(), flat.clone()) {
                watcher.set_roots(&roots.0, &roots.1).map_err(host)?;
                (deep, flat) = roots;
                // A new source folder may have changed while its watch was being registered.
                state.refresh_all()?;
            }
            Ok(true)
        });
        if matches!(refreshed, Ok(false)) {
            continue;
        }
        report.timings.push(("update".into(), clock.elapsed()));
        if let Err(failure) = refreshed {
            report.failures.push(failure);
        } else if !state.retry && Arc::ptr_eq(&before, &state.workspace.snapshot()) {
            continue;
        }
        if let Err(code) = state.round(args, cwd, report) {
            return Ok(code);
        }
    }
    Ok(130)
}

fn host(error: HostError) -> Failure {
    error.to_string().into()
}

struct State {
    root: PathBuf,
    workspace: Workspace,
    /// Loaded source and configuration paths; removed or detached files leave the workspace.
    known: BTreeSet<String>,
    retry: bool,
}
impl State {
    fn source_dirs(&mut self) -> Vec<PathBuf> {
        self.workspace
            .snapshot()
            .project()
            .packages
            .iter()
            .map(|p| normalize(&self.root.join(&*p.source)))
            .collect()
    }
    fn roots(&mut self) -> Result<(Vec<PathBuf>, Vec<PathBuf>), Failure> {
        let snapshot = self.workspace.snapshot();
        let mut flat = BTreeSet::from([self.root.clone()]);
        flat.extend(
            snapshot
                .project()
                .packages
                .iter()
                .map(|p| normalize(&self.root.join(&*p.dir))),
        );
        for manifest in &snapshot.project().pending_manifests {
            let path = normalize(&self.root.join(manifest.as_ref()));
            let mut parent = path.parent().unwrap();
            while !is_directory(parent)? {
                parent = parent
                    .parent()
                    .ok_or_else(|| Failure::from("No existing dependency parent".to_string()))?;
            }
            flat.insert(parent.to_path_buf());
        }
        let mut deep = BTreeSet::new();
        for source in self.source_dirs() {
            let mut parent = source.as_path();
            while !is_directory(parent)? {
                parent = parent.parent().ok_or_else(|| {
                    Failure::from(format!("No existing parent for {}.", source.display()))
                })?;
            }
            if parent == source {
                deep.insert(source);
            } else {
                flat.insert(parent.to_path_buf());
            }
        }
        Ok((deep.into_iter().collect(), flat.into_iter().collect()))
    }
    fn set_file(&mut self, path: &Path) -> Result<(), Failure> {
        let name = workspace_path(&self.root, path);
        match canoa_host::read_text(path) {
            Ok(Some(text)) => {
                if path.file_name().is_some_and(|file| file == "canoa.json") {
                    self.workspace
                        .set_build_files(&name, canoa_host::build_files(path));
                }
                self.workspace.set_text(&name, text);
                self.known.insert(name);
            }
            Ok(None) => {
                self.workspace.remove(&name);
                self.known.remove(&name);
            }
            Err(HostError::NotUtf8 { prefix, .. }) if source(path) => {
                self.workspace.set_not_utf8(&name, prefix);
                self.known.insert(name);
            }
            Err(error) => return Err(host(error)),
        }
        Ok(())
    }
    fn refresh(&mut self, paths: &[PathBuf]) -> Result<bool, Failure> {
        let sources = self.source_dirs();
        let pending: Vec<_> = self
            .workspace
            .snapshot()
            .project()
            .pending_manifests
            .iter()
            .map(|p| normalize(&self.root.join(p.as_ref())))
            .collect();
        let mut native_changed = false;
        let snapshot = self.workspace.snapshot();
        let ts_source = snapshot
            .project()
            .targets
            .iter()
            .any(|target| target.target == Target::Ts)
            .then(|| {
                snapshot
                    .project()
                    .packages
                    .first()
                    .map(|p| normalize(&self.root.join(&*p.source)))
            })
            .flatten();
        let native_files = snapshot.native_paths();
        let mut reload = false;
        let mut files = BTreeSet::new();
        for path in paths {
            let path = normalize(path);
            let own = workspace_path(&self.root, &path);
            native_changed |= (native_files.iter())
                .any(|wanted| canoa_base::find_extern_file(wanted, [&*own]).is_some());
            if let Some(source) = &ts_source {
                let native = path.starts_with(source)
                    && !path.file_name().and_then(|s| s.to_str()).is_some_and(|s| {
                        s == "cn_rt.ts" || s.ends_with(".cn.ts") || s.ends_with(".canoa.ts")
                    })
                    && path
                        .extension()
                        .and_then(|s| s.to_str())
                        .is_some_and(|s| matches!(s, "ts" | "tsx" | "mts" | "cts"))
                    && !path.components().any(|part| {
                        matches!(part.as_os_str().to_str(), Some("node_modules" | ".canoa"))
                    });
                let config = path.parent() == Some(self.root.as_path())
                    && path.file_name().and_then(|s| s.to_str()).is_some_and(|s| {
                        s == "package.json" || (s.starts_with("tsconfig") && s.ends_with(".json"))
                    });
                if config
                    || (native
                        && !canoa_host::read_text(&path)
                            .map_err(host)?
                            .is_some_and(|text| {
                                text.lines()
                                    .next()
                                    .is_some_and(canoa_project::is_header_line)
                            }))
                {
                    native_changed = true;
                }
            }
            if path == self.root
                || pending.iter().any(|manifest| manifest.starts_with(&path))
                || path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| {
                        name == "canoa.json" || canoa_project::BUILD_FILES.contains(&name)
                    })
                || sources.iter().any(|dir| dir.starts_with(&path))
            {
                reload = true;
            } else if sources.iter().any(|dir| path.starts_with(dir)) {
                if is_directory(&path)?
                    || self.known.iter().any(|file| {
                        self.root.join(file).starts_with(&path) && self.root.join(file) != path
                    })
                {
                    reload = true;
                } else if source(&path) {
                    files.insert(path);
                }
            }
        }
        let relevant = reload || !files.is_empty() || native_changed;
        // The `ts:` inputs are intentionally absent from Workspace; still schedule a check when
        // only their disk contents changed and the Canoa snapshot is unchanged.
        self.retry |= native_changed;
        if reload {
            self.refresh_all()?;
        } else {
            for path in files {
                self.set_file(&path)?;
            }
            self.load_natives()?;
        }
        Ok(relevant)
    }
    fn refresh_all(&mut self) -> Result<(), Failure> {
        self.set_file(&self.root.join("canoa.json"))?;
        let mut visited = BTreeSet::from(["canoa.json".to_string()]);
        loop {
            let snapshot = self.workspace.snapshot();
            let paths: Vec<_> = snapshot
                .project()
                .packages
                .iter()
                .map(|p| workspace_path(Path::new(""), &Path::new(&*p.dir).join("canoa.json")))
                .chain(
                    snapshot
                        .project()
                        .pending_manifests
                        .iter()
                        .map(|p| p.to_string()),
                )
                .filter(|p| !visited.contains(p))
                .collect();
            if paths.is_empty() {
                break;
            }
            for path in paths {
                visited.insert(path.clone());
                self.set_file(&self.root.join(&path))?;
            }
        }
        let snapshot = self.workspace.snapshot();
        let invalid = snapshot
            .project_diagnostics()
            .iter()
            .any(|(_, d)| d.severity == Severity::Error && (5000..5100).contains(&d.code.0));
        if !invalid {
            let sources = canoa_host::find_sources(&self.source_dirs()).map_err(host)?;
            self.workspace.set_missing_folders(
                sources
                    .missing
                    .iter()
                    .map(|path| workspace_path(&self.root, path).into())
                    .collect(),
            );
            for path in sources.files {
                visited.insert(workspace_path(&self.root, &path));
                self.set_file(&path)?;
            }
        }
        let removed: Vec<_> = self.known.difference(&visited).cloned().collect();
        for path in removed {
            self.workspace.remove(&path);
            self.known.remove(&path);
        }
        self.load_natives()
    }
    fn load_natives(&mut self) -> Result<(), Failure> {
        canoa_host::load_natives(&mut self.workspace, &self.root).map_err(host)
    }
    fn round(&mut self, args: &Args, cwd: &Path, mut report: Report) -> Result<(), u8> {
        let snapshot = self.workspace.snapshot();
        report.snapshot = Some(snapshot.clone());
        report.diagnostics = snapshot.project_diagnostics();
        report.inputs.clear();
        report.inputs.extend(
            self.known
                .iter()
                .filter(|path| path.ends_with("canoa.json"))
                .map(|path| {
                    normalize(&self.root.join(path))
                        .to_string_lossy()
                        .into_owned()
                }),
        );
        for path in self.source_dirs() {
            if is_directory(&path).unwrap_or(false) {
                report.inputs.push(path.to_string_lossy().into_owned());
            }
        }
        if report.failures.is_empty() {
            let failure = build_snapshot(args, &self.root, cwd, &snapshot, &mut report).err();
            report.failures.extend(failure);
            crate::at_source(args, &mut self.workspace, &mut report);
        }
        self.retry = report.failures.iter().any(|failure| failure.kind == "host");
        let out = render_report(args, "watch", report);
        if !write_out(&out)? {
            return Err(0);
        }
        if out.code == 3 {
            return Err(3);
        }
        Ok(())
    }
}

fn source(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|s| s.to_str()),
        Some("cn" | "canoa")
    )
}
fn is_directory(path: &Path) -> Result<bool, Failure> {
    canoa_host::is_directory(path).map_err(host)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_files_are_ignored_and_root_rescans_are_kept() {
        let mut workspace = Workspace::new(1);
        workspace.set_text(
            "canoa.json",
            Arc::from(r#"{"targets":{"ts":{"platform":"node"}}}"#),
        );
        let file = workspace.set_text("src/main.cn", Arc::from("export fn main() {}"));
        let before = workspace.snapshot();
        let root = PathBuf::from("/watch-test");
        let mut state = State {
            root: root.clone(),
            workspace,
            known: BTreeSet::from(["canoa.json".into(), "src/main.cn".into()]),
            retry: false,
        };
        for path in ["src/main.cn.ts", "src/.main.cn.tmp", "src/cn_rt.ts"] {
            assert!(
                matches!(state.refresh(&[root.join(path)]), Ok(false)),
                "{path}"
            );
        }
        assert!(matches!(
            state.refresh(&[root.join("src/foreign.ts")]),
            Ok(true)
        ));
        assert!(state.retry);
        assert!(matches!(
            state.refresh(&[root.join("tsconfig.app.json")]),
            Ok(true)
        ));
        let after = state.workspace.snapshot();
        assert!(Arc::ptr_eq(&before, &after));
        assert_eq!(after.source_files(), [file]);
        // An overflow can report only the root, even when the project has no valid sources.
        assert!(matches!(state.refresh(&[root]), Ok(true)));
    }
}
