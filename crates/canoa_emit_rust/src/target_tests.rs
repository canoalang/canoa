//! The test that runs rustc with the settings of TEST3: edition 2024, `#![forbid(unsafe_code)]` and `-D warnings`.
//! It runs only with `CANOA_TARGET_TESTS=1`, so that `cargo test` passes without the target toolchain, and writes
//! under `CANOA_TARGET_OUT` (default: the temporary folder).
// spec gap: section 19, rule 2 of the architecture lets only `canoa_host` touch files and processes, and names no
// exception for the tests that compile the output of a printer; these tests are not shipped.
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use canoa_ir::{EmitOptions, FileIr};

use crate::tests::{CASES, buffer, buffer_stdout};
use crate::{emit, project_files};

/// The folder of one target test, empty; `None` when the target tests are off.
fn out_dir(name: &str) -> Option<PathBuf> {
    if std::env::var("CANOA_TARGET_TESTS").as_deref() != Ok("1") {
        return None;
    }
    let base = std::env::var_os("CANOA_TARGET_OUT").map_or_else(
        || std::env::temp_dir().join("canoa_emit_rust"),
        PathBuf::from,
    );
    let dir = base.join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("the folder of a target test");
    Some(dir)
}

fn write(dir: &Path, path: &str, text: &str) {
    let path = dir.join(path);
    fs::create_dir_all(path.parent().expect("a folder")).expect("the folder of a file");
    fs::write(&path, text).expect("write a file");
}

fn rustc(main: &Path, program: &Path, flags: &[&str]) {
    let output = Command::new("rustc")
        .args(["--edition", "2024", "--crate-type", "bin", "-D", "warnings"])
        .args(flags)
        .arg(main)
        .arg("-o")
        .arg(program)
        .output()
        .expect("rustc runs");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "rustc {flags:?} failed:\n{stderr}");
}

fn run(program: &Path, case: &str) -> Output {
    Command::new(program)
        .arg(case)
        .output()
        .expect("the program runs")
}

fn first_line(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .lines()
        .next()
        .unwrap_or("")
        .to_owned()
}

/// Names the first line that differs.
fn assert_text(actual: &[u8], expected: &str, what: &str) {
    let actual = String::from_utf8_lossy(actual);
    if actual != expected {
        let line = actual
            .lines()
            .zip(expected.lines())
            .position(|(a, e)| a != e);
        let line = line.unwrap_or_else(|| actual.lines().count().min(expected.lines().count()));
        let got = actual.lines().nth(line).unwrap_or("<end>");
        let want = expected.lines().nth(line).unwrap_or("<end>");
        panic!("{what}: line {} is `{got}`, expected `{want}`", line + 1);
    }
}

/// Every case of `tests::CASES` and the buffer program in one crate, each in its own name space, with the root file
/// of `project_files`, one runtime, and one entry that chooses the case by its first argument (TEST1). Two builds,
/// each runs every case: a debug build with overflow checks, and an optimized build that aborts on a panic, so the
/// panic hook ends the program (`execution.md`, section 5.5).
#[test]
fn every_case_compiles_and_runs() {
    let Some(dir) = out_dir("cases") else { return };
    let src = dir.join("src");
    let mut programs: Vec<(&str, Vec<FileIr>)> = CASES
        .iter()
        .map(|case| (case.name, (case.modules)()))
        .collect();
    programs.push(("buffer", vec![buffer()]));
    let mut entry = String::from(
        "#![forbid(unsafe_code)]\n#![deny(warnings)]\n\ninclude!(\"cn_root.rs\");\n\nfn main() {\n    \
         let mut args: Vec<std::ffi::OsString> = std::env::args_os().collect();\n    \
         let case = if args.len() > 1 { args.remove(1) } else { std::ffi::OsString::new() };\n    \
         let status = match case.to_str() {\n",
    );
    let mut root = String::from(
        "#[allow(dead_code, unused_variables, unused_assignments, unreachable_code, bindings_with_variant_name, non_snake_case, non_camel_case_types, non_upper_case_globals)]\n#[forbid(unsafe_code)]\npub mod canoa {\n    pub mod cn_rt { include!(\"cn_rt.rs\"); }\n    pub fn cn_isolate() { cn_rt::isolate() }\n",
    );
    for (i, (name, modules)) in programs.iter().enumerate() {
        let namespace = format!("c{i:02}");
        let start = "cn_main";
        let options = EmitOptions {
            namespace: Some(namespace.clone().into()),
            ..EmitOptions::default()
        };
        let mut metas = Vec::new();
        for ir in modules {
            let output = emit(ir, &options);
            for file in &output.files {
                write(&src, &file.path, &file.text);
            }
            metas.push(output.meta);
        }
        for file in project_files(&metas, &options) {
            // The part `task` of a name space needs `tokio`, which plain rustc lacks; the conformance build compiles it.
            let text = if &*file.path == "cn_rt.rs" {
                crate::RUNTIME
            } else {
                &file.text
            };
            write(&src, &file.path, text);
        }
        root += &format!("    pub mod {namespace} {{ include!(\"{namespace}/cn_root.rs\"); }}\n");
        let module = modules[0].module.replace('-', "_").replace('/', "::");
        entry +=
            &format!("        Some(\"{name}\") => canoa::{namespace}::{module}::{start}(args),\n");
    }
    entry += "        _ => 2,\n    };\n    std::process::exit(status)\n}\n";
    write(&src, "main.rs", &entry);
    root += "}\n";
    write(&src, "cn_root.rs", &root);

    let builds = [
        (
            dir.join("cases_debug"),
            ["-C", "overflow-checks=on"].as_slice(),
        ),
        (
            dir.join("cases_abort"),
            ["-C", "opt-level=2", "-C", "panic=abort"].as_slice(),
        ),
    ];
    let main = src.join("main.rs");
    std::thread::scope(|scope| {
        for (program, flags) in &builds {
            let main = &main;
            scope.spawn(move || rustc(main, program, flags));
        }
    });
    for (program, _) in &builds {
        for case in CASES {
            let what = format!("{} ({})", case.name, program.display());
            let output = run(program, case.name);
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert_text(&output.stdout, case.stdout, &what);
            assert_eq!(
                output.status.code(),
                Some(case.status),
                "the status of {what}; standard error: {stderr}"
            );
            assert_eq!(
                first_line(&output.stderr),
                case.stderr,
                "the first line of standard error of {what}"
            );
        }
        // More than 65,536 bytes of lines, then one line longer than the buffer (STR7).
        let output = run(program, "buffer");
        assert_text(&output.stdout, &buffer_stdout(), "buffer");
        assert_eq!(output.status.code(), Some(0));
        assert!(output.stderr.is_empty());
    }
}

/// The current-test context must survive both unwind and abort panic strategies.
#[test]
fn test_runtime_flushes_protocol_before_unwind_and_abort() {
    let Some(dir) = out_dir("test-protocol") else {
        return;
    };
    write(&dir, "cn_rt.rs", crate::RUNTIME);
    write(
        &dir,
        "main.rs",
        r#"#![forbid(unsafe_code)]
#[allow(dead_code)] mod cn_rt { include!("cn_rt.rs"); }
fn direct() { cn_rt::fail_test("first\nsecond", 9); }
fn trapped() { cn_rt::trap("helper failed") }
fn last() { assert!(cn_rt::args().is_empty()); assert!(cn_rt::test_check(true)); assert!(!cn_rt::test_check(false)); }
fn main() { std::process::exit(cn_rt::cn_test_run(std::env::args_os(), &[
cn_rt::CnTest{name:"direct",file:"a.cn",line:1,run:direct},
cn_rt::CnTest{name:"trapped",file:"a.cn",line:2,run:trapped},
cn_rt::CnTest{name:"last",file:"a.cn",line:3,run:last}])); }
"#,
    );
    for flags in [
        &["-C", "panic=unwind"][..],
        &["-C", "panic=abort", "-O"][..],
    ] {
        let program = dir.join("test-runtime");
        rustc(&dir.join("main.rs"), &program, flags);
        let output = Command::new(&program).output().unwrap();
        assert_eq!(output.status.code(), Some(70));
        assert_text(
            &output.stdout,
            "FAILED direct: first\\nsecond at a.cn:9\nFAILED trapped: trap: helper failed at a.cn:2\n",
            "test trap",
        );
        assert_eq!(first_line(&output.stderr), "canoa: trap: helper failed");
        let output = run(&program, "last");
        assert_eq!(output.status.code(), Some(0));
        assert_text(&output.stdout, "ok last\n", "test selector");
        let output = run(&program, "missing");
        assert_eq!(output.status.code(), Some(2));
        assert_text(
            &output.stderr,
            "canoa: unknown test missing\n",
            "unknown selector",
        );
    }
}
