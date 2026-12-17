#!/usr/bin/env node
import { spawnSync } from "node:child_process";
import { constants } from "node:os";
import { binaryPath } from "../lib/binary.js";

let exe;
try {
  exe = binaryPath();
} catch (error) {
  console.error(error.message);
  process.exit(2);
}
const args = process.argv.slice(2);
if (process.platform !== "win32" && typeof process.execve === "function") {
  try {
    process.execve(exe, [exe, ...args]);
  } catch {
    // A failed replacement leaves this process alive; use the portable fallback.
  }
}
const result = spawnSync(exe, args, { stdio: "inherit", windowsHide: true });
if (result.error) {
  console.error(`canoa: cannot start ${exe}: ${result.error.message}`);
  process.exit(2);
}
process.exitCode = result.signal ? 128 + (constants.signals[result.signal] ?? 0) : (result.status ?? 1);
