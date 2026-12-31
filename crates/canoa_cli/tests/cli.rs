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
        (wrong.stderr).contains("unknown command `frobnicate`. See canoa --help."),
        "{}",
        wrong.stderr
    );
}

/// The build of a single file starts no worker, and the main thread of Windows has 1 MB (architecture, section 5.8).
#[test]
fn a_deep_tree_of_a_single_file_builds() {
    let sum = "n + ".repeat(250);
    let dir = project(
        "deep-tree",
        &[
            (
                "canoa.json",
                r#"{"name":"deep","targets":{"ts":{"platform":"node"}}}"#,
            ),
            (
                "src/main.cn",
                &format!("export fn main() {{ const n = 3; print({sum}1) }}\n"),
            ),
        ],
    );
    let built = canoa(&dir, &["build", "--target", "ts", "--out-dir", "out"]);
    assert_eq!(built.status, Some(0), "{}", built.stderr);
}

/// Section 3.5: output that is lost is a failure, but a reader that is gone is none. Section 4.15: the version and the
/// help need no current folder.
#[test]
#[cfg(target_os = "linux")]
fn lost_output_a_lost_folder_and_a_large_frame() {
    let shell = |script: &str| {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
        let arguments = ["-c", script, "sh", env!("CARGO_BIN_EXE_canoa")];
        run(Path::new("bash"), &arguments, dir, None).expect("bash runs")
    };
    for arguments in ["--version", "check --help", "check --message-format json"] {
        let full = shell(&format!("\"$1\" {arguments} > /dev/full"));
        assert_eq!(full.status, Some(2), "{arguments}");
        assert!(
            full.stderr.starts_with("canoa: standard output: "),
            "{}",
            full.stderr
        );
    }
    let closed = shell("\"$1\" --help | true; exit ${PIPESTATUS[0]}");
    assert_eq!((closed.status, &*closed.stderr), (Some(0), ""));
    // A frame that is too large ends the language server, and takes no memory (editors-and-lsp, section 2.1).
    let frame = shell("printf 'Content-Length: 99999999999\\r\\n\\r\\n' | \"$1\" lsp");
    assert_eq!(frame.status, Some(1));
    assert!(
        frame.stderr.contains("oversized Content-Length"),
        "{}",
        frame.stderr
    );
    let gone = "mkdir -p gone && cd gone && rmdir ../gone && ";
    for arguments in ["--version", "--help", "--exe-path", "build --help"] {
        let run = shell(&format!("{gone}\"$1\" {arguments} 2>&1"));
        assert_eq!(run.status, Some(0), "{arguments}: {}", run.stdout);
    }
    let check = shell(&format!("{gone}\"$1\" check --message-format json"));
    assert_eq!(check.status, Some(2));
    assert!(
        check.stdout.contains("\"kind\":\"host\""),
        "{}",
        check.stdout
    );
}

/// Section 4.15: the form of the command and one line for each of its flags, and no flag of another command.
#[test]
fn the_help_of_a_command_holds_its_flags() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let commands = [
        ("check", "--copies"),
        ("build", "--out-dir"),
        ("watch", "--out-dir"),
        ("sync", "--release"),
        ("run", "-- <args>..."),
        ("test", "--target"),
        ("new", "--template"),
        ("init", "--ext"),
        ("fmt", "--check"),
        ("fix", "--timings"),
    ];
    for (command, flag) in commands {
        let help = canoa(dir, &[command, "--help"]);
        assert_eq!(help.status, Some(0));
        let head = format!("Usage: canoa {command} ");
        assert!(help.stdout.starts_with(&head), "{}", help.stdout);
        assert!(help.stdout.contains(flag), "{}", help.stdout);
        assert!(help.stdout.contains("  --message-format human|json "));
        assert!(!help.stdout.contains("Options of"), "{}", help.stdout);
    }
    let build = canoa(dir, &["build", "--help"]);
    assert!(!build.stdout.contains("--template"), "{}", build.stdout);
}

/// Section 4.8, step 1: the operands are read before a tool is needed.
#[test]
fn the_operands_of_test_name_a_source_file_with_a_test() {
    let dir = project(
        "test-operands",
        &[
            ("canoa.json", r#"{"targets":{"ts":{"platform":"node"}}}"#),
            (
                "src/main.cn",
                "fn one(): int { return 1 }\n\ntest \"one\" { assertEqual(one(), 1) }\n",
            ),
        ],
    );
    for (operand, message) in [
        (
            "src/none.cn",
            "`src/none.cn` must be a .cn or .canoa source file",
        ),
        (
            "src/main.cn:x",
            "`src/main.cn:x` must be a .cn or .canoa source file",
        ),
        (
            "canoa.json",
            "`canoa.json` must be a .cn or .canoa source file",
        ),
        ("src/main.cn:1", "`src/main.cn:1` has no test."),
    ] {
        let out = canoa(&dir, &["test", operand]);
        assert_eq!(out.status, Some(2), "{}", out.stderr);
        assert!(out.stderr.contains(message), "{}", out.stderr);
    }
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
fn a_build_has_one_unit_of_the_server_functions() {
    let files = [
        (
            "canoa.json",
            r#"{ "name": "shop", "main": "main.cn", "targets": { "ts": { "platform": "node", "out": "client" } },
  "backends": { "api": { "target": "ts", "platform": "node", "transport": "shop/bus", "main": "api.cn", "out": "api" } },
  "defaultBackend": "api" }"#,
        ),
        (
            "src/bus.cn",
            "export type Place = { backend: string, module: string, name: string, options: Map<string, string> }\nexport fn expose<I, O>(at: Place, run: async (input: I) => O) {}\nexport async fn invoke<I, O>(at: Place, input: I): O {\n  return trap(\"no network\")\n}\n",
        ),
        (
            "src/m.cn",
            "import { note, query } from \"./db\"\n\nconst secret = \"s3cret\"\nexport server async fn f(a: int): string {\n  return `${secret} ${query()}`\n}\n#if (server) {\n  export fn side(): string {\n    return `0n-server ${note}`\n  }\n} #else {\n  export fn side(): string {\n    return \"0n-client\"\n  }\n}\n",
        ),
        (
            // Only the backend uses `query`, and only a test uses `reset`.
            "src/db.cn",
            "export const note = \"0n-db-note\"\nconst key = \"0n-db\"\nexport fn query(): string {\n  return key\n}\nexport fn reset(): string {\n  return `${key} reset`\n}\ntest \"reset\" {\n  assert(reset() != \"\")\n}\n",
        ),
        (
            // The native text can name `size`, so the callers keep it, and nothing says that it is not used.
            "src/page.cn",
            "export const title = \"0n-page\"\nexport extern fn width(): int { ts`/* size */ 4` }\nfn size(): int {\n  return 3\n}\nexport server async fn area(): int {\n  return size()\n}\n",
        ),
        (
            "src/main.cn",
            "import { f, side } from \"./m\"\nimport { title } from \"./page\"\n\nexport async fn main() {\n  print(title)\n  print(side())\n  print(await f(1))\n}\n",
        ),
        (
            "src/api.cn",
            "import { side } from \"./m\"\n\nexport fn main() {\n  print(\"0n-api-main\")\n  print(side())\n}\n",
        ),
    ];
    let dir = project("server-functions", &files);
    let out = canoa(&dir, &["build", "--backend", "nope"]);
    assert_eq!(out.status, Some(2), "{}", out.stderr);
    assert!(out.stderr.contains("`api`"), "{}", out.stderr);
    assert!(out.stderr.contains("--backend nope"), "{}", out.stderr);

    let out = canoa(&dir, &["build"]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    let client = text(&dir.join("client/src/m.cn.ts"));
    assert!(
        client.contains("0n-client") && !client.contains("0n-server"),
        "{client}"
    );
    assert!(!client.contains("s3cret"), "{client}");
    // Each program holds what it uses and nothing of the other one, in all of its files.
    let all = |folder: &str| {
        let names = ["m", "db", "page", "main", "api"];
        let files = names.map(|name| dir.join(format!("{folder}/src/{name}.cn.ts")));
        let texts = files
            .iter()
            .filter(|path| path.exists())
            .map(|path| text(path));
        texts.collect::<String>()
    };
    let client = all("client");
    assert!(client.contains("0n-page"), "{client}");
    for word in ["0n-db", "0n-api-main", "query"] {
        assert!(!client.contains(word), "{word} in {client}");
    }
    assert!(!out.stderr.contains("warning["), "{}", out.stderr);

    let out = canoa(&dir, &["build", "--backend", "api"]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    let api = text(&dir.join("api/src/m.cn.ts"));
    assert!(api.contains("0n-server") && api.contains("s3cret"), "{api}");
    assert!(!text(&dir.join("client/src/m.cn.ts")).contains("s3cret"));
    let api = all("api");
    assert!(
        api.contains("0n-db") && api.contains("0n-api-main"),
        "{api}"
    );
    assert!(!api.contains("0n-page"), "{api}");
    assert!(!out.stderr.contains("warning["), "{}", out.stderr);

    // Two programs cannot share a variable: every build says so.
    let shared = "import { f, side } from \"./m\"\n\nlet count = 0\n\nserver async fn next(): int {\n  count += 1\n  return count\n}\n\nexport async fn main() {\n  print(side())\n  print(await f(1))\n  print(`${count} ${await next()}`)\n}\n";
    project("server-functions", &[("src/main.cn", shared)]);
    for command in [&["check"][..], &["check", "--backend", "api"]] {
        let out = canoa(&dir, command);
        assert_eq!(out.status, Some(2), "{command:?} {}", out.stderr);
        assert_eq!(out.stderr.matches("CN5113").count(), 1, "{}", out.stderr);
        assert!(out.stderr.contains("src/main.cn:3:1"), "{}", out.stderr);
        assert!(out.stderr.contains("its own copy"), "{}", out.stderr);
    }
    project("server-functions", &files);
}

#[test]
fn an_inline_server_function_takes_its_constants_with_it() {
    let main = |user: &str, body: &str| {
        format!(
            "const secret = \"s3cret\"\n\nexport async fn main() {{\n  {user}\n  const note = \"0nly-server\"\n  const save = server async (id: int): string => {{\n    {body}\n  }}\n  print(await save(user))\n}}\n"
        )
    };
    let good = main("const user = 7", "return `${secret} ${note} ${user} ${id}`");
    let files = [
        (
            "canoa.json",
            r#"{ "name": "shop", "main": "main.cn", "targets": { "ts": { "platform": "node", "out": "client" } },
  "backends": { "api": { "target": "ts", "platform": "node", "transport": "shop/bus", "main": "main.cn", "out": "api" } },
  "defaultBackend": "api" }"#,
        ),
        (
            "src/bus.cn",
            "export type Place = { backend: string, module: string, name: string, options: Map<string, string> }\nexport fn expose<I, O>(at: Place, run: async (input: I) => O) {}\nexport async fn invoke<I, O>(at: Place, input: I): O {\n  return trap(\"no network\")\n}\n",
        ),
        ("src/main.cn", good.as_str()),
    ];
    let dir = project("server-inline", &files);
    for command in [
        &["fmt", "--check"][..],
        &["build"],
        &["build", "--backend", "api"],
    ] {
        let out = canoa(&dir, command);
        assert_eq!(out.status, Some(0), "{command:?} {}", out.stderr);
    }
    let client = text(&dir.join("client/src/main.cn.ts"));
    assert!(client.contains("\"main.save\""), "{client}");
    assert!(!client.contains("s3cret"), "{client}");
    // `note` moves with the body. Both programs use `user`, so both have it.
    assert!(!client.contains("0nly-server"), "{client}");
    assert!(client.contains("= 7"), "{client}");
    let api = text(&dir.join("api/src/main.cn.ts"));
    for word in ["s3cret", "0nly-server", "= 7"] {
        assert!(api.contains(word), "{word} in {api}");
    }

    // Each unit, and the tests with no unit, report a variable of the function around it. The line is one of the source.
    project(
        "server-inline",
        &[(
            "src/main.cn",
            &main("let user = 7", "return `${note} ${user} ${id}`"),
        )],
    );
    for command in [&["check"][..], &["check", "--backend", "api"], &["test"]] {
        let out = canoa(&dir, command);
        assert_eq!(out.status, Some(2), "{command:?} {}", out.stderr);
        assert_eq!(out.stderr.matches("CN5113").count(), 1, "{}", out.stderr);
        assert!(out.stderr.contains("src/main.cn:7:23"), "{}", out.stderr);
    }
    project(
        "server-inline",
        &[("src/main.cn", &main("const user = 7", "return id"))],
    );
    let out = canoa(&dir, &["check", "--backend", "api"]);
    assert_eq!(out.status, Some(1), "{}", out.stderr);
    assert!(out.stderr.contains("src/main.cn:7:12"), "{}", out.stderr);
    project("server-inline", &[("src/main.cn", &good)]);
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
    let prior_runtime = text(&dir.join("gen/cn_rt.ts"));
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
    let synced = canoa(&dir, &["sync"]);
    assert_eq!(synced.status, Some(0), "{}", synced.stderr);
    let checked = canoa(&dir, &["check"]);
    assert_eq!(checked.status, Some(0), "{}", checked.stderr);
    assert!(
        checked.stderr.contains("warning[CN5202]"),
        "{}",
        checked.stderr
    );
    assert!(
        checked.stderr.ends_with("0 errors, 1 warning\n"),
        "{}",
        checked.stderr
    );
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
    let written = 1 + usize::from(prior_runtime != text(&dir.join("gen/cn_rt.ts")));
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
                r#"{"owner":"../../other/canoa.json","version":"1","files":[]}"#,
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

#[test]
fn fix_rechecks_nested_forms_and_is_idempotent() {
    let dir = project(
        "fix-rounds",
        &[
            ("canoa.json", r#"{"targets":{"ts":{"platform":"node"}}}"#),
            (
                "src/main.cn",
                "export fn main() { var x = 1, y = 2; print(x + y) }\n",
            ),
        ],
    );
    let fixed = canoa(&dir, &["fix"]);
    assert_eq!(fixed.status, Some(0), "{}", fixed.stderr);
    let result = text(&dir.join("src/main.cn"));
    assert!(!result.contains("var "), "{result}");
    assert!(!result.contains(", y"), "{result}");
    assert!(result.contains("const x"), "{result}");
    assert!(result.contains("const y"), "{result}");
    assert!(
        fixed.stderr.contains("fixes applied in 1 file"),
        "{}",
        fixed.stderr
    );
    assert_eq!(canoa(&dir, &["check"]).status, Some(0));
    let again = canoa(&dir, &["fix"]);
    assert_eq!(again.status, Some(0));
    assert_eq!(again.stderr, "0 fixes applied in 0 files\n");
    assert_eq!(text(&dir.join("src/main.cn")), result);
}

#[test]
fn a_fix_of_a_shorthand_field_keeps_the_field() {
    let source = "enum Color { Red, Blue }\nexport fn main() { print({ NaN, Red }) }\n";
    let dir = project(
        "fix-shorthand",
        &[
            ("canoa.json", r#"{"targets":{"ts":{"platform":"node"}}}"#),
            ("src/main.cn", source),
        ],
    );
    let fixed = canoa(&dir, &["fix"]);
    assert_eq!(fixed.status, Some(0), "{}", fixed.stderr);
    let result = text(&dir.join("src/main.cn"));
    assert!(
        result.contains("{ NaN: float.NaN, Red: Color.Red }"),
        "{result}"
    );
}

#[test]
fn fix_respects_operands_and_reports_the_last_check_as_json() {
    let dir = project(
        "fix-files",
        &[
            ("canoa.json", r#"{"targets":{"ts":{"platform":"node"}}}"#),
            ("src/main.cn", "export fn main() { var x = 1; print(x) }\n"),
            (
                "src/util.canoa",
                "export fn value(): int { var x = 2; return x }\n",
            ),
        ],
    );
    let before = text(&dir.join("src/main.cn"));
    let fixed = canoa(
        &dir.join("src"),
        &[
            "fix",
            "--message-format=json",
            "--timings",
            "--",
            "util.canoa",
            "util.canoa",
        ],
    );
    assert_eq!(fixed.status, Some(1), "{}", fixed.stdout);
    assert!(fixed.stderr.is_empty());
    assert!(!text(&dir.join("src/util.canoa")).contains("var "));
    assert_eq!(text(&dir.join("src/main.cn")), before);
    assert!(fixed.stdout.contains("\"command\":\"fix\""));
    assert!(fixed.stdout.contains("\"written\":1"));
    assert!(
        !fixed
            .stdout
            .lines()
            .filter(|line| line.contains("\"severity\":\"error\""))
            .any(|line| line.contains("src/util.canoa")),
        "{}",
        fixed.stdout
    );
    for operand in ["../canoa.json", "missing.cn", "../../outside.cn"] {
        let invalid = canoa(&dir.join("src"), &["fix", operand]);
        assert_eq!(invalid.status, Some(2), "{}", invalid.stderr);
    }
    assert_eq!(text(&dir.join("src/main.cn")), before);
}

#[test]
fn fix_leaves_unsafe_suggestions_unchanged() {
    let source = "export fn main() { for (value of xs) {} }\n";
    let dir = project(
        "fix-unsafe",
        &[
            ("canoa.json", r#"{"targets":{"ts":{"platform":"node"}}}"#),
            ("src/main.cn", source),
        ],
    );
    let fixed = canoa(&dir, &["fix"]);
    assert_eq!(fixed.status, Some(1));
    assert_eq!(text(&dir.join("src/main.cn")), source);
    assert!(fixed.stderr.contains("0 fixes applied in 0 files"));
}

/// The fix of `T | null` gives `T?`, and the place can be optional already.
#[test]
fn fix_of_an_optional_field_or_parameter_with_null_leaves_one_question_mark() {
    let dir = project(
        "fix-nested-optional",
        &[
            ("canoa.json", r#"{"targets":{"ts":{"platform":"node"}}}"#),
            (
                "src/main.cn",
                "export type A = { a?: string | null, b?: int | undefined, c: int?? }\nexport fn f(x?: int | null): (int | null)? { return x }\n",
            ),
        ],
    );
    let fixed = canoa(&dir, &["fix"]);
    assert_eq!(
        text(&dir.join("src/main.cn")),
        "export type A = { a?: string, b?: int, c: int? }\nexport fn f(x?: int): (int?) { return x }\n",
        "{}",
        fixed.stderr
    );
}

/// A fix of a declaration that the parser could not read, or that removes a name that the code uses, can lose code.
#[test]
fn fix_deletes_no_code_that_a_repair_needs() {
    let config = r#"{"targets":{"ts":{"platform":"node"}}}"#;
    let kept = [
        (
            "late-declaration",
            "export fn f(): int {\n  return n\n  let n = 0\n  n += 1\n}\n",
        ),
        (
            "late-function",
            "export fn f(n: int): int {\n  return g()\n  fn g(): int { return n }\n}\n",
        ),
        (
            "statement-end",
            "fn g(xs: int[]) {\n  for (const x of xs) {\n    break found = x\n    print(x)\n  }\n}\n",
        ),
        ("unclosed-head", "fn g(a: bool) {\n  if (a\n  print(1)\n}\n"),
        (
            "unclosed-type",
            "type User = { name: string\n  age: int\ntype Other = { id: int }\n",
        ),
        (
            "exit-place",
            "fn g(xs: int[]) {\n  const ys = [1, -return 2]\n  print(xs)\n  print(ys)\n}\n",
        ),
        (
            "arm",
            "enum E { A, B }\nfn h(e: E): int {\n  return match (e) {\n    x = 1\n    .A => 1,\n    .B => 2,\n  }\n}\n",
        ),
    ];
    for (name, source) in kept {
        let dir = project(
            &format!("fix-keeps-{name}"),
            &[("canoa.json", config), ("src/main.cn", source)],
        );
        assert_eq!(canoa(&dir, &["fix"]).status, Some(1), "{name}");
        assert_eq!(text(&dir.join("src/main.cn")), source, "{name}");
    }
    // The other declarations of the file are still fixed.
    let dir = project(
        "fix-other-item",
        &[
            ("canoa.json", config),
            (
                "src/main.cn",
                "fn a() { print(1 2) }\nexport fn main() { if (1 === 1) { print(1) } }\n",
            ),
        ],
    );
    canoa(&dir, &["fix"]);
    assert!(text(&dir.join("src/main.cn")).contains("if (1 == 1)"));
}

#[test]
fn scalar_diagnostic_fixes_preserve_utf8_and_leave_manual_renames() {
    let config = r#"{"targets":{"ts":{"platform":"node"}}}"#;
    let cases = [
        ("lone-cr", "// maçã\rexport fn main() {}\n"),
        ("control", "export fn main() { print(\"maçã\u{7}\") }\n"),
        (
            "direction",
            "export fn main() { print(\"maçã\u{202e}\") }\n",
        ),
        ("space", "export fn main() { print(\u{a0}1) }\n"),
        ("body", "export fn value(): int => 1\n"),
        ("loop", "export fn main() { loop { break } }\n"),
        ("annotation", "export const value = 40 + 2\n"),
    ];
    for (name, source) in cases {
        let dir = project(
            &format!("scalar-fix-{name}"),
            &[("canoa.json", config), ("src/main.cn", source)],
        );
        if name == "control" {
            let checked = canoa(&dir, &["check", "--message-format=json"]);
            let start = source.find('\u{7}').unwrap();
            assert_eq!(checked.status, Some(1));
            assert!(checked.stdout.contains("\"code\":\"CN1003\""));
            assert!(
                checked.stdout.contains(&format!(
                    "\"span\":{{\"start\":{start},\"end\":{}}}",
                    start + 1
                )),
                "{}",
                checked.stdout
            );
        }
        let fixed = canoa(&dir, &["fix"]);
        assert_eq!(fixed.status, Some(0), "{name}: {}", fixed.stderr);
        let result = text(&dir.join("src/main.cn"));
        assert_ne!(result, source, "{name}");
        assert_eq!(canoa(&dir, &["check"]).status, Some(0), "{name}");
        assert_eq!(canoa(&dir, &["fix"]).status, Some(0), "{name}");
        assert_eq!(text(&dir.join("src/main.cn")), result, "{name}");
    }
    let source = "export fn worker() {}\n";
    let dir = project(
        "scalar-fix-manual-rename",
        &[("canoa.json", config), ("src/main.cn", source)],
    );
    assert_eq!(canoa(&dir, &["fix"]).status, Some(1));
    assert_eq!(text(&dir.join("src/main.cn")), source);
}

#[test]
fn fmt_check_is_read_only_and_formatting_is_syntax_only() {
    let source = "export fn main(){print( 1 );}\n";
    let dir = project(
        "format",
        &[
            ("canoa.json", r#"{"targets":{"ts":{"platform":"node"}}}"#),
            ("src/main.cn", source),
            ("src/other.canoa", "fn f( ) {missing(  )}\n"),
            ("src/broken.cn", "fn {"),
        ],
    );
    let check = canoa(
        &dir,
        &["fmt", "--check", "--message-format=json", "src/main.cn"],
    );
    assert_eq!(check.status, Some(1), "{}", check.stdout);
    assert!(check.stderr.is_empty());
    assert!(check.stdout.contains("would reformat src/main.cn"));
    assert!(check.stdout.contains("\"written\":0"));
    assert_eq!(text(&dir.join("src/main.cn")), source);
    let formatted = canoa(
        &dir.join("src"),
        &["fmt", "--timings", "main.cn", "other.canoa"],
    );
    assert_eq!(formatted.status, Some(0), "{}", formatted.stderr);
    assert!(formatted.stderr.contains("2 files formatted"));
    assert_eq!(
        text(&dir.join("src/main.cn")),
        "export fn main() {\n  print(1)\n}\n"
    );
    let checked = canoa(&dir, &["fmt", "--check", "src/main.cn"]);
    assert_eq!(checked.status, Some(0), "{}", checked.stderr);
    let broken = canoa(&dir, &["fmt"]);
    assert_eq!(broken.status, Some(1), "{}", broken.stderr);
    assert_eq!(text(&dir.join("src/broken.cn")), "fn {");
    assert_eq!(canoa(&dir, &["fmt", "canoa.json"]).status, Some(2));
}

#[test]
fn formatter_preserves_the_valid_corpus_and_is_idempotent() {
    use canoa_project::Workspace;
    use std::sync::Arc;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let sources = canoa_host::find_sources(&[root.join("tests"), root.join("examples")]).unwrap();
    let check_cases = root.join("tests/check");
    let mut checked = 0;
    let mut failures = Vec::new();
    for path in sources.files {
        let original = match read_text(&path) {
            // The conformance runner verifies these invalid-source expectations.
            Err(canoa_host::HostError::NotUtf8 { .. }) if path.starts_with(&check_cases) => {
                continue;
            }
            other => other.unwrap().unwrap(),
        };
        let mut workspace = Workspace::new(1);
        let file = workspace.set_text("src/sample.cn", original.clone());
        let snapshot = workspace.snapshot();
        let parse = snapshot.parse(file).unwrap();
        if parse.has_errors() {
            continue;
        }
        checked += 1;
        let formatted = canoa_fmt::format(&original, &parse).unwrap();
        workspace.set_text("src/sample.cn", Arc::from(formatted.as_str()));
        let reparsed = workspace.snapshot().parse(file).unwrap();
        let mut token_lists = Vec::new();
        let mut shapes = Vec::new();
        for (text, parse) in [(original.as_ref(), &parse), (formatted.as_str(), &reparsed)] {
            token_lists.push(
                (0..parse.tokens.len())
                    .filter_map(|token| {
                        let span = parse.tokens.span(token);
                        let token = &text[span.start as usize..span.end as usize];
                        if matches!(token, "," | ";")
                            || token.chars().all(|c| c.is_whitespace() || c == '\u{feff}')
                        {
                            return None;
                        }
                        Some(
                            token
                                .replace("\r\n", "\n")
                                .split('\n')
                                .map(str::trim_end)
                                .collect::<Vec<_>>()
                                .join("\n"),
                        )
                    })
                    .collect::<Vec<_>>(),
            );
            shapes.push(
                parse
                    .tree
                    .nodes
                    .iter()
                    .filter(|node| {
                        !(node.token_start..node.token_end).all(|token| {
                            let span = parse.tokens.span(token);
                            text[span.start as usize..span.end as usize]
                                .chars()
                                .all(|c| c == ';' || c.is_whitespace())
                        })
                    })
                    .map(|node| node.kind)
                    .collect::<Vec<_>>(),
            );
        }
        if reparsed.has_errors()
            || token_lists[0] != token_lists[1]
            || shapes[0] != shapes[1]
            || canoa_fmt::format(&formatted, &reparsed).as_deref() != Some(formatted.as_str())
        {
            failures.push(format!(
                "{}\n{formatted}\nerrors: {:?}\ntokens equal: {}; shapes equal: {}",
                path.display(),
                reparsed.errors,
                token_lists[0] == token_lists[1],
                shapes[0] == shapes[1]
            ));
        }
    }
    assert!(checked >= 150, "only {checked} valid files checked");
    assert!(
        failures.is_empty(),
        "{} failures of {checked} valid files:\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}

/// Reset only the files that setup can create in these dedicated test folders.
fn init_project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = project(name, &[]);
    let mut remove: Vec<Box<str>> = ["canoa.json", "build.rs", "src/lib.rs"]
        .into_iter()
        .map(Into::into)
        .collect();
    for source in [
        "src",
        "src/main/canoa",
        "Sources/AppCore/canoa",
        "Sources/ALibrary/canoa",
    ] {
        for module in ["main", "greet"] {
            for extension in ["cn", "canoa"] {
                remove.push(format!("{source}/{module}.{extension}").into());
            }
        }
    }
    let result = apply(
        &dir,
        &WritePlan {
            write: Vec::new(),
            remove,
            fresh: Vec::new(),
            tool_folder: true,
            manifest: Manifest::default(),
        },
    );
    assert!(result.errors.is_empty(), "{:?}", result.errors);
    project(name, files)
}

#[test]
fn init_cargo_preserves_existing_files_and_detects_it_before_node() {
    let cargo = "[package]\nname = \"existing\"\nversion = \"0.1.0\"\n";
    let build = "fn main() { /* user build */ }\n";
    let lib = "pub fn user_code() {}\n";
    let dir = init_project(
        "init-cargo",
        &[
            ("Cargo.toml", cargo),
            ("package.json", "{}\n"),
            ("build.rs", build),
            ("src/lib.rs", lib),
        ],
    );
    let out = canoa(&dir, &["init"]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    assert!(text(&dir.join("canoa.json")).contains("\"rust\""));
    assert_eq!(text(&dir.join("Cargo.toml")), cargo);
    assert_eq!(text(&dir.join("build.rs")), build);
    assert_eq!(text(&dir.join("src/lib.rs")), lib);
    assert!(!canoa_host::path_exists(&dir.join("src/greet.cn")).unwrap());
    assert!(out.stdout.contains("[profile.release]"));
    assert!(out.stdout.contains("include!(concat!"));
    assert!(
        out.stdout
            .contains("npm install --save-dev --save-exact canoa@0.1.1")
    );
    assert!(out.stderr.contains("Skipped existing build.rs"));
    let manifest = text(&dir.join("canoa.json"));
    let again = canoa(&dir, &["init"]);
    assert_eq!(again.status, Some(2));
    assert!(again.stderr.contains("canoa.json already exists here."));
    assert_eq!(text(&dir.join("canoa.json")), manifest);
}

#[test]
fn init_creates_missing_cargo_hooks_and_starters_with_the_requested_extension() {
    let dir = init_project(
        "init-empty-cargo",
        &[(
            "Cargo.toml",
            "[package]\nname=\"host\"\nversion=\"0.1.0\"\n",
        )],
    );
    let out = canoa(
        &dir,
        &["init", "--ext=canoa", "--message-format=json", "--timings"],
    );
    assert_eq!(out.status, Some(0), "{}", out.stdout);
    assert!(out.stderr.is_empty());
    assert!(out.stdout.contains("\"command\":\"init\""));
    assert!(out.stdout.contains("\"written\":5"));
    assert!(
        out.stdout
            .lines()
            .all(|line| line.starts_with('{') && line.ends_with('}'))
    );
    assert!(text(&dir.join("build.rs")).contains("CANOA_BINARY"));
    assert!(text(&dir.join("src/lib.rs")).contains("/canoa/cn_root.rs"));
    assert!(text(&dir.join("src/main.canoa")).contains("./greet"));
    let checked = canoa(&dir, &["check"]);
    assert_eq!(checked.status, Some(0), "{}", checked.stderr);
    let built = canoa(
        &dir,
        &["build", "--target", "rust", "--out-dir", "generated"],
    );
    assert_eq!(built.status, Some(0), "{}", built.stderr);
}

#[test]
fn init_selects_swift_library_targets_and_gradle_platforms() {
    let swift = init_project(
        "init-swift",
        &[
            ("Package.swift", "// user package\n"),
            ("Sources/0Executable/main.swift", "print(1)\n"),
            ("Sources/ALibrary/file.swift", "// library\n"),
            ("Sources/AppCore/file.swift", "// another library\n"),
        ],
    );
    let out = canoa(&swift, &["init"]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    let manifest = text(&swift.join("canoa.json"));
    assert!(manifest.contains("Sources/ALibrary/canoa"));
    assert!(manifest.contains("\"module\": \"ALibrary\""));
    assert!(out.stdout.contains("exclude: [\"canoa\"]"));
    for (name, build, platform, package) in [
        (
            "init-gradle-jvm",
            "group = \"com.example.core\"\n",
            "jvm",
            "com.example.core",
        ),
        (
            "init-gradle-android",
            "plugins { id(\"com.android.application\") }\ngroup = \"dev.app\"\n",
            "android",
            "dev.app",
        ),
        ("when", "plugins {}\n", "jvm", "dev.example.when_app"),
    ] {
        let dir = init_project(name, &[("build.gradle.kts", build)]);
        let out = canoa(&dir, &["init"]);
        assert_eq!(out.status, Some(0), "{}", out.stderr);
        let manifest = text(&dir.join("canoa.json"));
        assert!(
            manifest.contains(&format!("\"platform\": \"{platform}\"")),
            "{manifest}"
        );
        assert!(manifest.contains(package), "{manifest}");
        assert!(manifest.contains("src/main/canoa"));
        assert_eq!(text(&dir.join("build.gradle.kts")), build);
        assert!(out.stdout.contains("ExecOperations"));
        assert!(out.stdout.contains(if platform == "android" {
            "addGeneratedSourceDirectory"
        } else {
            "kotlin.srcDir"
        }));
    }
}

#[test]
fn init_vite_selects_the_source_config_in_a_typescript_solution() {
    let solution = "{\"files\":[],\"references\":[{\"path\":\"./tsconfig.node.json\"},{\"path\":\"./tsconfig.app.json\"}]}\n";
    let config = "// Existing Vite configuration.\n";
    let dir = init_project(
        "init-vite",
        &[
            (
                "package.json",
                "{\"devDependencies\":{\"canoa\":\"0.1.0\"}}\n",
            ),
            ("vite.config.ts", config),
            ("tsconfig.json", solution),
            ("tsconfig.node.json", "{\"include\":[\"vite.config.ts\"]}"),
            ("tsconfig.app.json", "{\"include\":[\"src\"],}"),
            ("src/main.ts", "// user source\n"),
        ],
    );
    let out = canoa(&dir, &["init"]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    assert!(text(&dir.join("canoa.json")).contains("browser"));
    assert!(out.stdout.contains("tsconfig.app.json:\n"));
    assert!(
        out.stdout
            .contains("\"extends\": \"./.canoa/tsconfig.json\"")
    );
    assert!(out.stdout.contains("worker: { plugins: () => [canoa()"));
    assert!(!out.stdout.contains("npm install --save-dev"));
    assert_eq!(text(&dir.join("vite.config.ts")), config);
    assert_eq!(text(&dir.join("tsconfig.json")), solution);
    assert!(!canoa_host::path_exists(&dir.join("src/greet.cn")).unwrap());
}

#[test]
fn init_node_reports_missing_source_configs_and_rejects_bad_inputs_without_writes() {
    let dir = init_project(
        "init-node",
        &[
            ("package.json", "{}\n"),
            (
                "tsconfig.json",
                "{\"files\":[],\"references\":[{\"path\":\"tsconfig.node.json\"}]}",
            ),
            ("tsconfig.node.json", "{\"include\":[\"build\"]}"),
        ],
    );
    let out = canoa(&dir, &["init"]);
    assert_eq!(out.status, Some(0), "{}", out.stderr);
    assert!(text(&dir.join("canoa.json")).contains("node"));
    assert!(
        out.stdout
            .contains("No referenced configuration includes `src`")
    );
    assert!(out.stdout.contains("canoa build && node src/entry.ts"));
    for args in [
        &["init", "--ext", "txt"][..],
        &["init", "extra"][..],
        &["init", "--ext=cn", "--ext=canoa"][..],
    ] {
        assert_eq!(canoa(&dir, args).status, Some(2));
    }
    let missing = init_project("init-no-host", &[]);
    assert_eq!(canoa(&missing, &["init"]).status, Some(2));
    assert!(!canoa_host::path_exists(&missing.join("canoa.json")).unwrap());
    let invalid = init_project(
        "init-invalid-host",
        &[("package.json", "{}"), ("tsconfig.json", "{broken}")],
    );
    assert_eq!(canoa(&invalid, &["init"]).status, Some(2));
    assert!(!canoa_host::path_exists(&invalid.join("canoa.json")).unwrap());
    assert!(!canoa_host::path_exists(&invalid.join("src/greet.cn")).unwrap());
}

#[test]
fn run_usage_and_project_failures_use_stderr_in_json_mode() {
    let directory = project(
        "run-no-project",
        &[("src/library.cn", "export fn value(): int { return 1 }")],
    );
    for arguments in [
        vec!["run", "--message-format=json", "--target=invalid"],
        vec!["run", "--message-format=json"],
    ] {
        let out = canoa(&directory, &arguments);
        assert_eq!(out.status, Some(2), "{}", out.stderr);
        assert!(out.stdout.is_empty(), "{}", out.stdout);
        assert!(
            out.stderr.contains("\"type\":\"failure\""),
            "{}",
            out.stderr
        );
        assert!(out.stderr.contains("\"command\":\"run\""), "{}", out.stderr);
    }
    let help = canoa(&directory, &["run", "--help"]);
    assert_eq!(help.status, Some(0));
    assert!(help.stdout.contains("-- <args>..."));
}

#[test]
fn run_checks_source_errors_before_reporting_a_missing_entry() {
    let directory = project(
        "run-invalid-library",
        &[
            (
                "canoa.json",
                r#"{"src":"src","targets":{"ts":{"platform":"node"}}}"#,
            ),
            (
                "src/library.cn",
                "export fn value(): int { return missing }",
            ),
        ],
    );
    let out = canoa(&directory, &["run", "--message-format=json"]);
    assert_eq!(out.status, Some(1), "{}", out.stderr);
    assert!(out.stdout.is_empty());
    assert!(out.stderr.contains("CN2003"), "{}", out.stderr);
    assert!(!out.stderr.contains("no-entry"), "{}", out.stderr);
    let directory = project(
        "run-valid-library",
        &[
            (
                "canoa.json",
                r#"{"src":"src","targets":{"ts":{"platform":"node"}}}"#,
            ),
            ("src/library.cn", "export fn value(): int { return 1 }"),
        ],
    );
    let out = canoa(&directory, &["run", "--message-format=json"]);
    assert_eq!(out.status, Some(2), "{}", out.stderr);
    assert!(out.stdout.is_empty());
    assert!(out.stderr.contains("no-entry"), "{}", out.stderr);
}

#[test]
fn init_writes_exact_canonical_sources_for_both_extensions() {
    for extension in ["cn", "canoa"] {
        let dir = init_project(
            &format!("canonical-init-{extension}"),
            &[("package.json", "{\"private\":true,\"type\":\"module\"}\n")],
        );
        let initialized = canoa(&dir, &["init", "--ext", extension]);
        assert_eq!(initialized.status, Some(0), "{}", initialized.stderr);
        assert_eq!(
            text(&dir.join(format!("src/main.{extension}"))),
            include_str!("../src/templates/main.cn.txt")
        );
        assert_eq!(
            text(&dir.join(format!("src/greet.{extension}"))),
            include_str!("../src/templates/greet.cn.txt")
        );
        assert!(!initialized.stderr.contains("M1 scalar"));
        let checked = canoa(&dir, &["check", "--message-format", "json"]);
        assert_eq!(
            checked.status,
            Some(0),
            "{}{}",
            checked.stdout,
            checked.stderr
        );
        let built = canoa(
            &dir,
            &[
                "build",
                "--target",
                "ts",
                "--out-dir",
                "generated",
                "--message-format",
                "json",
            ],
        );
        assert_eq!(built.status, Some(0), "{}{}", built.stdout, built.stderr);
    }
}

#[test]
fn new_library_uses_canonical_source_without_reading_a_project() {
    let parent = project(&format!("new-library-{}", std::process::id()), &[]);
    let destination = parent.join(format!("9 Café {}", std::process::id()));
    let requested = destination.to_str().unwrap();
    let out = canoa(
        &parent,
        &[
            "new",
            requested,
            "--template",
            "library",
            "--ext",
            "canoa",
            "--message-format",
            "json",
        ],
    );
    assert_eq!(out.status, Some(0), "{}{}", out.stdout, out.stderr);
    assert!(out.stderr.is_empty(), "{}", out.stderr);
    assert!(
        out.stdout
            .lines()
            .last()
            .unwrap()
            .contains("\"command\":\"new\",\"exit\":0")
    );
    assert!(out.stdout.lines().last().unwrap().contains("\"written\":4"));
    assert_eq!(
        text(&destination.join("src/greet.canoa")),
        include_str!("../src/templates/greet.cn.txt")
    );
    assert!(!canoa_host::path_exists(&destination.join("src/main.canoa")).unwrap());
    assert!(!canoa_host::path_exists(&destination.join(".canoa-manifest.json")).unwrap());
    let package = text(&destination.join("package.json"));
    assert!(package.contains("app-9-Caf-"), "{package}");
    assert!(
        package.contains(concat!("\"canoa\": \"", env!("CARGO_PKG_VERSION"), "\"")),
        "{package}"
    );
    let before: Vec<_> = [
        "canoa.json",
        "package.json",
        ".gitignore",
        "src/greet.canoa",
    ]
    .into_iter()
    .map(|file| (file, text(&destination.join(file))))
    .collect();
    let repeat = canoa(&parent, &["new", requested, "--template", "library"]);
    assert_eq!(repeat.status, Some(2));
    assert!(
        repeat.stderr.contains("is not empty. Choose a new folder."),
        "{}",
        repeat.stderr
    );
    for (file, expected) in before {
        assert_eq!(text(&destination.join(file)), expected);
    }
}

#[test]
fn new_usage_errors_do_not_create_the_destination() {
    let parent = project(&format!("new-usage-{}", std::process::id()), &[]);
    let destination = parent.join("must-not-exist");
    for arguments in [
        vec!["new", destination.to_str().unwrap()],
        vec![
            "new",
            destination.to_str().unwrap(),
            "--template",
            "library",
            "--ios",
        ],
        vec![
            "new",
            destination.to_str().unwrap(),
            "--template",
            "swift",
            "--android",
        ],
        vec![
            "new",
            destination.to_str().unwrap(),
            "--template",
            "unknown",
        ],
    ] {
        let out = canoa(&parent, &arguments);
        assert_eq!(
            out.status,
            Some(2),
            "{arguments:?}: {}{}",
            out.stdout,
            out.stderr
        );
        assert!(!canoa_host::path_exists(&destination).unwrap());
    }
}

/// The hand-written files stay in the project, so the modules of an `out` folder reach back to them.
#[test]
fn an_output_folder_imports_the_hand_written_files() {
    let source = "import { twice } from \"ts:./lib.ts\"\nextern fn device(): string\n\
                  extern fn half(n: int): int from \"./half\"\n\
                  export fn main() {\n  const n: int = twice(2)\n  print(device() + `${n}${half(n)}`)\n}\n";
    let dir = project(
        "host-out",
        &[
            (
                "canoa.json",
                "{ \"src\": \"src\", \"targets\": { \"ts\": { \"platform\": \"node\", \"out\": \"dist\" } } }",
            ),
            ("src/main.cn", source),
            (
                "src/half.ts",
                "export function half(n: number): number { return n / 2; }\n",
            ),
        ],
    );
    let host = |folder: &str| {
        text(&dir.join(folder).join("src/main.cn.ts"))
            .lines()
            .filter(|line| {
                ["lib.ts", "host.ts", "half.ts"]
                    .iter()
                    .any(|file| line.contains(file))
            })
            .map(|line| line.split('"').nth(1).unwrap_or_default().to_string())
            .collect::<Vec<_>>()
    };
    let built = canoa(&dir, &["build"]);
    assert_eq!(built.status, Some(0), "{}", built.stdout);
    assert_eq!(
        host("dist"),
        ["../../src/lib.ts", "../../src/host.ts", "../../src/half.ts"]
    );
    let built = canoa(&dir, &["build", "--target", "ts", "--out-dir", "."]);
    assert_eq!(built.status, Some(0), "{}", built.stdout);
    assert_eq!(host("."), ["./lib.ts", "./host.ts", "./half.ts"]);
}
