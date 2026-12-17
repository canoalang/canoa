#!/usr/bin/env python3
"""Check untouched canonical starters, source tests and native host arguments offline."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile


def check_starter(binary, cargo, node, ecosystem, extension):
    with tempfile.TemporaryDirectory(prefix="canoa-starter-") as temporary:
        root = Path(temporary)
        marker = "Cargo.toml" if ecosystem == "cargo" else "package.json"
        original = ('[package]\nname="starter_smoke"\nversion="0.1.0"\nedition="2024"\n'
                    if ecosystem == "cargo" else '{"private":true,"type":"module"}\n')
        (root / marker).write_text(original, encoding="utf-8")
        marker_bytes = (root / marker).read_bytes()

        def run(*arguments):
            result = subprocess.run(arguments, cwd=root, capture_output=True, text=True, timeout=60)
            assert result.returncode == 0, result.stdout + result.stderr
            return result.stdout

        initialized = run(binary, "init", "--ext", extension, "--message-format", "json")
        messages = [json.loads(line) for line in initialized.splitlines()]
        assert messages[-1]["type"] == "summary" and messages[-1]["exit"] == 0
        instructions = "\n".join(message.get("message", "") for message in messages)
        assert (root / marker).read_bytes() == marker_bytes
        sources = {path: path.read_bytes() for path in (root / "src").glob(f"*.{extension}")}
        assert len(sources) == 2, sources
        templates = Path(__file__).resolve().parents[1] / "crates/canoa_cli/src/templates"
        assert (root / f"src/main.{extension}").read_bytes() == (templates / "main.cn.txt").read_bytes()
        assert (root / f"src/greet.{extension}").read_bytes() == (templates / "greet.cn.txt").read_bytes()
        target = "rust" if ecosystem == "cargo" else "ts"
        for arguments in (("check",), ("build", "--target", target, "--out-dir", "generated")):
            messages = [json.loads(line) for line in run(binary, *arguments, "--message-format", "json").splitlines()]
            assert messages[-1]["type"] == "summary" and messages[-1]["errors"] == 0
        before = {path: path.read_bytes() for path in root.rglob("*") if path.is_file()}
        repeated = subprocess.run([binary, "init", "--ext", extension, "--message-format", "json"],
                                  cwd=root, capture_output=True, text=True, timeout=30)
        assert repeated.returncode == 2, repeated.stdout + repeated.stderr
        assert {path: path.read_bytes() for path in root.rglob("*") if path.is_file()} == before
        tested = [json.loads(line) for line in run(
            binary, "test", "--target", target, "--message-format", "json").splitlines()]
        tests = [message for message in tested if message["type"] == "test"]
        assert [(test["name"], test["result"]) for test in tests] == [("greet says hello", "ok")], tested
        assert tested[-1]["type"] == "summary" and tested[-1]["exit"] == 0
        assert run(binary, "run", "--target", target, "--", "Scratch 😀") == "Hello, Scratch 😀!\n"
        if ecosystem == "node":
            assert f"main.{extension}.ts" in instructions and "cn_main" in instructions
            entry = root / "entry.mjs"
            entry.write_text(
                f'import {{ cn_main }} from "./generated/src/main.{extension}.ts";\n'
                f'import {{ greet }} from "./generated/src/greet.{extension}.ts";\n'
                'if (greet("Ann") !== "Hello, Ann!") throw new Error("native greeting");\n'
                'cn_main();\n', encoding="utf-8")
            assert run(node, entry) == "Hello, world!\n"
            assert run(node, entry, "Native 😀") == "Hello, Native 😀!\n"
        else:
            assert "canoa::main::cn_main(std::env::args_os())" in instructions
            # This is the host entry; the generated Canoa sources stay untouched.
            (root / "src/main.rs").write_text(
                'fn main() { assert_eq!(starter_smoke::canoa::greet::greet("Ann"), "Hello, Ann!"); '
                'std::process::exit(starter_smoke::canoa::main::cn_main(std::env::args_os())); }\n',
                encoding="utf-8")
            environment = dict(os.environ, CANOA_BINARY=str(binary), CARGO_TARGET_DIR=str(root / "target"),
                               RUSTFLAGS="-D warnings")
            environment.pop("CARGO_ENCODED_RUSTFLAGS", None)
            for arguments, expected in [([], "Hello, world!\n"), (["--", "Native 😀"], "Hello, Native 😀!\n")]:
                native = subprocess.run([cargo, "run", "--offline", "--quiet", *arguments], cwd=root, env=environment,
                                        capture_output=True, text=True, timeout=60)
                assert native.returncode == 0, native.stdout + native.stderr
                assert native.stdout == expected, repr(native.stdout)
        assert {path: path.read_bytes() for path in sources} == sources


def check_cargo(binary, cargo):
    with tempfile.TemporaryDirectory(prefix="canoa-init-smoke-") as temporary:
        root = Path(temporary)
        (root / "Cargo.toml").write_text(
            '[package]\nname="init_smoke"\nversion="0.1.0"\nedition="2024"\n',
            encoding="utf-8",
        )
        (root / "src").mkdir()
        (root / "src/main.cn").write_text(
            "export fn main() { print(42) }\n", encoding="utf-8"
        )
        initialized = subprocess.run(
            [str(binary), "init"], cwd=root, capture_output=True, text=True
        )
        assert initialized.returncode == 0, initialized.stdout + initialized.stderr
        assert not (root / "src/greet.cn").exists(), "nonempty sources must be kept"
        environment = os.environ.copy()
        environment.update(
            CANOA_BINARY=str(binary),
            CARGO_TARGET_DIR=str(root / "target"),
            RUSTFLAGS="-D warnings",
        )
        environment["PATH"] = str(cargo.parent) + os.pathsep + environment.get("PATH", "")
        environment.pop("CARGO_ENCODED_RUSTFLAGS", None)
        generated = []
        for mode in ("debug", "debug", "release"):
            arguments = [str(cargo), "build", "--offline"]
            if mode == "release":
                arguments.append("--release")
            built = subprocess.run(
                arguments, cwd=root, env=environment, capture_output=True, text=True
            )
            assert built.returncode == 0, built.stdout + built.stderr
            roots = list((root / "target" / mode / "build").glob("**/out/canoa/cn_root.rs"))
            assert len(roots) == 1, roots
            generated.append((roots[0], roots[0].stat().st_mtime_ns))
        assert generated[0] == generated[1], "unchanged generated files were rewritten"
        assert generated[0][0] != generated[2][0], "build modes shared an output folder"


def check_node(binary, node):
    with tempfile.TemporaryDirectory(prefix="canoa-node-preview-") as temporary:
        root = Path(temporary)
        package = '{"private":true,"type":"module"}\n'
        source = "export fn main() {\n  print(42)\n}\n"
        (root / "package.json").write_text(package, encoding="utf-8")
        (root / "src").mkdir()
        main = root / "src/main.cn"
        main.write_text(source, encoding="utf-8")

        def run(*args):
            result = subprocess.run(args, cwd=root, capture_output=True, text=True, timeout=30)
            assert result.returncode == 0, result.stdout + result.stderr
            return result.stdout

        run(binary, "init")
        assert main.read_text(encoding="utf-8") == source
        assert (root / "package.json").read_text(encoding="utf-8") == package
        assert not (root / "src/greet.cn").exists(), "existing sources must be kept"
        run(binary, "check")
        run(binary, "build", "--target", "ts", "--out-dir", "generated")
        output = run(node, "--input-type=module", "-e",
                     'import { cn_main } from "./generated/src/main.cn.ts"; cn_main()')
        assert output == "42\n", repr(output)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path, help="the built Canoa compiler")
    parser.add_argument("--cargo", type=Path, default=shutil.which("cargo"))
    parser.add_argument("--node", type=Path, default=shutil.which("node"))
    options = parser.parse_args()
    if options.cargo is None:
        parser.error("Cargo is not on PATH; pass --cargo")
    if options.node is None:
        parser.error("Node.js is not on PATH; pass --node")
    for ecosystem in ("node", "cargo"):
        for extension in ("cn", "canoa"):
            check_starter(options.binary.resolve(), options.cargo.absolute(), options.node.absolute(),
                          ecosystem, extension)
            print(f"Untouched {ecosystem} starter ({extension}): check, build, greet test and scratch/native arguments passed.")
    check_cargo(options.binary.resolve(), options.cargo.absolute())
    print("Cargo init hook: offline debug, repeated debug and release builds passed.")
    check_node(options.binary.resolve(), options.node.absolute())
    print("Node.js host integration: init, check, build and generated TypeScript execution passed.")


if __name__ == "__main__":
    main()
