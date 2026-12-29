//! Fixed M1 checks of testing.md 3.4: malformed-input resilience, determinism and IR invariants.
// Test-only corpus reads and deadlines stay outside the pure compiler.
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use canoa_base::Target;
use canoa_ir::validate;
use canoa_lower::{LowerConfig, caps, legalize};
use canoa_project::{
    BuildOptions, Built, EmitOptions, FactsMode, Files, Goal, Request, Snapshot, Workspace,
    diagnostics_json,
};
use canoa_syntax::{SyntaxKind, lex};

const PROJECT: &str = r#"{"src":".","targets":{"ts":{"platform":"node"},"rust":{},"swift":{"module":"Conformance"},"kotlin":{"package":"conformance","platform":"jvm"}}}"#;
const DEADLINE: Duration = Duration::from_secs(2);

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn sources(dir: &Path) -> Vec<PathBuf> {
    files(dir, &["cn", "canoa"])
}

fn files(dir: &Path, extensions: &[&str]) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(dir) = pending.pop() {
        if !dir.exists() {
            continue;
        }
        for entry in std::fs::read_dir(&dir).expect("read corpus directory") {
            let entry = entry.expect("corpus entry");
            let path = entry.path();
            let kind = entry.file_type().expect("corpus file type");
            if kind.is_dir() {
                if !["node_modules", ".canoa", "target"]
                    .contains(&entry.file_name().to_str().unwrap_or(""))
                {
                    pending.push(path);
                }
            } else if kind.is_file()
                && (path.extension()).is_some_and(|e| extensions.iter().any(|x| e == *x))
            {
                files.push(path);
            }
        }
    }
    files.sort_by_key(|path| relative(path, dir));
    files
}

fn relative(path: &Path, root: &Path) -> String {
    path.strip_prefix(root)
        .expect("inside corpus")
        .components()
        .map(|part| part.as_os_str().to_str().expect("UTF-8 corpus path"))
        .collect::<Vec<_>>()
        .join("/")
}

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

/// Gives each native file that a module imports an empty text: these tests run no native compiler.
fn set_natives(workspace: &mut Workspace) {
    let paths = workspace.snapshot().native_paths();
    workspace.set_natives(
        paths
            .into_iter()
            .map(|path| (path.into(), Arc::from("")))
            .collect(),
    );
}

fn set_bytes(workspace: &mut Workspace, path: &str, bytes: &[u8]) {
    match std::str::from_utf8(bytes) {
        Ok(text) => {
            workspace.set_text(path, Arc::from(text));
        }
        Err(error) => {
            let prefix = std::str::from_utf8(&bytes[..error.valid_up_to()]).expect("valid prefix");
            workspace.set_not_utf8(path, Arc::from(prefix));
        }
    }
}

fn no_internal_errors(built: &Built, context: &str) {
    let internal: Vec<_> = built
        .diagnostics
        .iter()
        .filter(|(_, d)| d.code.0 < 1000)
        .collect();
    assert!(
        internal.is_empty(),
        "{context}: internal diagnostics: {internal:?}"
    );
}

struct SplitMix64(u64);
impl SplitMix64 {
    fn below(&mut self, limit: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut n = self.0;
        n = (n ^ (n >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        n = (n ^ (n >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((n ^ (n >> 31)) % limit as u64) as usize
    }
}

fn significant_tokens(bytes: &[u8]) -> Vec<std::ops::Range<usize>> {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return Vec::new();
    };
    let (tokens, _) = lex(text);
    (0..tokens.len())
        .filter(|&i| {
            !matches!(
                tokens.kind(i),
                SyntaxKind::Whitespace
                    | SyntaxKind::Newline
                    | SyntaxKind::LineComment
                    | SyntaxKind::BlockComment
                    | SyntaxKind::DocComment
            )
        })
        .map(|i| {
            let span = tokens.span(i);
            span.start as usize..span.end as usize
        })
        .collect()
}

fn mutate(
    bytes: &[u8],
    tokens: &[std::ops::Range<usize>],
    rng: &mut SplitMix64,
) -> (Vec<u8>, String) {
    let kind = rng.below(4);
    let offset = rng.below(bytes.len() + 1);
    let mut mutant = bytes.to_vec();
    match kind {
        0 if !bytes.is_empty() => {
            mutant.remove(offset.min(bytes.len() - 1));
        }
        1 => {
            mutant.insert(offset, b"{}()[]\"/*\n"[rng.below(10)]);
        }
        2 if tokens.len() >= 2 => {
            let index = tokens
                .partition_point(|span| span.end <= offset)
                .min(tokens.len() - 2);
            let (a, b) = (&tokens[index], &tokens[index + 1]);
            mutant.splice(
                a.start..b.end,
                bytes[b.clone()]
                    .iter()
                    .chain(&bytes[a.end..b.start])
                    .chain(&bytes[a.clone()])
                    .copied(),
            );
        }
        _ => {
            mutant.truncate(offset);
        }
    }
    (mutant, format!("edit {kind} at byte {offset}"))
}

#[test]
fn twenty_seeded_mutants_of_every_source_survive_the_check_pipeline() {
    let root = repository();
    let files: Vec<_> = ["tests", "examples"]
        .into_iter()
        .flat_map(|dir| sources(&root.join(dir)))
        .collect();
    assert!(!files.is_empty(), "source corpus is missing");
    let mut rng = SplitMix64(1);
    for path in files {
        let bytes = std::fs::read(&path).expect("read corpus source");
        let tokens = significant_tokens(&bytes);
        for number in 0..20 {
            let (mutant, edit) = mutate(&bytes, &tokens, &mut rng);
            let context = format!("{} mutant {number}, {edit}", relative(&path, &root));
            let worker_context = context.clone();
            let virtual_path = path
                .file_name()
                .expect("source filename")
                .to_str()
                .expect("UTF-8 filename")
                .to_string();
            let (send, receive) = mpsc::sync_channel(1);
            let worker = std::thread::spawn(move || {
                let started = Instant::now();
                let result = std::panic::catch_unwind(|| {
                    let mut workspace = Workspace::new(1);
                    workspace.set_text("canoa.json", Arc::from(PROJECT));
                    set_bytes(&mut workspace, &virtual_path, &mutant);
                    let built = workspace.snapshot().build(&request(Goal::Check));
                    no_internal_errors(&built, &worker_context);
                });
                let _ = send.send((result, started.elapsed()));
            });
            let (result, elapsed) = receive.recv_timeout(DEADLINE).unwrap_or_else(|error| {
                panic!("{context}: did not finish within 2 seconds: {error}")
            });
            worker.join().expect("mutation worker completed");
            assert!(elapsed <= DEADLINE, "{context}: check took {elapsed:?}");
            assert!(result.is_ok(), "{context}: a compiler step panicked");
        }
    }
}

/// What the validator refuses in the IR of the program, plain and legalized for each target. A program with an
/// error has no IR, and only a program that must build needs one.
fn invalid_ir(snapshot: &Snapshot, options: BuildOptions, must_build: bool) -> Vec<String> {
    let plain = snapshot.build(&Request {
        options,
        ..request(Goal::Copies)
    });
    let mut found: Vec<_> = (plain.diagnostics.iter())
        .filter(|(_, d)| d.code.0 < 1000)
        .map(|(_, d)| d.message.clone())
        .collect();
    if must_build && plain.irs.is_empty() {
        found.push(format!("no IR: {:?}", plain.diagnostics));
    }
    let mut check = |file, stage: &str, valid: &dyn Fn()| {
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(valid)).is_err() {
            let path = snapshot.path(file);
            found.push(format!("{path}: the {stage} is not valid with {options:?}"));
        }
    };
    for (file, configs, ir) in &plain.irs {
        check(*file, "plain IR", &|| validate(ir));
        // Every configuration without a native condition shares one IR, which every target takes.
        let native = configs
            .iter()
            .all(|config| matches!(config.target, Target::Rust | Target::Swift));
        let has =
            |configs: &[LowerConfig], target| configs.iter().any(|config| config.target == target);
        for target in snapshot.project().targets.iter().map(|c| c.target) {
            let another =
                (plain.irs.iter()).any(|(other, configs, _)| other == file && has(configs, target));
            if has(configs, target) || !native && !another {
                check(*file, &format!("IR for {target:?}"), &|| {
                    validate(&legalize(ir, caps(target)))
                });
            }
        }
    }
    found
}

struct Record {
    diagnostics: String,
    outputs: Vec<(Box<str>, String)>,
}

fn build(files: &[(String, Vec<u8>)], threads: usize, reverse: bool) -> BTreeMap<Target, Record> {
    let mut workspace = Workspace::new(threads);
    let order: Vec<_> = if reverse {
        files.iter().rev().collect()
    } else {
        files.iter().collect()
    };
    for (path, bytes) in order {
        set_bytes(&mut workspace, path, bytes);
    }
    set_natives(&mut workspace);
    let snapshot = workspace.snapshot();
    snapshot
        .project()
        .targets
        .iter()
        .map(|config| {
            let target = config.target;
            let platform =
                matches!(target, Target::Ts | Target::Kotlin).then(|| config.platforms[0]);
            let built = snapshot.build(&request(Goal::Emit {
                target,
                platform,
                emit: EmitOptions::default(),
            }));
            no_internal_errors(&built, "determinism case");
            let diagnostics = diagnostics_json(&snapshot, &built.diagnostics, |_, _| String::new());
            let outputs = built
                .outputs
                .into_iter()
                .map(|f| (format!("output/{}", f.path).into(), f.text))
                .chain(
                    built
                        .tool_files
                        .into_iter()
                        .map(|f| (format!("tool/{}", f.path).into(), f.text)),
                )
                .collect();
            (
                target,
                Record {
                    diagnostics,
                    outputs,
                },
            )
        })
        .collect()
}

fn compare(expected: &BTreeMap<Target, Record>, actual: &BTreeMap<Target, Record>, context: &str) {
    assert_eq!(
        expected.keys().collect::<Vec<_>>(),
        actual.keys().collect::<Vec<_>>(),
        "{context}"
    );
    for (target, expected) in expected {
        let actual = &actual[target];
        assert_eq!(
            expected.diagnostics, actual.diagnostics,
            "{context}, {target:?}: diagnostics"
        );
        assert_eq!(
            expected.outputs.len(),
            actual.outputs.len(),
            "{context}, {target:?}: output count"
        );
        for ((path, bytes), (other_path, other_bytes)) in
            expected.outputs.iter().zip(&actual.outputs)
        {
            assert_eq!(path, other_path, "{context}, {target:?}: output order");
            let first = bytes
                .bytes()
                .zip(other_bytes.bytes())
                .position(|(a, b)| a != b)
                .unwrap_or(bytes.len().min(other_bytes.len()));
            assert!(
                bytes == other_bytes,
                "{context}, {target:?}, {path}: byte {first} differs (lengths {} and {})",
                bytes.len(),
                other_bytes.len()
            );
        }
    }
}

/// The sources of each run case, by the folder `<area>/<name>`. A case of the area `tests` has no `main`.
fn run_cases(root: &Path) -> BTreeMap<PathBuf, Vec<PathBuf>> {
    let mut cases = BTreeMap::<_, Vec<_>>::new();
    for path in sources(root) {
        let inside = path.strip_prefix(root).expect("source below the root");
        let case = root.join(inside.iter().take(2).collect::<PathBuf>());
        cases.entry(case).or_default().push(path);
    }
    cases
}

/// The manifest, the sources and the manifests of the packages of the project in the folder.
fn inputs<'a>(
    case: &Path,
    sources: impl IntoIterator<Item = &'a PathBuf>,
) -> Vec<(String, Vec<u8>)> {
    let config = case.join("canoa.json");
    let config = if config.is_file() {
        std::fs::read(config).expect("read case manifest")
    } else {
        PROJECT.as_bytes().to_vec()
    };
    let mut inputs = vec![("canoa.json".to_string(), config)];
    for file in sources {
        inputs.push((
            relative(file, case),
            std::fs::read(file).expect("read case source"),
        ));
    }
    // Package fixtures include manifests in addition to Canoa source slots.
    let mut discovery = Workspace::new(1);
    set_bytes(&mut discovery, "canoa.json", &inputs[0].1);
    let mut visited = BTreeSet::from(["canoa.json".to_string()]);
    loop {
        let snapshot = discovery.snapshot();
        let pending: Vec<_> = snapshot
            .project()
            .pending_manifests
            .iter()
            .filter(|path| !visited.contains(path.as_ref()))
            .map(|path| path.to_string())
            .collect();
        if pending.is_empty() {
            break;
        }
        for path in pending {
            visited.insert(path.clone());
            let bytes = std::fs::read(case.join(&path)).expect("read dependency manifest");
            set_bytes(&mut discovery, &path, &bytes);
            inputs.push((path, bytes));
        }
    }
    inputs
}

#[test]
fn every_run_case_is_deterministic_across_threads_and_installation_order() {
    let root = repository().join("tests/conformance/run");
    let cases = run_cases(&root);
    assert!(!cases.is_empty(), "run corpus is missing");
    let threads = std::thread::available_parallelism()
        .expect("available threads")
        .get();
    for (case, files) in &cases {
        let inputs = inputs(case, files);
        let baseline = build(&inputs, 1, false);
        assert!(
            !baseline.is_empty(),
            "{}: no configured targets",
            case.display()
        );
        for (count, reverse) in [(threads, false), (1, true), (threads, true)] {
            let actual = build(&inputs, count, reverse);
            let context = format!(
                "{}, threads {count}, reverse {reverse}",
                relative(case, &root)
            );
            compare(&baseline, &actual, &context);
        }
    }
}

/// The programs of the documents: the text of each block of code with the word `canoa`.
fn blocks(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut found = Vec::new();
    for path in files(dir, &["md"]) {
        let text = std::fs::read_to_string(&path).expect("read document");
        for (index, part) in text.split("\n```canoa").enumerate().skip(1) {
            let (_, code) = part.split_once('\n').unwrap_or_default();
            let code = code.split("\n```").next().unwrap_or_default();
            let name = format!("{} block {index}", relative(&path, dir));
            found.push((name, format!("{code}\n").into_bytes()));
        }
    }
    found
}

/// The validator runs on the IR of each program of the repository, with the ownership pass and without it, with the
/// probe, and with the conservative facts (ir 13).
#[test]
fn every_program_of_the_repository_has_valid_ir() {
    let root = repository();
    let mut programs: Vec<_> = run_cases(&root.join("tests/conformance/run"))
        .iter()
        .map(|(case, files)| (relative(case, &root), inputs(case, files)))
        .collect();
    let cases = programs.len();
    for dir in ["examples", "benchmarks"] {
        for manifest in files(&root.join(dir), &["json"]) {
            if manifest.ends_with("canoa.json") {
                let project = manifest.parent().expect("a folder");
                programs.push((relative(project, &root), inputs(project, &sources(project))));
            }
        }
    }
    let alone = |(name, text)| (name, vec![("main.cn".to_string(), text)]);
    programs.extend(sources(&root.join("tests/check")).iter().map(|path| {
        alone((
            relative(path, &root),
            std::fs::read(path).expect("read source"),
        ))
    }));
    for dir in ["website", "spec"] {
        programs.extend(blocks(&root.join(dir)).into_iter().map(alone));
    }
    let mut found = Vec::new();
    for (index, (name, files)) in programs.iter().enumerate() {
        let mut workspace = Workspace::new(1);
        workspace.set_text("canoa.json", Arc::from(PROJECT));
        for (path, bytes) in files {
            set_bytes(&mut workspace, path, bytes);
        }
        set_natives(&mut workspace);
        let snapshot = workspace.snapshot();
        for (ownership, facts, probe) in [
            (true, FactsMode::Inferred, false),
            (false, FactsMode::Inferred, false),
            (true, FactsMode::Conservative, false),
            (true, FactsMode::Inferred, true),
        ] {
            let options = BuildOptions {
                debug: true,
                ownership,
                facts,
                probe,
            };
            found.extend(
                (invalid_ir(&snapshot, options, index < cases).iter())
                    .map(|error| format!("{name}, {error}")),
            );
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}
