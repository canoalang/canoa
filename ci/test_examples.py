#!/usr/bin/env python3
"""Check every example, emit four targets, and compare selected native runs."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile


def run(arguments, cwd):
    result = subprocess.run([str(value) for value in arguments], cwd=cwd,
                            capture_output=True, text=True, encoding="utf-8", timeout=180)
    if result.returncode:
        raise AssertionError(f"{' '.join(map(str, arguments))}\n{result.stdout}{result.stderr}")
    return result.stdout


def check_example(binary, example, native, tools, kotlin_lib):
    expected = (example / "expected.txt").read_text(encoding="utf-8")
    config = json.loads((example / "canoa.json").read_text(encoding="utf-8"))
    before = {path: path.read_bytes() for path in example.rglob("*") if path.is_file()}
    with tempfile.TemporaryDirectory(prefix=f"canoa-{example.name}-") as temporary:
        work = Path(temporary)
        project = work / "source"
        shutil.copytree(example, project, ignore=shutil.ignore_patterns(".canoa"))
        run([binary, "check"], project)
        run([binary, "fmt", "--check"], project)
        for target in ("ts", "rust", "swift", "kotlin"):
            output = work / target
            run([binary, "build", "--target", target, "--out-dir", output], project)
            if target not in native:
                continue
            if target == "rust":
                entry = output / "entry.rs"
                entry.write_text('include!("cn_root.rs");\nfn main() { std::process::exit(canoa::main::cn_main(std::env::args_os())); }\n', encoding="utf-8")
                program = output / ("example.exe" if os.name == "nt" else "example")
                run([tools[target], "--edition=2024", "-D", "warnings", entry, "-o", program], output)
                actual = run([program], output)
            elif target == "ts":
                entry = output / "entry.mjs"
                entry.write_text(f'import {{ cn_main }} from "./{config["src"]}/{config["main"]}.ts";\ncn_main();\n', encoding="utf-8")
                actual = run([tools[target], entry], output)
            elif target == "kotlin":
                jars = []
                for name in ("kotlin-compiler-embeddable", "kotlin-stdlib", "kotlin-script-runtime",
                             "kotlin-reflect", "kotlin-daemon-embeddable", "annotations",
                             "kotlinx-coroutines-core-jvm"):
                    matches = sorted(kotlin_lib.glob(f"{name}-[0-9]*.jar"))
                    if not matches:
                        matches = [path for path in (kotlin_lib / f"{name}.jar",
                                   kotlin_lib / f"{name.removesuffix('-embeddable')}.jar") if path.is_file()]
                    if not matches and name == "kotlin-compiler-embeddable":
                        matches = [kotlin_lib / "kotlin-compiler.jar"] if (kotlin_lib / "kotlin-compiler.jar").is_file() else []
                    assert matches, f"missing {name} in {kotlin_lib}"
                    jars.append(str(matches[0]))
                compiler = os.pathsep.join(jars)
                library = os.pathsep.join((jars[1], jars[5], jars[6]))
                entry = output / "Entry.kt"
                entry.write_text('fun main(args: Array<String>) { kotlin.system.exitProcess(example.main.cnMain(args)) }\n', encoding="utf-8")
                classes = output / "classes"
                run([tools[target], "--enable-native-access=ALL-UNNAMED", "-cp", compiler,
                     "org.jetbrains.kotlin.cli.jvm.K2JVMCompiler", "-no-stdlib", "-no-reflect",
                     "-language-version", "2.2", "-api-version", "2.2", "-Werror", "-jvm-target", "21",
                     "-cp", library, "-d", classes, *sorted(output.rglob("*.kt"))], output)
                actual = run([tools[target], "-cp", str(classes) + os.pathsep + library, "EntryKt"], output)
            else:
                entry = output / "entry.swift"
                entry.write_text('import Foundation\n@main struct ExampleEntry { static func main() async { exit(await cnMain([])) } }\n', encoding="utf-8")
                program = output / "example"
                run([tools[target], "-parse-as-library", "-swift-version", "6", "-warnings-as-errors",
                     *sorted(output.glob("*.swift")), "-o", program], output)
                actual = run([program], output)
            assert actual == expected, f"{example.name}/{target}: expected {expected!r}, got {actual!r}"
    assert {path: path.read_bytes() for path in example.rglob("*") if path.is_file()} == before
    print(f"{example.name}: check, format, four-target emission; native {', '.join(native)} passed")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--native", action="append", choices=("rust", "ts", "swift", "kotlin"),
                        help="native target to execute (repeatable; default rust)")
    parser.add_argument("--rustc", default=shutil.which("rustc"))
    parser.add_argument("--node", default=shutil.which("node"), help="Node.js with TypeScript stripping, or Bun")
    parser.add_argument("--swiftc", default=shutil.which("swiftc"))
    parser.add_argument("--java", default=shutil.which("java"))
    parser.add_argument("--kotlin-lib", type=Path, help="Gradle 9.8.1 lib folder with Kotlin compiler jars")
    options = parser.parse_args()
    native = list(dict.fromkeys(options.native or ["rust"]))
    tools = {"rust": options.rustc, "ts": options.node, "swift": options.swiftc, "kotlin": options.java}
    for target in native:
        if tools[target] is None:
            parser.error(f"native {target} tool is unavailable; supply its executable option")
        tools[target] = str(Path(tools[target]).absolute())
    if "kotlin" in native and options.kotlin_lib is None:
        parser.error("--native kotlin requires --kotlin-lib")
    root = Path(__file__).resolve().parents[1]
    examples = sorted(path.parent for path in (root / "examples").glob("*/expected.txt"))
    assert examples, "no example projects found"
    for example in examples:
        check_example(options.binary.resolve(), example, native, tools,
                      options.kotlin_lib.resolve() if options.kotlin_lib else None)


if __name__ == "__main__":
    main()
