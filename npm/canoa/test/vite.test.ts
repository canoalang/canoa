// npm/canoa/test/vite.test.ts: canoa/vite with the real executable in CANOA_BINARY (spec/toolchain/npm-and-vite.md, section 11).
import assert from "node:assert/strict";
import { spawnSync, type ChildProcess } from "node:child_process";
import { once } from "node:events";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { setTimeout as sleep } from "node:timers/promises";
import { build, createServer, type InlineConfig, type ViteDevServer } from "vite";
import canoa from "canoa/vite";
import { Service } from "../lib/service.js";
import { canoaJson, edit, escape, HOST, HOST_RESULT, project } from "./fixture.ts";

assert(process.env["CANOA_BINARY"], "set CANOA_BINARY to the canoa executable");

/** Each request of the service client, with its answer and the process that serves it. */
interface Call { method: string; params: any; answer: Promise<any>; child: ChildProcess }
const calls: Call[] = [];
const request = Service.prototype.request;
Service.prototype.request = function (this: Service & { child: ChildProcess }, method: string, params?: object) {
  const answer = request.call(this, method, params);
  calls.push({ method, params, answer: answer.catch(() => undefined), child: this.child });
  return answer;
} as typeof request;
const since = (mark: number, method: string): Call[] => calls.slice(mark).filter((c) => c.method === method);

async function until(what: string, check: () => unknown): Promise<void> {
  for (const deadline = Date.now() + 10_000; !(await check()); await sleep(20)) {
    if (Date.now() > deadline) throw new Error(`timed out: ${what}`);
  }
}

const exited = (child: ChildProcess): Promise<number | string | null> =>
  new Promise((resolve, reject) => {
    if (child.exitCode !== null || child.signalCode !== null) return resolve(child.exitCode ?? child.signalCode);
    const timer = setTimeout(() => reject(new Error("the service did not end")), 10_000);
    child.once("exit", (code, signal) => { clearTimeout(timer); resolve(code ?? signal); });
  });

const config = (root: string): InlineConfig => ({ root, configFile: false, logLevel: "silent", plugins: [canoa()] });
async function serve(options: InlineConfig): Promise<ViteDevServer> {
  // Polling, as in npm/tests/vite.mjs.in: a host whose inotify watches run out drops native events without a word.
  const server = await createServer({ ...options, server: { port: 0, watch: { usePolling: true, interval: 20 } } });
  // An edit is seen only after the first scan (the event `ready` of chokidar) and the first stat of each file.
  const watcher = server.watcher as typeof server.watcher & { _readyEmitted?: boolean };
  if (!watcher._readyEmitted) await once(watcher, "ready");
  await sleep(150);
  return server;
}

/** `close` sends `shutdown` and the service ends with 0. */
async function close(server: ViteDevServer): Promise<void> {
  const mark = calls.length;
  await server.close();
  const [shutdown, ...more] = since(mark, "shutdown");
  assert(shutdown && more.length === 0, "close sends one shutdown");
  assert.equal(await exited(shutdown.child), 0);
}

/** Counts the `full-reload` messages that each environment sends. */
function reloads(server: ViteDevServer): Record<"client" | "ssr", number> {
  const count = { client: 0, ssr: 0 };
  for (const name of ["client", "ssr"] as const) {
    const hot = server.environments[name].hot;
    const send = hot.send.bind(hot);
    hot.send = ((...args: any[]) => {
      if (args[0]?.type === "full-reload") count[name] += 1;
      return (send as any)(...args);
    }) as typeof hot.send;
  }
  return count;
}

const GREET = "export fn greet(name: string): string {\n  return `hello ${name}`\n}\n";
const basic = () => project({
  "canoa.json": canoaJson("basic"),
  "src/greet.cn": GREET,
  "src/math.cn": "export fn double(value: int): int { return value * 2 }\nexport fn shout(name: string) { print(name) }\n",
});

test("dev: transformRequest in client (browser) and ssr (node), and the runtime by virtual:canoa/runtime", async () => {
  const root = basic();
  const greet = path.join(root, "src/greet.cn");
  const mark = calls.length;
  const server = await serve(config(root));
  try {
    for (const name of ["client", "ssr"] as const) {
      const result = await server.environments[name].transformRequest("/src/greet.cn");
      assert.match(result!.code, /function greet\(name\s*\)/);
      assert.equal(result!.map && "mappings" in result!.map && result!.map.sources.length, 1);
      const runtime = await server.environments[name].transformRequest("virtual:canoa/runtime");
      assert(/function cn_print\(/.test(runtime!.code), "the runtime defines cn_print");
    }
    assert.deepEqual(since(mark, "transform").map((c) => c.params), [
      { path: greet, platform: "browser", mode: "debug" },
      { path: greet, platform: "node", mode: "debug" },
    ]);
    assert.deepEqual(since(mark, "runtime").map((c) => c.params), [
      { platform: "browser", mode: "debug" },
      { platform: "node", mode: "debug" },
    ]);
    const math = await server.environments.ssr.runner.import("/src/math.cn");
    assert.equal(math.double(21), 42);
  } finally {
    await close(server);
  }
});

test("dev: an edit gives one update for two environments, invalidates the module and sends one full-reload; a comment sends none", async () => {
  const root = basic();
  const greet = path.join(root, "src/greet.cn");
  const server = await serve(config(root));
  try {
    await server.environments.client.transformRequest("/src/greet.cn");
    assert.equal((await server.environments.ssr.runner.import("/src/greet.cn")).greet("Ada"), "hello Ada");
    const count = reloads(server);
    const modules = () => ["client", "ssr"].flatMap((name) => [...server.environments[name]!.moduleGraph.getModulesByFile(greet) ?? []]);
    assert.equal(modules().length, 2);
    assert(modules().every((m) => m.lastHMRTimestamp === 0));

    let mark = calls.length;
    edit(greet, GREET.replace("hello", "hi"));
    await until("a full-reload in both environments", () => count.client > 0 && count.ssr > 0);
    await sleep(200);
    assert.deepEqual(since(mark, "update").map((c) => c.params.path), [greet]);
    assert.deepEqual(count, { client: 1, ssr: 1 });
    assert(modules().every((m) => m.lastHMRTimestamp > 0), "the module is invalidated in both environments");
    await until("the new code", async () => (await server.environments.ssr.runner.import("/src/greet.cn")).greet("Ada") === "hi Ada");

    mark = calls.length;
    edit(greet, `${GREET.replace("hello", "hi")}// only a comment\n`);
    await until("the update of the comment", () => since(mark, "update").length > 0);
    assert.deepEqual(await since(mark, "update")[0]!.answer, { changed: [] });
    await sleep(200);
    assert.equal(since(mark, "update").length, 1);
    assert.deepEqual(count, { client: 1, ssr: 1 }, "an edit of a comment sends no full-reload");
  } finally {
    await close(server);
  }
});

test("dev: a program error lets the server start, and the error gives loc and frame", async () => {
  const root = project({
    "canoa.json": canoaJson("broken"),
    "src/greet.cn": "export fn greet(name: string): string {\n  return 42\n}\n",
  });
  const greet = path.join(root, "src/greet.cn");
  const server = await serve(config(root));
  try {
    await assert.rejects(server.environments.client.transformRequest("/src/greet.cn"), (error: any) => {
      assert.equal(error.plugin, "canoa");
      assert.match(error.message, /CN\d{4}: /);
      assert.deepEqual(error.loc, { file: greet, line: 2, column: 9 });
      assert.match(error.frame, /return 42\n\s*\|\s*\^/);
      return true;
    });
  } finally {
    await close(server);
  }
});

test("dev: an error of the project model (CN5xxx) stops the server, and the service gets shutdown", async () => {
  const root = project({ "canoa.json": canoaJson("gone", { dependencies: { gone: "../gone" } }), "src/main.cn": GREET });
  const mark = calls.length;
  await assert.rejects(serve(config(root)), (error: Error) => {
    assert.match(error.message, new RegExp(`^${escape(root)}/canoa\\.json:\\d+:\\d+: CN5\\d{3}: `));
    return true;
  });
  assert.deepEqual(calls.slice(mark).map((c) => c.method), ["project", "shutdown"], "config releases the service before it throws");
  assert.equal(await exited(calls.at(-1)!.child), 0);
});

/** A config file, as in section 6.1: a restart loads it again, so the new server has a new plugin. */
function configFile(root: string): InlineConfig {
  const file = path.join(root, "vite.config.mjs");
  edit(file, `import canoa from ${JSON.stringify(import.meta.resolve("canoa/vite"))};\nexport default { plugins: [canoa()] };\n`);
  return { root, configFile: file, configLoader: "native", logLevel: "silent" };
}

// With inline plugins a restart keeps the plugin object of the old server (C20).
for (const [form, options] of Object.entries({ "a config file": configFile, "inline plugins": config })) {
  test(`dev: with ${form}, a change of canoa.json restarts the server once, with one service`, async () => {
    const root = basic();
    const mark = calls.length;
    const server = await serve(options(root));
    try {
      assert.equal(since(mark, "project").length, 1);
      const before = server.config;
      edit(path.join(root, "canoa.json"), canoaJson("basic", {}, { serverPlatform: "bun" }));
      await until("the restart", () => server.config !== before);
      await sleep(200);
      assert.deepEqual(since(mark, "update").map((c) => path.basename(c.params.path)), ["canoa.json"]);
      assert.equal(since(mark, "project").length, 2, "one restart");
      await server.environments.ssr.transformRequest("/src/greet.cn");
      assert.equal(since(mark, "transform").at(-1)!.params.platform, "bun", "the new server reads the new canoa.json");
      assert.equal(new Set(calls.slice(mark).map((c) => c.child)).size, 1, "the old and the new server share one service");
      assert.deepEqual(since(mark, "shutdown"), [], "the restart sends no shutdown");
    } finally {
      await close(server);
    }
  });

  test(`dev: with ${form}, a restart that fails with a CN5xxx error keeps the old server, and close sends shutdown`, async () => {
    const root = basic();
    const server = await serve(options(root));
    try {
      const before = server.config;
      const mark = calls.length;
      edit(path.join(root, "canoa.json"), canoaJson("basic", { dependencies: { gone: "../gone" } }));
      await until("the project of the restart", () => since(mark, "project").length > 0);
      const answer = await since(mark, "project")[0]!.answer;
      assert(answer.diagnostics.some((d: any) => /^CN5\d{3}$/.test(d.code)), "the new canoa.json has an error of the project model");
      await sleep(200);
      assert.equal(server.config, before, "the restart failed, so the old server goes on");
    } finally {
      await close(server);
    }
  });
}

test("dev: a dependency package outside the root folder calls and re-exports a host function, and host.ts runs once", async () => {
  const app = path.join(project(HOST), "app");
  const server = await serve(config(app));
  try {
    assert.deepEqual((await server.environments.ssr.runner.import("/src/entry.ts")).result, HOST_RESULT);
    const main = await server.environments.client.transformRequest("/src/main.cn");
    const lib = await server.environments.client.transformRequest(`/@fs${path.join(app, "../shared/src/lib.cn")}`);
    assert.match(main!.code, /from "\/src\/host\.ts"/);
    assert.match(lib!.code, /from "\/src\/host\.ts"/, "virtual:canoa/host is the same module as ./host.ts");
  } finally {
    await close(server);
  }
});

const BUILD = `
import { once } from "node:events";
import { build } from ${JSON.stringify(import.meta.resolve("vite"))};
import canoa from ${JSON.stringify(import.meta.resolve("canoa/vite"))};
import { Service } from ${JSON.stringify(new URL("../lib/service.js", import.meta.url).href)};
const calls = [], children = new Set();
const request = Service.prototype.request;
Service.prototype.request = function (method, params) {
  calls.push({ method, params });
  children.add(this.child);
  return request.call(this, method, params);
};
await build({
  root: process.cwd(), configFile: false, logLevel: "silent",
  plugins: [canoa()], worker: { plugins: () => [canoa()] },
  build: { outDir: "dist", rolldownOptions: { input: "src/entry.ts" } },
});
// The event loop is empty, so the build left nothing that keeps Node alive. Report, with the status of each service.
process.once("beforeExit", async () => {
  const statuses = await Promise.all([...children].map(async (child) => {
    if (child.exitCode === null && child.signalCode === null) { child.ref(); await once(child, "exit"); }
    return child.exitCode ?? child.signalCode;
  }));
  console.log(JSON.stringify({ calls, statuses }));
});
`;

test("build: vite build writes dist/ with mode release and a worker chunk, exits, and the service ends with 0", () => {
  const root = project({
    "canoa.json": canoaJson("worker"),
    "src/work.cn": "export fn work(text: string): string { return `worked ${text}` }\n",
    "src/worker.ts": 'import { work } from "./work.cn";\nself.onmessage = (event: MessageEvent<string>) => self.postMessage(work(event.data));\n',
    "src/entry.ts": 'import { work } from "./work.cn";\nconst worker = new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });\nworker.postMessage(work("main"));\n',
    "build.mjs": BUILD,
  });
  const run = spawnSync(process.execPath, ["build.mjs"], { cwd: root, encoding: "utf8", timeout: 60_000 });
  assert.equal(run.error, undefined, "vite build exits");
  assert.equal(run.status, 0, run.stderr);
  const { calls, statuses } = JSON.parse(run.stdout);
  assert.deepEqual(statuses, [0], "one service, which ends with 0");
  assert.deepEqual(calls.map((c: any) => c.method), ["project", "project", "transform", "transform", "shutdown"]);
  for (const c of calls.filter((c: any) => c.method === "transform")) {
    assert.deepEqual(c.params, { path: path.join(root, "src/work.cn"), platform: "browser", mode: "release" });
  }
  const assets = readdirSync(path.join(root, "dist/assets"));
  const worker = assets.find((name) => /^worker-[\w-]+\.js$/.test(name));
  assert(worker, `a worker chunk in ${assets}`);
  assert.match(readFileSync(path.join(root, "dist/assets", worker), "utf8"), /worked /);
  const entry = assets.find((name) => name.startsWith("entry-"));
  assert.match(readFileSync(path.join(root, "dist/assets", entry!), "utf8"), new RegExp(escape(worker)));
});

test("build: a program error stops the build in config with every error", async () => {
  const root = project({
    "canoa.json": canoaJson("broken"),
    "src/a.cn": "export fn a(): string { return 1 }\n",
    "src/b.cn": 'export fn b(): int {\n  return "b"\n}\n',
    "src/entry.ts": 'import { a } from "./a.cn";\nimport { b } from "./b.cn";\nconsole.log(a(), b());\n',
  });
  const mark = calls.length;
  await assert.rejects(build({ ...config(root), build: { ssr: "src/entry.ts", outDir: "dist" } }), (error: Error) => {
    assert.match(error.message, new RegExp(`^${escape(root)}/src/a\\.cn:1:\\d+: CN\\d{4}: `, "m"));
    assert.match(error.message, new RegExp(`^${escape(root)}/src/b\\.cn:2:\\d+: CN\\d{4}: `, "m"));
    return true;
  });
  assert.deepEqual(calls.slice(mark).map((c) => c.method), ["project", "shutdown"], "the build stops in config, before any transform");
  assert(!existsSync(path.join(root, "dist")));
});

test("build: a dependency package outside the root folder calls and re-exports a host function, and host.ts runs once", async () => {
  const app = path.join(project(HOST), "app");
  await build({ ...config(app), build: { ssr: "src/entry.ts", outDir: "dist" } });
  const run = spawnSync(process.execPath, ["dist/entry.js"], { cwd: app, encoding: "utf8", timeout: 30_000 });
  assert.equal(run.status, 0, run.stderr);
  assert.deepEqual(JSON.parse(run.stdout), HOST_RESULT);
});
