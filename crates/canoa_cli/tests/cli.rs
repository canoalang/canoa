//! The binary `canoa` in temporary folders (TOOL5): the commands, their output and their exit codes.
//! Only `canoa_host` touches files and processes (architecture, section 19, rule 2), so the tests
//! write their projects with `canoa_host::apply` and run the binary with `canoa_host::run`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use canoa_host::{MANIFEST, ToolRun, apply, read_text, run};
use canoa_project::{CliMessage, Manifest, OutputFile, WritePlan, is_header_line};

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
        fresh: Vec::new(),
        tool_folder: true,
        manifest: Manifest::default(),
    };
    let result = apply(&dir, &plan);
    assert!(result.errors.is_empty(), "{:?}", result.errors);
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
        wrong.stderr.contains("unknown command `frobnicate`"),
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
        out.stderr.contains("No canoa.json was found in `"),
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
        out.stderr.contains("error[CN5101]")
            || out.stderr.contains("error[CN5102]")
            || out.stderr.contains("error[CN5"),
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
            .contains("the target `kotlin` is not in `canoa.json`"),
        "{}",
        missing.stderr
    );
    let no_out = canoa(&dir, &["build"]);
    assert_eq!(no_out.status, Some(0), "{}", no_out.stderr);
    assert!(
        no_out
            .stderr
            .contains("note: Target `rust` has no output folder."),
        "{}",
        no_out.stderr
    );
}

#[test]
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
            .starts_with("error[CN5003]: `canoa.json` has no key `x`."),
        "{}",
        human.stderr
    );
    let json = canoa(&dir, &["check", "--message-format", "json", "--timings"]);
    assert_eq!(json.status, Some(2), "{}", json.stderr);
    assert!(json.stderr.is_empty(), "{}", json.stderr);
    let diagnostic = json
        .stdout
        .lines()
        .find(|line| line.starts_with("{\"type\":\"diagnostic\""))
        .expect("one diagnostic line");
    assert!(
        diagnostic.contains("\"code\":\"CN5003\",\"name\":\"project-unknown-key\""),
        "{diagnostic}"
    );
    assert!(diagnostic.contains("\"file\":\"canoa.json\""));
    assert!(diagnostic.contains("\"start\":{\"line\":3,\"column\":3}"));
    assert!(diagnostic.contains("\"rendered\":\"error[CN5003]"));
    assert!(
        !json.stdout.contains("\"phase\":\"check\""),
        "invalid configuration stops before checking"
    );
    assert_eq!(
        json.stdout.lines().last(),
        Some(
            "{\"type\":\"summary\",\"command\":\"check\",\"exit\":2,\"errors\":1,\"warnings\":0,\"hints\":0,\"written\":0,\"removed\":0}"
        )
    );
}

#[test]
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
    assert!(out.stderr.contains("error[CN1"), "{}", out.stderr);
    assert_eq!(
        read_text(&dir.join("src/util.cn.ts")).expect("readable"),
        None
    );
}

#[test]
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
    for (file, source) in [
        ("src/main.cn.ts", "src/main.cn"),
        ("src/util.cn.ts", "src/util.cn"),
    ] {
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
        listed.contains(&"src/main.cn.ts") && listed.contains(&"src/util.cn.ts"),
        "{listed:?}"
    );
    assert!(!listed.contains(&"user.ts"), "{listed:?}");

    // The module `util` is gone: its file goes, and the file that the build did not write stays.
    let second = project_file("other");
    project("build", &[("canoa.json", second.as_str())]);
    let out = canoa(&dir, &["build", "--target", "ts"]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    assert_eq!(
        read_text(&out_dir.join("src/util.cn.ts")).expect("readable"),
        None
    );
    assert!(
        text(&out_dir.join("other/main.cn.ts"))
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

#[test]
fn json_success_and_usage_keep_the_protocol_on_stdout() {
    let dir = project(
        "json-success",
        &[
            (
                "canoa.json",
                r#"{"targets":{"ts":{"platform":"node","out":"gen"}}}"#,
            ),
            ("src/main.cn", "export fn main() { print(\"ok\") }\n"),
        ],
    );
    let had_runtime = read_text(&dir.join("gen/cn_rt.ts")).unwrap().is_some();
    let prior = text(&dir.join("gen/src/main.cn.ts"));
    let marker = if prior.contains("\"ok\"") {
        "fresh"
    } else {
        "ok"
    };
    project(
        "json-success",
        &[(
            "src/main.cn",
            &format!("export fn main() {{ print(\"{marker}\") }}\n"),
        )],
    );
    let checked = canoa(&dir, &["check"]);
    assert_eq!(checked.status, Some(0), "{}", checked.stderr);
    assert_eq!(checked.stderr, "no errors\n");
    let built = canoa(
        &dir,
        &[
            "build",
            "--message-format=json",
            "--timings",
            "--ownership=off",
            "--facts=conservative",
        ],
    );
    assert_eq!(built.status, Some(0), "{}{}", built.stderr, built.stdout);
    assert!(built.stderr.is_empty());
    let lines: Vec<_> = built.stdout.lines().collect();
    let input = |path: &Path| {
        CliMessage::Input {
            path: &path.to_string_lossy(),
        }
        .to_json()
    };
    assert_eq!(lines[0], input(&dir.join("canoa.json")).trim_end());
    assert_eq!(lines[1], input(&dir.join("src")).trim_end());
    assert!(
        lines
            .iter()
            .any(|line| line.contains("\"phase\":\"emit ts\""))
    );
    let written = if had_runtime { 1 } else { 2 };
    assert_eq!(lines.last().copied(),Some(format!("{{\"type\":\"summary\",\"command\":\"build\",\"exit\":0,\"errors\":0,\"warnings\":0,\"hints\":0,\"written\":{written},\"removed\":0}}").as_str()));
    let again = canoa(&dir, &["build", "--message-format=json"]);
    assert_eq!(again.status, Some(0));
    assert!(
        again
            .stdout
            .lines()
            .last()
            .unwrap()
            .contains("\"written\":0,\"removed\":0")
    );
    let bad = canoa(&dir, &["check", "--message-format=json", "--unknown"]);
    assert_eq!(bad.status, Some(2));
    assert!(bad.stderr.is_empty());
    assert_eq!(bad.stdout.lines().count(), 2);
    assert!(
        bad.stdout
            .starts_with("{\"type\":\"failure\",\"kind\":\"usage\"")
    );
    let protected = canoa(
        &dir,
        &[
            "build",
            "--target=ts",
            "--out-dir=.canoa/bad",
            "--message-format=json",
        ],
    );
    assert_eq!(protected.status, Some(2));
    assert!(protected.stdout.contains("\"kind\":\"usage\""));
}

#[test]
fn a_root_read_error_is_a_host_failure() {
    let dir = project(
        "root-read-error",
        &[(
            "canoa.json/child",
            "a directory is not a configuration file",
        )],
    );
    let out = canoa(&dir, &["check", "--message-format=json"]);
    assert_eq!(out.status, Some(2));
    assert!(out.stderr.is_empty());
    assert!(out.stdout.contains("\"kind\":\"host\""), "{}", out.stdout);
    assert!(!out.stdout.contains("\"kind\":\"no-project\""));
}

#[test]
fn another_output_owner_is_a_project_diagnostic() {
    let dir = project(
        "other-owner",
        &[
            (
                "canoa.json",
                r#"{"targets":{"ts":{"platform":"node","out":"gen"}}}"#,
            ),
            ("src/main.cn", "export fn main() {}\n"),
            (
                "gen/.canoa-manifest.json",
                r#"{"owner":"../../other/canoa.json","version":"1","files":{}}"#,
            ),
        ],
    );
    let out = canoa(&dir, &["build", "--message-format=json"]);
    assert_eq!(out.status, Some(2));
    assert!(out.stderr.is_empty());
    assert!(
        out.stdout
            .contains("\"code\":\"CN5111\",\"name\":\"two-output-roots\""),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("\"span\":{\"start\":12,\"end\":16}"));
    assert!(
        read_text(&dir.join("gen/src/main.cn.ts"))
            .unwrap()
            .is_none()
    );
}
