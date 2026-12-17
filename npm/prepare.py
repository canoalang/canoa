#!/usr/bin/env python3
"""Prepare private local npm packages from explicitly supplied native binaries."""
import argparse
import json
from pathlib import Path
import re
import shutil
import platform as host_platform
import subprocess
import sys

ROOT = Path(__file__).resolve().parent
PLATFORMS = {f"{system}-{arch}" for system in ("linux", "darwin", "win32")
             for arch in ("x64", "arm64")}


def prepare(destination, version, binaries):
    if not re.fullmatch(r"\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?", version):
        raise ValueError("version must be an exact semantic version")
    selected = {}
    for item in binaries:
        platform, separator, filename = item.partition("=")
        if not separator or platform not in PLATFORMS or platform in selected:
            raise ValueError(f"invalid or duplicate platform assignment: {item}")
        binary = Path(filename).resolve(strict=True)
        if not binary.is_file():
            raise ValueError(f"not a binary file: {binary}")
        selected[platform] = binary
    if not selected:
        raise ValueError("at least one native binary is required")
    system = {"linux": "linux", "darwin": "darwin", "win32": "win32"}.get(sys.platform)
    arch = {"x86_64": "x64", "AMD64": "x64", "arm64": "arm64", "aarch64": "arm64"}.get(host_platform.machine())
    native = selected.get(f"{system}-{arch}")
    if native:
        result = subprocess.run([str(native), "--version"], capture_output=True, text=True, timeout=10)
        if result.returncode != 0 or result.stdout.strip() != f"canoa {version}":
            raise ValueError(f"native executable version does not match package version {version}")
    destination.mkdir(parents=True, exist_ok=False)
    main = destination / "canoa"
    shutil.copytree(ROOT / "canoa", main, ignore=shutil.ignore_patterns("node_modules", "lib"))
    metadata = json.loads((main / "package.json").read_text())
    metadata.pop("devDependencies", None)
    metadata["version"] = version
    metadata["optionalDependencies"] = {f"@canoa/cli-{platform}": version for platform in sorted(selected)}
    (main / "package.json").write_text(json.dumps(metadata, indent=2) + "\n")
    # Checked-in assets are verified by build.py; preparation never installs tools.
    shutil.copytree(ROOT / "canoa/lib", main / "lib")
    (main / "bin/canoa.js").chmod(0o755)
    for platform, binary in selected.items():
        system, arch = platform.split("-")
        package = destination / f"cli-{platform}"
        package.mkdir()
        filename = "canoa.exe" if system == "win32" else "canoa"
        shutil.copyfile(binary, package / filename)
        (package / filename).chmod(0o755)
        (package / "package.json").write_text(json.dumps({
            "name": f"@canoa/cli-{platform}", "version": version, "private": True,
            "description": f"The Canoa executable for {platform}.",
            "os": [system], "cpu": [arch], "files": [filename], "preferUnplugged": True,
        }, indent=2) + "\n")
    return main


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=Path)
    parser.add_argument("--version", required=True)
    parser.add_argument("--binary", action="append", required=True, metavar="PLATFORM=FILE")
    args = parser.parse_args()
    try:
        prepare(args.destination, args.version, args.binary)
    except (ValueError, OSError, subprocess.SubprocessError) as error:
        parser.exit(2, f"canoa npm: {error}\n")


if __name__ == "__main__":
    main()
