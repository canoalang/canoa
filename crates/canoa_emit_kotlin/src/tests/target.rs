//! The target test, on with `CANOA_TARGET_TESTS=1`: kotlinc compiles the printed samples, a table of 1,285 `float`
//! values, the runtime and its native test (`runtime/test/RtTest.kt`) with the settings of TEST3, and the JVM runs
//! them. Each sample is a conformance case of TEST1: its own name space and its own start function, one runtime copy
//! and one entry that chooses the case by its first argument.
//!
//! - `CANOA_KOTLINC`: the compiler, called as kotlinc is (default `kotlinc`);
//! - `CANOA_KOTLIN_STDLIB`: `kotlin-stdlib.jar`, for `java`;
//! - `CANOA_KOTLIN_OUT`: the folder of the sources and classes (default: a folder in the temporary folder).

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "the target test writes files and runs kotlinc and java, as `canoa_host` does for a build"
)]

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use canoa_ir::{EmitOptions, FileIr, ItemKind, ModuleMeta, Vis};

use super::build::*;
use super::meta;
use super::samples::{End, SAMPLES};
use crate::names::package;
use crate::{HIDDEN, HTTP, JSON, LIST, PARTS, emit, project_files};

/// The settings of TEST3 for Kotlin.
const STRICT: [&str; 7] = [
    "-language-version",
    "2.2",
    "-api-version",
    "2.2",
    "-Werror",
    "-jvm-target",
    "21",
];

/// The runs of the native runtime test: the mode `trap <name>`, its first line of standard error and its status.
const TRAPS: [(&str, &str, i32); 18] = [
    ("overflow", "canoa: trap: integer overflow", 70),
    ("division", "canoa: trap: division by zero", 70),
    ("rem", "canoa: trap: division by zero", 70),
    ("exponent", "canoa: trap: negative exponent", 70),
    ("conversion", "canoa: trap: conversion out of range", 70),
    ("index", "canoa: trap: index out of range", 70),
    ("assert", "canoa: trap: assertion failed", 70),
    ("message", "canoa: trap: custom message", 70),
    ("status", "canoa: trap: conversion out of range", 70),
    ("negative", "canoa: trap: conversion out of range", 70),
    ("foreign", "canoa: trap: foreign exception", 70),
    ("limit", "java.lang.StackOverflowError", 70),
    ("array-index", "canoa: trap: index out of range", 70),
    ("array-filled-negative", "canoa: trap: invalid argument", 70),
    (
        "array-filled-limit",
        "java.lang.OutOfMemoryError: canoa: array size limit",
        70,
    ),
    (
        "array-limit",
        "java.lang.OutOfMemoryError: canoa: array size limit",
        70,
    ),
    ("exit", "", 3),
    ("big", "canoa: trap: late", 70),
];

/// What `check` of the native runtime test prints after its line for the text of floats: one line for each group of
/// checks.
const CHECKS: &str = "ok edges 432\nok indexes 15\nok arrays 15\nok array ranges 205\nok lists 16\nok filled arrays 14\nok strings 11\nok cells 10\nok printing 6\nok arguments 17\n";

/// One run of `java`, with what it must print and how it must end.
struct Job {
    main: &'static str,
    args: Vec<OsString>,
    stdout: String,
    /// The first line of standard error; empty for none.
    line: &'static str,
    status: i32,
    /// The run uses the runtime written for the platform `android` (TEST6).
    android: bool,
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().expect("a file in a folder")).expect("make the folder");
    std::fs::write(path, text).expect("write the file");
}

/// The program that prints the 1,285 values of the fixture of NUM5 as `float` literals, 100 in each function.
fn float_table() -> (Vec<FileIr>, String) {
    let values: Vec<(f64, &str)> = crate::float_text::tests::fixture().collect();
    let mut items: Vec<ItemKind> = values
        .chunks(100)
        .enumerate()
        .map(|(k, chunk)| {
            let stmts = chunk
                .iter()
                .map(|&(value, _)| print(float(value)))
                .collect();
            ItemKind::Fn(Body::default().func(&format!("part{k}"), Vis::Private, VOID, stmts))
        })
        .collect();
    let calls = (0..items.len())
        .map(|k| run(call(own(k), Vec::new(), VOID)))
        .collect();
    items.push(ItemKind::Fn(Body::default().func(
        "main",
        Vis::Export,
        VOID,
        calls,
    )));
    items.push(main_item(items.len() - 1, false));
    let stdout = values.iter().map(|(_, text)| format!("{text}\n")).collect();
    (vec![module("floats", items)], stdout)
}

#[test]
fn the_samples_compile_with_the_settings_of_test3_and_run_on_the_jvm() {
    if std::env::var("CANOA_TARGET_TESTS").as_deref() != Ok("1") {
        return;
    }
    let out = std::env::var_os("CANOA_KOTLIN_OUT").map_or_else(
        || std::env::temp_dir().join("canoa_emit_kotlin"),
        PathBuf::from,
    );
    let kotlinc = std::env::var_os("CANOA_KOTLINC").unwrap_or_else(|| "kotlinc".into());
    let stdlib = std::env::var_os("CANOA_KOTLIN_STDLIB")
        .expect("CANOA_KOTLIN_STDLIB names kotlin-stdlib.jar");
    let src = out.join("src");
    let classes = out.join("classes");
    if out.exists() {
        std::fs::remove_dir_all(&out).expect("clear the output folder");
    }

    // The cases: the samples, then the table of `float` values.
    let (floats, float_stdout) = float_table();
    let mut cases: Vec<(&str, Vec<FileIr>, String, End)> = SAMPLES
        .iter()
        .map(|sample| {
            (
                sample.name,
                (sample.modules)(),
                sample.stdout.to_owned(),
                sample.end,
            )
        })
        .collect();
    cases.push(("float_table", floats, float_stdout, End::Status(0)));

    let mut files = Vec::new();
    let mut metas: Vec<ModuleMeta> = Vec::new();
    let mut entries = Vec::new();
    for (name, modules, _, _) in &cases {
        let options = EmitOptions {
            namespace: Some((*name).into()),

            ..EmitOptions::default()
        };
        for ir in modules {
            let output = emit(ir, &options);
            for file in &output.files {
                let path = src.join(&*file.path);
                write(&path, &file.text);
                files.push(path);
            }
            if output.meta.has_main {
                entries.push((*name, format!("{}.cnMain", package(&ir.module, &options))));
            }
            metas.push(output.meta);
        }
    }
    // No sample uses `json`, `http`, `list` or `show`, whose behavior the conformance cases check; this build
    // still compiles them, and the native test checks the list classes.
    metas.push(meta(JSON | HTTP | LIST | HIDDEN));
    let needs = metas.iter().fold(0, |all, meta| all | meta.needs.0);
    assert_eq!(
        needs,
        PARTS.iter().fold(0, |all, (_, bit)| all | bit),
        "the build has every part of the runtime"
    );
    for file in project_files(&metas, &EmitOptions::default()) {
        let path = src.join(&*file.path);
        write(&path, &file.text);
        files.push(path);
    }
    // The entry of the conformance build (TEST1): the first argument chooses the case.
    let mut entry = String::from("package cnrun\n\nimport kotlin.system.exitProcess\n");
    entry.push_str("\nfun main(args: Array<String>) {\n    val rest = args.copyOfRange(1, args.size)\n    val status = when (args[0]) {\n");
    for (name, function) in &entries {
        entry.push_str(&format!("        \"{name}\" -> {function}(rest)\n"));
    }
    entry.push_str("        else -> 2\n    }\n    exitProcess(status)\n}\n");
    let entry_path = src.join("cnrun/CnRun.kt");
    write(&entry_path, &entry);
    files.push(entry_path);
    let runtime_test = Path::new(env!("CARGO_MANIFEST_DIR")).join("runtime/test");
    files.push(runtime_test.join("RtTest.kt"));

    let compile = Command::new(&kotlinc)
        .args(STRICT)
        .arg("-d")
        .arg(&classes)
        .args(&files)
        .output()
        .expect("run kotlinc");
    assert!(
        compile.status.success(),
        "kotlinc failed:\n{}{}",
        String::from_utf8_lossy(&compile.stdout),
        String::from_utf8_lossy(&compile.stderr)
    );
    // The forced run of TEST6: the runtime written for the platform `android`, with the native runtime test, so the
    // exact digits of `cnShortestDigits` run on the JVM too.
    let android = out.join("android");
    let android_options = EmitOptions {
        platform: Some(canoa_base::Platform::Android),
        ..EmitOptions::default()
    };
    let mut android_files = vec![runtime_test.join("RtTest.kt")];
    for file in project_files(&metas, &android_options) {
        let path = android.join("src").join(&*file.path);
        write(&path, &file.text);
        android_files.push(path);
    }
    let compile = Command::new(&kotlinc)
        .args(STRICT)
        .arg("-d")
        .arg(android.join("classes"))
        .args(&android_files)
        .output()
        .expect("run kotlinc");
    assert!(
        compile.status.success(),
        "kotlinc failed for android:\n{}{}",
        String::from_utf8_lossy(&compile.stdout),
        String::from_utf8_lossy(&compile.stderr)
    );

    // The runs: each case, the checks of the native runtime test, and each of its traps.
    let mut jobs: Vec<Job> = cases
        .iter()
        .map(|(name, _, stdout, end)| {
            let (status, line) = match *end {
                End::Status(status) => (status, ""),
                End::Trap(line) => (70, line),
            };
            Job {
                main: "cnrun.CnRunKt",
                args: vec![(*name).into()],
                stdout: stdout.clone(),
                line,
                status,
                android: false,
            }
        })
        .collect();
    jobs.extend([false, true].map(|android| Job {
        main: "cnrttest.RtTestKt",
        args: vec![
            "check".into(),
            runtime_test.join("floattext.txt").into(),
            runtime_test.join("edges.txt").into(),
        ],
        stdout: format!("ok float text 1285 with exact digits {android}\n{CHECKS}"),
        line: "",
        status: 0,
        android,
    }));
    jobs.extend(TRAPS.iter().map(|&(mode, line, status)| Job {
        main: "cnrttest.RtTestKt",
        args: vec!["trap".into(), mode.into()],
        stdout: if mode == "big" {
            format!("before\n{}\nafter\n", "x".repeat(70_000))
        } else {
            "before\n".into()
        },
        line,
        status,
        android: false,
    }));

    let classpath =
        std::env::join_paths([classes.as_os_str(), stdlib.as_os_str()]).expect("a class path");
    let android_classes = android.join("classes");
    let android_classpath = std::env::join_paths([android_classes.as_os_str(), stdlib.as_os_str()])
        .expect("a class path");
    let next = AtomicUsize::new(0);
    let failures = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                while let Some(job) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let output = Command::new("java")
                        .arg("-cp")
                        .arg(if job.android { &android_classpath } else { &classpath })
                        .arg(job.main)
                        .args(&job.args)
                        .output()
                        .expect("run java");
                    let stdout = String::from_utf8_lossy(&output.stdout);
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    let line = stderr.lines().next().unwrap_or_default();
                    if stdout != job.stdout || output.status.code() != Some(job.status) || line != job.line {
                        let failure = format!(
                            "{} {:?}: status {:?}, first line of stderr {line:?}, {} bytes of stdout:\n{}",
                            job.main,
                            job.args,
                            output.status.code(),
                            stdout.len(),
                            stdout.chars().take(2000).collect::<String>()
                        );
                        failures.lock().expect("no run panics").push(failure);
                    }
                }
            });
        }
    });
    let failures = failures.into_inner().expect("no run panics");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
