//! The tests that run swiftc, with the settings of TEST3: `-swift-version 6 -warnings-as-errors`, with and without
//! `-default-isolation MainActor`. They run only with `CANOA_TARGET_TESTS=1`, so that `cargo test` passes on a
//! machine with no Swift toolchain, and write under `CANOA_TARGET_OUT` (default: the temporary folder).
// spec gap: section 19, rule 2 of the architecture lets only `canoa_host` touch files and processes, and names no
// exception for the tests that compile the output of a printer; these tests are not shipped.
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use canoa_ir::EmitOptions;

use crate::tests::CASES;
use crate::{emit, project_files};

/// The folder of one target test, empty; `None` when the target tests are off.
fn out_dir(name: &str) -> Option<PathBuf> {
    if std::env::var("CANOA_TARGET_TESTS").as_deref() != Ok("1") {
        return None;
    }
    let base = std::env::var_os("CANOA_TARGET_OUT").map_or_else(
        || std::env::temp_dir().join("canoa_emit_swift"),
        PathBuf::from,
    );
    let dir = base.join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("the folder of a target test");
    Some(dir)
}

fn swiftc(files: &[PathBuf], out: &Path, main_actor: bool) {
    let mut command = Command::new("swiftc");
    command.args(["-swift-version", "6", "-warnings-as-errors"]);
    if main_actor {
        command.args(["-default-isolation", "MainActor"]);
    }
    let output = command
        .args(files)
        .arg("-o")
        .arg(out)
        .output()
        .expect("swiftc runs");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "swiftc (main actor: {main_actor}) failed:\n{stderr}"
    );
}

fn run(program: &Path, args: &[&str], stdin: Option<&Path>) -> Output {
    let mut command = Command::new(program);
    command.args(args);
    if let Some(path) = stdin {
        command.stdin(fs::File::open(path).expect("the input file"));
    }
    command.output().expect("the program runs")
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

/// Every case of `tests::CASES` in one Swift module, each in its own name space, with one runtime and one entry
/// that chooses the case by its first argument (TEST1). Two builds; each runs every case.
#[test]
fn every_case_compiles_and_runs() {
    let Some(dir) = out_dir("cases") else { return };
    let mut files = Vec::new();
    let mut entry = String::from(
        "import Foundation\n\nlet cnCaseArgs = [CommandLine.arguments[0]] + CommandLine.arguments.dropFirst(2)\n\
         switch CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : \"\" {\n",
    );
    for (i, case) in CASES.iter().enumerate() {
        let start = format!("c{i:02}_cnMain");
        let options = EmitOptions {
            namespace: Some(format!("c{i:02}").into()),
            ..EmitOptions::default()
        };
        for file in emit(&(case.ir)(), &options)
            .files
            .into_iter()
            .chain(project_files(&[], &options))
        {
            let path = dir.join(&*file.path);
            fs::write(&path, file.text).expect("write a Swift file");
            if !files.contains(&path) {
                files.push(path);
            }
        }
        entry.push_str(&format!(
            "case \"{}\": exit(await {start}(cnCaseArgs))\n",
            case.name
        ));
    }
    entry.push_str("default: exit(2)\n}\n");
    let main = dir.join("main.swift");
    fs::write(&main, entry).expect("write the entry");
    files.push(main);

    let builds = [
        (false, dir.join("cases")),
        (true, dir.join("cases_main_actor")),
    ];
    std::thread::scope(|scope| {
        for (main_actor, program) in &builds {
            let files = &files;
            scope.spawn(move || swiftc(files, program, *main_actor));
        }
    });
    for (main_actor, program) in &builds {
        for case in CASES {
            let what = format!("{} (main actor: {main_actor})", case.name);
            let output = run(program, &[case.name], None);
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
    }
}

/// The kind of trap of a case of `int_edges.txt` (ERR2).
fn trap_kind(words: &[&str]) -> &'static str {
    match words[0] {
        "a.div" | "a.rem" => "division by zero",
        "a.pow" if words[2].starts_with('-') => "negative exponent",
        "a.add" | "a.sub" | "a.mul" | "a.pow" => "integer overflow",
        "a.floor" | "a.ceil" | "a.trunc" | "a.round" => "conversion out of range",
        "idx.add" | "idx.mul" | "idx.cadd" | "idx.cmul" => "index out of range",
        op => panic!("no case of `{op}` traps"),
    }
}

/// A run that writes `stdout`, then traps with `line` and ends with 70: the flush comes before the trap line.
fn assert_trap(program: &Path, args: &[&str], stdout: &str, line: &str) {
    let output = run(program, args, None);
    assert_text(&output.stdout, stdout, &format!("{args:?}"));
    assert_eq!(
        first_line(&output.stderr),
        format!("canoa: trap: {line}"),
        "{args:?}"
    );
    assert_eq!(output.status.code(), Some(70), "{args:?}");
}

/// `runtime/test/main.swift` with the runtime: the text of floats, the checked operations at their edges, each
/// trap line with its status, the flush, the exit status, strings, the writer and the float functions.
#[test]
fn the_runtime_passes_its_native_tests() {
    let Some(dir) = out_dir("runtime") else {
        return;
    };
    let runtime = Path::new(env!("CARGO_MANIFEST_DIR")).join("runtime");
    let program = dir.join("rt_test");
    swiftc(
        &[runtime.join("cn_rt.swift"), runtime.join("test/main.swift")],
        &program,
        false,
    );

    for main_actor in [false, true] {
        let array_program = if main_actor {
            dir.join("rt_test_main_actor")
        } else {
            program.clone()
        };
        if main_actor {
            swiftc(
                &[runtime.join("cn_rt.swift"), runtime.join("test/main.swift")],
                &array_program,
                true,
            );
        }
        let ranges = run(&array_program, &["array-ranges"], None);
        assert_eq!(ranges.status.code(), Some(0), "{:?}", ranges);
        assert_text(&ranges.stdout, "ok array ranges\n", "array ranges");
        let arrays = run(&array_program, &["arrays"], None);
        assert_eq!(arrays.status.code(), Some(0), "{:?}", arrays);
        assert_text(
            &arrays.stdout,
            "1,2,3,4\n1\n4\n4\n1\n-1\n-1\n-1\n-1\n-1\n1,2,3\n1 2\n-1\n5\n",
            "arrays",
        );
        assert_trap(
            &array_program,
            &["array-place"],
            "before\nindex\nvalue\n",
            "index out of range",
        );
        for count in ["-1", "-9007199254740991"] {
            assert_trap(
                &array_program,
                &["array-filled-negative", count],
                "before\n",
                "invalid argument",
            );
        }
        for scene in ["array-limit", "array-filled-limit"] {
            let limit = run(&array_program, &[scene], None);
            assert!(!limit.status.success());
            assert_text(&limit.stdout, "before\n", "array limit flush");
            let stderr = String::from_utf8_lossy(&limit.stderr);
            assert!(stderr.contains("canoa: limit:"), "{stderr}");
            assert!(!stderr.contains("canoa: trap:"), "{stderr}");
        }

        for index in ["-1", "1", "9007199254740991"] {
            assert_trap(
                &array_program,
                &["array-index", index],
                "before\n",
                "index out of range",
            );
        }
    }

    let floats = runtime.join("test/float_text.txt");
    let expected = fs::read_to_string(&floats).expect("the float fixture");
    assert_text(
        &run(&program, &["floats"], Some(&floats)).stdout,
        &expected,
        "float text",
    );

    let edges = fs::read_to_string(runtime.join("test/int_edges.txt")).expect("the edge fixture");
    let (traps, plain): (Vec<&str>, Vec<&str>) =
        edges.lines().partition(|line| line.ends_with("=> trap"));
    let plain = plain.join("\n") + "\n";
    let input = dir.join("edges.txt");
    fs::write(&input, &plain).expect("write the edges that do not trap");
    assert_text(
        &run(&program, &["edges"], Some(&input)).stdout,
        &plain,
        "edges",
    );
    for line in traps {
        let case = line.split(" =>").next().unwrap_or(line);
        let words: Vec<&str> = case.split(" #").next().unwrap_or(case).split(' ').collect();
        let mut args = vec!["trap"];
        args.extend(&words);
        assert_trap(&program, &args, "before\n", trap_kind(&words));
    }

    assert_trap(&program, &["message"], "before\n", "the message");
    assert_trap(&program, &["assert"], "before\n", "assertion failed");
    assert_trap(
        &program,
        &["int-in"],
        "before\n9007199254740991\n",
        "conversion out of range",
    );
    assert_trap(
        &program,
        &["end", "256"],
        "before\n",
        "conversion out of range",
    );
    assert_trap(
        &program,
        &["end", "-1"],
        "before\n",
        "conversion out of range",
    );
    for status in ["0", "3", "255"] {
        let output = run(&program, &["end", status], None);
        assert_text(&output.stdout, "before\n", "end");
        assert_eq!(
            output.status.code().map(|code| code.to_string()).as_deref(),
            Some(status)
        );
        assert!(output.stderr.is_empty());
    }

    // Without the start function a trap is a native failure, and `print` writes through with no buffer.
    let output = run(&program, &["no-start"], None);
    assert_text(&output.stdout, "before\n", "no-start");
    assert_ne!(output.status.code(), Some(70));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("canoa: trap: outside the start function")
    );
    // A native failure under the start function: the handler flushes and ends with 70; Swift wrote its own text.
    let output = run(&program, &["native"], None);
    assert_text(&output.stdout, "before\n", "native");
    assert_eq!(output.status.code(), Some(70));
    assert!(String::from_utf8_lossy(&output.stderr).contains("Index out of range"));

    let mut big = String::new();
    for i in 0..2_000 {
        big.push_str(&format!("{i}{}\n", "-".repeat(95)));
    }
    big.push_str(&"x".repeat(70_000));
    big.push_str("\nend\n");
    let output = run(&program, &["big"], None);
    assert_eq!(output.stdout.len(), big.len());
    assert_text(&output.stdout, &big, "big");

    // STR5: equal scalars, and the order of the UTF-8 bytes, which is the order of `str` in Rust.
    let pairs = [
        ("", ""),
        ("", "a"),
        ("a", "b"),
        ("ab", "abc"),
        ("Z", "a"),
        ("\u{E9}", "e\u{301}"),
        ("e\u{301}", "e\u{301}"),
        ("\u{FF5E}", "\u{1F600}"),
        ("\u{1F600}", "\u{1F600}"),
        ("a\u{0}", "a"),
        ("\u{7F}", "\u{80}"),
    ];
    let mut expected: String = pairs
        .iter()
        .map(|(a, b)| format!("{} {}\n", a == b, a.cmp(b) as i8))
        .collect();
    // Long strings: two with their own storage, canonically equal ones with other scalars, one value with itself.
    expected.push_str("true false true\n");
    assert_text(
        &run(&program, &["strings"], None).stdout,
        &expected,
        "strings",
    );

    let text = "abcd\u{1F600}-42-9223372036854775808184467440737095516150";
    let expected = format!("{text}!\n{text}\n10000 true\n{text}!\n");
    assert_text(
        &run(&program, &["writer"], None).stdout,
        &expected,
        "writer",
    );

    let expected =
        "1.4142135623730951\nNaN\nNaN\nNaN\n1\nInfinity\nNaN\n1e+21\n3\n-2\n0\n0\n2\n-1\n";
    assert_text(&run(&program, &["float"], None).stdout, expected, "float");
}

#[test]
fn test_runtime_flushes_protocol_before_traps_in_both_isolation_modes() {
    let Some(dir) = out_dir("test-protocol") else {
        return;
    };
    let entry = dir.join("main.swift");
    fs::write(
        &entry,
        r#"import Foundation
let tests = [
    CnTestCase(file: "a.cn", name: "direct", line: 1, run: { cnFailTest("first\nsecond", 9) }),
    CnTestCase(file: "a.cn", name: "trapped", line: 2, run: { cnTrap("helper failed") }),
    CnTestCase(file: "a.cn", name: "fatal", line: 4, run: { cnPrint { $0.write("before fatal") }; fatalError("foreign fatal") }),
    CnTestCase(file: "a.cn", name: "last", line: 3, run: { assert(cnArgs.isEmpty); assert(cnTestCheck(true)); assert(!cnTestCheck(false)) })
]
exit(await cnTestRun(CommandLine.arguments, tests))
"#,
    )
    .unwrap();
    let runtime = Path::new(env!("CARGO_MANIFEST_DIR")).join("runtime/cn_rt.swift");
    for main_actor in [false, true] {
        let program = dir.join("test-runtime");
        swiftc(&[runtime.clone(), entry.clone()], &program, main_actor);
        let output = run(&program, &[], None);
        assert_eq!(output.status.code(), Some(70));
        assert_text(
            &output.stdout,
            "FAILED direct: first\\nsecond at a.cn:9\nFAILED trapped: trap: helper failed at a.cn:2\n",
            "test trap",
        );
        assert_eq!(first_line(&output.stderr), "canoa: trap: helper failed");
        let output = run(&program, &["last"], None);
        assert_eq!(output.status.code(), Some(0));
        assert_text(&output.stdout, "ok last\n", "test selector");
        let fatal = run(&program, &["fatal"], None);
        assert_eq!(fatal.status.code(), Some(70));
        assert_text(
            &fatal.stdout,
            "before fatal\nFAILED fatal: trap: foreign exception at a.cn:4\n",
            "terminating native failure",
        );
        let output = run(&program, &["missing"], None);
        assert_eq!(output.status.code(), Some(2));
        assert_text(
            &output.stderr,
            "canoa: unknown test missing\n",
            "unknown selector",
        );
    }
}

/// A program may declare the names that `targets/swift.md`, section 3.4, calls not reserved, and the runtime never
/// takes them. The conformance cases do not show this, because the runner writes a prefix before every name.
#[test]
fn the_runtime_ignores_the_names_of_the_program() {
    let Some(dir) = out_dir("program-names") else {
        return;
    };
    let entry = dir.join("main.swift");
    fs::write(
        &entry,
        "import Foundation\nprint(cnSlice([1, 2, 3, 4], -2, 4), cnStrSlice(\"hello\", -3, 5))\n",
    )
    .unwrap();
    let mut names = String::new();
    for name in ["min", "max"] {
        names += &format!("nonisolated public func {name}(_ a: Int, _ b: Int) -> Int {{ -100 }}\n");
    }
    for name in ["type", "unsafeBitCast", "withExtendedLifetime"] {
        names += &format!("nonisolated public func {name}(_ a: Int) -> Int {{ -100 }}\n");
    }
    for name in [
        "Range",
        "Slice",
        "MemoryLayout",
        "StaticString",
        "StrideThrough",
        "BinaryInteger",
        "FixedWidthInteger",
        "SignedInteger",
        "Copyable",
        "UnsafeMutableRawPointer",
    ] {
        names +=
            &format!("nonisolated public struct {name}: Sendable {{ public var from: Int }}\n");
    }
    let program_names = dir.join("names.swift");
    fs::write(&program_names, names).unwrap();
    let runtime = Path::new(env!("CARGO_MANIFEST_DIR")).join("runtime/cn_rt.swift");
    let program = dir.join("program-names");
    swiftc(&[runtime, program_names, entry], &program, false);
    let output = run(&program, &[], None);
    assert_text(&output.stdout, "[3, 4] llo\n", "slices");
}

#[test]
fn test_restart_selectors_distinguish_canonically_equivalent_names() {
    let Some(dir) = out_dir("test-unicode-selectors") else {
        return;
    };
    let entry = dir.join("main.swift");
    fs::write(
        &entry,
        r#"import Foundation
var counter = 0
let tests = [
    CnTestCase(file: "a.cn", name: "é", line: 1, run: { counter = 1 }),
    CnTestCase(file: "a.cn", name: "trap between names", line: 2, run: { cnTrap("middle") }),
    CnTestCase(file: "a.cn", name: "e\u{301}", line: 3, run: { assert(counter == 0) }),
    CnTestCase(file: "a.cn", name: "last", line: 4, run: { assert(counter == 0) })
]
exit(await cnTestRun(CommandLine.arguments, tests))
"#,
    )
    .unwrap();
    let runtime = Path::new(env!("CARGO_MANIFEST_DIR")).join("runtime/cn_rt.swift");
    for main_actor in [false, true] {
        let program = dir.join("unicode-selectors");
        swiftc(&[runtime.clone(), entry.clone()], &program, main_actor);
        let initial = run(&program, &[], None);
        assert_eq!(initial.status.code(), Some(70));
        assert_text(
            &initial.stdout,
            "ok é\nFAILED trap between names: trap: middle at a.cn:2\n",
            "initial process",
        );
        let restarted = run(&program, &["e\u{301}"], None);
        assert_eq!(restarted.status.code(), Some(0));
        assert_text(
            &restarted.stdout,
            "ok e\u{301}\nok last\n",
            "scalar-exact restart selector",
        );
        assert!(restarted.stderr.is_empty());
    }
}

#[test]
fn deeply_nested_array_signatures_compile() {
    let Some(dir) = out_dir("deep-array-signature") else {
        return;
    };
    let output = emit(
        &crate::tests::deep_array_signature(),
        &EmitOptions::default(),
    );
    let source = dir.join("deep.swift");
    fs::write(&source, &output.files[0].text).unwrap();
    let entry = dir.join("main.swift");
    fs::write(&entry, "print(deepSignature([]))\n").unwrap();
    for main_actor in [false, true] {
        let program = dir.join("deep-array");
        swiftc(&[source.clone(), entry.clone()], &program, main_actor);
        let output = run(&program, &[], None);
        assert!(output.status.success());
        assert_text(&output.stdout, "false\n", "deep array signature");
    }
}
