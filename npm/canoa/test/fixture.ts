// npm/canoa/test/fixture.ts: fixture projects for the tests of canoa/vite and canoa/bun.
import { mkdirSync, mkdtempSync, realpathSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { after } from "node:test";

const base = realpathSync(mkdtempSync(path.join(tmpdir(), "canoa-test-")));
after(() => rmSync(base, { recursive: true, force: true }));
let count = 0;

/** Writes `files` (a relative path and its text) into a new folder and returns its real path. */
export function project(files: Record<string, string>): string {
  const root = path.join(base, String(++count));
  for (const [name, text] of Object.entries(files)) {
    const file = path.join(root, name);
    mkdirSync(path.dirname(file), { recursive: true });
    writeFileSync(file, text);
  }
  return root;
}

/** Replaces a file in one step, so a watcher never sees it half written. */
export function edit(file: string, text: string): void {
  const next = path.join(base, `edit-${++count}`);
  writeFileSync(next, text);
  renameSync(next, file);
}

/** The text of a `canoa.json` with a TypeScript target. */
export const canoaJson = (name: string, more: object = {}, ts: object = {}): string =>
  JSON.stringify({ name, src: "src", targets: { ts: { platform: "browser", out: ".", ...ts } }, ...more });

/**
 * The folders `app` and `shared`, side by side: the dependency package `shared` lies outside the root folder.
 * It declares a host function and calls it; `app` re-exports it, calls it, and has a host function of its own,
 * so `app/src/host.ts` is reached both as `./host.ts` and as `virtual:canoa/host`.
 */
export const HOST: Record<string, string> = {
  "shared/canoa.json": canoaJson("shared"),
  "shared/src/lib.cn": "export extern fn hostName(): string\n\nexport fn hello(): string { return `hello ${hostName()}` }\n",
  "app/package.json": '{"private":true,"type":"module"}',
  "app/canoa.json": canoaJson("app", { dependencies: { shared: "../shared" } }),
  "app/src/main.cn": [
    'import { hello, hostName } from "shared/lib"',
    'export { hostName } from "shared/lib"',
    "",
    "extern fn appName(): string",
    "",
    "export fn both(): string { return `${appName()}: ${hello()} ${hostName()}` }",
    "",
  ].join("\n"),
  "app/src/host.ts": [
    "const counter = globalThis as { hostRuns?: number };",
    "counter.hostRuns = (counter.hostRuns ?? 0) + 1;",
    'export function hostName(): string { return "host"; }',
    'export function appName(): string { return "app"; }',
    "",
  ].join("\n"),
  "app/src/entry.ts": [
    'import { both, hostName } from "./main.cn";',
    "export const result = [both(), hostName(), (globalThis as { hostRuns?: number }).hostRuns];",
    "console.log(JSON.stringify(result));",
    "",
  ].join("\n"),
};

/** What `app/src/entry.ts` prints: the calls through both packages, and one run of `host.ts`. */
export const HOST_RESULT: unknown[] = ["app: hello host host", "host", 1];

export const escape = (text: string): string => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
