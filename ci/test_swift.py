#!/usr/bin/env python3
"""Offline regressions for the pinned Swift installer; no user installation is changed."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

STUB = r'''
import json, os, pathlib, subprocess, sys
name, args = pathlib.Path(sys.argv[0]).name, sys.argv[1:]
root = pathlib.Path(os.environ["SWIFT_TEST_ROOT"])
with (root / "calls").open("a") as log:
    log.write(json.dumps([name, *args]) + "\n")
if name == "swiftc":
    version = json.loads(os.environ["SWIFT_TEST_VERSIONS"]).get(sys.argv[0], "6.4.2")
    print("Apple Swift version " + version + " (offline fixture)")
elif name == "swiftly":
    assert len(args) == 6 and args[:5] == ["install", "6.4.2", "--use", "--assume-yes", "--post-install-file"]
    (pathlib.Path(os.environ["SWIFTLY_HOME_DIR"]) / "bin/swiftc").symlink_to(root / "stub")
    pathlib.Path(args[5]).write_text('printf executed > "$SWIFT_TEST_POST"\n')
elif name == "node":
    if args == ["--version"]:
        print("v26.14.0")
    else:
        print("6.0.3" if "tsc-oldest" in args[1] else "7.0.2")
elif name == "bun":
    print("1.4.0")
elif name == "java":
    print('java version "25"')
elif name == "javac":
    print("javac 25.0.5.1")
elif name == "kotlinc":
    print("2.4.10")
elif name in ("rustup", "npm", "cargo"):
    pass
elif name == "sudo":
    if args[:2] == ["-n", "sh"]:
        sys.exit(subprocess.call(args[1:]))
    if args == ["-n", "apt-get", "update"]:
        sys.exit(0)
    assert args[:2] == ["xcode-select", "-s"]
    sys.exit(subprocess.call([str(root / "bin/xcode-select"), *args[1:]]))
elif name == "xcode-select":
    if args == ["-p"]:
        print(os.environ["SWIFT_TEST_DEVELOPER"])
    else:
        assert args[0] == "-s"
        (root / "selected").write_text(args[1])
elif name == "xcrun":
    developer = pathlib.Path((root / "selected").read_text())
    if args == ["--sdk", "macosx", "--show-sdk-path"]:
        print(developer / "Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk")
    else:
        assert args == ["swiftc", "--version"]
        sys.exit(subprocess.call([str(developer / "Toolchains/XcodeDefault.xctoolchain/usr/bin/swiftc"), "--version"]))
else:
    sys.exit("Offline test forbids " + name)
'''


@unittest.skipUnless(os.name == "posix", "swift.sh runs on Linux and macOS")
class SwiftInstallerTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="canoa-swift-test-")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.bin = self.root / "bin"
        self.bin.mkdir()
        stub = self.root / "stub"
        stub.write_text(f"#!{sys.executable}\n" + STUB)
        stub.chmod(0o755)
        for name in ("swiftc", "swiftly", "curl", "tar", "sudo", "xcode-select", "xcrun",
                     "node", "bun", "java", "javac", "rustup", "npm", "cargo"):
            (self.bin / name).symlink_to(stub)
        home = self.root / "swiftly"
        (home / "bin").mkdir(parents=True)
        # Match Swiftly's Bash-only PATH expansion. A /bin/sh caller fails before installing.
        (home / "env.sh").write_text(
            'SWIFTLY_BIN_DIR="$SWIFTLY_HOME_DIR/bin"\n'
            'PATH="${PATH//:$SWIFTLY_BIN_DIR/}"\n'
            'export PATH="$SWIFTLY_BIN_DIR:$PATH"\n'
        )
        self.developer = self.root / "Selected Xcode.app/Contents/Developer"
        self.versions = {str(self.bin / "swiftc"): "6.4.20"}
        self.env = dict(os.environ, PATH=f"{self.bin}:{os.environ['PATH']}")
        self.env.pop("RUNNER_ENVIRONMENT", None)
        self.env.update(SWIFT_TEST_ROOT=str(self.root), SWIFTLY_HOME_DIR=str(home),
                        SWIFT_TEST_DEVELOPER=str(self.developer),
                        SWIFT_TEST_POST=str(self.root / "post-install"),
                        GITHUB_PATH=str(self.root / "github-path"))
        source = Path(__file__).with_name("swift.sh").read_text()
        # Isolate the fallback glob too, so actual Xcodes can never affect an offline test.
        self.assertEqual(source.count("/Applications/Xcode*.app"), 1)
        (self.root / "ci").mkdir()
        self.script = self.root / "ci/swift.sh"
        self.script.write_text(source.replace("/Applications/Xcode*.app",
                                              f"{self.root}/Applications/Xcode*.app"))
        self.script.chmod(0o755)

    def run_installer(self, platform):
        self.env["SWIFT_TEST_VERSIONS"] = json.dumps(self.versions)
        return subprocess.run([str(self.script), platform], env=self.env,
                              text=True, capture_output=True, timeout=10)

    def calls(self):
        return [json.loads(line) for line in (self.root / "calls").read_text().splitlines()]

    def compiler(self, developer, version):
        path = developer / "Toolchains/XcodeDefault.xctoolchain/usr/bin/swiftc"
        path.parent.mkdir(parents=True, exist_ok=True)
        (developer / "Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk").mkdir(parents=True, exist_ok=True)
        path.unlink(missing_ok=True)
        if version is not None:
            path.symlink_to(self.root / "stub")
            self.versions[str(path)] = version
        return developer

    def test_linux_exact_compiler_skips_all_installation(self):
        self.versions[str(self.bin / "swiftc")] = "6.4.2"
        result = self.run_installer("linux")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.calls(), [["swiftc", "--version"]])
        self.assertFalse((self.root / "github-path").exists())

    def test_linux_existing_swiftly_installs_exact_pin_and_runs_followup(self):
        result = self.run_installer("linux")
        self.assertEqual(result.returncode, 0, result.stderr)
        install = next(call for call in self.calls() if call[0] == "swiftly")
        self.assertEqual(install[1:6], ["install", "6.4.2", "--use", "--assume-yes", "--post-install-file"])
        self.assertFalse(Path(install[6]).exists())
        self.assertEqual((self.root / "post-install").read_text(), "executed")
        self.assertEqual((self.root / "github-path").read_text(), f"{self.root}/swiftly/bin\n")
        self.assertFalse(any(call[0] in ("curl", "tar") for call in self.calls()))

    def test_linux_ci_installer_uses_swiftly_path_in_parent_shell(self):
        install = self.root / "ci/install.sh"
        install.write_bytes(Path(__file__).with_name("install.sh").read_bytes())
        install.chmod(0o755)
        # Kotlin and Gradle provisioners have their own tests; isolate Swift setup.
        (self.root / "ci/fetch-verified.sh").write_text("exit 0\n")
        (self.root / "ci/install-gradle.sh").write_text("exit 0\n")
        (self.root / "ci/install-kotlin.sh").write_text("exit 0\n")
        kotlin = self.root / "target/ci/kotlin/kotlinc"
        (kotlin / "lib").mkdir(parents=True)
        (kotlin / "lib/kotlin-compiler.jar").touch()
        (kotlin / "bin").mkdir()
        (kotlin / "bin/kotlinc").symlink_to(self.root / "stub")
        # The installer fetches the Rust packages of the conformance runner from its tokio line.
        native = self.root / "crates/canoa_conformance/src/native.rs"
        native.parent.mkdir(parents=True)
        native.write_text('tokio = { version = "1.54.1", features = ["rt"] }\n')
        self.env["RUNNER_ENVIRONMENT"] = "github-hosted"
        self.env["SWIFT_TEST_VERSIONS"] = json.dumps(self.versions)
        result = subprocess.run([str(install), "linux"], cwd=self.root, env=self.env,
                                text=True, capture_output=True, timeout=10)
        self.assertEqual(result.returncode, 0, result.stderr)
        sudo = [call[1:3] for call in self.calls() if call[0] == "sudo"]
        self.assertEqual(sudo, [["-n", "apt-get"], ["-n", "sh"]])
        self.assertEqual((self.root / "post-install").read_text(), "executed")
        self.assertIn(["npm", "ci", "--prefix", "tests/conformance", "--ignore-scripts"], self.calls())
        manifest = "target/ci/rust-packages/Cargo.toml"
        self.assertIn(["cargo", "fetch", "--manifest-path", manifest], self.calls())
        self.assertIn('tokio = { version = "1.54.1", features = ["rt"] }', (self.root / manifest).read_text())

    def test_macos_prefers_selected_exact_xcode_and_uses_apple_sdk(self):
        self.compiler(self.developer, "6.4.2")
        self.compiler(self.root / "Applications/XcodeFallback.app/Contents/Developer", "6.4.2")
        result = self.run_installer("macos")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((self.root / "selected").read_text(), str(self.developer))
        self.assertIn(["sudo", "xcode-select", "-s", str(self.developer)], self.calls())
        self.assertIn(["xcrun", "--sdk", "macosx", "--show-sdk-path"], self.calls())
        self.assertIn("MacOSX.platform/Developer/SDKs/MacOSX.sdk", result.stdout)
        self.assertIn("Swift version 6.4.2 ", result.stdout)

    def test_macos_falls_back_to_matching_xcode(self):
        self.compiler(self.developer, "6.4.20")
        fallback = self.compiler(self.root / "Applications/XcodePinned.app/Contents/Developer", "6.4.2")
        result = self.run_installer("macos")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((self.root / "selected").read_text(), str(fallback))

    def test_macos_rejects_wrong_missing_and_prefix_only_versions(self):
        for version in ("6.3.2", "6.4.20", None):
            with self.subTest(version=version):
                self.compiler(self.developer, version)
                result = self.run_installer("macos")
                self.assertEqual(result.returncode, 1)
                self.assertIn("requires an installed Xcode with Swift 6.4.2 and the Apple SDK", result.stderr)
                self.assertFalse((self.root / "selected").exists())
                self.assertFalse(any(call[0] == "sudo" for call in self.calls()))


if __name__ == "__main__":
    unittest.main()
