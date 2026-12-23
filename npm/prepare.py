#!/usr/bin/env python3
"""Prepare npm packages from explicitly supplied native binaries; they are private without --public."""
import argparse
import json
from pathlib import Path
import re
import shutil
import platform as host_platform
import subprocess
import sys

ROOT = Path(__file__).resolve().parent
LICENSES = ("LICENSE-APACHE", "LICENSE-MIT")
PLATFORMS = {f"{system}-{arch}" for system in ("linux", "darwin", "win32")
             for arch in ("x64", "arm64")}


def stage(source, folder, version, public, **fields):
    """Copy a package of this folder without its tools, with the version and the pins of the release."""
    shutil.copytree(source, folder, ignore=shutil.ignore_patterns("node_modules", "lib", "test"))
    metadata = json.loads((folder / "package.json").read_text())
    metadata.pop("devDependencies", None)
    if public:
        del metadata["private"]
    metadata.update(fields, version=version, files=[*metadata["files"], *LICENSES])
    (folder / "package.json").write_text(json.dumps(metadata, indent=2) + "\n")


def prepare(destination, version, binaries, public=False):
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
    if public and set(selected) != PLATFORMS:
        raise ValueError(f"a public release needs every platform; missing: {', '.join(sorted(PLATFORMS - set(selected)))}")
    system = {"linux": "linux", "darwin": "darwin", "win32": "win32"}.get(sys.platform)
    arch = {"x86_64": "x64", "AMD64": "x64", "arm64": "arm64", "aarch64": "arm64"}.get(host_platform.machine())
    native = selected.get(f"{system}-{arch}")
    if native:
        result = subprocess.run([str(native), "--version"], capture_output=True, text=True, timeout=10)
        if result.returncode != 0 or result.stdout.strip() != f"canoa {version}":
            raise ValueError(f"native executable version does not match package version {version}")
    destination.mkdir(parents=True, exist_ok=False)
    main = destination / "canoa"
    stage(ROOT / "canoa", main, version, public,
          optionalDependencies={f"@canoa/cli-{platform}": version for platform in sorted(selected)})
    # Checked-in assets are verified by build.py; preparation never installs tools.
    shutil.copytree(ROOT / "canoa/lib", main / "lib")
    starter = destination / "create-canoa"
    stage(ROOT / "create-canoa", starter, version, public, dependencies={"canoa": version})
    (starter / "bin/create-canoa.js").chmod(0o755)
    (main / "bin/canoa.js").chmod(0o755)
    for platform, binary in selected.items():
        system, arch = platform.split("-")
        package = destination / f"cli-{platform}"
        package.mkdir()
        filename = "canoa.exe" if system == "win32" else "canoa"
        shutil.copyfile(binary, package / filename)
        (package / filename).chmod(0o755)
        (package / "package.json").write_text(json.dumps({
            "name": f"@canoa/cli-{platform}", "version": version, **({} if public else {"private": True}),
            "description": f"The Canoa executable for {platform}.",
            "license": "MIT OR Apache-2.0",
            "repository": {"type": "git", "url": "git+https://github.com/canoalang/canoa.git",
                           "directory": f"npm/cli-{platform}"},
            "os": [system], "cpu": [arch], "files": [filename, *LICENSES],
            "preferUnplugged": True,
        }, indent=2) + "\n")
    for package in destination.iterdir():
        for name in LICENSES:
            shutil.copyfile(ROOT.parent / name, package / name)
    return main


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=Path)
    parser.add_argument("--version", required=True)
    parser.add_argument("--binary", action="append", required=True, metavar="PLATFORM=FILE")
    parser.add_argument("--public", action="store_true", help="packages that npm can publish: no `private`, every platform")
    args = parser.parse_args()
    try:
        prepare(args.destination, args.version, args.binary, args.public)
    except (ValueError, OSError, subprocess.SubprocessError) as error:
        parser.exit(2, f"canoa npm: {error}\n")


if __name__ == "__main__":
    main()
