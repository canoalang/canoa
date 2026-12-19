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

test("generated JavaScript runtime loads without a TypeScript transform", async () => {
  const typed = await import("../cn_rt.ts?asset-api");
  const javascript = await import("../cn_rt.js?asset-api");
  assert.deepEqual(Object.keys(javascript), Object.keys(typed));
  assert.equal(javascript.cn_strCount("é😀"), 2);
  assert.equal(javascript.cn_intPow(2, 10), 1024);
  assert.throws(() => javascript.cn_unwrap(undefined), javascript.cn_isTrap);
});

test("native entry preserves traps and limits and converts foreign exceptions", async () => {
  const runtime = await import("../cn_rt.js?entry");
  assert.equal(runtime.cn_entry(() => 42), 42);
  let trap;
  try { runtime.cn_trap("conversion out of range"); } catch (error) { trap = error; }
  assert.throws(() => runtime.cn_entry(() => { throw trap; }), error => error === trap);
  const limit = new RangeError("Invalid string length");
  assert.throws(() => runtime.cn_entry(() => { throw limit; }), error => error === limit);
  assert.throws(() => runtime.cn_entry(() => { throw new Error("native failure"); }), error => runtime.cn_isTrap(error) && error.message === "canoa: trap: foreign exception");
});

test("test condition boundary rejects calls outside an active test", async () => {
  const runtime = await import("../cn_rt.js?test-condition");
  for (const condition of [false, true]) {
    assert.throws(() => runtime.cn_testCheck(condition), error => runtime.cn_isTrap(error) && error.message === "canoa: trap: test assertion outside a test");
  }
});

test("opaque errors are frozen nominal values with scalar equality and display", async () => {
  const runtime = await import("../cn_rt.js?opaque-error");
  for (const [name, message, text] of [["", "", ""], ["Name", "", "Name"], ["", "message", "message"], ["Name", "message", "Name: message"]]) {
    const value = runtime.cn_errorFrom(name, message);
    assert.ok(value instanceof runtime.CnError);
    assert.ok(Object.isFrozen(value));
    assert.throws(() => { value.name = "changed"; }, TypeError);
    assert.throws(() => { value.message = "changed"; }, TypeError);
    assert.equal(runtime.cn_errorShow(value), text);
    assert.ok(runtime.cn_errorEq(value, runtime.cn_errorFrom(name, message)));
  }
  assert.equal(runtime.cn_errorEq(runtime.cn_errorFrom("é", "same"), runtime.cn_errorFrom("e\u0301", "same")), false);
  assert.equal(runtime.cn_errorEq(runtime.cn_errorFrom("same", "é"), runtime.cn_errorFrom("same", "e\u0301")), false);
});

test("a relative address uses the document, also when the host has a process", async (t) => {
  const asked = [];
  t.mock.method(globalThis, "fetch", async (url) => {
    asked.push(String(url));
    return new Response("ok");
  });
  const { cn_httpFetch } = await import("../cn_rt.ts?document");
  assert.equal((await cn_httpFetch({ url: "/api" })).kind, "Err");
  globalThis.document = { baseURI: "http://127.0.0.1:3030/app/" };
  try {
    assert.equal((await cn_httpFetch({ url: "/api" })).kind, "Ok");
  } finally {
    delete globalThis.document;
  }
  assert.deepEqual(asked, ["http://127.0.0.1:3030/api"]);
});
