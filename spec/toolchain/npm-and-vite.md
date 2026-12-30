# npm packages, the Vite plugin and the build service

This chapter is the normative text for the npm distribution of Canoa, the release of the binaries, the build service `canoa service --stdio`, the Vite plugin `canoa/vite`, the Bun loader `canoa/bun`, the declaration mirror of TypeScript, `canoa sync`, and the template `web`. It makes TOOL9, TOOL10, the parts of TOOL5, FFI8, PRJ2, PRJ3, PRJ5, ID3, ID4, TGT2, TGT6, TEST4 and TEST6 that touch these tools exact enough to implement.

The chapter is about stage [0.1]. A rule of a later stage carries the tag [next] or [later]; section 13 lists these rules.

Other chapters hold the neighbouring rules:

- `architecture.md`: the pipeline, `Snapshot::build`, the workspace, the host layer, the loop of the service (section 13.5 there), span maps and the JavaScript flavour (section 11.6 there).
- `cli-and-projects.md`: every command of the CLI, `canoa.json`, `canoa new` and the other templates.
- `editors-and-lsp.md`: the language server and the editor extensions, which find the executable by PRJ5.
- `testing.md`: the test suites and the CI jobs.
- `../language/interop.md`: foreign imports, foreign TypeScript values, the TypeScript stage of `canoa check` and its check folder (section 12.2 there), and the summary of the declaration mirror (section 10.4 there).
- `../targets/typescript.md`: the TypeScript output, its file names and the TypeScript runtime.

## Contents

1. [Terms](#1-terms)
2. [The parts and who uses them](#2-the-parts-and-who-uses-them)
3. [The npm packages](#3-the-npm-packages)
4. [The release](#4-the-release)
5. [The build service](#5-the-build-service)
6. [The Vite plugin](#6-the-vite-plugin)
7. [The Bun loader](#7-the-bun-loader)
8. [The declaration mirror and TypeScript files that import Canoa](#8-the-declaration-mirror-and-typescript-files-that-import-canoa)
9. [`canoa sync`](#9-canoa-sync)
10. [From `npm create canoa@latest` to a page in the browser](#10-from-npm-create-canoalatest-to-a-page-in-the-browser)
11. [Checks in CI](#11-checks-in-ci)
12. [What was run for this chapter](#12-what-was-run-for-this-chapter)
13. [Later stages](#13-later-stages)
14. [Chapter decisions](#14-chapter-decisions)
15. [Problems in the decisions and the foundation chapters](#15-problems-in-the-decisions-and-the-foundation-chapters)

## 1. Terms

**Executable.** The one Rust program `canoa` (TOOL1), built for one system and one processor.

**Platform package.** An npm package that holds the executable for one system and one processor, for example `@canoa/cli-linux-x64` (TOOL9, ID4).

**Main package.** The npm package `canoa`. It holds JavaScript only: the launcher, `canoa/vite`, `canoa/bun` and `canoa/binary`.

**Launcher.** The file `bin/canoa.js` of the main package. npm links it as the command `canoa` in `node_modules/.bin`.

**System name and processor name.** The values of `process.platform` (`darwin`, `linux`, `win32`) and `process.arch` (`x64`, `arm64`) of Node. A platform package is named with them.

**Service.** The process `canoa service --stdio` (TOOL5, TOOL10). Its loop is `canoa_lsp::run_service` (`architecture.md`, section 13.5).

**Client.** The JavaScript code that starts the service and talks to it: `canoa/vite` and `canoa/bun`.

**Project folder.** The folder of the root `canoa.json` (PRJ1). The service runs in it.

**Build unit.** The modules of the root package and of its dependency packages (PRJ4).

**Pair.** One platform and one build mode of the TypeScript target, for example (`browser`, `debug`). The platform is one of the platforms of the `ts` target, `browser`, `node`, `bun` and `deno` (PRJ1); the mode is `debug` or `release` (TOOL5).

**Mirror configuration.** The pair (the `platform` of the `ts` target in the root `canoa.json`, a build mode). The mode is `debug` in the service, and the mode of the flag `--debug|--release` in `canoa watch` and `canoa sync`, whose default is `--debug` (TOOL5). With the default it is the configuration of the TypeScript stage of `canoa check` (`../language/interop.md`, section 12.2, rule 1). The declaration mirror is printed from a build of this pair. (CD-npm-1)

**Declaration mirror.** The declaration files of FFI8 under `.canoa/types/`, with `.canoa/tsconfig.json` (ID3). Section 8 gives the files.

**Protocol path.** A path in a message of the service: the absolute real path of a file or a folder (symbolic links resolved), with `/` as the separator. On Windows it starts with a drive letter, `C:/app/src/main.cn`. This is the form of a module id in Vite, whose resolver follows symbolic links (`resolve.preserveSymlinks` is `false` by default). `canoa_host` takes the real path from the system. On Windows it removes the verbatim prefix that `std::fs::canonicalize` adds (`\\?\C:\x` becomes `C:/x`, and `\\?\UNC\server\share\x` becomes `//server/share/x`) and writes `/` for each backslash. The root of a protocol path comes from its text, in the same way on every system: for a path that starts with `//`, the server and the share (`//server/share`); for a path that starts with a letter and `:`, the drive letter with its colon (`C:`); else `/`. Two roots are equal when their texts are equal without ASCII case. (CD-npm-2)

**Workspace path.** A path relative to the project folder, with `/` (`architecture.md`, section 1). A file of a dependency package outside the project folder has a path with `..`: `../shared/src/todo.cn` (`cli-and-projects.md`, section 6.2). The service converts the two forms by the package that holds the file. A protocol path lies under the `dir` of a package (section 5.4.1), the longest such `dir` when several match; its workspace path is the workspace path of that package folder, then the rest of the protocol path. The way back joins the `dir` of the package and the rest of the workspace path. A protocol path that lies under no package folder is not a file of the build unit. Every file of the build unit has a workspace path, because every path of `canoa.json` is relative and resolved as text (PRJ4; `cli-and-projects.md`, section 5.3). When the service matches a protocol path to a `dir`, it compares a drive letter without case. (CD-npm-2)

## 2. The parts and who uses them

| Part | What it is | Who starts it | Decision |
| --- | --- | --- | --- |
| `canoa` | the main package: launcher, plugins, `canoa/binary` | the user installs it; `npm create canoa` installs it | TOOL9 |
| `@canoa/cli-<system>-<processor>` | six platform packages, one executable each | the package manager, as an optional dependency of `canoa` | TOOL9, ID4 |
| `create-canoa` | starts `canoa new` | `npm create canoa@latest` | PRJ3 |
| `canoa service --stdio` | the build service | `canoa/vite` and `canoa/bun` | TOOL10 |
| `canoa/vite` | the Vite plugin | `vite.config.ts` | TOOL10 |
| `canoa/bun` | the loader of the Bun runtime | a preload file of `bunfig.toml` | PRJ2 |
| `.canoa/types/`, `.canoa/tsconfig.json` | the declaration mirror | written by the service, `canoa watch` and `canoa sync` | FFI8, ID3 |

The executable is the same file in every channel: in the platform package, in the GitHub Release, and in the binary that an editor or a build hook starts (TOOL8, PRJ5).

## 3. The npm packages

### 3.1 Names

The names are those of ID4:

| Package | Content |
| --- | --- |
| `canoa` | the main package |
| `@canoa/cli-darwin-arm64` | the executable for macOS on arm64 |
| `@canoa/cli-darwin-x64` | the executable for macOS on x64 |
| `@canoa/cli-linux-x64` | the executable for Linux on x64, static musl |
| `@canoa/cli-linux-arm64` | the executable for Linux on arm64, static musl |
| `@canoa/cli-win32-x64` | the executable for Windows on x64 |
| `@canoa/cli-win32-arm64` | the executable for Windows on arm64 |
| `create-canoa` | the starter of `npm create canoa` |

**The fallback names** (ID4, O1). When the scope `@canoa` is not free at the first publish, the scope is `@canoalang`, and every rule of this chapter, of PRJ5 and of TOOL8 reads `@canoalang/cli-<system>-<processor>` in place of `@canoa/cli-<system>-<processor>`. When the name `create-canoa` is not free, the starter is `create-canoalang`, and the command is `npm create canoalang@latest` (the proposal of O1). When the name `canoa` is not free, O1 has no proposal, and the owner decides.

The scope is written in these places, and only there: the constant `SCOPE` of `canoa/binary` (section 3.5), the `optionalDependencies` of section 3.3, the hook files of the templates (`cli-and-projects.md`, section 9), and the lookups of the VS Code and Zed extensions (`editors-and-lsp.md`). A test of the release job (section 4.4, step 2) checks that they agree.

### 3.2 The folder `npm/` of the repository

```text
npm/
  canoa/
    package.json          section 3.3
    tsconfig.json         section 3.9
    bin/canoa.js          the launcher, section 3.5
    src/binary.ts         the export "canoa/binary", section 3.5
    src/service.ts        the client of the service, section 6.2
    src/vite.ts           the export "canoa/vite", section 6.2
    src/bun.ts            the export "canoa/bun", section 7
    lib/                  made by the release job from src/ (section 3.9); not committed
    test/                 the tests of section 11; not published
  cli-darwin-arm64/package.json
  cli-darwin-x64/package.json
  cli-linux-x64/package.json
  cli-linux-arm64/package.json
  cli-win32-x64/package.json
  cli-win32-arm64/package.json
  create-canoa/
    package.json          section 3.8
    bin/create-canoa.js   section 3.8
    test/                 the test of section 11; not published
```

The folder of a platform package holds only its `package.json` in the repository. The release job copies the executable into it (section 4.4). The README of the skeleton names a folder `npm/ts-bridge/`. It is not made: the TypeScript engine of TOOL7 is the `tsc --api` process of the project's own `typescript`, a child process of the language server, not a package of Canoa.

Every `package.json` of `npm/` holds the version `0.0.0` in the repository. The release job writes the version of the tag into each of them (section 4.1).

### 3.3 The main package `canoa`

`npm/canoa/package.json`, as the release job publishes it for the version `0.1.0`:

```json
{
  "name": "canoa",
  "version": "0.1.0",
  "description": "The Canoa compiler, with its Vite plugin and its Bun loader.",
  "license": "MIT OR Apache-2.0",
  "homepage": "https://canoalang.org",
  "repository": { "type": "git", "url": "git+https://github.com/canoalang/canoa.git", "directory": "npm/canoa" },
  "type": "module",
  "bin": { "canoa": "bin/canoa.js" },
  "exports": {
    "./vite": { "types": "./lib/vite.d.ts", "default": "./lib/vite.js" },
    "./bun": { "types": "./lib/bun.d.ts", "default": "./lib/bun.js" },
    "./binary": { "types": "./lib/binary.d.ts", "default": "./lib/binary.js" },
    "./package.json": "./package.json"
  },
  "files": ["bin", "lib"],
  "engines": { "node": ">=24" },
  "peerDependencies": { "typescript": ">=6.0.0", "vite": "^8.3.0" },
  "peerDependenciesMeta": { "typescript": { "optional": true }, "vite": { "optional": true } },
  "optionalDependencies": {
    "@canoa/cli-darwin-arm64": "0.1.0",
    "@canoa/cli-darwin-x64": "0.1.0",
    "@canoa/cli-linux-arm64": "0.1.0",
    "@canoa/cli-linux-x64": "0.1.0",
    "@canoa/cli-win32-arm64": "0.1.0",
    "@canoa/cli-win32-x64": "0.1.0"
  }
}
```

Rules:

1. **The exports.** `canoa/vite` is the Vite plugin (section 6). `canoa/bun` is the Bun loader (section 7). `canoa/binary` gives the path of the executable to any tool (section 3.5). `canoa/package.json` lets a tool read the version. The package has no export `"."`: `import "canoa"` is an error of the module resolver. `lib/service.js` is internal and has no export.
2. **Exact pins.** Each platform package is pinned to the exact version of `canoa`, never a range (TOOL9). A package manager installs only the platform package whose `os` and `cpu` match the machine. The list holds exactly the platform packages that the same release publishes (section 4.4, step 4): two at M4, six from M6 (section 4.5). So no version is pinned that the registry does not have. (CD-npm-13)
3. **`engines`.** The floor is Node 24, the floor of TGT2. Node 24 has `process.execve`, and Vite 8 runs on it. One floor serves the generated code and the tools. (CD-npm-3)
4. **`license`** is the answer of the owner to O2. Every published package holds `LICENSE-APACHE` and `LICENSE-MIT` at its root, and the release job adds these two names to `files`.
5. **`vite`** is an optional peer dependency with the range `^8.3.0`. The plugin needs Vite 8: the hook filters, `this.environment`, `hotUpdate` and `moduleType` (`canoa-specs/survey/research-npm-vite.md`, sections 11 and 12). It also needs the hook `closeServer`, which Vite 8.3.0 added (section 6.3).
6. **`typescript`** is an optional peer dependency (TOOL9). Section 3.7 gives the range and the table of supported versions.
7. **No `scripts`.** The package has no `preinstall`, `install`, `postinstall` or `prepare` script (section 3.6).

### 3.4 The platform packages

`npm/cli-linux-x64/package.json`, as the release job publishes it:

```json
{
  "name": "@canoa/cli-linux-x64",
  "version": "0.1.0",
  "description": "The canoa executable for Linux on x64 (static, musl).",
  "license": "MIT OR Apache-2.0",
  "repository": { "type": "git", "url": "git+https://github.com/canoalang/canoa.git", "directory": "npm/cli-linux-x64" },
  "os": ["linux"],
  "cpu": ["x64"],
  "files": ["canoa"],
  "preferUnplugged": true
}
```

The six packages differ only in the fields of this table and in `repository.directory`, which is `npm/<folder>`. The `description` is "The canoa executable for <words>.":

| Folder | `name` | `os` | `cpu` | The file in `files` | The words in `description` |
| --- | --- | --- | --- | --- | --- |
| `cli-darwin-arm64` | `@canoa/cli-darwin-arm64` | `darwin` | `arm64` | `canoa` | macOS on arm64 |
| `cli-darwin-x64` | `@canoa/cli-darwin-x64` | `darwin` | `x64` | `canoa` | macOS on x64 |
| `cli-linux-x64` | `@canoa/cli-linux-x64` | `linux` | `x64` | `canoa` | Linux on x64 (static, musl) |
| `cli-linux-arm64` | `@canoa/cli-linux-arm64` | `linux` | `arm64` | `canoa` | Linux on arm64 (static, musl) |
| `cli-win32-x64` | `@canoa/cli-win32-x64` | `win32` | `x64` | `canoa.exe` | Windows on x64 |
| `cli-win32-arm64` | `@canoa/cli-win32-arm64` | `win32` | `arm64` | `canoa.exe` | Windows on arm64 |

Rules:

1. The executable stands at the root of the package, with the name `canoa` (`canoa.exe` on Windows). PRJ5 (rule 2) and the editors find it there.
2. A platform package has no `main`, no `exports` and no `bin`. So a resolver can resolve `<name>/package.json`, and no command name is linked for it.
3. There is no `libc` field. The Linux executables are static and run on glibc and on musl systems (TOOL9). Section 4.3 gives the one case that adds `libc`.
4. `preferUnplugged: true` makes Yarn Plug'n'Play unpack the package, because an executable inside a zip archive cannot start.
5. In the tarball the executable has the mode `0755` (section 4.4, step 5).

### 3.5 The launcher and `canoa/binary`

`npm/canoa/src/binary.ts` (built to `lib/binary.js`, section 3.9):

```ts
// npm/canoa/src/binary.ts: the export "canoa/binary".
import { createRequire } from "node:module";
import path from "node:path";

const require = createRequire(import.meta.url);

/** The npm scope of the platform packages (ID4); "@canoalang" when "@canoa" is not free (section 3.1). */
const SCOPE = "@canoa";

/** The name of the platform package of this machine, for example "@canoa/cli-linux-x64". */
export function platformPackage(): string {
  return `${SCOPE}/cli-${process.platform}-${process.arch}`;
}

/** The absolute path of the canoa executable. Throws an Error with the repair steps when it is missing. */
export function binaryPath(): string {
  const fromEnv = process.env["CANOA_BINARY"];
  if (fromEnv) return fromEnv;
  const pkg = platformPackage();
  let dir: string;
  try {
    dir = path.dirname(require.resolve(`${pkg}/package.json`));
  } catch {
    throw new Error(missing(pkg));
  }
  const { version } = require("../package.json") as { version: string };
  const { version: found } = require(`${pkg}/package.json`) as { version: string };
  if (found !== version) {
    throw new Error([
      `canoa: the package ${pkg} has the version ${found}, and canoa has the version ${version}.`,
      "Remove node_modules and install again, or set CANOA_BINARY to the path of a canoa executable.",
    ].join("\n"));
  }
  const exe = path.join(dir, process.platform === "win32" ? "canoa.exe" : "canoa");
  return process.platform === "win32" && exe.length >= 248 ? `\\\\?\\${exe}` : exe;
}

function missing(pkg: string): string {
  const { optionalDependencies = {} } = require("../package.json") as { optionalDependencies?: Record<string, string> };
  const systems = Object.keys(optionalDependencies).map((name) => name.slice(`${SCOPE}/cli-`.length));
  return [
    `canoa: the package ${pkg} is not installed, so the canoa executable was not found.`,
    "Causes and repairs:",
    `- This system (${process.platform}-${process.arch}) has no canoa package. This version of canoa supports`,
    `  ${systems.join(", ")}.`,
    "- The install left out optional dependencies (--omit=optional, --no-optional). Install again without it.",
    "- node_modules was copied from another system (a container, WSL, another computer). Remove node_modules",
    "  and install again on this system.",
    "- The lockfile was written on another system and lists only its package. Remove node_modules and the",
    `  lockfile entries of ${SCOPE}/cli-*, then install again.`,
    "- Or set CANOA_BINARY to the path of a canoa executable.",
  ].join("\n");
}
```

`npm/canoa/bin/canoa.js`, the launcher, in full:

```js
#!/usr/bin/env node
// npm/canoa/bin/canoa.js: the launcher of the command canoa.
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
    // Fall through to spawnSync.
  }
}
const result = spawnSync(exe, args, { stdio: "inherit", windowsHide: true });
if (result.error) {
  console.error(`canoa: cannot start ${exe}: ${result.error.message}`);
  process.exit(2);
}
process.exitCode = result.signal ? 128 + (constants.signals[result.signal] ?? 0) : (result.status ?? 1);
```

The rules of the lookup, in this order:

1. **`CANOA_BINARY`.** When the environment variable is set and not empty, its value is the path. This is rule 1 of PRJ5. Nothing checks the file before it starts.
2. **The platform package, from the main package.** `createRequire` is made from the file of `canoa/binary` itself, so the platform package is resolved from the folder of the main package and not from the project. Under pnpm, Yarn and the isolated linker of Bun the project cannot resolve the platform package, and the main package can (`canoa-specs/survey/research-npm-vite.md`, section 6). This is the JavaScript form of rule 2 of PRJ5.
3. **The file name.** `canoa`, or `canoa.exe` on Windows, in the folder of the platform package.
4. **Long paths on Windows.** A path of 248 characters or more gets the prefix `\\?\`.
5. **No `PATH`.** The launcher never looks at `PATH`. The `canoa` on `PATH` can be this launcher, and then the launcher would start itself. Rule 3 of PRJ5 is for build hooks and editors only.
6. **The message** of a missing platform package names the systems of the `optionalDependencies` of the installed main package, so it fits the release that the user has (section 3.3, rule 2).
7. **The version.** The platform package must have the version of the main package. The exact pins give that; after a broken install the lookup fails with a message that names both versions, and the launcher ends with status 2. (CD-npm-8)

The rules of the start:

1. **Unix.** When `process.execve` exists (Node 22.15 and later, Bun 1.4), the launcher replaces its own process with the executable. No Node process stays in memory, and signals, the exit status and the terminal reach the executable directly. This matters for `canoa lsp` and `canoa watch`.
2. **Windows, Deno, and a failed `execve`.** The launcher runs the executable as a child with `spawnSync` and the inherited standard streams. It exits with the status of the child. A child that a signal ended gives `128 + n`, where `n` is the number of the signal, as a shell does.
3. **Exit code 2** when the executable is not found or cannot start: this is the code of a configuration error (TOOL5).
4. The launcher adds no argument, reads no `canoa.json` and checks no version. The versions are equal by the exact pins (section 3.3, rule 2).

The launcher costs one start of Node, about 26 ms (`canoa-specs/survey/research-npm-vite.md`, section 4). So no tool starts the launcher in a loop: the plugins (section 6.2), the build hooks (PRJ5) and the editors (TOOL8) start the executable itself.

**`canoa --exe-path`** (TOOL5) prints the absolute path of the running executable, with the symbolic links resolved, and a line end. An editor that found `canoa` on `PATH` runs it to learn the real file, because the file on `PATH` can be the launcher or a `.cmd` file that a language client cannot start (TOOL8).

### 3.6 No install script

No package of this chapter has an install script (TOOL9). The reasons:

1. npm 12 skips the install scripts of dependencies, pnpm 11 and later fails the install, and Yarn 4 and Bun 1.4 skip them (`canoa-specs/survey/research-npm-vite.md`, section 3). A package that needs a script is broken for a new user.
2. The launcher needs no script: it is JavaScript that finds the executable when it runs.
3. The platform package is a normal optional dependency, and the package manager chooses it by `os` and `cpu`. A download at install time or at the first run would break behind a mirror of the registry and would bypass the integrity check of the lockfile.

The project of a user may have its own scripts. They are not install scripts of a dependency, and this rule does not cover them.

### 3.7 `typescript` and the table of supported versions

`typescript` is an optional peer dependency of `canoa` (TOOL9). A Swift, Rust or Kotlin project downloads no TypeScript, and a web project uses the `typescript` that it has.

**The range** of the peer dependency is `>=6.0.0`: the oldest version of the table, with no upper bound. A version outside a peer range makes npm report a conflict at install time, and the compiler accepts every version: it runs a version that is not in the table, with a note that names the table (`../language/interop.md`, section 12.1, rule 1). So the range only keeps out the versions that are older than the table. When lab L4 changes the oldest version of the table, the range changes with it. (CD-npm-4)

**The table** is "the supported `tsc` versions" of FFI5a, FFI11, TEST3 and the gate of M7 (TOOL9). It is one constant of `canoa_host`, the crate that finds and runs `tsc` (`architecture.md`, section 13.2, rule 3):

```rust
// crates/canoa_host/src/lib.rs
/// The supported minor versions of `tsc` (TOOL9), oldest first. Lab L4 fixes the content.
pub const SUPPORTED_TSC: &[(u16, u16)] = &[(6, 0), (7, 0), (7, 1)];
```

(CD-npm-5) The content is the proposal of TOOL9 until lab L4 ends:

| Minor | How Canoa runs it (`../language/interop.md`, section 12.1, rule 1) | The check of FFI11 and stage B | The editor part of FFI5a (TOOL7) | TEST3 |
| --- | --- | --- | --- | --- |
| 6.0 | `<typescript>/bin/tsc` with `node`, or with `bun` when there is no `node` | yes | no: `tsc --api` needs 7.0 or later | the oldest version |
| 7.0 | the file `lib/tsc` of `@typescript/typescript-<system>-<processor>` | yes | yes; the oldest version of the gate of M7 | the newest version while 7.1 has no stable release |
| 7.1 | the same | yes | yes | the newest version from its first stable release |

TEST3 runs only stable releases: the first and the last row that have one, pinned in `tests/conformance/package.json` (`testing.md`, section 7). Lab L4 keeps a row, and a later release adds one, only for a minor version that has a stable release (TOOL9).

A version is in the table when its major and minor numbers are a row; the patch number does not matter. A version older than the first row and a version newer than the last row are run, with the note of `../language/interop.md`, section 12.1, rule 1. The table changes only with a release of Canoa.

### 3.8 `create-canoa`

`npm/create-canoa/package.json`, as the release job publishes it:

```json
{
  "name": "create-canoa",
  "version": "0.1.0",
  "description": "Creates a Canoa project: npm create canoa@latest.",
  "license": "MIT OR Apache-2.0",
  "repository": { "type": "git", "url": "git+https://github.com/canoalang/canoa.git", "directory": "npm/create-canoa" },
  "type": "module",
  "bin": { "create-canoa": "bin/create-canoa.js" },
  "files": ["bin"],
  "engines": { "node": ">=24" },
  "dependencies": { "canoa": "0.1.0" }
}
```

`npm/create-canoa/bin/create-canoa.js`, in full:

```js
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
```

Rules (PRJ3):

1. `npm create canoa@latest [dir] [-- options]` runs `create-canoa` with the arguments. `create-canoa` asks for the values that are missing, then runs `canoa new` with the answers first and all its own arguments after them, in their order. So `npm create canoa@latest my-app -- --template web --ext cn` runs `canoa new my-app --template web --ext cn` and asks nothing. (CD-npm-6)
2. **The questions.** When the standard input is a terminal, `create-canoa` asks on standard error, in this order, for each value that the arguments do not give:

   | Question | Answers | An empty answer |
   | --- | --- | --- |
   | `Folder of the new project [canoa-app]: ` | any folder | `canoa-app` |
   | `Template (web, api, swift, kotlin, library, workspace) [web]: ` | one of the six names; another answer asks again | `web` |
   | `Extension of the source files (cn, canoa) [cn]: ` | `cn` or `canoa`; another answer asks again | `cn` (ID2) |

   A flag counts in both forms, `--template web` and `--template=web` (`cli-and-projects.md`, section 3.2). Ctrl-C or Ctrl-D at a question ends `create-canoa` with exit code 130, and nothing is written. With `--help` nothing is asked: `canoa new` prints its help.
3. **No terminal.** When the standard input is not a terminal (CI, a pipe), nothing is asked: `canoa new` gets the arguments as they are, and it reports a missing folder or a missing `--template` as a usage error with exit code 2 (`cli-and-projects.md`, section 4.13).
4. **One implementation.** `canoa new` checks the values and writes the files; `create-canoa` has no template of its own (PRJ3).
5. `canoa` is a normal dependency with the exact version of `create-canoa`. npm installs it, and its platform package, into its cache of `npm create` packages.
6. The exit status is the status of `canoa new`.

### 3.9 How the main package is built

The sources of `canoa/vite`, `canoa/bun`, `canoa/binary` and the client are TypeScript files in `npm/canoa/src/`. The release job compiles them to `npm/canoa/lib/` with `tsc -p npm/canoa`, using the newest `typescript` of the table of section 3.7. The output is JavaScript and declaration files. The package ships JavaScript, because Node does not strip types from a file inside `node_modules`, and Vite loads `vite.config.ts` with the plugin as a package of `node_modules`. The launcher `bin/canoa.js` is JavaScript in the repository. (CD-npm-7)

`npm/canoa/tsconfig.json`:

```json
{
  "compilerOptions": {
    "target": "es2024",
    "module": "nodenext",
    "rootDir": "src",
    "outDir": "lib",
    "declaration": true,
    "rewriteRelativeImportExtensions": true,
    "strict": true,
    "noUncheckedIndexedAccess": true,
    "exactOptionalPropertyTypes": true,
    "erasableSyntaxOnly": true,
    "verbatimModuleSyntax": true,
    "isolatedDeclarations": true,
    "noImplicitOverride": true,
    "noPropertyAccessFromIndexSignature": true,
    "noImplicitReturns": true,
    "noFallthroughCasesInSwitch": true,
    "noUnusedLocals": true,
    "noUnusedParameters": true,
    "types": ["node"]
  },
  "include": ["src"]
}
```

These are the settings of TEST3. The sources import each other with the `.ts` extension, and `rewriteRelativeImportExtensions` writes `.js` into `lib/`. The development dependencies of the build (`typescript`, `@types/node`, `vite`) live in the root `package.json` of the repository, not in `npm/canoa/package.json`.

## 4. The release

### 4.1 The version rule

One version for everything that one tag releases (TOOL9):

1. The version is the `version` of the Cargo workspace (`architecture.md`, section 18.2, rule 1). The executable reports it in `canoa --version`, in the manifest of PRJ6, and in the answer of the request `project` (section 5.4.1).
2. The tag is `v<version>`, for example `v0.1.0`.
3. The npm packages of section 3.1 that the release publishes carry that version. The main package pins its platform packages to it (section 3.3, rule 2), and `create-canoa` pins `canoa` to it.
4. The GitHub Release of the tag holds the same executables (section 4.4, step 8).
5. The release job fails when the tag differs from the version of the workspace.
6. A version with a pre-release part (`0.2.0-rc.1`) goes to the npm dist-tag `next`; every other version goes to `latest`.
7. **Before 0.1.** The releases of M4 and M5 (section 4.5) have the versions `0.0.<n>`, with `n` from 1 and no pre-release part, so they go to `latest`, and `npm install canoa` and `npm create canoa@latest` give them. The version `0.1.0` is the release of M6. (CD-npm-46)

The Vite plugin compares the version of the executable (the `version` of `project`) with the version of the main package, and stops when they differ and `CANOA_BINARY` is not set (section 6.2). It compares before it looks at the errors of `project` (section 6.8, rule 1), because an executable of another version can report wrong errors. With the exact pins they differ only after a broken install, for example a platform package left from another version. `CANOA_BINARY` may name an executable of any version, so the check is off then. The Bun loader does not ask the executable; the lookup of section 3.5, rule 7 compares the versions of the two packages for every user. (CD-npm-8)

### 4.2 The six executables

| Platform package | Rust target | Runner of the build | Command | Linking |
| --- | --- | --- | --- | --- |
| `linux-x64` | `x86_64-unknown-linux-musl` | Linux x64 | `cargo zigbuild --release --locked -p canoa_cli --target x86_64-unknown-linux-musl` | static |
| `linux-arm64` | `aarch64-unknown-linux-musl` | Linux x64 | `cargo zigbuild --release --locked -p canoa_cli --target aarch64-unknown-linux-musl` | static |
| `darwin-arm64` | `aarch64-apple-darwin` | macOS arm64 | `cargo build --release --locked -p canoa_cli --target aarch64-apple-darwin` | the system libraries of macOS |
| `darwin-x64` | `x86_64-apple-darwin` | macOS arm64 | `cargo build --release --locked -p canoa_cli --target x86_64-apple-darwin` | the system libraries of macOS |
| `win32-x64` | `x86_64-pc-windows-msvc` | Windows x64 | `cargo build --release --locked -p canoa_cli --target x86_64-pc-windows-msvc` | static C runtime |
| `win32-arm64` | `aarch64-pc-windows-msvc` | Windows x64 | `cargo build --release --locked -p canoa_cli --target aarch64-pc-windows-msvc` | static C runtime |

Rules:

1. **The toolchain** is Rust 1.98, the `rust-version` of the workspace (`architecture.md`, section 18.2, rule 2). The job runs `rustup default 1.98` before it builds, because the workspace has no `rust-toolchain.toml`. So the same tag gives the same executable on a later day. (CD-npm-9)
2. **The profile** is the release profile of the workspace: `lto = "fat"`, `codegen-units = 1`, `strip = "symbols"`, and `panic = "unwind"` (`architecture.md`, sections 16 and 18.2).
3. **Static Linux.** The musl targets of Rust link the C runtime statically by default. `cargo zigbuild` gives the linker for both processors. The job checks each Linux executable: `file` names it "statically linked", and `ldd` says "not a dynamic executable". The executable uses the allocator of musl, because the compiler has no C code (TOOL1) and TOOL4 lists no allocator crate. TEST4 measures the cost (section 4.3).
4. **Static Windows.** The Windows builds set `RUSTFLAGS="-C target-feature=+crt-static"`, so the executable needs no Visual C++ runtime on the machine. (CD-npm-10)
5. **Cross builds.** `darwin-x64` is built on the arm64 runner, and `win32-arm64` on the x64 runner. `linux-arm64` is built on the x64 runner.

### 4.3 The glibc fallback rule

TEST4 runs the compiler benchmark (`architecture.md`, section 17) with the static musl executable and with a glibc executable of the same commit, with all cores. When the musl executable is more than 10% slower on a budget of the compiler, the next release changes the Linux packages:

1. `@canoa/cli-linux-x64` and `@canoa/cli-linux-arm64` hold glibc builds, for `x86_64-unknown-linux-gnu.2.28` and `aarch64-unknown-linux-gnu.2.28` with `cargo zigbuild`. The executables then run on glibc 2.28 and later. Their `package.json` adds `"libc": ["glibc"]`. (CD-npm-11)
2. Two packages are added: `@canoa/cli-linux-x64-musl` and `@canoa/cli-linux-arm64-musl`, with the static musl builds and `"libc": ["musl"]` (TEST4).
3. `canoa` lists eight platform packages in `optionalDependencies`.
4. **The lookup** in `binaryPath()`, in PRJ5 (rule 2) and in the editors (TOOL8) takes the folder `@canoa/cli-<system>-<processor>` when it exists, and else `@canoa/cli-<system>-<processor>-musl`. npm, pnpm, Yarn and Bun skip a package whose `libc` does not match the machine (`canoa-specs/survey/research-npm-vite.md`, section 5). So on a musl system only the `-musl` package is installed, and on a glibc system the glibc package is installed and found first. No tool detects the C library. (CD-npm-12)
5. The change is a release of its own, and its notes name the measurement.
6. The smoke job and the install test of section 4.4 (steps 4 and 6) for a `-musl` package run in an Alpine Linux container on the runner of its processor. The glibc packages keep the machines of section 4.4.

Until TEST4 asks for it, none of this applies, and the six packages of section 3.1 are the whole list.

### 4.4 The release job

The release job runs on a push of a tag `v*` to `canoalang/canoa`. Its steps, in order. A step that fails stops the job, and nothing is published.

1. **Check the version** (section 4.1, rule 5).
2. **Build** the six executables of section 4.2. Write the version into every `package.json` of `npm/`. Build `npm/canoa/lib/` (section 3.9). Check that the scope of the platform packages is the same in every place that section 3.1 lists.
3. **Test on the hosts of TEST6.** Linux x64, macOS arm64 and Windows x64 run their jobs of TEST6 with the executable of their own system and processor.
4. **Smoke test on every platform.** For each platform package of the stage (section 4.5), a job on a machine of that system and processor runs `canoa --version`, `canoa new` with the template `library` into an empty folder, and `canoa check` in that folder. The machines: the three hosts of TEST6; a Linux arm64 runner; a Windows arm64 runner; and for `darwin-x64` the macOS arm64 runner through Rosetta 2 (`arch -x86_64`). A red smoke job fails the step, so the release publishes nothing. A release never leaves out a platform package of its stage (TOOL9, TEST6). The job removes every platform package outside the stage from the `optionalDependencies` of `npm/canoa/package.json` before step 5 (section 3.3, rule 2). A user on a platform without a package gets the message of section 3.5. (CD-npm-13)
5. **Pack.** Copy each executable into the folder of its platform package, set the mode `0755`, and run `npm pack` in each folder of `npm/`. The job lists each tarball with `tar -tvzf` and fails when the executable in it does not have the mode `-rwxr-xr-x`. A file that an artifact upload of GitHub passes on can lose the mode, so the job sets it again after each download.
6. **Install test.** A registry on `127.0.0.1` serves the tarballs of step 5. On Linux x64 (glibc), on Alpine Linux (musl), on macOS arm64 and on Windows x64, when the release has the platform package of that system, a job installs `canoa` with npm, pnpm, Yarn (with `nodeLinker: node-modules` and with Plug'n'Play) and Bun, and runs `npx canoa --version` and `npm create canoa@<version> app -- --template web --ext cn` (with `--template library` before M5, which brings the template `web`). For pnpm and Yarn the job turns off the age gate of new versions (`minimumReleaseAge`, `npmMinimalAgeGate`). On the machines of step 4 for `linux-arm64` and `win32-arm64`, and on the macOS arm64 runner for `darwin-x64`, a job does the same with npm only, when that platform package belongs to the stage. The job of `darwin-x64` installs an x64 Node with `actions/setup-node` and `architecture: x64`. So npm and the launcher choose `darwin-x64` by `process.arch`, and its executable runs through Rosetta 2. Every job of this step then runs `npx canoa check` in `app`. So `npm install canoa`, `canoa new` and `canoa check` pass on every published platform, as the gate of M6 asks (TEST6).
7. **Publish to npm** with trusted publishing: the job runs on a runner of GitHub, with the permission `id-token: write`, npm 11.5.1 or later and Node 22.14 or later. npm then adds a provenance statement to each package. The job stages the packages with `npm stage publish`, and a person approves them with two-factor authentication, in two batches:
   1. the published platform packages;
   2. after the first batch is visible in the registry, `canoa`, then `create-canoa`.
   So a user who installs `canoa` always finds its platform package (TOOL9; `canoa-specs/survey/research-npm-vite.md`, section 8).
8. **Publish the GitHub Release** of the tag. It holds one archive for each published executable: `canoa-<version>-<system>-<processor>.tar.gz` with the file `canoa` for macOS and Linux, and `canoa-<version>-win32-<processor>.zip` with the file `canoa.exe` for Windows. Each archive also holds `LICENSE-APACHE` and `LICENSE-MIT`. The executable in an archive is the same file as in the platform package. The file `SHA256SUMS` lists the SHA-256 of each archive. Machines without Node take the executable from here and put it on `PATH` or name it in `CANOA_BINARY` (TOOL9, PRJ5).

**The first publish.** A trusted publisher of npm is set for each package, and only for a package that exists. So the owner publishes version `0.0.0` of each of the eight packages one time by hand, with a placeholder content and the dist-tag `placeholder`, so that the first release of M4 can be `0.0.1` (section 4.1, rule 7), and then sets the trusted publisher of each package to the workflow of the release job. Each package has the setting "Require two-factor authentication and disallow tokens". (Whether npm still needs the package to exist first was not verified here; `canoa-specs/survey/research-npm-vite.md`, section 21.)

### 4.5 Stages

| Step of ROAD | What is published |
| --- | --- |
| M4 | `canoa` with `canoa/binary` and the launcher; `@canoa/cli-linux-x64` and `@canoa/cli-darwin-arm64` (TOOL9); `create-canoa`; versions `0.0.<n>` (section 4.1, rule 7) |
| M5 | `canoa/vite` and `canoa/bun`, the service (section 5) and the template `web` (CD-npm-14) |
| M6 | the other four platform packages (TOOL9); the release 0.1 |

Before M5 the main package has no export `./vite` and no export `./bun`. So the Vite host of the gate of M4 uses files on disk. It keeps files on disk after M5, so the gate keeps its commands (ROAD, rule 2), and the example `web/` uses the plugin. Its `canoa.json` sets `"out": "."` in `targets.ts`, because a `ts` target with the platform `browser` has no default output folder (`cli-and-projects.md`, section 8.1). Its `build` script runs `canoa build` before `vite build`, and its TypeScript files import `./x.cn.ts` (FFI8; TEST5).

## 5. The build service

The service is the loop `canoa_lsp::run_service` (`architecture.md`, section 13.5; TOOL10). This section gives its start, its messages and its rules. `architecture.md`, section 13.5 gives what each request computes with `Snapshot::build`; this section repeats that only where the protocol needs it.

### 5.1 The command

```text
canoa service --stdio
```

1. The service reads requests on standard input and writes answers on standard output. It writes its log on standard error. The flag `--stdio` is required; with no flag the command exits with 2 and the message "canoa service: the only transport is --stdio." (TOOL5). Any argument other than `--stdio`, also `--message-format` and `--timings`, writes the line "canoa service takes no argument except --stdio." to standard error and exits with 2. This test comes before the test of `--stdio`. `--help` is the one exception: it prints the help of the command and exits with 0 (`cli-and-projects.md`, section 4.15).
2. The service runs in the current folder. A client starts it in the project folder (section 6.2, `findProject`). The project folder of the service is the real path of its current folder. When the current folder has no `canoa.json`, the service writes the message "canoa service: no canoa.json in <folder>." on standard error and exits with 2. The service does not look in the folders above: the client has done that. (CD-npm-15)
3. One service serves one project folder. A process that needs two projects starts two services.

### 5.2 Frames

The transport is the transport of the language server (TOOL10; `architecture.md`, section 13.5):

1. A **frame** is a header part, the four bytes `\r\n\r\n`, and a body.
2. The header part holds one or more lines `Name: value`, separated by `\r\n`. The header `Content-Length` is required; its value is the length of the body in bytes, as decimal digits. Other headers, `Content-Type` included, are read and ignored.
3. The **body** is one JSON-RPC 2.0 message in UTF-8: a request, a notification or an answer. A batch (a JSON array) is not used.
4. There is **no handshake**. The first frame of the client is a request. The service sends no request and no notification of its own.
5. **Order.** The service answers the requests one at a time, in the order in which they arrive (`architecture.md`, section 13.5: one thread owns the workspace). A client may send a request before the answer of the previous one; it then waits for each answer by its `id`.
6. A notification (a message without `id`) gets no answer. The service ignores every notification, also `exit` and `$/cancelRequest`. (CD-npm-16)

A request:

```text
Content-Length: 127\r\n
\r\n
{"jsonrpc":"2.0","id":3,"method":"transform","params":{"path":"/home/ann/app/src/main.cn","platform":"browser","mode":"debug"}}
```

(The `\r\n` stand for the two bytes; the length is the length of the body.)

An answer:

```json
{ "jsonrpc": "2.0", "id": 3, "result": { "code": "…", "map": { "version": 3, "…": "…" }, "diagnostics": [] } }
```

An error answer:

```json
{ "jsonrpc": "2.0", "id": 3, "error": { "code": -32602, "message": "transform: /home/ann/app/README.md is not a source file of the build unit." } }
```

### 5.3 Shared values

The schemas below use JSON Schema 2020-12. `$defs` of this section are shared by the methods of section 5.4.

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "https://canoalang.org/schema/service/0.1/defs.json",
  "$defs": {
    "Path": { "type": "string", "description": "A protocol path: absolute, with / as the separator." },
    "Platform": { "enum": ["browser", "node", "bun", "deno"] },
    "Mode": { "enum": ["debug", "release"] },
    "Label": {
      "type": "object",
      "required": ["path", "line", "column", "message"],
      "additionalProperties": false,
      "properties": {
        "path": { "$ref": "#/$defs/Path" },
        "line": { "type": "integer", "minimum": 1 },
        "column": { "type": "integer", "minimum": 0 },
        "message": { "type": "string" }
      }
    },
    "Diagnostic": {
      "type": "object",
      "required": ["code", "severity", "path", "start", "end", "line", "column", "endLine", "endColumn", "message", "labels", "notes"],
      "additionalProperties": false,
      "properties": {
        "code": { "type": "string", "pattern": "^CN[0-9]{4}$" },
        "severity": { "enum": ["error", "warning", "hint"] },
        "path": { "$ref": "#/$defs/Path" },
        "start": { "type": "integer", "minimum": 0 },
        "end": { "type": "integer", "minimum": 0 },
        "line": { "type": "integer", "minimum": 1 },
        "column": { "type": "integer", "minimum": 0 },
        "endLine": { "type": "integer", "minimum": 1 },
        "endColumn": { "type": "integer", "minimum": 0 },
        "message": { "type": "string" },
        "labels": { "type": "array", "items": { "$ref": "#/$defs/Label" } },
        "notes": { "type": "array", "items": { "type": "string" } }
      }
    },
    "SourceMap": {
      "type": "object",
      "required": ["version", "file", "sources", "sourcesContent", "names", "mappings"],
      "additionalProperties": false,
      "properties": {
        "version": { "const": 3 },
        "file": { "type": "string" },
        "sources": { "type": "array", "items": { "type": "string" }, "minItems": 1, "maxItems": 1 },
        "sourcesContent": { "type": "array", "items": { "type": "string" }, "minItems": 1, "maxItems": 1 },
        "names": { "type": "array", "maxItems": 0 },
        "mappings": { "type": "string" }
      }
    }
  }
}
```

**A diagnostic** in a message is the `Diagnostic` value of `architecture.md`, section 5.5, at the border of the service (CD-npm-17):

| Field | Value |
| --- | --- |
| `code` | the code, `CN` and four digits |
| `severity` | the severity in lower case |
| `path` | the protocol path of the file of the primary span; for a diagnostic of a project step, the root `canoa.json` |
| `start`, `end` | the primary span, in UTF-8 bytes from the start of the file |
| `line`, `column` | the start of the primary span: the line from 1, the column from 0 in UTF-16 code units (`LineIndex::line_col` with `Encoding::Utf16`, line plus 1) |
| `endLine`, `endColumn` | the end of the primary span, in the same units |
| `message` | the message |
| `labels` | each label: its file as a protocol path, the start of its span as a line from 1 and a column from 0 in UTF-16 code units, and its message |
| `notes` | the notes |

The fixes and the mark `unnecessary` of the value are not sent in 0.1. A line from 1 and a column from 0 are the units of `this.error` and `this.warn` of a Vite plugin, so the plugin passes them on with no change. A list of diagnostics is in the order of `architecture.md`, section 5.5.

### 5.4 The methods

Five methods exist, as TOOL10 names them. `project` gives the plugin the packages before the first transform (section 6.2), and `runtime` gives the module `virtual:canoa/runtime`, which is a module of its own in Vite. Both clients need the source folder of the root package for `virtual:canoa/host` (sections 6.2 and 7). (CD-npm-18)

| Method | Params | Result | When the client sends it |
| --- | --- | --- | --- |
| `project` | `{}` | `{version, root, packages, serverPlatform, optimize, diagnostics}` | the `config` hook of `canoa/vite`: at each start and restart of Vite, and for each worker build; the Bun loader at its start (section 7) |
| `transform` | `{path, platform, mode}` | `{code, map, diagnostics}` | Vite or Bun loads a `.cn` or `.canoa` module |
| `runtime` | `{platform, mode}` | `{code}` | Vite loads `virtual:canoa/runtime`; the Bun loader at its start |
| `update` | `{path, text}` | `{changed}` | a file of the project changed on disk |
| `shutdown` | `{}` or no `params` | `null` | the client closes |

#### 5.4.1 `project`

The request:

```json
{
  "$id": "https://canoalang.org/schema/service/0.1/project.params.json",
  "type": "object", "additionalProperties": false, "properties": {}
}
```

The result:

```json
{
  "$id": "https://canoalang.org/schema/service/0.1/project.result.json",
  "type": "object",
  "required": ["version", "root", "packages", "serverPlatform", "optimize", "diagnostics"],
  "additionalProperties": false,
  "properties": {
    "version": { "type": "string" },
    "root": { "$ref": "defs.json#/$defs/Path" },
    "packages": {
      "type": "array",
      "items": {
        "type": "object", "required": ["name", "dir", "src"], "additionalProperties": false,
        "properties": {
          "name": { "type": ["string", "null"] },
          "dir": { "$ref": "defs.json#/$defs/Path" },
          "src": { "$ref": "defs.json#/$defs/Path" }
        }
      }
    },
    "serverPlatform": { "enum": ["node", "bun", "deno"] },
    "optimize": { "type": "array", "items": { "type": "string" } },
    "diagnostics": { "type": "array", "items": { "$ref": "defs.json#/$defs/Diagnostic" } }
  }
}
```

The fields:

1. `version`: the version of the executable (section 4.1).
2. `root`: the protocol path of the project folder.
3. `packages`: the packages of the build unit. The first one is the root package; the dependency packages follow, sorted by name. `name` is the `name` of the `canoa.json` of the package, or `null` when it has none (only a root package may lack it). `dir` is the protocol path of the folder of the `canoa.json` of the package, and `src` is the protocol path of its source folder (PRJ1, PRJ4).
4. `serverPlatform`: the `serverPlatform` of the `ts` target of the root `canoa.json`, or `node` when the key is missing (PRJ1).
5. `optimize`: the bare specifiers of npm packages that the plugin gives to `optimizeDeps.include` (TOOL10). Section 5.4.6 gives the rule.
6. `diagnostics`: the diagnostics with the severity `error`, and only those, of the current workspace: the errors of the project model and of a `build` with `Files::All` and `Goal::Facts`. The first `project` takes the build of the start (section 5.5, step 3); a later one runs the build again, which the memo cells make cheap when nothing changed (`architecture.md`, section 12.1). The client decides what stops it (section 6.8).

Each `project` answers from the current state of the workspace, so a `project` after an `update` of a `canoa.json` gives the new packages and the new list `optimize`. When the project model has an error (a CN5xxx code), `packages` and `optimize` are empty, `serverPlatform` is `node`, and `diagnostics` holds the error. (CD-npm-47)

Errors: -32002 when the root `canoa.json` is valid and has no `ts` target, and -32003 while the service keeps the error of section 5.5, step 1 (section 5.6).

#### 5.4.2 `transform`

The request:

```json
{
  "$id": "https://canoalang.org/schema/service/0.1/transform.params.json",
  "type": "object", "required": ["path", "platform", "mode"], "additionalProperties": false,
  "properties": {
    "path": { "$ref": "defs.json#/$defs/Path" },
    "platform": { "$ref": "defs.json#/$defs/Platform" },
    "mode": { "$ref": "defs.json#/$defs/Mode" }
  }
}
```

The result:

```json
{
  "$id": "https://canoalang.org/schema/service/0.1/transform.result.json",
  "type": "object", "required": ["code", "map", "diagnostics"], "additionalProperties": false,
  "properties": {
    "code": { "type": ["string", "null"] },
    "map": { "oneOf": [{ "$ref": "defs.json#/$defs/SourceMap" }, { "type": "null" }] },
    "diagnostics": { "type": "array", "items": { "$ref": "defs.json#/$defs/Diagnostic" } }
  }
}
```

The algorithm (`architecture.md`, section 13.5, point 2):

1. When the project model has an error (a CN5xxx code), answer -32001. When the service keeps the error -32003, answer it. Else convert `path` to a workspace path (section 1). When it is not a source file of the build unit, answer -32602.
2. When the pair (`platform`, `mode`) has no first build yet, run `build` with `Files::All`, `Goal::Emit`, the target TypeScript, that platform, `BuildOptions::debug` equal to `mode == "debug"`, and `EmitOptions::vite`. Keep its module outputs as the base of the pair (section 5.4.4), and its runtime as the runtime of the base when step 7 ran (section 5.4.3). Add the pair to the set of pairs in use.
3. Run `build` with `Files::One(file)` and the same goal and options.
4. `diagnostics` are the diagnostics of the file, in the order of `architecture.md`, section 5.5. They include the errors of the steps that `Files::One` ran for the file and the warnings and hints of the file. The list also holds each CN0001 of a project step: those of the build of step 3, and the CN0001 of step 7 of the last build of the pair with `Files::All` (step 2 of this section, or step 4 of section 5.4.4).
5. When one of these diagnostics has the severity `error`, `code` and `map` are `null`. Else `code` is `canoa_emit_ts::javascript` of the output of the file, and `map` is its Source Map v3 (section 5.8).

A diagnostic of another file is not in the answer, except the CN0001 of a project step: Vite shows one error for each module, and the other file gets its own `transform`. The CN0001 of a project step belongs to no module, so every module shows it: a bug of the compiler does not stay hidden in the dev server (TOOL12), and after a panic in step 2 no file has an output. A build that has an error writes nothing and gives no runtime (`architecture.md`, section 12.4), but the transform of a file without error still gives code, so a page shows its other modules. (CD-npm-19)

#### 5.4.3 `runtime`

The request:

```json
{
  "$id": "https://canoalang.org/schema/service/0.1/runtime.params.json",
  "type": "object", "required": ["platform", "mode"], "additionalProperties": false,
  "properties": {
    "platform": { "$ref": "defs.json#/$defs/Platform" },
    "mode": { "$ref": "defs.json#/$defs/Mode" }
  }
}
```

The result:

```json
{
  "$id": "https://canoalang.org/schema/service/0.1/runtime.result.json",
  "type": "object", "required": ["code"], "additionalProperties": false,
  "properties": { "code": { "type": "string" } }
}
```

The algorithm:

1. When the project model has an error (a CN5xxx code), answer -32001. When the service keeps the error -32003, answer it. When the pair has no first build yet, run it as in step 2 of section 5.4.2.
2. Take the runtime file of the last build of the pair in which step 7 ran. Its `code` is `canoa_emit_ts::javascript` of that file. The runtime has no span map entry (`architecture.md`, section 14.1, rule 1), so the answer has no map. Step 7 ran when it gave the project files. A step 7 that panicked gave none (`architecture.md`, section 16, rule 3), so it did not run: step 2 takes the runtime of an earlier build of the pair, and step 3 answers -32001 when no build of the pair ran step 7.
3. When no build of the pair has run step 7, answer -32001: the build unit has an error. (CD-npm-20)

#### 5.4.4 `update`

The request:

```json
{
  "$id": "https://canoalang.org/schema/service/0.1/update.params.json",
  "type": "object", "required": ["path", "text"], "additionalProperties": false,
  "properties": {
    "path": { "$ref": "defs.json#/$defs/Path" },
    "text": { "type": ["string", "null"] }
  }
}
```

The result:

```json
{
  "$id": "https://canoalang.org/schema/service/0.1/update.result.json",
  "type": "object", "required": ["changed"], "additionalProperties": false,
  "properties": {
    "changed": { "type": "array", "items": { "type": "string" } }
  }
}
```

`text` is the new text of the file, or `null` when the file was removed. The algorithm (`architecture.md`, section 13.5, point 3):

1. **A `canoa.json` of a package of the build unit.** Load the build unit again (`cli-and-projects.md`, section 6.2): `params.text` is the text of this file (`null`: the file is missing), and `canoa_host::read_text` reads the other `canoa.json` files. When the project model now has an error (a CN5xxx code) other than `main-file-missing` and `entry-without-main`, keep the sources as they are, answer `{changed: []}`, and do not run steps 4 and 5: `project` reports the error, and `transform` and `runtime` answer -32001, until an `update` of a `canoa.json` repairs it. Else test the folders as in section 5.5, step 1. When the test fails, keep the error -32003, keep the sources as they are, answer `{changed: []}`, and do not run steps 4 and 5. When it passes, drop the error -32003, then list the sources of every package with `canoa_host::find_sources` and read them. Call `set_text` for each new or changed file, `remove` for each source that is gone, and `set_missing_folders` with the `Package::source` of each folder of `Sources::missing`. When the project model then has an error (`source-folder-missing`), answer `{changed: []}` and do not run steps 4 and 5; else go on with step 4.
2. **A source file.** While the project model has an error other than `main-file-missing` and `entry-without-main`, or the service keeps the error -32003, answer `{changed: []}` and do nothing else: step 1 reads every source again when the build unit is repaired. Those two model errors read the slots, so an update of a source file can repair them (`architecture.md`, section 12.2, the checks of the key `"main"`). The one exception is a `text` that is not `null` for a path that has no source slot and lies under the source folder of a package with `source-folder-missing`. Then list and read the sources again, as step 1 does after the load, and go on as step 1 says. This exception does not bypass -32003. Else, when the path ends in `.cn` or `.canoa`, lies under the source folder of a package of the build unit, and is not inside a folder named `node_modules` or `.canoa` (the rule of `find_sources`, `architecture.md`, section 13.1): call `set_text` with the text, or `remove` when `text` is `null`. A new file is added. When the text is equal to the text of its slot, or a `null` text names a file that has no slot, answer `{changed: []}` and stop.
3. **Any other path** gives `{changed: []}`, and nothing else happens.
4. **Builds.** For each pair in use, in the order of the platforms `browser`, `node`, `bun`, `deno`, and for one platform `debug` before `release`: run `build` with `Files::All` and `Goal::Emit` as in step 2 of section 5.4.2, and compare it with the base of the pair (`architecture.md`, section 13.5, point 3):
   - a module whose `javascript` text differs, or which only one of the two builds has, goes into `changed`. A file with an error has no output (`architecture.md`, section 12.4), so a file that gets an error or loses it is in `changed`;
   - each file that has an error in the new build goes into `changed`, so Vite asks for it again and shows its current error;
   - when step 7 ran and its runtime differs from the runtime of the base, or the base has none, the literal id `virtual:canoa/runtime` goes into `changed`.
   - when the CN0001 diagnostics of the project steps of the new build differ from those of the base, every source file of the build unit goes into `changed`, so Vite asks for each module again and shows the new error or drops the old one. The base keeps the CN0001 diagnostics of the project steps of its build.
   The module outputs of the new build become the base of the pair, also when the build has an error. The runtime of the base changes only when step 7 ran. (CD-npm-21)
5. **The mirror.** Write the declaration mirror (section 8.3).
6. Answer `changed`: the protocol paths of the source files of the modules and the literal id, sorted by bytes, each one time.

A path in `changed` is the path of the source file (`/home/ann/app/src/util.cn`), never the path of a generated file. The plugin looks up its modules with that path (section 6.2).

#### 5.4.5 `shutdown`

The params are `{}` or missing. The service answers `null`, flushes standard output, and exits with 0 (`architecture.md`, section 13.5, point 4). It does not wait for an `exit` notification.

#### 5.4.6 The list `optimize`

Vite pre-bundles npm packages for the browser. The plugin hands Vite the packages that the generated code imports, because Vite cannot see an import inside a `.cn` file before it transforms the file (TOOL10).

`optimize` is the list of the specifiers of the foreign imports `ts:<specifier>` (FFI4) of the modules of the build unit, with these rules:

1. Take each foreign import that is active for the target `ts` and the platform `browser`, in either build mode: an import outside every `#if`, or inside an `#if` branch whose condition holds for them (`../language/interop.md`, section 7).
2. Leave out `ts:global`, every specifier that starts with `node:`, `bun:`, `.` or `/`, and every specifier that names the host file (`../language/interop.md`, section 5.1, rule 4).
3. Keep the specifier as it is written: `zod`, `@scope/pkg`, `lit/decorators.js`.
4. Sort the list by bytes and remove the duplicates.

The service computes the list at each `project` request from the summaries of step 1 of the current workspace. A summary holds the imports and not their uses, and `legalize` decides later whether an import is a value import or a type-only import (FFI4; `../language/interop.md`, section 5.3). So the list also holds the packages that the code uses only as types. Vite pre-bundles such a package as any other; a package that has types and no JavaScript makes Vite print "Failed to resolve dependency" as a warning, and Vite goes on (Vite 8.4.1). The plugin sends `project` in its `config` hook, so a new npm import reaches `optimizeDeps.include` at the next start or restart of Vite. Until then the scanner of Vite finds it at its first load, and Vite reloads the page one time. (CD-npm-22)

### 5.5 The start

`canoa_lsp::run_service` does these steps before it reads the first frame (`architecture.md`, section 13.5, point 1):

1. **The project.** Read the root `canoa.json` of the current folder and the files of its dependency packages (PRJ1, PRJ4). A file that is missing, a `canoa.json` that is not valid, or a dependency that is not found is a configuration error. The service keeps such errors as diagnostics with a CN5xxx code and goes on to step 5; each request then answers as section 5.6 says. When the project model has no error, the service takes the real path of each package folder and of each source folder (the `dir` and `src` of section 5.4.1), in the order of `packages`, a package folder before its source folder. When the root of one of them differs from the root of the real project folder (section 1), the service keeps the error -32003 for the first such folder and goes on to step 5, as for a configuration error, because no request can use the sources, a build or the mirror while the error holds (TOOL10). The service tests the folders again after each new load of a `canoa.json` (section 5.4.4, step 1). A restart of Vite keeps the service (CD-npm-44), so a change of a link alone, with no change of a `canoa.json`, takes effect when a new service starts.
2. **The sources.** List and read the sources of all packages with `canoa_host::find_sources` and `read_text`, and call `set_text` for each. Call `set_missing_folders` with the `Package::source` of each folder of `Sources::missing`. A source that is not UTF-8 gets `set_not_utf8` (`architecture.md`, section 13.1, rule 2).
3. **The check.** Run `build` with `Files::All` and `Goal::Facts`: steps 1 to 4 for the whole project (TOOL10). Its errors are the `diagnostics` of `project`.
4. **The mirror.** When the root `canoa.json` has a `ts` target and the build of step 3 has no error, run `build` with `Files::All` and `Goal::Emit` for the TypeScript target in the mirror configuration (section 1): the `platform` of the `ts` target, the mode `debug`, and no `EmitOptions` switch. Then write the declaration mirror from the `tool_files` of that build by steps 2 to 6 of section 8.3. The build of step 3 cannot give the mirror, because `Goal::Facts` ends before step 7 of `build` (`architecture.md`, section 12.4). The service writes the mirror at the start too, so the editor sees the types of a new checkout as soon as Vite starts. (CD-npm-23)
5. **The tools.** The service does not look for `tsc`, `node` or Vite. It never runs a target tool.
6. Read the first frame.

The start reads each file one time and makes no network request. A HostError while the service reads a source file is logged on standard error, and the file is treated as missing (`architecture.md`, section 13, CD-architecture-36).

### 5.6 Errors

| Code | Name | When |
| --- | --- | --- |
| -32700 | Parse error | the body is not valid JSON; the `id` of the answer is `null` |
| -32600 | Invalid request | the body is JSON but not a JSON-RPC 2.0 request, or the header part has no `Content-Length` |
| -32601 | Method not found | a method that section 5.4 does not list |
| -32602 | Invalid params | params that do not match the schema; a `path` that is not a source of the build unit (`transform`) |
| -32603 | Internal error | a panic outside the steps while the service answers a request, except while `update` changes the workspace (`architecture.md`, section 16, rule 4); the message is the message of that rule |
| -32001 | Project has errors | `transform` and `runtime` when the project model has an error (a CN5xxx code), so no build can run; `runtime` when no build of the pair ran step 7. The message is "canoa: the project has errors. Run canoa check to see them." |
| -32002 | No TypeScript target | any request except `shutdown`, when the root `canoa.json` is valid and has no `ts` target |
| -32003 | Folder on another drive | `project`, `transform` and `runtime` while the service keeps the error of section 5.5, step 1. The message is "canoa: the folder <folder> of the package <name> is on another drive or share than the project folder <root>, so no relative import can join them. Move it to the drive or share of the project folder." <folder> and <root> are protocol paths. For a root package without a `name`, "the package <name>" is "the root package". |

Of -32001, -32002 and -32003, -32002 comes first. -32001 and -32003 never apply together, because the service tests the folders only when the project model has no error.

A panic inside a step is not an error answer (TOOL12). A panic in a file step (1, 3, 5 or 6) is CN0001 on that file: the `transform` of that file returns it, and `project` returns it when it comes from step 1 or 3. A panic in a project step (2, 4 or 7) is CN0001 at the start of the root `canoa.json` (`architecture.md`, section 16, rule 2): `project` returns it when it comes from step 2 or 4, and the `transform` of every module returns it (section 5.4.2). The service goes on after every error, after every panic inside a step, and after a panic outside the steps that gives -32603. Every other panic ends it with exit code 3 (section 5.7). A frame with a header part that the service cannot read ends the service with exit code 3, because it cannot find the start of the next frame. (CD-npm-24)

### 5.7 The life of the process

1. **Start.** The client starts the service (section 6.2). The service does the steps of section 5.5.
2. **Work.** It answers the requests of section 5.4, one at a time.
3. **End.** The service ends in one of four ways:

   | Event | Exit code |
   | --- | --- |
   | `shutdown` | 0 |
   | the end of standard input before `shutdown` (the client died or closed the pipe) | 1 |
   | no `canoa.json` in the current folder, a missing `--stdio`, or another argument (section 5.1) | 2 |
   | a frame that cannot be read; a write to standard output that fails; a panic outside the steps outside every request (at the start or between two requests) or while `update` changes the workspace (`architecture.md`, section 16, rule 4) | 3 |

4. **The client side.** One Node process has at most one service for each project folder: the plugin of the main build, the plugin of the worker build and the Bun loader share it through `acquire`, and the last `release` sends `shutdown` (section 6.2). A plugin object holds the service while it uses it, and once more for each dev server, from `configResolved` to `closeServer`. Vite keeps the plugin object of inline plugins (`createServer({ configFile: false, plugins: [canoa()] })`) across `server.restart()`, so the reference of the new server keeps the service while the old server closes. (CD-npm-44) A client sends `shutdown` when Vite closes the server or ends the build, and then closes standard input. A `config` hook that throws gets no later hook, so it releases the service before it throws: a start or a restart that fails on an error of `project` also ends with `shutdown` when it leaves no other user. When the service ends for another reason, the client rejects every waiting request with the cause and starts a new service at the next request (section 6.2). The pipes do not keep the Node process alive while no request waits, so `vite build` ends without waiting for the service (section 6.2, `hold`).
5. **No watching.** The service does not watch files; the plugin sends `update` (`architecture.md`, section 13.3).

### 5.8 The source map

The `map` of a `transform` is a Source Map v3 of the JavaScript text. It is made from the span map of the TypeScript output and the two texts, as `architecture.md`, section 11.6 asks. The function lives in the TypeScript emitter:

```rust
// crates/canoa_emit_ts/src/lib.rs (the Source Map v3 of the JavaScript flavour)

/// `js`: the JavaScript text of `out`; `source`: the text of the source file; `name`: the file name of the source.
pub fn source_map(out: &canoa_ir::OutputFile, js: &str, source: &str, name: &str) -> String { todo!() }
```

The fields:

| Field | Value |
| --- | --- |
| `version` | `3` |
| `file` | the file name of the source with `.js` added: `main.cn.js` |
| `sources` | one entry: the file name of the source, `main.cn` |
| `sourcesContent` | one entry: the text of the source |
| `names` | `[]` |
| `mappings` | the segments of the algorithm below |

The file name has no folder, because the map and its source stand in the same folder of Vite. (CD-npm-25)

The algorithm for `mappings`. Lines and columns of both texts are from 0, and columns count UTF-16 code units (`LineIndex::line_col` with `Encoding::Utf16`).

1. **Points.** Collect the output offsets: 0, the start and the end of the output range of every map entry, and the start of every line of the JavaScript text. Sort them and remove the duplicates.
2. **The entry of a point.** For each point `p`, take the innermost entry that contains `p` (`SpanMap::find`).
3. **The source offset of a point.** With no entry, the point is unmapped. Else, when the entry is `Raw`, or when its output range and its source range have the same length, the source offset is `source.start + (p - out.start)`. Else it is `source.start`.
4. **Segments.** For each point in order, compute the output line and column of `p` in the JavaScript text, and the source line and column of the source offset in the source text. A mapped point gives a segment with four values. An unmapped point gives a segment with one value, and only when the last segment of the same output line was mapped; else it gives nothing.
5. **No repeats.** Leave out a segment that is equal, in all its values except the output column, to the last segment of its line.
6. **Encoding.** Write the segments of each output line in order, separated by `,`; separate the lines by `;`. Each value is a base64 VLQ, relative to the same value of the previous segment: the output column relative to the previous segment of the same line, and the source index, line and column relative to the previous mapped segment of the whole map (Source Map v3).

The entries of kind `Made` and `Host` map to their source range, like `Source` (step 3): a stack trace then points at the construct that made the code.

A sample. The file `src/greet.cn` holds:

```canoa
export fn greet(name: string): string {
  return `hello ${name}`
}
```

Its JavaScript text is:

```js
// Generated by canoa from src/greet.cn. Do not edit.
// src/greet.cn:1
export function greet(name        )         {
  return `hello ${name}`;
}
```

The span map has four entries, all `Source`. The ranges are byte offsets, the end not included; the JavaScript text has the offsets of the TypeScript text (`architecture.md`, section 11.6):

| Entry | Output range | Source range |
| --- | --- | --- |
| the declaration, from `export` to `}` | 72 to 145 | 0 to 66 |
| the parameter `name` | 94 to 98 | 16 to 20 |
| the template, from `` ` `` to `` ` `` | 127 to 142 | 49 to 64 |
| `name` inside the template | 136 to 140 | 58 to 62 |

The `mappings` are:

```text
;;AAAA,sBAAgB,IAAhB;AAAA,SACS,SAAS,IAAI,EADtB;AAAA,C;
```

The header line and the position comment have no segment. `export` maps to line 1, column 0 of the source; `name` in the parameter list maps to line 1, column 16; the template maps to line 2, column 9 (lines from 1, columns from 0, as a source map library reports them). The closing `}` lies in the declaration entry only, whose two ranges differ in length, so it maps to the start of the declaration. The point after `}` is the end of the declaration and lies in no entry, so it gives the segment `C` with one value. (The sample was made with an implementation of this algorithm and read back with the library `source-map-js` for this chapter.)

## 6. The Vite plugin

`canoa/vite` is a thin plugin (TOOL10). It keeps the ids of `.cn` and `.canoa` files, sends their paths to one service, and returns JavaScript with a source map. It needs Vite 8.3 or later (section 3.3, rule 5). The plugin is content of step M5 (CD-npm-14).

### 6.1 Use

```ts
// vite.config.ts
import { defineConfig } from "vite";
import canoa from "canoa/vite";

export default defineConfig({
  plugins: [canoa()],
  worker: { plugins: () => [canoa()] },
});
```

`canoa()` takes no options in 0.1. Every setting comes from `canoa.json` and from Vite. (CD-npm-26)

### 6.2 The source

The plugin is two files: the client of the service, which `canoa/bun` shares, and the plugin. They are the normative text of the plugin; a change of behaviour changes this section.

`npm/canoa/src/service.ts`:

```ts
// npm/canoa/src/service.ts: the client of `canoa service --stdio`, shared by canoa/vite and canoa/bun.
import { spawn, type ChildProcess } from "node:child_process";
import { existsSync, realpathSync } from "node:fs";
import type { Socket } from "node:net";
import path from "node:path";
import { binaryPath } from "./binary.ts";

export type Platform = "browser" | "node" | "bun" | "deno";
export type Mode = "debug" | "release";

export interface Label { path: string; line: number; column: number; message: string }
export interface Diagnostic {
  code: string; severity: "error" | "warning" | "hint"; path: string;
  start: number; end: number; line: number; column: number; endLine: number; endColumn: number;
  message: string; labels: Label[]; notes: string[];
}
export interface SourceMap {
  version: 3; file: string; sources: string[]; sourcesContent: string[]; names: string[]; mappings: string;
}
export interface Project {
  version: string; root: string; packages: { name: string | null; dir: string; src: string }[];
  serverPlatform: Platform; optimize: string[]; diagnostics: Diagnostic[];
}
export interface Transformed { code: string | null; map: SourceMap | null; diagnostics: Diagnostic[] }
export interface Runtime { code: string }

export class ServiceError extends Error {
  readonly code: number;
  constructor(code: number, message: string) {
    super(message);
    this.code = code;
  }
}

/** A pipe keeps the process alive only while a request waits for its answer. Bun's pipes have no `ref`. */
function hold(pipe: unknown, on: boolean): void {
  const socket = pipe as Partial<Socket>;
  if (on) socket.ref?.();
  else socket.unref?.();
}

interface Waiter { resolve: (value: unknown) => void; reject: (error: Error) => void }

export class Service {
  private readonly child: ChildProcess;
  private readonly waiting = new Map<number, Waiter>();
  private nextId = 1;
  private buffer = Buffer.alloc(0);
  private ended: Error | undefined;

  constructor(dir: string) {
    this.child = spawn(binaryPath(), ["service", "--stdio"], { cwd: dir, stdio: ["pipe", "pipe", "inherit"], windowsHide: true });
    this.child.stdout!.on("data", (chunk: Buffer) => this.read(chunk));
    this.child.stdin!.on("error", (error) => this.end(error));
    this.child.on("error", (error) => this.end(error));
    this.child.on("close", (code, signal) => this.end(new Error(`canoa service ended (${signal ?? `status ${code}`})`)));
    this.child.unref();
    hold(this.child.stdin, false);
    hold(this.child.stdout, false);
  }

  get running(): boolean {
    return this.ended === undefined;
  }

  request<T>(method: string, params: object = {}): Promise<T> {
    if (this.ended) return Promise.reject(this.ended);
    const id = this.nextId++;
    const body = Buffer.from(JSON.stringify({ jsonrpc: "2.0", id, method, params }), "utf8");
    this.child.stdin!.write(Buffer.concat([Buffer.from(`Content-Length: ${body.length}\r\n\r\n`, "ascii"), body]));
    if (this.waiting.size === 0) {
      this.child.ref();
      hold(this.child.stdout, true);
    }
    return new Promise<T>((resolve, reject) => {
      this.waiting.set(id, { resolve: resolve as (value: unknown) => void, reject });
    });
  }

  async close(): Promise<void> {
    if (this.ended) return;
    await this.request("shutdown").catch(() => undefined);
    this.child.stdin!.end();
  }

  private read(chunk: Buffer): void {
    this.buffer = Buffer.concat([this.buffer, chunk]);
    for (;;) {
      const head = this.buffer.indexOf("\r\n\r\n");
      if (head < 0) return;
      const length = Number(/^Content-Length: *(\d+)$/im.exec(this.buffer.subarray(0, head).toString("ascii"))?.[1]);
      if (!Number.isSafeInteger(length)) return this.end(new Error("canoa service: a frame without Content-Length"));
      if (this.buffer.length < head + 4 + length) return;
      let message;
      try {
        message = JSON.parse(this.buffer.subarray(head + 4, head + 4 + length).toString("utf8"));
        if (message === null || typeof message !== "object") throw new Error("Invalid response");
      } catch {
        return this.end(new Error("canoa service: invalid JSON response"));
      }
      this.buffer = this.buffer.subarray(head + 4 + length);
      const waiter = this.waiting.get(message.id);
      if (!waiter) continue;
      this.waiting.delete(message.id);
      if (this.waiting.size === 0) {
        this.child.unref();
        hold(this.child.stdout, false);
      }
      if (message.error) waiter.reject(new ServiceError(message.error.code, message.error.message));
      else waiter.resolve(message.result);
    }
  }

  private end(error: Error): void {
    this.ended ??= error;
    for (const waiter of this.waiting.values()) waiter.reject(this.ended);
    this.waiting.clear();
    this.child.unref();
    hold(this.child.stdout, false);
    this.child.stdin?.destroy();
    this.child.stdout?.destroy();
    if (this.child.exitCode === null && this.child.signalCode === null) this.child.kill();
    for (const [dir, entry] of shared) if (entry.service === this) shared.delete(dir);
  }
}

const shared = new Map<string, { service: Service; users: number }>();

/** One service for each project folder in one process; each user calls `release` one time. */
export function acquire(dir: string): Service {
  const entry = shared.get(dir) ?? { service: new Service(dir), users: 0 };
  entry.users += 1;
  shared.set(dir, entry);
  return entry.service;
}

export function release(dir: string): void {
  const entry = shared.get(dir);
  if (!entry || --entry.users > 0) return;
  shared.delete(dir);
  void entry.service.close();
}

/** The real path of the folder of the nearest canoa.json at or above `start`. */
export function findProject(start: string): string {
  for (let dir = path.resolve(start); ; dir = path.dirname(dir)) {
    if (existsSync(path.join(dir, "canoa.json"))) return realpathSync(dir);
    if (path.dirname(dir) === dir) throw new Error(`canoa: no canoa.json in ${start} or a folder above it.`);
  }
}

/** The text of a diagnostic for a terminal or the error overlay. */
export function describe(d: Diagnostic): string {
  return [
    `${d.code}: ${d.message}`,
    ...d.labels.map((l) => `  ${l.path}:${l.line}:${l.column + 1}: ${l.message}`),
    ...d.notes.map((note) => `  note: ${note}`),
  ].join("\n");
}
```

`npm/canoa/src/vite.ts`:

```ts
// npm/canoa/src/vite.ts: the export "canoa/vite".
import { readFileSync } from "node:fs";
import path from "node:path";
import { searchForWorkspaceRoot, type EnvironmentModuleNode, type Plugin } from "vite";
import {
  acquire, describe, findProject, release, ServiceError,
  type Diagnostic, type Mode, type Platform, type Project, type Runtime, type Service, type Transformed,
} from "./service.ts";

const SOURCE = /\.(?:cn|canoa)$/;
const RUNTIME = "virtual:canoa/runtime";
const HOST = "virtual:canoa/host";
const RESOLVED_RUNTIME = "\0virtual:canoa/runtime";
const VERSION: string = JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8")).version;

export default function canoa(): Plugin {
  let dir = "";
  let project: Project | undefined;
  let mode: Mode = "debug";
  let service: Service | undefined;
  let lastUpdate: { key: string; changed: Promise<string[]> } | undefined;

  const use = (): Service => {
    if (!service?.running) service = acquire(dir);
    return service;
  };
  const platformOf = (consumer: string | undefined): Platform =>
    consumer === "server" ? project!.serverPlatform : "browser";
  const position = (d: Diagnostic) => ({ line: d.line, column: d.column });
  const isProjectFile = (file: string): boolean =>
    project!.packages.some((p) => path.resolve(p.dir, "canoa.json") === path.resolve(file));

  /** Sends one `update` for one change of the disk, also when several environments ask. */
  const update = (key: string, file: string, text: () => Promise<string | null>): Promise<string[]> => {
    if (lastUpdate?.key !== key) {
      const changed = text().then((t) => use().request<{ changed: string[] }>("update", { path: file, text: t }));
      lastUpdate = { key, changed: changed.then((answer) => answer.changed) };
    }
    return lastUpdate.changed;
  };

  return {
    name: "canoa",
    enforce: "pre",

    async config(user, env) {
      if (env.isPreview) return;
      const root = path.resolve(user.root ?? process.cwd());
      dir = findProject(root);
      try {
        project = await use().request<Project>("project");
        if (project.version !== VERSION && !process.env["CANOA_BINARY"]) {
          throw new Error(`canoa: the executable is version ${project.version} and the package canoa is ${VERSION}. Run the install again.`);
        }
        const stops = project.diagnostics.filter((d) => d.severity === "error" && (env.command === "build" || d.code.startsWith("CN5")));
        if (stops.length > 0) throw new Error(stops.map((d) => `${d.path}:${d.line}:${d.column + 1}: ${describe(d)}`).join("\n"));
      } catch (error) {
        // A config that throws gets no closeBundle, so it releases the service of `use` here (section 5.7, rule 4).
        service = undefined;
        release(dir);
        throw error;
      }
      const sources = project.packages.slice(1).map((p) => p.src);
      return {
        optimizeDeps: { include: project.optimize },
        server: {
          fs: { allow: user.server?.fs?.allow ? sources : [searchForWorkspaceRoot(root), ...sources] },
          watch: { ignored: ["**/.canoa/**"] },
        },
      };
    },

    configResolved(config) {
      mode = config.mode === "production" ? "release" : "debug";
      // Each dev server (not `vite preview`, which has no project) holds the service until its closeServer (CD-npm-44).
      if (config.command === "serve" && project) acquire(dir);
    },

    configureServer(server) {
      for (const p of project?.packages ?? []) server.watcher.add([p.src, path.join(p.dir, "canoa.json")]);
    },

    resolveId: {
      filter: { id: /^virtual:canoa\/(?:runtime|host)$/ },
      handler(id) {
        if (id === RUNTIME) return RESOLVED_RUNTIME;
        if (id === HOST) return `${project!.packages[0]!.src}/host.ts`;
        return undefined;
      },
    },

    load: {
      filter: { id: /^\0virtual:canoa\/runtime$/ },
      async handler(id) {
        if (id !== RESOLVED_RUNTIME) return;
        const platform = platformOf(this.environment?.config.consumer);
        try {
          const runtime = await use().request<Runtime>("runtime", { platform, mode });
          return { code: runtime.code, map: null, moduleType: "js" };
        } catch (error) {
          if (error instanceof ServiceError) this.error(error.message);
          throw error;
        }
      },
    },

    transform: {
      filter: { id: SOURCE },
      async handler(_code, id) {
        if (!SOURCE.test(id)) return;
        const platform = platformOf(this.environment?.config.consumer);
        const answer = await use().request<Transformed>("transform", { path: id, platform, mode });
        for (const d of answer.diagnostics) if (d.severity === "warning") this.warn(describe(d), position(d));
        const error = answer.diagnostics.find((d) => d.severity === "error");
        if (error && !SOURCE.test(error.path)) this.error(`${error.path}: ${describe(error)}`);
        if (error) this.error(describe(error), position(error));
        if (answer.code === null) this.error("canoa: the service gave no code for this module.");
        return { code: answer.code, map: answer.map, moduleType: "js" };
      },
    },

    async hotUpdate({ type, file, read, server, timestamp }) {
      const key = `${type}:${file}:${timestamp}`;
      if (path.basename(file) === "canoa.json" && project && isProjectFile(file)) {
        const first = lastUpdate?.key !== key;
        await update(key, file, async () => (type === "delete" ? null : await read()));
        if (first) await server.restart();
        return [];
      }
      if (!SOURCE.test(file)) return;
      const changed = await update(key, file, async () => (type === "delete" ? null : await read()));
      const graph = this.environment.moduleGraph;
      const seen = new Set<EnvironmentModuleNode>();
      for (const p of changed) {
        const modules = p === RUNTIME ? [graph.getModuleById(RESOLVED_RUNTIME)] : [...(graph.getModulesByFile(p) ?? [])];
        for (const m of modules) if (m) graph.invalidateModule(m, seen, timestamp, true);
      }
      if (changed.length > 0) {
        this.environment.hot.send({ type: "full-reload" });
      }
      return [];
    },

    closeServer() {
      release(dir);
    },

    closeBundle() {
      if (!service) return;
      service = undefined;
      release(dir);
    },
  };
}
```

Both files compile with `tsc` 6.0.3 and 7.0.2 under the settings of section 3.9, and the plugin ran in Vite 8.4.1 for this chapter (section 12).

### 6.3 The hooks

| Hook | Filter | What it does |
| --- | --- | --- |
| `config` | none | Finds the project folder from the Vite root (`findProject`). Starts the service and sends `project`. Stops Vite with the errors of `project`: all of them in `vite build`, those of the project model (CN5xxx) in the dev server (section 6.8). Compares the versions (section 4.1). Before it throws, it releases the service (section 5.7, rule 4). Returns the settings of section 6.6. Does nothing for `vite preview`, which serves built files. |
| `configResolved` | none | Takes the build mode from the Vite mode (section 6.5). In the dev server, acquires the service once more, for this server (section 5.7, rule 4). `vite preview` has no `project`, so it acquires nothing. |
| `configureServer` | none | Adds the source folder and the `canoa.json` of each package to the watcher of Vite, so a change in a dependency package reaches `hotUpdate`. |
| `resolveId` | `id: /^virtual:canoa\/(?:runtime\|host)$/` | Resolves `virtual:canoa/runtime` to `\0virtual:canoa/runtime`, and `virtual:canoa/host` to the `src` of the first entry of `project.packages`, followed by `/host.ts`. |
| `load` | `id: /^\0virtual:canoa\/runtime$/` | Sends `runtime` with the platform and the mode, and returns its code. |
| `transform` | `id: /\.(?:cn\|canoa)$/` | Sends `transform` and returns `{code, map, moduleType: "js"}`, or reports the diagnostics (section 6.8). |
| `hotUpdate` | none | Sends `update` for a change of a source or a `canoa.json`, invalidates the modules of `changed`, and reloads the page (section 6.7). |
| `closeServer` | none | Releases the service of `configResolved`; the last user sends `shutdown`. Vite calls it one time for each dev server, when the server closes or restarts (Vite 8.3). |
| `closeBundle` | none | Releases the service of `use`; the last user sends `shutdown`. Vite calls it at the end of `vite build` and when the dev server closes. |

Rules:

1. **`enforce: "pre"`.** The plugin runs before the plugins of Vite, so no other plugin sees the Canoa text. In `plugins` and in `worker.plugins`, `canoa()` stands before any plugin that resolves ids through the `paths` of `tsconfig.json`, such as `vite-tsconfig-paths`, which is also `enforce: "pre"` and resolves bare ids. Plugins with the same `enforce` run in their order in the list, and the first `resolveId` that gives an answer wins. So a plugin before `canoa()` could resolve `virtual:canoa/runtime` to a file of `.canoa/` (section 8.4). Vite's own option `resolve.tsconfigPaths` belongs to its core plugins, which run after the plugins with `enforce: "pre"`.
2. **The filters** are the hook filters of Vite 8. Vite does not call the handler for another id. Each handler tests the id again, so the plugin also works in a tool that ignores filters.
3. **`moduleType: "js"`** is set on every result. Vite 8 needs it for a module whose id does not end in `.js`.
4. **Ids.** The id of a Canoa module is the real path of its source file, a protocol path (section 1), so the module graph of Vite holds `/home/ann/app/src/main.cn`. The plugin needs the default `resolve.preserveSymlinks: false`: with `true`, an id under a symbolic link is not a file of the build unit for the service, and `transform` answers -32602. An id with a query (`main.cn?url`, `main.cn?raw`) does not match the filter, and Vite handles it as a plain file. (CD-npm-27)
5. **`resolveId`** handles `virtual:canoa/runtime` and `virtual:canoa/host`. Vite resolves the relative ids `./util.cn` of the generated code by its own rules, to the file on disk.

### 6.4 The platform

The platform of each `transform` and `load` comes from the Vite environment of the hook (TOOL10):

| `this.environment.config.consumer` | The platform |
| --- | --- |
| `client` (the browser and its workers) | `browser` |
| `server` (SSR and every server environment) | `serverPlatform` of `project`: the `serverPlatform` of the `ts` target, or `node` |

The `platform` of the `ts` target in `canoa.json` is not read here: it is the platform of `canoa check`, `canoa build` and the mirror (section 8). A project with `"platform": "node"` that runs a page in Vite gets `browser` code for the page. (CD-npm-28)

### 6.5 The build mode

| The Vite mode (`config.mode`) | The mode of the service (TOOL5) |
| --- | --- |
| `production` | `release` |
| any other value (`development`, `staging`, a name of the user) | `debug` |

`vite build` runs in `production` unless `--mode` says another name. `vite` (the dev server) runs in `development`.

### 6.6 The settings that the plugin adds

The `config` hook returns this object, which Vite merges into the user's configuration:

| Setting | Value | Why |
| --- | --- | --- |
| `optimizeDeps.include` | `optimize` of `project` (section 5.4.6) | Vite cannot scan the imports of a `.cn` file, so it would find these packages late and reload the page (TOOL10). |
| `server.fs.allow` | the source folder `src` of each dependency package; and, when the user set no `server.fs.allow`, `searchForWorkspaceRoot(root)` first | A dependency package can live outside the project folder (`"shared": "../shared"`, PRJ4), and Vite serves no file outside the allowed folders (TOOL10). Setting `server.fs.allow` turns off the default of Vite, so the plugin adds the default back. When the user set the key, Vite merges the two lists. |
| `server.watch.ignored` | `**/.canoa/**` | The service writes the mirror into `.canoa/`; a change there must not start an update. |

The source folder of the root package is inside the root of Vite, so it needs no entry. The plugin also adds the source folder and the `canoa.json` of every package to the watcher of Vite (`configureServer`), because Vite watches only its root, and a change in `../shared` must reach the service. (CD-npm-43)

### 6.7 The reload rule

A change of a Canoa file is a full reload by default (TOOL10). `hotUpdate` runs once for each Vite environment (`client`, `ssr`, and others). The algorithm for one event of the watcher (`type` is `create`, `update` or `delete`; `file` is the path; `timestamp` is the time of the event):

1. **A `canoa.json` of a package of the build unit.** Send `update` with the new text, or `null` for `delete`. In the first environment that sees this event, call `server.restart()`, so Vite reads the settings of section 6.6 again. Return `[]`.
2. **Another file that is not a `.cn` or `.canoa` file.** Return nothing; Vite handles it.
3. **A source file.** Send `update` with the text that Vite read, or `null` for `delete`. The key `type:file:timestamp` makes sure that the service gets one `update` for one event, also when several environments ask: each environment waits for the same answer.
4. **Invalidate.** For each path of `changed`: find the modules of that file in the module graph of the environment (`getModulesByFile`), or the module `\0virtual:canoa/runtime` for the literal id. Invalidate each one, as a change of the file itself.
5. **Reload.** When `changed` is not empty, send `{type: "full-reload"}` on the channel of the environment. Vite reloads the page of the client, and empties the module cache of a server environment.
6. Return `[]`, so Vite does no update of its own.

In a project without errors, an edit that changes no JavaScript (a comment, a blank line) gives `changed: []` and reloads nothing. Hot module replacement of a Canoa module is [next] (section 13).

### 6.8 Diagnostics and the error overlay

1. **Errors at the start** (`config`). In `vite build` the plugin throws one `Error` that lists each error of `project` as `path:line:column: CNxxxx: message`; Vite prints it and does not build. So a build shows every error at once. In the dev server it throws only for the errors of the project model (a CN5xxx code), because then no module can be built; an error of the program shows in the error overlay when the page loads its module (rule 2). So the dev server starts and restarts while the program has an error. Until a build of the pair has no error, `virtual:canoa/runtime` fails with -32001 (section 5.4.3), and the overlay shows the first module that fails; the fix of the last error puts `virtual:canoa/runtime` into `changed`, and the page reloads (section 5.4.4). (CD-npm-48)
2. **Errors of a module** (`transform`). The plugin calls `this.error` with the text of the first error of the answer and its position: `line` from 1 and `column` from 0 (section 5.3). Vite adds the file, the position and a code frame. In the dev server the browser shows the error overlay of Vite with that text. In `vite build` the build fails with that error. When the `path` of that error is not a source file (the CN0001 of a project step, on the root `canoa.json`), the plugin calls `this.error` with that path, `: ` and the text of `describe`, and with no position, so Vite shows no code frame of the module.
3. **Warnings** of the answer go to `this.warn` with their position. Vite prints them in the terminal. Hints are not shown.
4. **The text** of a diagnostic is made by `describe`: the code and the message on the first line, then each label as `path:line:column: message`, then each note as `note: text`.
5. **An error answer** of the service (section 5.6) becomes a plugin error with the message of the answer.
6. **A failed service.** When the service ends, each waiting request fails with "canoa service ended (...)". The next request starts a new service (`use`). The log of the service goes to the standard error of Vite, because the client starts it with `stdio: [..., "inherit"]`.

### 6.9 Workers

Vite builds a worker with its own list of plugins, `worker.plugins` (TOOL10). The template gives the same plugin there (section 6.1). In 0.1 the entry of a worker is a TypeScript file that imports Canoa modules:

```ts
// src/worker.ts
import { work } from "./work.cn";

self.onmessage = (event: MessageEvent<string>) => self.postMessage(work(event.data));
```

```ts
// in src/entry.ts
const worker = new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
```

A worker runs in the environment `client`, so its platform is `browser`. The worker build shares the service of the main build: `acquire` gives one service for each project folder in one process. A `.cn` file as the direct entry of `new Worker` is [next]. (CD-npm-29)

### 6.10 Paths in memory and the check folder

The service holds the generated modules in memory. Their paths follow the layout of the check folder of `../language/interop.md`, section 12.2, rule 1, so the same build code serves both. Only the import specifiers differ, by `EmitOptions::vite` and `EmitOptions::check_layout`. (CD-npm-30)

| Module | `OutputFile::path` in memory (section 5.4) | The id in Vite | The file in `.canoa/check/ts/` | The file on disk (`canoa build`) |
| --- | --- | --- | --- | --- |
| `src/todos.cn` of the root package | `src/todos.cn.ts` | `<root>/src/todos.cn` | `src/todos.cn.ts` | `src/todos.cn.ts` in the package folder, next to the source |
| `src/todo.cn` of the dependency `shared` | `cn_deps/shared/src/todo.cn.ts` | the protocol path of `todo.cn`, `/…/shared/src/todo.cn` | `cn_deps/shared/src/todo.cn.ts` | `cn_deps/shared/src/todo.cn.ts` in the package folder |
| the runtime | `cn_rt.ts` | `virtual:canoa/runtime` (resolved id `\0virtual:canoa/runtime`) | `cn_rt.ts` | `cn_rt.ts` in the package folder (TGT6) |

On disk the output folder of TypeScript is the package folder, so a file on disk has the path of the check folder. The package folder is the default output folder of the platforms `node`, `bun` and `deno`; a `browser` target has no default and gets the package folder with `"out": "."` (`cli-and-projects.md`, sections 7.1, 8.1 and 8.2; section 4.5).

The import specifiers of the generated code:

| The import | With `EmitOptions::vite` | With `EmitOptions::check_layout` | Files on disk |
| --- | --- | --- | --- |
| a module of the same package | `./todos.cn`: the relative path between the two source files | `./todos.cn.ts` | `./todos.cn.ts` |
| a module of a dependency package | the relative path from the folder of the workspace path of the importing file to the workspace path of the imported file: from `src/main.cn` to `../shared/src/todo.cn` it is `../../shared/src/todo.cn` | the relative path inside the check folder, `../cn_deps/shared/src/todo.cn.ts` | the same, `../cn_deps/shared/src/todo.cn.ts` |
| the host file `<src>/host.ts`, from a module of a dependency package | `virtual:canoa/host`, which the plugin and the Bun loader resolve to `<src>/host.ts` of the root package (sections 6.3 and 7) | the relative path inside the check folder, `../../../src/host.ts` from `cn_deps/shared/src/todo.cn.ts` | the same, `../../../src/host.ts` |
| the runtime | `virtual:canoa/runtime` | the relative path to `cn_rt.ts` at the root of the check folder, `../cn_rt.ts` | the same, `../cn_rt.ts` |

A relative specifier starts with `./` or `../` and uses `/`. It is computed from workspace paths, which are never absolute (CD-architecture-1). Under `EmitOptions::vite` the host file seen from a module of a dependency package is the fixed id `virtual:canoa/host`, so there is no exception. No specifier holds an absolute path, so the output depends on no absolute path (TOOL12; `architecture.md`, section 15). Vite resolves a relative specifier from the real folder of the importing module to the file on disk and then to its real path, which the service converts by its package (section 1). (CD-npm-31) These relative specifiers always exist, because the service serves only a build unit whose real folders share one root (section 5.5, step 1; TOOL10).

## 7. The Bun loader

`canoa/bun` is a plugin of the Bun runtime (PRJ2). It lets `bun run` and `bun test` load `.cn` and `.canoa` files from memory, through the same service. The generated code imports `./util.cn` and re-exports from `./util.cn`, as under Vite (TGT2; ruling L12), so the `transform` request is the same. The service handles it with `EmitOptions::vite`: section 5.4.2, steps 2 and 3 call `Snapshot::build` with that switch for the Bun pair, just as for Vite (architecture 11.3; L13).

`npm/canoa/src/bun.ts`:

```ts
// npm/canoa/src/bun.ts: the export "canoa/bun", a plugin of the Bun runtime.
import { acquire, describe, findProject, type Diagnostic, type Mode, type Project, type Runtime, type Transformed } from "./service.ts";

/** The part of Bun's plugin builder that this plugin uses. */
export interface BunPluginBuilder {
  module(specifier: string, callback: () => { contents: string; loader: "js" }): void;
  onLoad(options: { filter: RegExp }, callback: (args: { path: string }) => Promise<{ contents: string; loader: "js" }>): void;
}

export interface BunPlugin { name: string; setup(build: BunPluginBuilder): void }

const where = (d: Diagnostic): string => `${d.path}:${d.line}:${d.column + 1}: ${describe(d)}`;

/** Use it in a preload file: `plugin(await canoa())`. */
export default async function canoa(): Promise<BunPlugin> {
  const service = acquire(findProject(process.cwd()));
  const mode: Mode = process.env["NODE_ENV"] === "production" ? "release" : "debug";
  const project = await service.request<Project>("project");
  const errors = project.diagnostics.filter((d) => d.severity === "error");
  if (errors.length > 0) throw new Error(errors.map(where).join("\n"));
  const runtime = await service.request<Runtime>("runtime", { platform: "bun", mode });
  return {
    name: "canoa",
    setup(build) {
      build.module("virtual:canoa/runtime", () => ({ contents: runtime.code, loader: "js" }));
      build.module("virtual:canoa/host", () => {
        const root = project.packages[0];
        if (!root) throw new Error(project.diagnostics.map(where).join("\n"));
        return { contents: `export * from ${JSON.stringify(`${root.src}/host.ts`)};`, loader: "js" };
      });
      build.onLoad({ filter: /\.(?:cn|canoa)$/ }, async (args) => {
        const path = args.path.replaceAll("\\", "/");
        const answer = await service.request<Transformed>("transform", { path, platform: "bun", mode });
        for (const d of answer.diagnostics) if (d.severity === "warning") console.warn(where(d));
        const errors = answer.diagnostics.filter((d) => d.severity === "error");
        if (answer.code === null || errors.length > 0) throw new Error(errors.map(where).join("\n"));
        const map = Buffer.from(JSON.stringify(answer.map), "utf8").toString("base64");
        return { contents: `${answer.code}\n//# sourceMappingURL=data:application/json;base64,${map}\n`, loader: "js" };
      });
    },
  };
}
```

The use: a preload file and `bunfig.toml` in the project folder.

```ts
// preload.ts
import { plugin } from "bun";
import canoa from "canoa/bun";

plugin(await canoa());
```

```toml
# bunfig.toml
preload = ["./preload.ts"]

[test]
preload = ["./preload.ts"]
```

Rules:

1. **The platform** is always `bun`. The mode is `release` when `NODE_ENV` is `production`, else `debug`. (CD-npm-32)
2. **The factory is async.** Bun does not wait for an async `setup`, and the runtime must be known before the first import. So `canoa()` starts the service, sends `project`, asks for the runtime, and returns the plugin; the preload file waits for it with `await`.
3. **Startup errors.** Before requesting the runtime, the loader reports each error of `project` using the same positioned diagnostic text as `onLoad`. This preserves the Canoa code and path when an invalid program prevents runtime generation.
4. **The virtual modules** are `virtual:canoa/runtime` and `virtual:canoa/host`, registered with `build.module`. The host module re-exports `<src>/host.ts` of the first package of `project`; with no package its callback throws the errors of `project`. A runtime plugin of Bun does not call `onResolve` for these ids; `build.module` serves them.
5. **The source map** goes inline, as a `sourceMappingURL` comment with a `data:` URL, because `onLoad` has no field for a map.
6. **Errors.** An error of a module throws an `Error` whose message lists each error as `path:line:column: CNxxxx: message`. Bun prints it and the import fails. Warnings go to `console.warn`.
6. **The end.** The service does not keep Bun alive (section 6.2, `hold`). When Bun exits, the service sees the end of its input and exits with 1 (section 5.7).
7. **No updates.** The loader sends no `update`: a Bun process loads each module one time. `bun --watch` starts a new process for a change, and with it a new service.
8. **The project folder** is found from the current folder of Bun (`findProject(process.cwd())`).
9. `Bun.build` (the bundler of Bun) with this plugin is [next] (section 13).

## 8. The declaration mirror and TypeScript files that import Canoa

In 0.1 a TypeScript file imports the Canoa modules of its own package by relative path (FFI8). Under Vite and Bun the module exists only in memory, so `tsc` and the editor read its types from the declaration mirror (FFI8; `../language/interop.md`, section 10.4). This section gives the full rules of the mirror.

### 8.1 The files

All paths are relative to the project folder.

| File | Content |
| --- | --- |
| `.canoa/tsconfig.json` | the settings that make `tsc` find the mirror (section 8.4) |
| `.canoa/types/<p>.d.<e>.ts` | the mirror of the module of the root package whose workspace path is `<p>.<e>`, with the extension `e` (`cn` or `canoa`): `src/todos.cn` has `.canoa/types/src/todos.d.cn.ts` (FFI8) |
| `.canoa/types/cn_deps/<name>/<q>.d.<e>.ts` | the mirror of the module of the dependency package `<name>` whose path relative to the folder of that package is `<q>.<e>` |
| `.canoa/types/cn_rt.d.ts` | the declarations of the TypeScript runtime |
| `.canoa/types/.canoa-manifest.json` | the manifest of the folder (PRJ6) |

The tree of `.canoa/types/` has the layout of the check folder `.canoa/check/ts/` (`../language/interop.md`, section 12.2, rule 1) and of the modules in memory (section 6.10). (CD-npm-30)

**Dependency modules and the runtime.** The mirror of a root module names the types that its signatures use. A signature can use a type of a dependency module or of the runtime, and a root module can re-export a name of a dependency module (section 8.2, rule 6). So `tsc` needs their declarations too, and the mirror holds them. A TypeScript file still imports only modules of its own package (`../language/interop.md`, section 10.4). `rootDirs` joins the whole project folder with `.canoa/types/`, so a hand-written import of `../cn_deps/shared/src/todo.cn` passes `tsc` (`tsc` 6.0.3 and 7.0.2); no such file exists for Vite, so it fails at run time. Such an import is an error of the user, like the mixed forms of section 8.5. (CD-npm-33; see problem P1 of section 15)

**The runtime declarations** are a fixed file: the declaration form of the whole runtime of TypeScript. It lives next to the runtime source, in `crates/canoa_emit_ts/runtime/cn_rt.d.ts`, and the emitter embeds it (`architecture.md`, section 18.3). Its first line is the header line of PRJ6 with `canoa.json`, as for every project file (`architecture.md`, section 11.4). A test of `canoa_emit_ts` runs `tsc --declaration --emitDeclarationOnly --isolatedDeclarations` on the runtime source and fails when the result differs from the file without its header line. (CD-npm-34)

### 8.2 The content of a mirror file

The TypeScript printer fills `ModuleMeta::mirror` (`architecture.md`, section 11.4). A mirror file is the header line of PRJ6 with the workspace path of its source, then the text of `mirror`, made by these rules from the declarations that the printer writes for the generated module:

1. **Order.** The lines come in the order of the generated module: the imports first, then the exported declarations.
2. **Exports.** Every name that the generated module exports is in the mirror, with its type, and no other name: the `export` declarations, the `public` declarations (MOD2), the derived functions and methods of exported types (`Type_method`, TGT2), the function `cn_check` of the check lines (TGT2), and `cn_main` (MOD3).
3. **Forms.** Each exported declaration has one declaration form:

   | In the generated module | In the mirror |
   | --- | --- |
   | `export function f<T>(a: A, b: B = d): R { … }` | `export declare function f<T>(a: A, b?: B): R;` |
   | `export async function f(a: A): Promise<R> { … }` | `export declare function f(a: A): Promise<R>;` |
   | `export const x: T = …;` | `export declare const x: T;` |
   | `export let x: T = …;` | `export declare let x: T;` |
   | `export type T<A> = …;` | the same text |
   | `export interface I { … }` | the same text |

   A parameter with a default becomes an optional parameter, because a declaration has no default. The printer writes an explicit type on every export (TGT2, FFI8), so it needs no type checker. A doc comment of the source is not copied in 0.1.
4. **Imports.** An import of the generated module stays in the mirror when the mirror text names one of its names, and lists only those names. Each one becomes a type-only import of the same form, because a declaration file needs only types: `import type { Schema } from "zod";`, `import type z from "zod";`, `import type * as fs from "node:fs";` (`../language/interop.md`, section 5.3). An import that the mirror does not use is left out.
5. **Specifiers.** Each specifier is written for the place of the mirror file:

   | The import | The specifier in the mirror |
   | --- | --- |
   | a Canoa module | the relative path from the folder of the mirror file to the mirror file of that module, with `.d.<e>.ts` replaced by `.<e>`: `./greet.cn`, `../cn_deps/shared/src/todo.cn` |
   | the runtime | the relative path from the folder of the mirror file to `cn_rt.d.ts`, with `.d.ts` replaced by `.js`: `../cn_rt.js` |
   | a hand-written file of the package (`host.ts`, a relative `ts:` specifier) | the relative path from the folder of the mirror file to that file, as written with its extension: `../../../src/host.ts` |
   | an npm package (`ts:zod`, `ts:lit/decorators.js`) | the specifier as written: `zod` |

   `tsc` finds the declaration file `x.d.cn.ts` for the specifier `x.cn` because of `allowArbitraryExtensions`, and finds `cn_rt.d.ts` for `cn_rt.js` under every module resolution. These forms do not depend on `EmitOptions::vite` or `EmitOptions::check_layout`. (CD-npm-35)
6. **Re-exports** (MOD1; ruling L5). The mirror writes a re-export as `export { a } from "<specifier>";`, where the specifier is the mirror specifier (rule 5) of the module that declares `a`, and as `export type { a } from "<specifier>";` when `a` is only a type (FFI8; `../language/interop.md`, section 10.4).
7. **No other text.** The mirror has no position comment (TOOL11), no body, no check line, and no source map. A declaration map that leads "go to definition" from TypeScript to the Canoa source is [next] (section 13).

A sample. The package `web` has the dependency `shared`. The sources:

```canoa
// shared/src/todo.cn
export type Todo = { id: int, title: string, done: bool }
```

```canoa
// web/src/greet.cn
import { Todo } from "shared/todo"

export fn greeting(name: string, count: int): string {
  return `Hello, ${name}. You clicked ${count} times.`
}

export fn first(todos: Todo[]): Todo? {
  if (todos.length == 0) {
    return null
  }
  return todos[0]
}
```

```canoa
// web/src/main.cn
export { greeting } from "./greet"
export { Todo } from "shared/todo"

export fn main() {}
```

The mirror files:

```ts
// web/.canoa/types/src/greet.d.cn.ts
// Generated by canoa from src/greet.cn. Do not edit.
import type { Todo } from "../cn_deps/shared/src/todo.cn";
export declare function greeting(name: string, count: number): string;
export declare function first(todos: Todo[]): Todo | undefined;
```

```ts
// web/.canoa/types/src/main.d.cn.ts
// Generated by canoa from src/main.cn. Do not edit.
export { greeting } from "./greet.cn";
export type { Todo } from "../cn_deps/shared/src/todo.cn";
export declare function main(): void;
export declare function cn_main(): void;
```

```ts
// web/.canoa/types/cn_deps/shared/src/todo.d.cn.ts
// Generated by canoa from ../shared/src/todo.cn. Do not edit.
export type Todo = { id: number; title: string; done: boolean };
```

The exact type text (`Todo[]`, `Todo | undefined`, `number`) is the type text of the TypeScript printer (`../targets/typescript.md`); the mirror copies it. A TypeScript file of `web` then writes:

```ts
// web/src/entry.ts
import { cn_main, greeting, type Todo } from "./main.cn";
import { first } from "./greet.cn";

const todo: Todo | undefined = first([{ id: 1, title: "a", done: false }]);
console.log(greeting("web", todo?.id ?? 0));
cn_main();
```

These files type-check with `tsc` 6.0.3 and 7.0.2 under the `tsconfig.json` of the template `web` (section 10.2), and a wrong use gives TS2322 at the right line (section 12).

### 8.3 When the mirror is written

The mirror is written by `canoa service` (section 5.5, step 4, and section 5.4.4, step 5), by `canoa watch`, and by `canoa sync` (section 9) (FFI8, TOOL10, `architecture.md`, section 3.3). Each of them does these steps:

1. Run `build` with `Files::All` and `Goal::Emit` for the TypeScript target, in the mirror configuration (section 1), with no `EmitOptions` switch. The service reuses the build of a pair in use when the pair is the mirror configuration, and else runs this build after the builds of section 5.4.4, step 4.
2. When the build has an error, stop: the mirror stays as it is. Old types are more useful to the editor than no types.
3. Take the mirror from `Built::tool_files` of that build. Step 7 of `build` makes it (`architecture.md`, section 12.4, step 13), and it calls `canoa_emit_ts::mirror` with the records of all modules of the build unit, sorted by module path, not only those of the root package (FFI8; CD-npm-33). `mirror` returns the mirror files of section 8.1 under `types/`, the file `types/cn_rt.d.ts`, and `tsconfig.json`.
4. Apply a write plan with `tool_folder` true for the folder `.canoa/types/` with the files under `types/` (`architecture.md`, section 12.7; PRJ6). So a file is written only when its bytes change, and the mirror of a removed module is removed.
5. Write `.canoa/tsconfig.json` only when its bytes differ from the file on disk.
6. A `HostError` of a write is logged on standard error (the service) or printed (the CLI, exit code 2), and the work goes on.

The mirror is written only when the project has a `ts` target. A project without one has no `.canoa/types/`. (CD-npm-36)

### 8.4 `.canoa/tsconfig.json`

The file has these bytes, with one line end after each line:

```jsonc
// Generated by canoa from canoa.json. Do not edit.
{ "compilerOptions": { "allowArbitraryExtensions": true, "rootDirs": ["..", "./types"], "paths": { "virtual:canoa/runtime": ["./types/cn_rt.d.ts", "./check/ts/cn_rt.ts"] } } }
```

The second line is the text of FFI8 (`../language/interop.md`, section 10.4, point 3). The first line is the header line of PRJ6; `tsc` reads `tsconfig.json` as JSON with comments, so the line is allowed. (CD-npm-37)

- `rootDirs` makes the project folder and `.canoa/types/` one folder for `tsc`. So `./todos.cn` in `src/main.ts` finds `.canoa/types/src/todos.d.cn.ts`.
- `allowArbitraryExtensions` lets `tsc` read `todos.d.cn.ts` for the specifier `./todos.cn`.
- `paths` maps `virtual:canoa/runtime` to `./types/cn_rt.d.ts` and then to `./check/ts/cn_rt.ts`. So a TypeScript file that imports `cn_isTrap` or `CnTrap` from the runtime (`../targets/typescript.md`, CD-ts-36) passes `tsc`, also in the check folder of a fresh clone. A project `tsconfig.json` that sets its own `paths` or a `baseUrl` holds this entry itself (`../language/interop.md`, section 10.4). At run time the plugin resolves the id (section 6.3), and `paths` is not used.
- A project `tsconfig.json` that sets its own `rootDirs` replaces this list; it must then list both folders (`../language/interop.md`, section 10.4).

### 8.5 How a TypeScript file imports a Canoa module, by ecosystem

This is issue 12 of the rulings, as FFI8, PRJ2 and TGT2 settle it:

| Ecosystem | The generated code | A TypeScript file writes | Types come from | The project `tsconfig.json` |
| --- | --- | --- | --- | --- |
| Vite (`canoa/vite`) | in memory, served by the service | `import { addTodo } from "./todos.cn"` | the mirror | `"extends": "./.canoa/tsconfig.json"`, `moduleResolution: "bundler"` (section 10.2) |
| Bun with `canoa/bun` | in memory, served by the service | `import { addTodo } from "./todos.cn"` | the mirror | `"extends": "./.canoa/tsconfig.json"`, `moduleResolution: "bundler"`, `types: ["bun"]` |
| Node | `todos.cn.ts` next to `todos.cn`, from `canoa build` or `canoa watch` | `import { addTodo } from "./todos.cn.ts"` | the generated file | `allowImportingTsExtensions` with `noEmit`; Node runs the `.ts` files with type stripping |
| Deno | as Node | `import { addTodo } from "./todos.cn.ts"` | the generated file | as Node |
| `tsc` that writes JavaScript | as Node | `import { addTodo } from "./todos.cn.ts"` | the generated file | `rewriteRelativeImportExtensions` |
| Bun without the loader | as Node | `import { addTodo } from "./todos.cn.ts"` | the generated file | as Node |

With the extension `.canoa` the specifiers are `./todos.canoa` and `./todos.canoa.ts` (ID2). The files-on-disk rows need no mirror and do not extend `.canoa/tsconfig.json`. A project of these rows can still extend it; the mirror then adds nothing that `tsc` uses, because `tsc` finds `todos.cn.ts` first. In a project whose `tsconfig.json` is a solution file, the last column means the referenced file of FFI11 (`../language/interop.md`, section 12.2, folder rule 3).

**Mixing the forms is an error of the user.** Under Vite, `./todos.cn.ts` names a file that does not exist. On disk, `./todos.cn` passes `tsc` through the mirror and then fails at run time: Node stops with `ERR_UNKNOWN_FILE_EXTENSION` (FFI8), and Bun without the loader loads the Canoa source `todos.cn` and stops with `SyntaxError: Export named 'addTodo' not found` (Bun 1.4.5; R5-053). The templates write the right form, and `cli-and-projects.md` gives each template.

## 9. `canoa sync`

```text
canoa sync [--debug|--release] [--message-format human|json] [--timings]
```

`canoa sync` writes the tool files of `.canoa/` that other tools read, and nothing else (TOOL5, ID3). A user runs it after a clone, after a pull, or when the editor shows that a `.cn` import has no types and no `vite` runs.

The steps (`architecture.md`, section 3.3):

1. Find the root `canoa.json` from the current folder upward and read the project (PRJ1, PRJ4). A configuration error prints its diagnostics and exits with 2.
2. Read the sources of all packages and call `set_text` for each.
3. For each target of `canoa.json`, in the order of the file: run `build` with `Files::All` and `Goal::Emit`, in the mode of the flag (default `--debug`, TOOL5), for the platform of the target. Without the tests.
4. When the build of a target has an error, print the diagnostics and write nothing for that target.
5. Else write `.canoa/api/<target>.txt` with the text of `architecture.md`, section 11.5, only when its bytes change (MOD2, PRJ6).
6. For the `ts` target, write the declaration mirror by steps 3 to 6 of section 8.3, from the build of step 3.
7. Remove `.canoa/api/<t>.txt` of each target `t` that `canoa.json` does not list any more, when the file starts with the line `canoa-api 1 <t>` (`cli-and-projects.md`, section 4.6, PRJ6, CD-cli-16).
8. Print the diagnostics in the order of `architecture.md`, section 5.5, and exit with the code of TOOL5.

`canoa sync` writes no output folder, no `.canoa/maps/`, no `.canoa/check/` and no `.canoa/test/`. It runs no target tool. The written files are those of the row `canoa sync` of `architecture.md`, section 3.3: `.canoa/types/`, `.canoa/tsconfig.json` and `.canoa/api/`.

| Exit code | When (TOOL5, in this order) |
| --- | --- |
| 3 | a diagnostic CN0001 or CN0003, or the failure `internal` |
| 2 | a configuration error, or a `HostError` of a write |
| 1 | an error of the program in a target; the files of the other targets were written |
| 0 | every target was written |

## 10. From `npm create canoa@latest` to a page in the browser

### 10.1 The steps of the user

The user needs Node 24 or later and npm (section 3.3, rule 3). No Rust, no compiler and no global install are needed.

1. **Create.** `npm create canoa@latest my-app`. npm downloads `create-canoa`, `canoa` and the platform package of the machine into its cache and runs `create-canoa my-app` (section 3.8). The standard input is a terminal and the arguments give no template and no extension, so `create-canoa` asks two questions: the template (the user takes the default, `web`) and the extension (the user takes the default, `cn`). Then it runs `canoa new --template web --ext cn my-app`. The same with no question: `npm create canoa@latest my-app -- --template web --ext cn`.
2. **Read the next steps.** `canoa new` writes the files of section 10.2 into `my-app/` and prints on standard error (`cli-and-projects.md`, section 4.13):

   ```text
   Created my-app with the template web.

     cd my-app
     npm install
     npm run dev
   ```

   `canoa new` runs no package manager: it writes files only (`architecture.md`, section 3.3). (CD-npm-38)
3. **Install.** `cd my-app` and `npm install`. npm installs `canoa` with its platform package, `typescript` with its platform package, and `vite`. No install script runs (section 3.6).
4. **Start.** `npm run dev` runs `vite`. Vite loads `vite.config.ts`. The `config` hook of `canoa/vite` finds `canoa.json` in `my-app/`, starts `canoa service --stdio` there from the platform package (section 3.5), and sends `project`. The service checks the project and writes `.canoa/types/` and `.canoa/tsconfig.json` (section 5.5). Vite prints its address, `http://localhost:5173/`.
5. **Open the page.** The browser asks for `/`. Vite serves `index.html`, which loads `/src/entry.ts`. Vite strips the types of `entry.ts`, sees the import `./main.cn`, and calls the `transform` hook with `/…/my-app/src/main.cn`. The plugin sends `transform` with the platform `browser` and the mode `debug` and returns the JavaScript. The JavaScript imports `./greet.cn` (transformed in the same way) and `virtual:canoa/runtime` (served by `load`). `entry.ts` calls `cn_main`, which calls `main`, which adds the click handler.
6. **Use the page.** A click on the button shows "Hello, web. You clicked 1 time." in the paragraph; a second click shows "… 2 times."
7. **Edit.** The user changes the text in `src/greet.cn` and saves. The watcher of Vite calls `hotUpdate`; the plugin sends `update`; the service answers `changed: ["/…/my-app/src/greet.cn"]` and writes the mirror; the plugin invalidates the module and the page reloads (section 6.7). A mistake shows the error overlay of Vite with the Canoa code, the message and the position (section 6.8).
8. **The other scripts.** `npm test` runs `canoa test`, which runs the test of `greet.cn` on Node and prints `ok greeting counts clicks` (MOD4). `main.cn` imports `ts:global` and the platform is `browser`, so it needs the host project; it has no test. `npm run check` runs `canoa check`. `npm run build` runs `vite build`, which writes `dist/` in the mode `release`. `npm run preview` serves `dist/`.

### 10.2 The files of the template `web`

`canoa new <dir> --template web --ext cn` writes these ten files. `<name>` is the name that `canoa new` makes from the folder name (`cli-and-projects.md`); the samples use `my-app`. With `--ext canoa` the two Canoa files are `main.canoa` and `greet.canoa`, `main` in `canoa.json` is `main.canoa`, and `entry.ts` imports `./main.canoa` (ID2). The files live in `crates/canoa_project/templates/web/` (`architecture.md`, section 18.3).

`package.json`:

```json
{
  "name": "my-app",
  "private": true,
  "version": "0.0.0",
  "type": "module",
  "scripts": {
    "dev": "vite",
    "build": "vite build",
    "preview": "vite preview",
    "test": "canoa test",
    "check": "canoa check"
  },
  "devDependencies": {
    "canoa": "0.1.0",
    "typescript": "~7.1.0",
    "vite": "^8.4.1"
  }
}
```

- `canoa` is pinned to the exact version of the `canoa` that runs `canoa new` (PRJ3).
- `typescript` takes the newest minor version of the table of section 3.7, with `~`, so a patch release comes in and a minor release does not. `vite` takes the version that the release of Canoa was tested with, with `^`. (CD-npm-39)
- `"type": "module"` makes Node load `vite.config.ts` as a module without a warning.
- The template has no `prepare` or `postinstall` script: an install must not fail because the program has an error.
- The web template sets no release flags (TGT6): `vite build` minifies by default.

`canoa.json`:

```json
{
  "name": "my-app",
  "main": "main.cn",
  "targets": { "ts": { "platform": "browser" } }
}
```

`vite.config.ts`:

```ts
import { defineConfig } from "vite";
import canoa from "canoa/vite";

export default defineConfig({
  plugins: [canoa()],
  worker: { plugins: () => [canoa()] },
});
```

`tsconfig.json`:

```json
{
  "extends": "./.canoa/tsconfig.json",
  "compilerOptions": {
    "target": "es2025",
    "lib": ["es2025", "dom", "dom.iterable"],
    "module": "esnext",
    "moduleResolution": "bundler",
    "types": ["vite/client"],
    "noEmit": true,
    "allowImportingTsExtensions": true,
    "strict": true,
    "noUncheckedIndexedAccess": true,
    "exactOptionalPropertyTypes": true,
    "erasableSyntaxOnly": true,
    "verbatimModuleSyntax": true,
    "noImplicitOverride": true,
    "noPropertyAccessFromIndexSignature": true,
    "noImplicitReturns": true,
    "noFallthroughCasesInSwitch": true,
    "noUnusedLocals": true,
    "noUnusedParameters": true
  },
  "include": ["src"]
}
```

- `extends` gives the settings of the mirror (section 8.4).
- `moduleResolution: "bundler"` resolves `./main.cn` to `main.d.cn.ts` through the mirror in the project, and to `main.cn.ts` in the check folder of stage B.
- `allowImportingTsExtensions` lets a TypeScript file of the project write a `.ts` specifier (`tsc` gives TS5097 without it). The `tsconfig.json` of the check folder sets the option by itself (`../language/interop.md`, section 12.2; FFI11). (CD-npm-40)
- The other options are those of TEST3.

`index.html`:

```html
<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>my-app</title>
    <link rel="icon" href="data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'%3E%3Crect width='16' height='16' rx='3' fill='%2314213a'/%3E%3Cpath fill='%23f5f4ef' fill-rule='evenodd' d='M8 1C11.3 3.4 13 5.8 13 8S11.3 12.6 8 15C4.7 12.6 3 10.2 3 8S4.7 3.4 8 1ZM8 3C5.7 3 4 5.8 4 8S5.7 13 8 13S12 10.2 12 8S10.3 3 8 3ZM6 4H10V5H6ZM5 7H11V9H5ZM6 11H10V12H6Z'/%3E%3C/svg%3E" />
    <style>
      :root {
        color-scheme: light dark;
        font: 1rem/1.5 system-ui, sans-serif;
        color: light-dark(#14213a, #f5f4ef);
        background: light-dark(#f5f4ef, #14213a);
      }
      body { margin: 2rem auto; max-width: 32rem; padding: 0 1rem }
    </style>
  </head>
  <body>
    <button id="greet">Greet</button>
    <p id="output"></p>
    <script type="module" src="/src/entry.ts"></script>
  </body>
</html>
```

`.gitignore`:

```text
# Canoa: tool files, except the recorded API (MOD2)
.canoa/*
!.canoa/api/
node_modules/
dist/
```

The first three lines are those of every template (`cli-and-projects.md`, section 8.7); the last two are the lines of the ecosystem.

The pattern `.canoa/*` with the exception `!.canoa/api/` keeps the recorded API in git (PRJ6). The pattern `.canoa/` would not work: git does not look inside an ignored folder for an exception.

`.canoa/api/ts.txt`:

```text
canoa-api 1 ts
```

The template has no `public` declaration, so the recorded API is the first line alone (`../language/interop.md`, section 10.2). The file is in the template, so the first `canoa check` gives no warning about a missing file. (CD-npm-41)

`src/entry.ts`:

```ts
import { cn_main } from "./main.cn";

cn_main();
```

`src/main.cn`:

```canoa
import { document } from "ts:global"
import { greeting } from "./greet"

let clicks = 0

export fn main() {
  const button = document.querySelector("#greet")!
  const output = document.querySelector("#output")!
  button.addEventListener("click", () => {
    clicks += 1
    output.textContent = greeting("web", clicks)
  })
}
```

`src/greet.cn`:

```canoa
export fn greeting(name: string, count: int): string {
  if (count == 1) {
    return `Hello, ${name}. You clicked 1 time.`
  }
  return `Hello, ${name}. You clicked ${count} times.`
}

test "greeting counts clicks" {
  assertEqual(greeting("Ann", 1), "Hello, Ann. You clicked 1 time.")
  assertEqual(greeting("Ann", 2), "Hello, Ann. You clicked 2 times.")
}
```

The two Canoa files show the split of a web project: `greet.cn` is plain Canoa and runs in `canoa test` on Node; `main.cn` holds the foreign values of the DOM (`../language/interop.md`, section 6.8) and runs only in the browser.

### 10.3 A fresh clone

`.canoa/types/` and `.canoa/tsconfig.json` are not in git. After a clone, `npm install` and `npm run dev` write them (section 5.5). Until then the editor reports that `./main.cn` has no types, and `tsc` reports TS5083 for the missing `.canoa/tsconfig.json`. `canoa sync` writes both files without starting Vite. The TypeScript stage of `canoa check` needs `.canoa/tsconfig.json`, because the tsconfig of the check folder extends the project tsconfig, which extends it. So that stage writes the file first, by step 5 of section 8.3, when its bytes differ. (CD-npm-42; see problem P4 of section 15)

## 11. Checks in CI

`testing.md` holds the jobs of CI. This chapter adds these tests, which run in the job `linux` of `ci.yml` (and, where a row says so, on the other hosts). (CD-npm-45)

| Test | Where | What it asserts |
| --- | --- | --- |
| the launcher | `npm/canoa/test/launcher.test.ts` (`node --test`), on the three hosts of TEST6 | the exit status of the executable passes through; a signal gives `128 + n` on Unix; a missing platform package gives exit code 2 and the text of section 3.5; `CANOA_BINARY` wins |
| the starter | `npm/create-canoa/test/test_create.py`, on Linux x64, with a stand-in executable in `CANOA_BINARY` | on a pseudo-terminal: each question of section 3.8 for a missing value, an empty answer takes the default, a wrong template asks again, Ctrl-C gives 130; without a terminal: no question, and the arguments reach `canoa new` unchanged; the status of `canoa new` passes through |
| the service | `crates/canoa_lsp/tests/service.rs`, frames in memory | each method of section 5.4 on a fixture project; `changed` after an edit of a body, of a signature, of a removed file and of a `canoa.json`, after an edit that makes an error and after the edit that fixes it (with `virtual:canoa/runtime`); a protocol path under a symbolic link to a dependency folder; each error code of section 5.6; the exit codes of section 5.7; a panic in a step gives CN0001 and the next request is answered; a panic in a project step gives CN0001 at the root `canoa.json` in `project` and in the `transform` of each module, and the next `update` without it puts every module into `changed`; a panic outside the steps in a request gives -32603 with the message of `architecture.md`, section 16, rule 4, and the next request is answered; a panic while `update` changes the workspace ends the loop with 3; the root test of section 1 runs on path strings on every CI host: `C:/app` and `c:/lib` have one root, `C:/app` and `D:/lib` have two, `//srv/share/a` and `//SRV/Share/b` have one, `//srv/a/x` and `//srv/b/x` have two, `/home/a` and `/mnt/b` have one |
| the source map | `crates/canoa_emit_ts`, a snapshot test | the `mappings` of section 5.8 for the sample, and for a file with a character outside ASCII inside a type |
| the plugin, dev | `npm/canoa/test/vite.test.ts` with the real executable and a fixture project | `createServer`: `transformRequest` of a `.cn` id in `client` (platform `browser`) and `ssr` (platform `node`); the runtime by `virtual:canoa/runtime`; an edit gives one `update` for two environments, invalidates the module and sends one `full-reload`; an edit of a comment sends none; an error gives `loc` and `frame`; a program error at the start lets the server start, and a CN5xxx error stops it and sends `shutdown`; a change of `canoa.json` restarts the server, with a config file and with inline plugins, with one service and no `shutdown` between the two servers; a restart that fails on a CN5xxx error keeps the old server, and its `close` sends `shutdown`; `close` sends `shutdown`; a dependency package outside the root folder calls and re-exports a host function, and `host.ts` runs once |
| the plugin, build | the same file | `vite build` writes `dist/` with mode `release`, a worker chunk, and exits; the service ends with 0; a program error stops the build in `config` with every error and sends `shutdown`; a dependency package outside the root folder calls and re-exports a host function, and `host.ts` runs once |
| the Bun loader | `npm/canoa/test/bun/`, with Bun 1.4 | `bun src/entry.ts` and `bun test` through the preload; an error stops the import with the text of section 7; Bun exits; a dependency package outside the root folder calls and re-exports a host function, and `host.ts` runs once |
| the mirror | `tests/mirror/`, with every version of the table of section 3.7 | `canoa sync` writes the files of section 8.1 for a fixture with a dependency package, a re-export, a type-only re-export, a runtime type and a `host.ts` type; `tsc --noEmit` passes; a file with a wrong use gives the expected TS code at the expected line |
| the template | `ci/examples.sh` | `canoa new t --template web --ext cn` and `--ext canoa`; `npm install` against the local registry of section 4.4; `npm test`, `npm run check`, `npm run build`; then a fresh clone of the result with `npm install` and `npm run check` |
| the packages | the release job, section 4.4, steps 2, 5 and 6 | the scope in every place of section 3.1; `optionalDependencies` equal to the published platform packages; the mode `0755`; the install with four package managers |

## 12. What was run for this chapter

The code of sections 3.5, 3.8, 6.2 and 7, the schemas of section 5 and the files of sections 8 and 10 were run on Linux x64 with Node 26.14.0, Bun 1.4.5, Vite 8.4.1, and `tsc` 6.0.3 and 7.0.2. A stand-in script that speaks the protocol of section 5 took the place of the executable, which does not exist yet.

1. `tsc` 7.0.2 and 6.0.3 compile `binary.ts`, `service.ts`, `vite.ts` and `bun.ts` under the settings of section 3.9 with no error.
2. `vite build`: the plugin resolves and loads the runtime, sends `transform` with the mode `release`, sends `shutdown`, and the process exits (0.23 s). With a worker (section 6.9), the worker build uses the same service: one start, two `project` requests, and the worker module is transformed with the platform `browser`.
3. The dev server (`createServer`): `client` sends the platform `browser` and `ssr` sends `node`; one edit sends one `update` although two environments call `hotUpdate`; the module is invalidated and one `full-reload` is sent; an error gives `loc` `{line: 2, column: 9}`, a code frame and the plugin name `canoa`; `close` sends `shutdown`.
4. A change of `canoa.json` sends `update` and restarts the server one time; the old and the new plugin share one service, and no process is left over.
5. Bun 1.4.5: `bun src/entry.ts` and `bun test` load `.cn` files through the preload; an error stops the import with the message; Bun exits. In Bun, `onResolve` is not called for `virtual:canoa/runtime` in a runtime plugin, an async `setup` is not awaited, and the pipes of a child have no `ref`; the code of sections 6.2 and 7 handles the three.
6. The launcher: exit status 3 through `execve`, through Bun, and 4 through `spawnSync`; a missing platform package gives exit code 2 and the text, which lists the systems of the `optionalDependencies`; `CANOA_BINARY` wins; `SIGTERM` gives 143 through `execve` and through `spawnSync`.
7. The mirror of section 8.2 with the `tsconfig.json` of section 10.2 type-checks with `tsc` 7.0.2 and 6.0.3, also with the real relative path of `host.ts`; a wrong use gives TS2322 at its line. Without `.canoa/tsconfig.json`, `tsc` gives TS5083. A hand-written import of `../cn_deps/shared/src/todo.cn` also passes `tsc`, through `rootDirs` (section 8.1).
8. A check folder in the layout of `../language/interop.md`, section 12.2, under the template `tsconfig.json`, passes `tsc` 7.0.2 and 6.0.3; without `allowImportingTsExtensions` in the template and in the check `tsconfig.json`, every import `./x.cn.ts` gives TS5097. Under `moduleResolution: "bundler"`, `./main.cn` resolves to `main.cn.ts`.
9. The source map algorithm of section 5.8, run on the four entries of its table, gives the `mappings` of the sample, and `source-map-js` reads them back to the stated positions.
10. `create-canoa` (section 3.8) on a pseudo-terminal: an empty answer takes the default, a wrong template asks again, `--template=api` leaves only the question of the extension, Ctrl-C gives 130, and `-- my-app` is passed on. Without a terminal it asks nothing and passes its arguments unchanged.
11. The start rules of section 6.8, rule 1: in the dev server a program error lets the server start and a CN5xxx error stops it; in `vite build` a program error stops the build in `config`. An executable of another version stops the plugin with the message of section 6.2, also when the program has an error (section 4.1), and `CANOA_BINARY` lets it start.
12. Every JSON block of the chapter parses; every `$ref` of the schemas of section 5 resolves, and the sample messages of each method validate against them, also a `project` result with a CN5001 error and a `transform` result with an error.

Not run: a build of the executables, static musl and glibc builds, macOS, Windows, Yarn, pnpm, the publishing steps, and `npm create` against a registry.

## 13. Later stages

| Stage | What |
| --- | --- |
| [next] | hot module replacement of a Canoa module; `changed` then drives `import.meta.hot` instead of a full reload |
| [next] | a Node loader, so Node resolves `./todos.cn` without files on disk (PRJ2) |
| [next] | a `.cn` file as the direct entry of `new Worker` |
| [next] | `Bun.build` with `canoa/bun` |
| [next] | declaration maps from the mirror to the Canoa source, for "go to definition" in TypeScript |
| [next] | a TypeScript specifier for a module of a dependency package (`../language/interop.md`, section 10.4) |
| [next] | options of `canoa()` |
| [later] | a published runtime package (TGT6); until then `virtual:canoa/runtime` and the runtime file of each output |
| [later] | the compiler as a library in other build tools (PRJ2) |

## 14. Chapter decisions

| ID | Rule | Reason |
| --- | --- | --- |
| CD-npm-1 | The mirror is printed from a build of the mirror configuration: the `platform` of the `ts` target, `debug` in the service, the flag mode in `canoa watch` and `canoa sync`. | The mirror needs one configuration; the default equals stage B. |
| CD-npm-2 | Paths in service messages are absolute real paths with `/` (protocol paths); the service converts them to workspace paths by the package folder that holds them. | They are the module ids of Vite, which follows symbolic links; a package is known by its real path (`cli-and-projects.md`, section 6.2). |
| CD-npm-3 | `engines.node` is `>=24` for `canoa` and `create-canoa`. | One floor (TGT2); Node 24 has `process.execve` and runs Vite 8. |
| CD-npm-4 | The `typescript` peer range is `>=<oldest minor of the table>`, today `>=6.0.0`. | A narrow peer range makes npm report conflicts; the compiler runs other versions with a note. |
| CD-npm-5 | The table of supported `tsc` versions is `canoa_host::SUPPORTED_TSC`. | `canoa_host` finds and runs `tsc`. |
| CD-npm-6 | On a terminal, `create-canoa` asks for the missing folder, template and extension, then runs `canoa new` with the answers and its own arguments, and returns its status; without a terminal it asks nothing. | PRJ3: `npm create` asks, and `create-canoa` starts `canoa new <dir> --template <name>`; `canoa new` requires `--template` (`cli-and-projects.md`, section 4.13). |
| CD-npm-7 | `npm/canoa` is TypeScript in `src/`, compiled by `tsc` to `lib/`; the launcher is JavaScript. | Node does not strip types inside `node_modules`. |
| CD-npm-8 | The Vite plugin stops when the executable version differs from the package version, unless `CANOA_BINARY` is set; the lookup of the executable compares the two packages (section 3.5, rule 7). | The exact pins make a difference a broken install. |
| CD-npm-9 | The release builds with Rust 1.98, the `rust-version` of the workspace. | The same tag gives the same executable later. |
| CD-npm-10 | Windows builds link the C runtime statically (`+crt-static`). | No Visual C++ runtime on the machine is needed. |
| CD-npm-11 | The glibc fallback targets glibc 2.28 with `cargo zigbuild`. | A wide range of Linux systems. |
| CD-npm-12 | With the glibc fallback, the lookup takes `cli-<s>-<p>` and then `cli-<s>-<p>-musl`; no tool detects the C library. | Package managers install only the package whose `libc` matches. |
| CD-npm-13 | Each platform package of the stage has a smoke job on a machine of its system and processor, and a red smoke job stops the release; `optionalDependencies` list exactly the platform packages of the stage. | TEST6 has three hosts; TOOL9 asks for a green job for each package; no pin names a version that the registry lacks, and no release leaves out a platform that the release before served. |
| CD-npm-14 | `canoa/vite`, `canoa/bun`, the service and the template `web` come at M5. | ROAD lists the Vite plugin in M5. |
| CD-npm-15 | Now in TOOL10 (R5-114): The service exits with 2 when the current folder has no `canoa.json`; it does not search upward. | The client has searched. |
| CD-npm-16 | The service ignores every notification and sends none. | No handshake (TOOL10); nothing to cancel in a serial loop. |
| CD-npm-17 | The diagnostic of a message has byte offsets, lines from 1 and UTF-16 columns from 0; no fixes. | The units of `this.error` of Vite. |
| CD-npm-18 | The fields and the clients of the five methods of TOOL10. | The plugin needs the packages before the first transform, and the runtime is a module of its own. |
| CD-npm-19 | `transform` answers the diagnostics of its file and the CN0001 of a project step; a file without error gets code although another file has an error. | Vite reports per module. |
| CD-npm-20 | `runtime` gives the runtime of the last build of the pair in which step 7 ran, else -32001. | Step 7 runs only without errors. |
| CD-npm-21 | Now in TOOL10 (R5-114): After an update, `changed` holds the modules whose JavaScript differs or that one of the two builds lacks, each file with an error, and `virtual:canoa/runtime` when step 7 gave another runtime; the module outputs of the new build always become the base. | `architecture.md`, section 13.5 compares with the last build; Vite asks again for a file with an error and shows its current error. |
| CD-npm-22 | `optimize` is computed at each `project` from the summaries: the `ts:` specifiers active for `browser`, without `global`, `node:`, `bun:`, relative ones and the host file; imports with only type uses are in it. | A summary holds no uses; Vite warns about a package without JavaScript and goes on. |
| CD-npm-23 | Now in TOOL10 (R5-114): The service writes the mirror also at the start. | The editor needs types before the first edit. |
| CD-npm-24 | An unreadable frame header ends the service with 3. | The next frame cannot be found. |
| CD-npm-25 | The source map names the source by its file name only, with `sourcesContent`. | The map and the source stand in one Vite folder. |
| CD-npm-26 | `canoa()` has no options in 0.1. | Every setting comes from `canoa.json` and Vite. |
| CD-npm-27 | An id with a query is not handled by the plugin. | Vite handles `?url` and `?raw` as plain files. |
| CD-npm-28 | The `client` environment always uses `browser`, whatever the `platform` of `canoa.json`. | TOOL10. |
| CD-npm-29 | A worker entry is a TypeScript file; the worker build shares the service. | `worker.plugins` makes new plugin instances in the same process. |
| CD-npm-30 | Modules in memory, the check folder and the mirror share one layout: `src/x.cn.ts`, `cn_deps/<p>/…`, `cn_rt.ts`. | One build code for all three. |
| CD-npm-31 | Under `EmitOptions::vite`, an import of a module of another package is the relative path between the workspace paths of the two files. | No output depends on an absolute path (TOOL12); Vite resolves it to the real path. |
| CD-npm-32 | The Bun loader uses the platform `bun` and the mode from `NODE_ENV`. | Bun has no mode of its own. |
| CD-npm-33 | The mirror covers the modules of dependency packages under `cn_deps/` and the runtime declarations. | FFI8; signatures and re-exports name their types. |
| CD-npm-34 | The runtime declarations are a fixed file next to the runtime source, with the header line, tested against `tsc --declaration` on the text after that line. | FFI8; the runtime is fixed text. |
| CD-npm-35 | Mirror specifiers: `.cn` for Canoa modules, `.js` for the runtime, the real relative path for hand-written files, bare npm names as written. | They resolve under every module resolution, verified. |
| CD-npm-36 | The mirror is written only when the build has no error and the project has a `ts` target. | Old types are better than none. |
| CD-npm-37 | `.canoa/tsconfig.json` starts with the header line of PRJ6. | PRJ6; `tsc` reads JSON with comments. |
| CD-npm-38 | `canoa new` runs no package manager and prints the next steps of `cli-and-projects.md`, section 4.13. | It writes files only. |
| CD-npm-39 | The template pins `typescript` to `~<newest minor of the table>` and `vite` with `^`. | A tested minor of `tsc`; Vite patches are safe. |
| CD-npm-40 | The template `tsconfig.json` sets `allowImportingTsExtensions`. | A TypeScript file of the project may write a `.ts` specifier; the check folder sets the option by itself (FFI11). |
| CD-npm-41 | The template holds `.canoa/api/ts.txt` with the line `canoa-api 1 ts`. | No warning of a missing file at the first check. |
| CD-npm-42 | The TypeScript stage of `canoa check` writes `.canoa/tsconfig.json` first when its bytes differ. | A fresh clone has no such file, and the check folder extends it. |
| CD-npm-43 | The plugin ignores `.canoa/**` in the watcher and adds every package source folder and `canoa.json`. | The mirror writes must not start updates; dependencies live outside the root. |
| CD-npm-44 | One process has one service for each project folder, shared by `acquire` and `release`; each dev server holds it from `configResolved` to `closeServer`, and a `config` that throws releases it first. | The worker build and the restart reuse it, also a restart that keeps the plugin object; a failed start or restart still ends with `shutdown`. |
| CD-npm-45 | The tests of section 11 are added to CI. | Each rule of this chapter has a test. |
| CD-npm-46 | Before 0.1 the releases of M4 and M5 have the versions `0.0.<n>` and go to `latest`; the placeholder of the first publish is `0.0.0`. | `npm create canoa@latest` must work from M4, and a pre-release version goes to `next`. |
| CD-npm-47 | Each `project` answers from the current workspace; with a CN5xxx error, `packages` and `optimize` are empty and `serverPlatform` is `node`. | A restart of Vite after a change of `canoa.json` needs the new packages. |
| CD-npm-48 | At the start, `vite build` stops for every error of `project`, and the dev server only for an error of the project model (CN5xxx). | A program error belongs to the overlay of its module; Vite does not try a failed restart again. |

## 15. Problems in the decisions and the foundation chapters

| ID | Where | Problem | Proposal |
| --- | --- | --- | --- |
| P1 | `architecture.md`, section 11.4, point 1, and section 12.4, step 13; `../language/interop.md`, section 10.4 | The mirror "covers no module of a dependency", and step 7 of `build` runs `mirror` on the root records only. A signature of a root module can name a type of a dependency module or of the runtime, and a root module can re-export a name of a dependency (FFI8), so `tsc` cannot check such a mirror. | Resolved by FFI8 (R5-034): sections 8.1 to 8.4 cover dependency modules and the runtime. |
| P4 | `architecture.md`, section 3.3; `../language/interop.md`, section 12.2 | `.canoa/tsconfig.json` is not in git, and only `canoa watch`, `canoa sync` and the service write it. The tsconfig of the check folder extends the project tsconfig, which extends it, so stage B on a fresh clone fails with TS5083. | Resolved by ruling R5-099: stage B writes `.canoa/tsconfig.json` (CD-npm-42; FFI8, TOOL2, TOOL7). The language server writes no file of the mirror in 0.1; stage B does not read the mirror. |
| P5 | `../language/interop.md`, section 12.2, rule 3 | The generated files of the check folder import `./x.cn.ts`, and the check tsconfig adds only `noEmit` and `rootDirs`. A Vite project tsconfig has no `allowImportingTsExtensions`, so `tsc` gives TS5097 on every generated import (verified with `tsc` 7.0.2). | Resolved by FFI11 (R5-035): the check folder sets `allowImportingTsExtensions` itself. |
| P6 | TOOL10 | `transform {path}` has no platform and no mode, although the plugin takes both from Vite and `architecture.md`, section 13.5 uses them. `update` has no form for a removed file, and the runtime has no request. | Resolved: TOOL10 has the five methods (chapter review), and the folder of the service, the base after a build with an error, the files with an error in `changed` and the mirror at the start (R5-114). |
| P7 | `architecture.md`, section 13.5, points 1 and 3 | The service writes the mirror only after an update, and the start runs `Goal::Facts` only, so the mirror of a new checkout is missing until the first edit. The comparison of point 3 has no rule for a build with an error. | Resolved: TOOL10 has the five methods (chapter review), and the folder of the service, the base after a build with an error, the files with an error in `changed` and the mirror at the start (R5-114). |
| P9 | `../language/interop.md`, section 12.2, rule 1 | The runtime file of the check folder stands "at the path from which the generated files import it", and `../targets/typescript.md` does not exist yet. | Resolved (R5-036): the runtime is `cn_rt.ts` at the root of the output folder and of the check folder (section 6.10; `../targets/typescript.md`, section 3.1). |
| P10 | `architecture.md`, section 11.4, point 3; `../language/interop.md`, section 10.4, point 3 | `.canoa/tsconfig.json` is "the fixed text" of one JSON line, but PRJ6 says that every generated file starts with the header line. | Resolved by ruling R5-099: PRJ6 gives the header line to every generated `tsconfig.json` (CD-npm-37). |
| P12 | `cli-and-projects.md`, sections 3.8, 5.5 and 8.4 | The `$id` of the schemas is `https://canoa.dev/schema/0.1/…`, but the site is `canoalang.org` (ID1). | Resolved: `cli-and-projects.md` uses `https://canoalang.org/schema/0.1/`, and TOOL5 puts the `$id` of every schema that has one under `https://canoalang.org/schema/` (R5-112). |
| P13 | `architecture.md`, section 13.5, last paragraph | "A panic gives an error answer with CN0001", but section 16 makes a panic inside a step a diagnostic CN0001 (rule 2) and gives the error answer -32603 only to a panic outside the steps (rule 4). | Resolved (R5-115): `architecture.md`, section 13.5 follows section 16; sections 5.6 and 5.7 follow the same panic rules. |
| P14 | CD-architecture-1; `cli-and-projects.md`, section 6.2 | On Windows a dependency folder on another drive has no relative workspace path, and a workspace path is never absolute. No rule says what happens. | Resolved (R5-116): TOOL10 and sections 1 and 5.5 reject real folders on another drive or share with service error -32003; no CN51xx code is needed. |
