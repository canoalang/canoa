//! The binary `canoa` in temporary folders (TOOL5): the commands, their output and their exit codes.
//! Only `canoa_host` touches files and processes (architecture, section 19, rule 2), so the tests
//! write their projects with `canoa_host::apply` and run the binary with `canoa_host::run`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use canoa_host::{MANIFEST, ToolRun, apply, read_text, run};
use canoa_project::{Manifest, OutputFile, WritePlan, is_header_line};

/// The folder `name` under the temporary folder of Cargo with the files `(path, text)`. The plan of
/// the host also writes an empty manifest at the top, which the tests ignore.
fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("cli")
        .join(name);
    let outputs: Vec<OutputFile> = files
        .iter()
        .map(|(path, text)| OutputFile {
            path: (*path).into(),
            text: (*text).into(),
            map: Default::default(),
            type_text: Vec::new(),
        })
        .collect();
    let plan = WritePlan {
        write: outputs.iter().collect(),
        remove: Vec::new(),
        manifest: Manifest::default(),
    };
    apply(&dir, &plan).expect("the files of the project");
    dir
}

fn canoa(dir: &Path, args: &[&str]) -> ToolRun {
    let program = Path::new(env!("CARGO_BIN_EXE_canoa"));
    run(program, args, dir, Some(Duration::from_secs(120))).expect("the binary runs")
}

fn text(path: &Path) -> String {
    read_text(path)
        .expect("readable")
        .map(|text| text.to_string())
        .unwrap_or_default()
}

#[test]
fn help_and_wrong_arguments() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let help = canoa(dir, &["--help"]);
    assert_eq!(help.status, Some(0));
    assert!(
        help.stdout.starts_with("Usage: canoa <command> [options]"),
        "{}",
        help.stdout
    );
    let wrong = canoa(dir, &["frobnicate"]);
    assert_eq!(wrong.status, Some(2));
    assert!(
        wrong
            .stderr
            .starts_with("error: unknown command `frobnicate`\n\nUsage:"),
        "{}",
        wrong.stderr
    );
}

#[test]
fn a_folder_without_canoa_json_is_a_configuration_error() {
    let dir = project("no-project", &[("src/main.cn", "export fn main() {}\n")]);
    let out = canoa(&dir.join("src"), &["check"]);
    assert_eq!(out.status, Some(2), "{}", out.stderr);
    assert!(
        out.stderr.contains("error: no `canoa.json` in "),
        "{}",
        out.stderr
    );
}

#[test]
fn a_missing_source_folder_is_a_configuration_error() {
    let project_file =
        "{\n  // A library for Node.\n  \"targets\": { \"ts\": { \"platform\": \"node\" } }\n}\n";
    let dir = project("no-source", &[("canoa.json", project_file)]);
    let out = canoa(&dir, &["check"]);
    assert_eq!(out.status, Some(2), "{}", out.stderr);
    assert!(
        out.stderr
            .contains(&format!("error: {}", dir.join("src").display())),
        "{}",
        out.stderr
    );
}

#[test]
fn a_target_that_cannot_be_built_is_a_configuration_error() {
    let files = [
        (
            "canoa.json",
            r#"{ "targets": { "ts": { "platform": "node" }, "rust": {} } }"#,
        ),
        ("src/main.cn", "export fn main() {}\n"),
    ];
    let dir = project("targets", &files);
    let missing = canoa(&dir, &["build", "--target", "kotlin"]);
    assert_eq!(missing.status, Some(2), "{}", missing.stderr);
    assert!(
        missing
            .stderr
            .contains("error: the target `kotlin` is not in `canoa.json`\n"),
        "{}",
        missing.stderr
    );
    let no_out = canoa(&dir, &["build"]);
    assert_eq!(no_out.status, Some(2), "{}", no_out.stderr);
    assert!(
        no_out
            .stderr
            .contains("error: the target `rust` has no output folder"),
        "{}",
        no_out.stderr
    );
}

#[test]
#[ignore = "needs the pipeline"]
fn check_prints_a_project_error_in_both_forms() {
    let files = [
        (
            "canoa.json",
            "{\n  \"targets\": { \"ts\": { \"platform\": \"node\" } },\n  \"x\": 1\n}\n",
        ),
        ("src/main.cn", "export fn main() {}\n"),
    ];
    let dir = project("unknown-key", &files);
    let human = canoa(&dir.join("src"), &["check"]);
    assert_eq!(human.status, Some(2), "{}", human.stderr);
    assert_eq!(human.stdout, "");
    assert!(
        human
            .stderr
            .starts_with("error[CN5002]: Unknown key `x`.\n --> canoa.json:3:3\n"),
        "{}",
        human.stderr
    );
    let json = canoa(&dir, &["check", "--message-format", "json", "--timings"]);
    assert_eq!(json.status, Some(2), "{}", json.stderr);
    assert_eq!(json.stdout.lines().count(), 1, "{}", json.stdout);
    assert!(
        json.stdout.starts_with(r#"{"path":"canoa.json","code":"CN5002","severity":"error","message":"Unknown key `x`.","start":{"offset":51,"line":2,"column":2}"#),
        "{}",
        json.stdout
    );
    assert!(json.stderr.contains("timing: check "), "{}", json.stderr);
}

#[test]
#[ignore = "needs the pipeline"]
fn an_error_of_the_program_is_exit_code_1_and_writes_nothing() {
    // A library: no key `main` and no `main.cn`, so the only error is the syntax error.
    let files = [
        (
            "canoa.json",
            r#"{ "targets": { "ts": { "platform": "node" } } }"#,
        ),
        ("src/util.cn", "export fn f( {\n"),
    ];
    let dir = project("syntax-error", &files);
    let out = canoa(&dir, &["build"]);
    assert_eq!(out.status, Some(1), "{}", out.stderr);
    assert!(out.stderr.starts_with("error[CN1"), "{}", out.stderr);
    assert_eq!(
        read_text(&dir.join("src/util.cn.ts")).expect("readable"),
        None
    );
}

#[test]
#[ignore = "needs the pipeline"]
fn build_writes_the_files_and_removes_only_its_own() {
    let project_file = |src: &str| {
        format!(
            r#"{{ "src": "{src}", "main": "main.cn", "targets": {{ "ts": {{ "platform": "node", "out": "gen" }} }} }}"#
        )
    };
    let first = project_file("src");
    let files = [
        ("canoa.json", first.as_str()),
        (
            "src/main.cn",
            "import { f } from \"./util\"\n\nexport fn main() {\n  f()\n}\n",
        ),
        ("src/util.cn", "export fn f() {\n  print(\"hi\")\n}\n"),
        ("other/main.cn", "export fn main() {\n  print(\"hi\")\n}\n"),
        (
            "gen/user.ts",
            "// Generated by canoa from src/x.cn. Do not edit.\n",
        ),
    ];
    let dir = project("build", &files);
    let out = canoa(&dir, &["build", "--release"]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    let out_dir = dir.join("gen");
    for (file, source) in [("main.cn.ts", "src/main.cn"), ("util.cn.ts", "src/util.cn")] {
        let generated = text(&out_dir.join(file));
        let header = generated.lines().next().unwrap_or_default();
        assert!(
            is_header_line(header) && header.contains(source),
            "{file}: {header}"
        );
    }
    let manifest = Manifest::from_json(&text(&out_dir.join(MANIFEST)));
    assert_eq!(&*manifest.owner, "../canoa.json");
    let listed: Vec<&str> = manifest.files.iter().map(|(path, _)| &**path).collect();
    assert!(
        listed.contains(&"main.cn.ts") && listed.contains(&"util.cn.ts"),
        "{listed:?}"
    );
    assert!(!listed.contains(&"user.ts"), "{listed:?}");

    // The module `util` is gone: its file goes, and the file that the build did not write stays.
    let second = project_file("other");
    project("build", &[("canoa.json", second.as_str())]);
    let out = canoa(&dir, &["build", "--target", "ts"]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    assert_eq!(
        read_text(&out_dir.join("util.cn.ts")).expect("readable"),
        None
    );
    assert!(
        text(&out_dir.join("main.cn.ts"))
            .lines()
            .next()
            .is_some_and(|line| line.contains("other/main.cn"))
    );
    assert!(
        read_text(&out_dir.join("user.ts"))
            .expect("readable")
            .is_some()
    );
}
