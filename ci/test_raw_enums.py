#!/usr/bin/env python3
"""Compile native consumers of generated raw-value enum APIs on selected targets."""
import argparse
import json
import os
from pathlib import Path
import shutil
import tempfile

from test_examples import run


RUST = '''include!("cn_root.rs");
fn main() {
    use canoa::model::{State, Code, Single};
    assert!(State::Draft.raw() == "draft");
    assert!(State::from("done") == Some(State::Done));
    assert!(State::from("e\\u{301}").is_none());
    assert!(State::from("é") == Some(State::Unicode));
    let mut all = State::all();
    all[0] = State::Done;
    assert!(State::all()[0] == State::Draft && all[0] == State::Done);
    assert!(Code::Missing.raw() == -1 && Code::Ready.raw() == 42);
    assert!(Code::from(42) == Some(Code::Ready) && Code::from(43).is_none());
    assert!(Code::all().len() == 3 && Single::all()[0] == Single::Only);
    println!("native raw enums");
}
'''
SWIFT = '''import Foundation
@main struct NativeEntry {
    static func main() {
        assert(State.draft.rawValue == "draft")
        assert(State(rawValue: "done") == .done)
        assert(State(rawValue: "e\\u{301}") == nil)
        assert(State(rawValue: "é") == .unicode)
        var all = State.allCases
        all[0] = .done
        assert(State.allCases[0] == .draft && all[0] == .done)
        assert(Code.missing.rawValue == -1 && Code.ready.rawValue == 42)
        assert(Code(rawValue: 42) == .ready && Code(rawValue: 43) == nil)
        assert(Code.allCases.count == 3 && Single.allCases[0] == .only)
        print("native raw enums")
    }
}
'''
KOTLIN = '''import example.model.State
import example.model.Code
import example.model.Single
fun main() {
    check(State.Draft.raw == "draft")
    check(State.from("done") == State.Done)
    check(State.from("e\\u0301") == null)
    check(State.from("é") == State.Unicode)
    val all = State.all
    all[0] = State.Done
    check(State.all[0] == State.Draft && all[0] == State.Done)
    check(Code.Missing.raw == -1L && Code.Ready.raw == 42L)
    check(Code.from(42L) == Code.Ready && Code.from(43L) == null)
    check(Code.all.size == 3 && Single.all[0] == Single.Only)
    println("native raw enums")
}
'''
TS = '''import type { State, Code, Single } from "./src/model.canoa.ts";
const state: State = "draft";
const code: Code = 42;
const single: Single = "only";
// @ts-expect-error Variant names are not raw-value enum values.
const invalidName: State = "Draft";
// @ts-expect-error Unlisted raw numbers are not enum values.
const invalidCode: Code = 43;
void invalidName; void invalidCode;
if (state !== "draft" || code !== 42 || single !== "only") throw new Error("raw values");
console.log("native raw enums");
'''


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--target", action="append", choices=("rust", "ts", "swift", "kotlin"))
    parser.add_argument("--kotlin-lib", type=Path)
    parser.add_argument("--tsc", type=Path)
    options = parser.parse_args()
    targets = list(dict.fromkeys(options.target or ("rust", "ts", "swift", "kotlin")))
    if "kotlin" in targets and options.kotlin_lib is None:
        parser.error("--target kotlin requires --kotlin-lib")
    root = Path(__file__).resolve().parents[1]
    binary = options.binary.resolve()
    tsc = options.tsc or root / "tests/conformance/node_modules/tsc-newest/bin/tsc"
    tools = {"rust": "rustc", "ts": "node", "swift": "swiftc", "kotlin": "java"}
    for target in targets:
        executable = shutil.which(tools[target])
        if executable is None:
            parser.error(f"{tools[target]} is not on PATH")
        tools[target] = executable
    with tempfile.TemporaryDirectory(prefix="canoa-raw-native-") as temporary:
        project = Path(temporary)
        (project / "src").mkdir()
        shutil.copyfile(root / "tests/conformance/run/types/enum-raw/model.canoa", project / "src/model.canoa")
        (project / "canoa.json").write_text(json.dumps({"src": "src", "targets": {
            "ts": {"platform": "node"}, "rust": {}, "swift": {"module": "Native"},
            "kotlin": {"package": "example", "platform": "jvm"}}}), encoding="utf-8")
        for target in targets:
            output = project / target
            run([binary, "build", "--target", target, "--out-dir", output], project)
            if target == "rust":
                entry = output / "entry.rs"
                entry.write_text(RUST, encoding="utf-8")
                program = output / ("native.exe" if os.name == "nt" else "native")
                run([tools[target], "--edition=2024", "-D", "warnings", entry, "-o", program], output)
                actual = run([program], output)
            elif target == "swift":
                (output / "Entry.swift").write_text(SWIFT, encoding="utf-8")
                program = output / "native"
                run([tools[target], "-parse-as-library", "-swift-version", "6", "-warnings-as-errors",
                     *sorted(output.glob("*.swift")), "-o", program], output)
                actual = run([program], output)
            elif target == "ts":
                entry = output / "entry.ts"
                entry.write_text(TS, encoding="utf-8")
                run([tools[target], tsc, "--strict", "--noEmit", "--skipLibCheck", "--target", "es2025",
                     "--module", "nodenext", "--moduleResolution", "nodenext", "--allowImportingTsExtensions", entry], output)
                actual = run([tools[target], entry], output)
            else:
                (output / "Entry.kt").write_text(KOTLIN, encoding="utf-8")
                library = options.kotlin_lib.resolve()
                jars = []
                for name in ("kotlin-stdlib", "kotlinx-coroutines-core-jvm"):
                    found = sorted(library.glob(f"{name}-[0-9]*.jar"))
                    if not found and (library / f"{name}.jar").is_file():
                        found = [library / f"{name}.jar"]
                    assert found, f"missing {name} in {library}"
                    jars.append(str(found[0]))
                classes = output / "classes"
                run([tools[target], "--enable-native-access=ALL-UNNAMED", "-cp", str(library / "*"),
                     "org.jetbrains.kotlin.cli.jvm.K2JVMCompiler", "-no-stdlib", "-no-reflect", "-Werror",
                     "-language-version", "2.2", "-api-version", "2.2", "-jvm-target", "21",
                     "-cp", os.pathsep.join(jars), "-d", classes, *sorted(output.glob("*.kt"))], output)
                actual = run([tools[target], "-cp", str(classes) + os.pathsep + os.pathsep.join(jars), "EntryKt"], output)
            assert actual == "native raw enums\n", (target, actual)
            print(f"{target}: native raw enum API passed")


if __name__ == "__main__":
    main()
