#!/usr/bin/env python3
"""Smoke-test the Cargo hook and the documented Node.js preview, offline.

The source uses the implemented scalar language. The canonical setup starters
also use later language features and are covered as scaffolding by CLI tests.
"""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile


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
    check_cargo(options.binary.resolve(), options.cargo.absolute())
    print("Cargo init hook: offline debug, repeated debug and release builds passed.")
    check_node(options.binary.resolve(), options.node.absolute())
    print("Node.js M1 preview: init, check, build and generated TypeScript execution passed.")


if __name__ == "__main__":
    main()
