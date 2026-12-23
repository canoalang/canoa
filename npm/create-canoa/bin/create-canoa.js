#!/usr/bin/env node
// npm/create-canoa/bin/create-canoa.js: npm create canoa@latest [dir] [options]
import { spawnSync } from "node:child_process";
import { createInterface } from "node:readline/promises";
import { binaryPath } from "canoa/binary";

const TEMPLATES = ["web", "api", "swift", "kotlin", "library", "workspace"];
const args = process.argv.slice(2);
const has = (flag) => args.some((a) => a === flag || a.startsWith(`${flag}=`));

/** True when the arguments hold the folder, the one operand of canoa new. */
function hasFolder() {
  for (let i = 0; i < args.length; i++) {
    if (args[i] === "--") return i + 1 < args.length;
    if (["--template", "--ext", "--message-format"].includes(args[i])) i++;
    else if (!args[i].startsWith("-")) return true;
  }
  return false;
}

/** Asks on the terminal for each argument that canoa new needs and that is missing. */
async function ask() {
  const rl = createInterface({ input: process.stdin, output: process.stderr });
  const question = async (text, choices, fallback) => {
    for (;;) {
      const list = choices ? ` (${choices.join(", ")})` : "";
      const answer = (await rl.question(`${text}${list} [${fallback}]: `)).trim() || fallback;
      if (!choices || choices.includes(answer)) return answer;
    }
  };
  const added = [];
  if (!hasFolder()) added.push(await question("Folder of the new project", null, "canoa-app"));
  if (!has("--template")) added.push("--template", await question("Template", TEMPLATES, "web"));
  if (!has("--ext")) added.push("--ext", await question("Extension of the source files", ["cn", "canoa"], "cn"));
  rl.close();
  return added;
}

let exe;
try {
  exe = binaryPath();
} catch (error) {
  console.error(error.message);
  process.exit(2);
}
let added = [];
if (process.stdin.isTTY && !args.includes("--help")) {
  try {
    added = await ask();
  } catch {
    process.exit(130); // Ctrl-C or Ctrl-D at a question
  }
}
const result = spawnSync(exe, ["new", ...added, ...args], { stdio: "inherit", windowsHide: true });
if (result.error) {
  console.error(`create-canoa: cannot start ${exe}: ${result.error.message}`);
  process.exit(2);
}
process.exitCode = result.status ?? 1;
