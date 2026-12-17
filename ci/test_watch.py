#!/usr/bin/env python3
"""Exercise the real watch process, filesystem notifications, and POSIX Ctrl-C.

Usage: python3 ci/test_watch.py target/debug/canoa
"""
import argparse
import json
import os
from pathlib import Path
import queue
import re
import shutil
import signal
import subprocess
import tempfile
import threading
import time


class Watching:
    def __init__(self, binary, root, *flags, human=False):
        self.human = human
        self.lines = queue.Queue()
        self.process = subprocess.Popen(
            [str(binary), "watch", *([] if human else ["--message-format=json"]), *flags],
            cwd=root, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
        )
        self.readers = []
        for name, stream in [("stdout", self.process.stdout), ("stderr", self.process.stderr)]:
            thread = threading.Thread(target=self.read, args=(name, stream), daemon=True)
            thread.start()
            self.readers.append(thread)

    def read(self, name, stream):
        for line in stream:
            self.lines.put((name, line.rstrip("\n")))

    def round(self, timeout=10):
        end = time.monotonic() + timeout
        messages = []
        while time.monotonic() < end:
            try:
                stream, line = self.lines.get(timeout=max(0.01, end - time.monotonic()))
            except queue.Empty:
                break
            messages.append((stream, line))
            if self.human:
                if line.startswith("[watch]"):
                    assert re.fullmatch(r"\[watch\] \d{2}:\d{2}:\d{2} \d+ errors, \d+ warnings, \d+ written, \d+ removed", line), line
                    return line
            else:
                assert stream == "stdout", messages
                message = json.loads(line)
                if message["type"] == "summary":
                    assert message["command"] == "watch", message
                    return message
        raise AssertionError(f"No completed watch round; status={self.process.poll()}, messages={messages}")

    def quiet(self):
        try:
            message = self.lines.get(timeout=0.2)
        except queue.Empty:
            return
        raise AssertionError(f"An unchanged or ignored file triggered output: {message}")

    def stop(self):
        self.process.send_signal(signal.SIGINT)
        assert self.process.wait(timeout=10) == 130
        for thread in self.readers:
            thread.join(timeout=1)
        self.process.stdout.close()
        self.process.stderr.close()

    def close(self):
        if self.process.poll() is None:
            self.process.kill()
            self.process.wait(timeout=10)
        for stream in (self.process.stdout, self.process.stderr):
            stream.close()


def source(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(f"export fn main() {{ print({value}) }}\n", encoding="utf-8")


def manifest(root, src="src"):
    (root / "canoa.json").write_text(json.dumps({"src": src, "targets": {"ts": {"platform": "node", "out": "src/generated"}}}), encoding="utf-8")


def changes(binary, root):
    manifest(root)
    main = root / "src/main.cn"
    source(main, 1)
    watch = Watching(binary, root, "--target", "ts", "--release", "--ownership=off", "--facts=conservative", "--timings")
    try:
        first = watch.round()
        assert first["exit"] == 0 and first["written"] > 0, first
        generated = list((root / "src/generated").rglob("main.cn.ts"))
        assert len(generated) == 1, generated
        generated = generated[0]
        original = generated.read_bytes()
        watch.quiet()
        # An editor's atomic save with equal bytes changes no slot or output.
        saved = main.with_suffix(".save")
        saved.write_bytes(main.read_bytes())
        os.replace(saved, main)
        watch.quiet()
        source(main, 2)
        changed = watch.round()
        assert changed["exit"] == 0 and changed["written"] > 0, changed
        assert generated.read_bytes() != original
        original = generated.read_bytes()
        watch.quiet()
        main.write_text("export fn main() { print( }\n", encoding="utf-8")
        broken = watch.round()
        assert broken["exit"] == 1 and broken["written"] == 0, broken
        assert generated.read_bytes() == original
        source(main, 3)
        assert watch.round()["exit"] == 0
        extra = root / "src/extra.canoa"
        extra.write_text("export fn answer(): int { return 4 }\n", encoding="utf-8")
        assert watch.round()["exit"] == 0
        extra.unlink()
        removed = watch.round()
        assert removed["exit"] == 0 and removed["removed"] > 0, removed
        staging = root / "staging"
        staging.mkdir()
        child = staging / "value.canoa"
        child.write_text("export fn value(): int { return 5 }\n", encoding="utf-8")
        os.replace(staging, root / "src/nested")
        assert watch.round()["exit"] == 0
        child = root / "src/nested/value.canoa"
        child.write_text("export fn value(): int { return 6 }\n", encoding="utf-8")
        assert watch.round()["exit"] == 0
        for directory in ["node_modules", ".canoa"]:
            ignored = root / "src" / directory / "ignored.cn"
            source(ignored, 7)
        watch.quiet()
        # Native TypeScript inputs schedule Stage B even when Canoa is unchanged.
        (root / "src/foreign.ts").write_text("// native source\n", encoding="utf-8")
        assert watch.round()["exit"] == 0
        watch.quiet()
        # Changing the project switches roots, then a missing nested source folder recovers.
        manifest(root, "missing/deeper")
        assert watch.round()["exit"] == 2
        moved = root / "missing/deeper/main.canoa"
        source(moved, 8)
        assert watch.round()["exit"] == 0
        # Removal and recreation within one debounce batch must replace stale native watches.
        shutil.rmtree(root / "missing")
        source(moved, 9)
        assert watch.round()["exit"] == 0
        source(moved, 10)
        assert watch.round()["exit"] == 0
        (root / "canoa.json").write_text("{broken}", encoding="utf-8")
        assert watch.round()["exit"] == 2
        manifest(root, "missing/deeper")
        assert watch.round()["exit"] == 0
        watch.quiet()
        watch.stop()
    finally:
        watch.close()


def startup_and_human(binary, root):
    manifest(root)
    source(root / "src/main.cn", 1)
    for arguments, status in [(["watch", "--help"], 0), (["watch", "--target", "rust"], 2), (["watch", "--out-dir", "generated"], 2)]:
        result = subprocess.run([str(binary), *arguments], cwd=root, capture_output=True, text=True, timeout=10)
        assert result.returncode == status, result.stdout + result.stderr
    watch = Watching(binary, root, human=True)
    try:
        watch.round()
        watch.quiet()
        watch.stop()
    finally:
        watch.close()


def linked_source_root(binary, root):
    # The explicit source root may be a link; links below that root are excluded.
    source(root / "actual/main.cn", 1)
    (root / "linked").symlink_to(root / "actual", target_is_directory=True)
    manifest(root, "linked")
    watch = Watching(binary, root)
    try:
        assert watch.round()["exit"] == 0
        source(root / "actual/main.cn", 2)
        assert watch.round()["exit"] == 0
        watch.quiet()
        watch.stop()
    finally:
        watch.close()


def four_target_parity(binary, root):
    targets = {"ts": {"platform": "node"}, "rust": {}, "swift": {"module": "WatchSmoke"},
               "kotlin": {"platform": "jvm", "package": "dev.watchsmoke"}}
    for target, config in targets.items():
        config["out"] = f"generated/{target}"
    (root / "canoa.json").write_text(json.dumps({"main": "main.cn", "targets": targets}), encoding="utf-8")
    main = root / "src/main.cn"
    extra = root / "src/extra.canoa"
    source(main, 1)
    extra.write_text("export fn extra(): int { return 4 }\n", encoding="utf-8")
    generated = root / "generated"

    def snapshot():
        return {target: {p.relative_to(generated): p.read_bytes()
                         for p in (generated / target).rglob("*") if p.is_file()}
                for target in targets}

    watch = Watching(binary, root, "--release")
    try:
        assert watch.round()["exit"] == 0
        initial = snapshot()
        for target, files in initial.items():
            assert files, f"no files emitted for {target}"
        source(main, 2)
        assert watch.round()["exit"] == 0
        updated = snapshot()
        for target in targets:
            assert updated[target] != initial[target], f"stale output for {target}"
        extra.unlink()
        removed = watch.round()
        assert removed["exit"] == 0 and removed["removed"] >= len(targets), removed
        watched = snapshot()
        watch.stop()
    finally:
        watch.close()

    shutil.rmtree(generated)
    clean = subprocess.run([str(binary), "build", "--release"], cwd=root, capture_output=True, text=True, timeout=30)
    assert clean.returncode == 0, clean.stdout + clean.stderr
    fresh = snapshot()
    assert watched == fresh, [target for target in targets if watched[target] != fresh[target]]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    options = parser.parse_args()
    if os.name != "posix":
        parser.error("this signal smoke test requires POSIX; unit tests remain portable")
    with tempfile.TemporaryDirectory(prefix="canoa-watch-smoke-") as temporary:
        root = Path(temporary)
        changes(options.binary.resolve(), root)
    with tempfile.TemporaryDirectory(prefix="canoa-watch-human-") as temporary:
        startup_and_human(options.binary.resolve(), Path(temporary))
    with tempfile.TemporaryDirectory(prefix="canoa-watch-link-") as temporary:
        linked_source_root(options.binary.resolve(), Path(temporary))
    with tempfile.TemporaryDirectory(prefix="canoa-watch-targets-") as temporary:
        four_target_parity(options.binary.resolve(), Path(temporary))
    print("Watch smoke: edits, recovery, Ctrl-C and clean build parity across four targets passed.")


if __name__ == "__main__":
    main()
