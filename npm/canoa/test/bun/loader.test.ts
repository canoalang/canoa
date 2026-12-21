// npm/canoa/test/bun/loader.test.ts: canoa/bun with Bun and the real executable in CANOA_BINARY (spec/toolchain/npm-and-vite.md, sections 7 and 11).
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, symlinkSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { edit, escape, HOST, HOST_RESULT, project } from "../fixture.ts";

assert(process.env["CANOA_BINARY"], "set CANOA_BINARY to the canoa executable");

// The use of section 7: a preload file and bunfig.toml in the project folder, and the package `canoa` in node_modules.
const parent = project({
  ...HOST,
  "app/preload.ts": 'import { plugin } from "bun";\nimport canoa from "canoa/bun";\n\nplugin(await canoa());\n',
  "app/bunfig.toml": 'preload = ["./preload.ts"]\n\n[test]\npreload = ["./preload.ts"]\n',
  "app/src/host.test.ts": [
    'import { expect, test } from "bun:test";',
    'import { both, hostName } from "./main.cn";',
    'test("a dependency package calls and re-exports a host function", () => {',
    '  expect([both(), hostName(), (globalThis as { hostRuns?: number }).hostRuns]).toEqual(["app: hello host host", "host", 1]);',
    "});",
    "",
  ].join("\n"),
});
const app = path.join(parent, "app");
mkdirSync(path.join(app, "node_modules"));
symlinkSync(fileURLToPath(new URL("../..", import.meta.url)), path.join(app, "node_modules/canoa"), "dir");

/** Runs Bun in the project folder; a run that does not end in time fails, so each check also proves that Bun exits. */
function bun(...args: string[]) {
  const run = spawnSync("bun", args, { cwd: app, encoding: "utf8", timeout: 30_000 });
  assert.equal(run.error, undefined, `bun ${args.join(" ")} exits`);
  return run;
}

test("bun src/entry.ts: a dependency package outside the root folder calls and re-exports a host function, and host.ts runs once", () => {
  const run = bun("src/entry.ts");
  assert.equal(run.status, 0, run.stderr);
  assert.deepEqual(JSON.parse(run.stdout), HOST_RESULT);
});

test("bun test through the preload, with the dependency package and host.ts", () => {
  const run = bun("test", "./src/host.test.ts");
  assert.equal(run.status, 0, run.stderr);
  assert.match(run.stderr, /\b1 pass\b/);
  assert.match(run.stderr, /\b0 fail\b/);
});

test("an error in the dependency package stops the import with the text of section 7, and Bun exits", () => {
  const lib = path.join(parent, "shared/src/lib.cn");
  edit(lib, "export extern fn hostName(): string\n\nexport fn hello(): string { return 42 }\n");
  const run = bun("src/entry.ts");
  assert.equal(run.status, 1, run.stderr);
  assert.equal(run.stdout, "");
  // path:line:column with the column from 1: `42` starts at column 35 from 0. Bun puts "error: " before the message.
  assert.match(run.stderr, new RegExp(`^error: ${escape(lib)}:3:36: CN\\d{4}: \\S`, "m"));
});
