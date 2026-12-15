import assert from "node:assert/strict";
import test from "node:test";

test("browser-like startup does not need process or SharedArrayBuffer", async (t) => {
  const { process, SharedArrayBuffer } = globalThis;
  const log = t.mock.method(console, "log", () => {});
  try {
    globalThis.process = undefined;
    globalThis.SharedArrayBuffer = undefined;
    const { cn_print } = await import("../cn_rt.ts?browser");
    cn_print("42");
  } finally {
    globalThis.process = process;
    globalThis.SharedArrayBuffer = SharedArrayBuffer;
  }
  assert.deepEqual(log.mock.calls.map((call) => call.arguments), [["42"]]);
});

test("server retries EAGAIN for 1 ms using one buffer", async (t) => {
  const offsets = [];
  t.mock.method(process, "getBuiltinModule", (id) => {
    assert.equal(id, "node:fs");
    return {
      writeSync(fd, bytes, offset) {
        assert.equal(fd, 1);
        assert.deepEqual([...bytes], [52, 50, 10]);
        offsets.push(offset);
        if (offsets.length === 1) return 1;
        if (offsets.length < 4) throw Object.assign(new Error("again"), { code: "EAGAIN" });
        return bytes.length - offset;
      },
    };
  });
  const wait = t.mock.method(Atomics, "wait", () => "timed-out");
  const { cn_print } = await import("../cn_rt.ts?server");
  cn_print("42");
  assert.deepEqual(offsets, [0, 1, 1, 1]);
  const calls = wait.mock.calls.map((call) => call.arguments);
  assert.equal(calls.length, 2);
  for (const [buffer, ...args] of calls) {
    assert.ok(buffer.buffer instanceof SharedArrayBuffer);
    assert.equal(buffer, calls[0][0]);
    assert.deepEqual(args, [0, 0, 1]);
  }
});
