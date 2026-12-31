# 28. The toolchain

Everything is one program, `canoa`: the compiler, the formatter, the test runner and the
language server. There is no plugin to choose and no style to configure. This chapter goes
through each command with a small project, and then shows CI, bundlers and editors.

## Contents

- [Where canoa comes from](#where-canoa-comes-from)
- [The commands](#the-commands)
- [Start a project](#start-a-project)
- [Install packages](#install-packages)
- [canoa.json](#canoajson)
- [check, and how to read a diagnostic](#check-and-how-to-read-a-diagnostic)
- [fix](#fix)
- [fmt](#fmt)
- [run](#run)
- [test](#test)
- [build](#build)
- [What to commit](#what-to-commit)
- [watch](#watch)
- [sync and the recorded API](#sync-and-the-recorded-api)
- [See the copies](#see-the-copies)
- [Ask the native compilers](#ask-the-native-compilers)
- [Messages for programs](#messages-for-programs)
- [Exit statuses](#exit-statuses)
- [A CI job](#a-ci-job)
- [Vite and Bun](#vite-and-bun)
- [Positions and source maps](#positions-and-source-maps)
- [Editors](#editors)
- [What is not in 0.1](#what-is-not-in-01)
- [Reference](#reference)
- [Exercises](#exercises)

## Where canoa comes from

Canoa 0.1 is not published. There is no package on npm, no Homebrew formula and no extension
in a marketplace. You build the compiler in a checkout of the repository, with Rust 1.98 or
later:

```sh
cargo install --path crates/canoa_cli --locked
canoa --version
```

The one executable has the standard library, the runtimes of the four targets and all
templates inside. Only `canoa install`, `canoa add` and `canoa remove` use the network. `run` and `test` also need the tools of the target:

| Target | `run` and `test` start |
| --- | --- |
| `ts` | Node.js 24 or later, also when the platform is `browser`, `bun` or `deno` |
| `rust` | Cargo and Rust 1.98 or later |
| `swift` | Swift 6.2 or later |
| `kotlin` | a full JDK, and the `gradlew` of the project or `gradle` |

`fmt`, `fix`, `build`, `watch` and `sync` need none of them. `check` needs none either; it calls the
`tsc` of your project when there is one.

Cargo and Gradle themselves download what they need the first time. A Rust program with `async`
needs the crate tokio, for example.

## The commands

| Command | What it does | Writes |
| --- | --- | --- |
| `canoa new` | makes a project from a template | a new folder |
| `canoa init` | adds Canoa to the project in this folder | the files that are missing |
| `canoa install`, `canoa add` | installs packages of the npm registry | `node_modules`, the lockfile, `package.json`, `canoa.json` |
| `canoa remove` | removes packages | the same files |
| `canoa check` | finds all errors and warnings | nothing in your folders |
| `canoa fix` | applies the safe fixes | your sources |
| `canoa fmt` | formats | your sources |
| `canoa run` | builds and starts the program | `.canoa/test/` |
| `canoa test` | builds and runs the tests on each target | `.canoa/test/` |
| `canoa build` | writes TypeScript, Rust, Swift, Kotlin | the output folder of each target |
| `canoa watch` | builds after each change | as `build` |
| `canoa sync` | records the native API | `.canoa/api/`, `.canoa/types/` |
| `canoa lsp` | the language server for editors | nothing |
| `canoa service` | the build service that the Vite and Bun plugins start | nothing in your folders |

`canoa --help` prints every command and option, and `canoa <command> --help` prints those of one
command. Each command looks for `canoa.json` in the current folder and then in the folders above
it, so it also works in a subfolder. `canoa install` and `canoa remove` also work in a project that
has only a `package.json`.

A wrong name gives a short message and the status 2:

<!-- test: shell -->
```sh
canoa explain 2>&1 || echo "status $?"
```

<!-- test: stdout -->
```text
canoa: canoa explain: unknown command `explain`. See canoa --help.
status 2
```

There is no `explain` and no `clean`. The page of an error is `website/errors/CN1234.md` of
the repository, and everything that `clean` would delete is in the output folders and in
`.canoa/`, where only `api/` must stay.

## Start a project

`canoa new` makes a complete project. It asks nothing and uses no network:

<!-- test: shell -->
```sh
canoa new hello --template library 2> /dev/null
cd hello
find . -type f | LC_ALL=C sort
```

<!-- test: stdout -->
```text
./.gitignore
./canoa.json
./package.json
./src/greet.cn
```

| Template | You get |
| --- | --- |
| `library` | a package for the four targets |
| `web` | a page with Vite |
| `api` | a server with Cargo and `http.serve` |
| `swift` | a SwiftPM package; `--ios` adds a SwiftUI app |
| `kotlin` | a Gradle project; `--android` adds an app |
| `workspace` | `web`, `api`, `swift` and `kotlin` around one `shared` package |

`--ext canoa` names the sources `.canoa` in place of `.cn`. Both extensions mean the same.

The command ends with the advice `canoa install` and `npm run dev`. The npm package `canoa` is
not published, so `canoa install` leaves it out with a note, and the scripts use the `canoa`
of your computer.

For a project that exists, use `canoa init` in its folder. It recognizes Cargo, SwiftPM,
Gradle, Vite and Node by their files. It writes only files that are missing, and prints the
lines that you add to the others:

<!-- test: shell -->
```sh
mkdir ../shop && cd ../shop
echo '{ "name": "shop", "type": "module" }' > package.json
canoa init > advice.txt 2> /dev/null
grep canoa advice.txt
cat canoa.json
```

<!-- test: stdout -->
```text
  "start": "canoa build && node src/entry.ts",
  "dev": "canoa watch"
.canoa/*
!.canoa/api/
npm install --save-dev --save-exact canoa@0.1.1
{
  "src": "src",
  "targets": {
    "ts": {
      "platform": "node"
    }
  }
}
```

## Install packages

`canoa install` installs what `package.json` names, from the npm registry. It needs no Node:

```sh
canoa install                    # what package.json and the lockfile say
canoa add words                  # add a package
canoa add words@^1.2 @acme/ui    # with a range, with a scope
canoa add typescript --dev       # for development only
canoa remove words
canoa install --frozen-lockfile  # for CI: fails when the lockfile would change
```

- **The lockfile stays yours.** The command reads and writes `package-lock.json`, `bun.lock` or
  `pnpm-lock.yaml`, whichever the project has. npm, bun and pnpm accept the file after that, so
  others in your team can go on with their tool. A project without a lockfile gets
  `package-lock.json`. Two lockfiles in one folder are an error: remove the one that nobody uses.
- **A Canoa package** is an npm package with a `canoa.json`. `canoa add` also writes its line into
  the `dependencies` of your `canoa.json`, so you can import it at once
  ([chapter 14](14-modules.md#packages)).
- **Plugins choose with you.** Without a version, `canoa add eslint eslint-plugin-import` takes the
  newest ESLint that the plugin works with. When a package cannot work with the version that you
  have, a project of npm gets an error, as from npm itself, and `legacy-peer-deps=true` in `.npmrc`
  turns the check off. In a project of bun or pnpm it is a note. A note also tells you when a plugin
  changes the version of a package that you have.
- **Private registries** work with the lines of `.npmrc` that npm reads: `registry`,
  `@scope:registry` and the tokens.
- **No script of a package runs.** The command names the packages that ask for one, such as
  `esbuild`. Many work without it. When one does not, let
  your other tool run the script, for example with `npm rebuild esbuild`.
- **Very new versions** can wait. `min-release-age=3` in `.npmrc` leaves out versions of the last
  three days. A project of pnpm waits one day by default, as pnpm does; `minimumReleaseAge` in
  `pnpm-workspace.yaml` changes it.
- Not yet: workspaces, and dependencies from a folder (`file:`), from git or from an address. The
  command says so and changes nothing. Certificates of your company (`cafile`) are not read.
- In a project of pnpm the packages stand flat in `node_modules`, as with npm. The next
  `pnpm install` makes the layout of pnpm again.

## canoa.json

The project of this chapter has two targets and a program:

<!-- test: write canoa.json -->
```json
{
  // Comments are allowed, trailing commas are not.
  "name": "shop",
  "src": "src",
  "main": "main.cn",
  "targets": {
    "ts": { "platform": "node" },
    "rust": {}
  }
}
```

| Key | Meaning |
| --- | --- |
| `name` | the name that other packages import. Letters, digits, `_` and `-`. Only a dependency must have one |
| `src` | the folder of the sources. Default: `src`; with SwiftPM `Sources/<module>/canoa`; with Gradle `src/main/canoa` |
| `main` | the entry module, seen from `src`. Default: `main.cn`, when it declares `main`. A package without one is a library |
| `dependencies` | other Canoa packages: `{ "shared": "../shared" }`, a name and a folder ([chapter 14](14-modules.md)) |
| `targets` | what the package compiles to, at least one. The first one is the default of `canoa run` |

Each target has its own keys:

| Target | Keys |
| --- | --- |
| `ts` | `platform`: `"browser"`, `"node"`, `"bun"` or `"deno"`, required. `serverPlatform`: the platform of server code in Vite, `"node"` by default |
| `rust` | none is required: `"rust": {}` |
| `swift` | `module`: the name of the Swift module, required |
| `kotlin` | `package`: the base package, and `platform`: `"jvm"` or `"android"`, both required |
| all | `out`: the output folder, relative to `canoa.json` |

There are no other keys. No option makes the checker softer, because then the same source
would mean two things. An unknown key is an error, so a typing mistake does not stay hidden:

<!-- test: shell -->
```sh
cp canoa.json good.json
sed -i 's/"platform"/"plattform"/' canoa.json
canoa check 2>&1 | grep '^error.*plattform' || true
cp good.json canoa.json && rm good.json
```

<!-- test: stdout -->
```text
error[CN5003]: `targets.ts` has no key `plattform`. Its keys are `platform`, `serverPlatform`, `out`.
```

What belongs to an ecosystem stays there: versions and npm packages in `package.json`, crates
in `Cargo.toml`, and so on.

## check, and how to read a diagnostic

Here is a program with three problems:

<!-- test: write src/main.cn -->
```canoa
type Item = { name: string, cents: int }

fn total(items: Item[]): int {
  const rounded = 0
  return items.reduce((sum, item) => sum + item.cents, 0)
}

export fn main() {
  const items: Item[] = [{ name: "rope", cents: 1250 }, { name: "oil", cents: 800 }]
  if (total(items) === 2050) {
    print("the sum is right")
  }
  print(total(items) + "cents")
}
```

<!-- test: shell -->
```sh
canoa check 2>&1 | grep -v '^$' || true
```

<!-- test: stdout -->
```text
warning[CN9004]: `rounded` is never used.
 --> src/main.cn:4:9
  |
4 |   const rounded = 0
  |         ^^^^^^^
  |
  = help: Discard this binding
error[CN1531]: Canoa has one equality, and it compares by content: write `==`.
  --> src/main.cn:10:20
   |
10 |   if (total(items) === 2050) {
   |                    ^^^
   |
   = help: Write `==` (canoa fix applies it)
error[CN2315]: `+` never converts a number to text. Write a template `` `${n}` `` or `string(n)`.
  --> src/main.cn:13:9
   |
13 |   print(total(items) + "cents")
   |         ^^^^^^^^^^^^^^^^^^^^^^
   |
   = help: Write ``${total(items)}cents`` (canoa fix applies it)
2 errors, 1 warning
```

Read one from the top:

1. **The severity and the code.** An `error` stops a build. A `warning` does not; it marks code
   that is probably a mistake. A `hint` is a suggestion.
2. **The message.** It names what the compiler expected and what it found, or the Canoa form of
   what you wrote.
3. **The place**: file, line and column. The marks `^^^` stand under the exact text.
4. **`= help:`** is a fix that the compiler knows. The words `canoa fix applies it` mean that it
   is safe.

The compiler goes on after an error, so one run shows all of them. A value whose
type is unknown because of an error causes no second error further down.

The first two digits of the code tell the area:

| Codes | Area |
| --- | --- |
| `CN1xxx` | the form of the code, and forms of TypeScript that Canoa does not have |
| `CN2xxx` | names and types |
| `CN3xxx` | changes through `&`, copies and tasks |
| `CN4xxx` | native code and targets |
| `CN5xxx` | `canoa.json` and packages |
| `CN9xxx` | warnings about code that is not used, and hints |
| `CN0xxx` | a bug in the compiler. Please report it |

Each code has a page in [`website/errors/`](../errors/CN1531.md), and
[chapter 34](34-common-errors.md) explains the frequent ones.

`check` looks at the code of all targets, also inside `#if`. When the package `typescript` is
installed in the project, it also runs `tsc` on the places where Canoa code meets TypeScript
values. Without the package it says so with the warning `CN5202`.

## fix

`canoa fix` applies every safe fix. Here it corrects both errors:

<!-- test: shell -->
```sh
canoa fix 2>&1 | grep -E 'applied|^(error|warning)'
grep -E '2050|print.*total' src/main.cn
```

<!-- test: stdout -->
```text
warning[CN9004]: `rounded` is never used.
2 fixes applied in 1 file
  if (total(items) == 2050) {
  print(`${total(items)}cents`)
```

The warning is left. The compiler cannot know if `rounded` is a leftover or if you forgot to
use it, so that fix is not marked as safe. This version removes the name, puts the missing
space into the text and reads an argument:

<!-- test: write src/main.cn -->
```canoa
type Item = { name: string, cents: int }

fn total(items: Item[]): int {
  return items.reduce((sum, item) => sum + item.cents, 0)
}

export fn main(args: string[]) {
  const items: Item[] = [{ name: "rope", cents: 1250 }, { name: "oil", cents: 800 }]
  if (args.includes("--list")) {
    print(items.map((item) => item.name))
  }
  print(`${total(items)} cents`)
}
```

`canoa fix` is a good first step after you paste TypeScript: it writes `fn` for `function`,
`(x) =>` for `x =>`, `==` for `===`, and double quotes. Your editor offers every fix, also the
ones that are not safe.

## fmt

`canoa fmt` rewrites the sources in the one style of the language. There are no options.

<!-- test: write src/messy.cn -->
```txt
export type  Point={x:int,y:int}
export fn distance( a : Point, b:Point ):float{
    const dx=a.x-b.x;
    const dy=a.y-b.y;


    return Math.hypot(float( dx ),float(dy))
}
export fn describe(first: Point, second: Point, unit: string, digits: int): string { return `${distance(first, second).toFixed(digits)} ${unit}` }
```

<!-- test: shell -->
```sh
canoa fmt --check 2>&1 || echo "status $?"
canoa fmt 2> /dev/null
cat src/messy.cn
```

<!-- test: stdout -->
```text
would reformat src/messy.cn
1 file would be reformatted
status 1
export type Point = { x: int, y: int }
export fn distance(a: Point, b: Point): float {
  const dx = a.x - b.x
  const dy = a.y - b.y

  return Math.hypot(float(dx), float(dy))
}
export fn describe(first: Point, second: Point, unit: string, digits: int): string {
  return `${distance(first, second).toFixed(digits)} ${unit}`
}
```

The style in short:

- two spaces, no semicolons, double quotes, a space inside `{ }`;
- a line has at most 100 columns. What does not fit goes on several lines, each part on its own,
  with a comma after the last one;
- the formatter decides about line breaks inside an expression. It keeps your comments, and one
  blank line where you have one or more;
- it changes the look and never the meaning. A file with a syntax error stays as it is.

`canoa fmt src/main.cn` formats one file. `--check` writes nothing and ends with the status 1
when a file would change. This is the form for CI.

## run

`canoa run` builds the entry module in a hidden host project below `.canoa/test/` and starts
it. What stands after `--` goes to the program:

<!-- test: shell -->
```sh
canoa run
canoa run --target rust -- --list
```

<!-- test: stdout -->
```text
2050 cents
["rope", "oil"]
2050 cents
```

- The default target is the first one of `canoa.json`.
- The status of `canoa run` is the status of the program. A trap gives 70.
- The compiler writes its messages to standard error, so `canoa run > out.txt` holds only the
  output of the program.
- `--release` turns on the optimizer of the native compiler. Measure with it, never without.

`run` and `test` use a host project of their own. A module that needs your project, such as an
npm package or a Swift file that you wrote, cannot run there. The message then names the
command that can, such as `npm run dev` or `cargo run`.

## test

<!-- test: write src/price.cn -->
```canoa
export fn withDiscount(cents: int, percent: int): int {
  return cents - (cents * percent).div(100)
}

test "a discount of zero changes nothing" {
  assertEqual(withDiscount(1250, 0), 1250)
}

test "the discount is rounded down" {
  assertEqual(withDiscount(999, 10), 899)
}
```

<!-- test: shell -->
```sh
canoa test 2>&1 || echo "status $?"
```

<!-- test: stdout -->
```text
ok greet says hello
ok a discount of zero changes nothing
FAILED the discount is rounded down: expected 899, got 900 at price.cn:10
2 passed, 1 failed, 0 need the host project
status 1
```

The second test is wrong: 10 percent of 999 is 99, and 999 - 99 is 900. The message shows both
values and the line. The tests ran on both targets, and the results were compared; a test that
passes on one target and not on the other is a failure of its own. While you work, one target
is quicker: `canoa test --target ts`. So is one test, by its line: `canoa test src/price.cn:9`. [Chapter 15](15-testing.md) is about tests.

<!-- test: shell -->
```sh
sed -i 's/899/900/' src/price.cn
canoa test --target ts 2>&1
```

<!-- test: stdout -->
```text
ok greet says hello
ok a discount of zero changes nothing
ok the discount is rounded down
3 passed, 0 failed, 0 need the host project
```

## build

`canoa run` hides the generated code. `canoa build` writes it into your project, where your
own build uses it:

<!-- test: shell -->
```sh
canoa build 2>&1
find . -type f -not -path './.canoa/test/*' | LC_ALL=C sort
```

<!-- test: stdout -->
```text
note: Target `rust` has no output folder. Set `"out"` in `canoa.json`, or pass `--out-dir`.
0 errors, 0 warnings, 7 files written, 0 removed
./.canoa-manifest.json
./.canoa/api/rust.txt
./.canoa/api/ts.txt
./advice.txt
./canoa.json
./cn_rt.ts
./package.json
./src/greet.cn
./src/greet.cn.ts
./src/main.cn
./src/main.cn.ts
./src/messy.cn
./src/messy.cn.ts
./src/price.cn
./src/price.cn.ts
```

The folder depends on the target:

| Target | Where the code goes without `out` |
| --- | --- |
| `ts` on `node`, `bun`, `deno` | next to the source: `src/main.cn` gives `src/main.cn.ts`. The runtime `cn_rt.ts` stands beside `canoa.json` |
| `ts` in a `browser` | nowhere: Vite keeps it in memory |
| `swift` | from `Sources/<module>/canoa` into `Sources/<module>/Generated` |
| `rust`, `kotlin` | nowhere: `build.rs` or the Gradle task passes `--out-dir` |

`canoa build --target rust --out-dir generated` writes one target into a folder of your
choice. The files are ordinary code, and a comment names the origin of each declaration:

<!-- test: shell -->
```sh
canoa build --target rust --out-dir generated 2> /dev/null
grep -B 1 withDiscount generated/price.cn.rs
```

<!-- test: stdout -->
```text
// src/price.cn:1
pub(crate) fn withDiscount(cents: i64, percent: i64) -> i64 {
```

The bodies are written for the native compiler and not for beauty.

Three rules protect your files:

- each generated file starts with `// Generated by canoa from ... Do not edit.`;
- `.canoa-manifest.json` lists what the compiler wrote. A module that you delete takes its
  generated file with it at the next build, and nothing else;
- the compiler refuses to overwrite a file that it did not write. It also leaves a file alone
  whose text did not change, so the native build does no work twice.

`--debug` is the default and `--release` the other mode. The mode decides which branch of
`#if (debug)` is in the code. Speed comes from the native compiler, which you also call in its
release mode. `cargo build --release` and `vite build` choose the right one by themselves.

[Chapter 26](26-canoa-in-native-apps.md) puts the generated code to work in each ecosystem.

## What to commit

| Files | Commit? |
| --- | --- |
| the sources and `canoa.json` | yes |
| `.canoa/api/` | yes: it is the record of the native API |
| everything else in `.canoa/` | no |
| `*.cn.ts`, `cn_rt.ts`, the folder `Generated/` | no. The exception is a library whose users build without Canoa |

Every template writes this `.gitignore`:

<!-- test: shell -->
```sh
cat ../hello/.gitignore
```

<!-- test: stdout -->
```text
# Canoa: tool files, except the recorded API (MOD2)
.canoa/*
!.canoa/api/
node_modules/
```

## watch

`canoa watch` is `canoa build` that does not end. It builds again after each change of a
source or of `canoa.json`, prints new errors, and closes each round with one line:

```txt
[watch] 14:03:10 0 errors, 0 warnings, 2 written, 0 removed
[watch] 14:03:22 1 errors, 0 warnings, 0 written, 0 removed
```

With an error it writes nothing, so the last good code stays in place. Stop it with Ctrl-C.
It needs a second program that uses the files, such as `node --watch`:

```sh
canoa watch &
node --watch src/entry.ts
```

You do not need it with Vite, Cargo or Gradle. Their builds call `canoa` themselves.

## sync and the recorded API

A `public` function is a promise to Swift, Kotlin, Rust or TypeScript code. `canoa sync`
writes this promise into one text file for each target:

<!-- test: write src/price.cn -->
```canoa
public fn withDiscount(cents: int, percent: int): int {
  return cents - (cents * percent).div(100)
}
```

<!-- test: shell -->
```sh
canoa sync 2> /dev/null
cat .canoa/api/ts.txt .canoa/api/rust.txt
```

<!-- test: stdout -->
```text
canoa-api 1 ts

module greet
fn greet: export function greet(name: string): string [free]

module price
fn withDiscount: export function withDiscount(cents: number, percent: number): number [free]
canoa-api 1 rust

module greet
fn greet: pub fn greet(name: &str) -> String [free]

module price
fn withDiscount: pub fn with_discount(cents: i64, percent: i64) -> i64 [free]
```

Change the signature, and `canoa check` compares it with the record:

<!-- test: shell -->
```sh
sed -i 's/percent: int)/percent: float)/; s/(cents \* percent).div(100)/Math.round(float(cents) * percent)/' src/price.cn
canoa check 2>&1 | grep -A 7 'CN4501' | head -7
```

<!-- test: stdout -->
```text
warning[CN4501]: The native API of `withDiscount` changed on target `rust`: it was `pub fn with_discount(cents: i64, percent: i64) -> i64 [free]` and is now `pub fn with_discount(cents: i64, percent: f64) -> i64 [free]`.
 --> src/price.cn:1:11
  |
1 | public fn withDiscount(cents: int, percent: float): int {
  |           ^^^^^^^^^^^^
  |
  = note: Run `canoa sync` to record the new API.
```

It is a warning, because the change may be what you want. Then run `canoa sync`, and the diff
of `.canoa/api/` shows the reviewer that native callers must change. `canoa build` updates
the files as well.

`sync` also writes `.canoa/types/`, the declarations with which `tsc` and your editor
understand `import { x } from "./main.cn"` in a TypeScript file.

## See the copies

Records and arrays are values, and the compiler removes the copies that nobody can notice.
`canoa check --copies` lists those that are left, each with its reason:

<!-- test: write src/main.cn -->
```canoa
type Item = { name: string, tags: string[] }

export fn main() {
  const items: Item[] = [{ name: "rope", tags: ["new"] }]
  let changed = items
  changed[0].tags.push("sale")
  print(items)
  print(changed)
}
```

<!-- test: shell -->
```sh
canoa check --copies src/main.cn 2> /dev/null
```

<!-- test: stdout -->
```text
src/main.cn:5:17  copy  used-later  a list of Item  items
    `items` is used later at line 7

1 copy: used-later 1
```

[Chapter 20](20-ownership-and-performance.md) explains the reasons and how to avoid a copy.

## Ask the native compilers

`canoa check` knows Canoa. It does not read the Rust, Swift or Kotlin text inside an
`extern fn`. `canoa check --compile` does everything of `check` and then lets the build tool of
your project look at the generated code and at your text: `cargo check`, `swift build` or
Gradle. Their errors come back with the position in your Canoa file:

```txt
error[CN4601]: E0308: mismatched types
 --> src/main.cn:1:45
  |
1 | extern fn read(path: string): string { rust`std::fs::read_to_string(path)` }
  | --------------------------------------------^------------------------------- Target text for `read` is declared here.
  |
  = note: Reported by `rustc`.
```

It needs the project of the ecosystem around it: a `Cargo.toml`, a `Package.swift` or a Gradle
wrapper. A tool that is missing is an error here. Run it in CI and before a release; `check`
alone is right while you type. `canoa run` and `canoa test` map errors in the same way.

## Messages for programs

`--message-format json` prints one JSON object on each line of standard output:

<!-- test: shell -->
```sh
echo 'export const LIMIT: int = "ten"' > src/limits.cn
canoa check --message-format json > messages.jsonl || true
node -e '
  for (const line of require("node:fs").readFileSync("messages.jsonl", "utf8").trim().split("\n")) {
    const m = JSON.parse(line);
    if (m.severity === "error") console.log(m.code, m.file, m.start.line, m.start.column, m.message);
    if (m.type === "summary") console.log("exit", m.exit, "errors", m.errors);
  }'
rm src/limits.cn messages.jsonl
```

<!-- test: stdout -->
```text
CN2121 src/limits.cn 1 27 Expected `int`, found `string`.
exit 1 errors 1
```

| `type` | From | Holds |
| --- | --- | --- |
| `diagnostic` | all | `severity`, `code`, `name`, `message`, `file`, `start`, `end`, `labels`, `notes`, `fixes`, and `rendered`: the text for people |
| `test` | `test` | `name`, `module`, `result`, one result for each target |
| `copy` | `check --copies` | the place, the reason and what is copied |
| `input` | `build`, `watch` | a file or folder that the build depends on |
| `note`, `failure`, `timing` | all | a remark, a reason to stop, a time |
| `summary` | all | the counts and the exit status; always the last message |

Skip a `type` or a key that you do not know: later versions add some. With `canoa run` the
messages go to standard error, because standard output belongs to the program.

`--timings` adds the time of each phase, which answers "is it Canoa or Cargo?".

## Exit statuses

| Status | Meaning |
| --- | --- |
| 0 | all is well, perhaps with warnings |
| 1 | an error in the program, a failed test, or a file that `fmt --check` would change |
| 2 | `canoa.json` is wrong, an argument is wrong, or a tool is missing |
| 3 | a bug in the compiler |

`canoa run` gives the status of the program itself: what `main` returns, or 70 after a trap.

A warning never changes the status. To refuse warnings in CI, count them:

<!-- test: shell -->
```sh
canoa sync 2> /dev/null
canoa check --message-format json | tail -n 1
```

<!-- test: stdout -->
```text
{"type":"summary","command":"check","exit":0,"errors":0,"warnings":1,"hints":0,"written":0,"removed":0}
```

## A CI job

The steps are the same everywhere. This is GitHub Actions for a library with the targets `ts`
and `rust`. It builds the compiler, because no package exists yet; put a commit of your
checkout in place of `<commit>`. Nothing on this page has run this file:

```yaml
name: canoa
on: [push, pull_request]
jobs:
  check:
    runs-on: ubuntu-24.04
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-node@v4
        with:
          node-version: 26
      - run: |
          git clone <the Canoa repository> ../canoa
          git -C ../canoa checkout <commit>
          cargo build --release -p canoa_cli --manifest-path ../canoa/Cargo.toml
          echo "$PWD/../canoa/target/release" >> "$GITHUB_PATH"
      - run: canoa fmt --check
      - run: canoa check
      - run: canoa test
      - run: canoa sync && git diff --exit-code .canoa/api
```

The last step fails when somebody changed the native API and did not commit the record. Use
one version of the compiler for the whole team: a new version may format or warn differently.

The same steps as a script that you can run before a push:

<!-- test: write ci.sh -->
```sh
#!/bin/sh
set -e
canoa fmt --check
canoa check
canoa test --target ts
```

<!-- test: shell -->
```sh
canoa fmt 2> /dev/null
sh ci.sh 2> /dev/null
echo "status $?"
```

<!-- test: stdout -->
```text
ok greet says hello
status 0
```

## Vite and Bun

The repository holds plugins for both in `npm/canoa`. They are part of the npm package that is
not published yet; `npm/README.md` says how to pack it from a checkout. The configuration is
what the template `web` writes:

```ts
// vite.config.ts
import { defineConfig } from "vite";
import canoa from "canoa/vite";

export default defineConfig({
  plugins: [canoa()],
  worker: { plugins: () => [canoa()] },
});
```

The plugin has no options. TypeScript files import Canoa modules by their name,
`import { cn_main } from "./main.cn"`, and no generated file appears on disk. An edit reloads
the page; an error shows in the overlay of Vite. `vite build` uses the release mode.

For Bun, a preload file does the same for `bun run` and `bun test`:

```ts
// preload.ts
import { plugin } from "bun";
import canoa from "canoa/bun";

plugin(await canoa());
```

Both find the compiler with the variable `CANOA_BINARY` first and then in `node_modules`. The
build script of Cargo and the Gradle task also look on `PATH`.

## Positions and source maps

You never search an error in generated code:

- **compile errors** of `tsc`, `rustc`, `swiftc` and `kotlinc` are translated to your Canoa file
  by `check --compile`, `run` and `test`;
- **in a browser**, the Vite plugin gives a source map with each module. The debugger shows the
  Canoa source and stops on its lines;
- **in files on disk**, a comment above each declaration names its origin, such as
  `// src/price.cn:1`. `canoa build` writes no source map for them.

A trap prints its kind and no position ([chapter 13](13-errors.md#traps)). For the position, use the
debugger of the target on the generated code, or a test: a failed test names its line.

## Editors

The repository has extensions for VS Code and Zed in `editors/`. Neither is in a marketplace;
`editors/README.md` says how to build and install them. Both start `canoa lsp`, so the editor
and the command line always agree. You get:

- errors and warnings while you type, also in a file that is not saved, and in VS Code also in the files
  that are not open;
- completion from the inferred types: the members of a value, the fields that a record still needs,
  the variants of the expected enum, and the values that fit the place first. A name of another
  module comes with its `import`;
- completion from the packages of your targets: the modules after `"ts:`, `"rust:`, `"swift:` and `"kotlin:`, their
  names in the braces of the import, and their members inside native text;
- the type and the comment of a name when you point at it, and the native signature of a
  `public` function on each target;
- go to definition and to the type, the outline of a file, the symbols of the project, and help with the
  parameters of a call;
- find all references, and rename in every file of the project. A file or a folder that you move keeps
  its imports;
- colors by the meaning of a name, and hints for types, parameter names and copies;
- formatting, quick fixes, and one action that applies all safe fixes. A name that is missing has the
  fix that imports it, or the nearest name;
- a button that runs `main`, tasks for the commands of `canoa`, and buttons for your tests. VS Code shows
  each test with its result in the Test Explorer;
- in VS Code, completion and checks in `canoa.json`.

A rename never changes what the program means. When the new name is not free, or when target text
uses the name, the editor shows the reason and changes nothing. A name of a dependency is renamed in
its own package. Files that you write in TypeScript, Rust, Swift or Kotlin keep the old name: change
them by hand; the build of your app shows where.

The hint `copy` stands before a value that is copied; point at it for the reason
([chapter 20](20-ownership-and-performance.md)). VS Code shows hints and colors with no setting. In Zed both are
off at first; turn them on in `settings.json`:

```json
{
  "languages": {
    "Canoa": {
      "inlay_hints": { "enabled": true },
      "semantic_tokens": "combined"
    }
  }
}
```

The VS Code setting `canoa.server.path` names a compiler that is not on `PATH`. The command
**Canoa: Restart Language Server** starts it again after you built a new one. The setting `canoa.target`
names the target of the Run button and of the tests; the default is the first one of `canoa.json`.

In a project with a `ts` target and TypeScript 7 installed, the server also asks the compiler
of TypeScript. Then completion, hover and go to definition know the types of an npm package and of the DOM. It
needs no setting. With an older TypeScript everything works except this.

Any other editor that speaks the Language Server Protocol can use the command `canoa lsp`. For
example, in Neovim 0.11 or later (not tested by this page):

```lua
vim.filetype.add({ extension = { cn = "canoa", canoa = "canoa" } })
vim.lsp.config("canoa", { cmd = { "canoa", "lsp" }, filetypes = { "canoa" }, root_markers = { "canoa.json" } })
vim.lsp.enable("canoa")
```

## What is not in 0.1

- a published package, installer or extension;
- a registry of its own: packages come from npm;
- a REPL, a debugger and a documentation generator;
- options for the checker, the linter or the formatter;
- hot module replacement: an edit reloads the page.

## Reference

| Command | Options |
| --- | --- |
| `canoa new <dir> --template <name>` | `--ext cn\|canoa`, `--ios`, `--android` |
| `canoa init` | `--ext cn\|canoa` |
| `canoa install [<package>...]`, `canoa add <package>...` | `--dev`; or `--frozen-lockfile` without a package |
| `canoa remove <package>...` | |
| `canoa check` | `--compile`; or `--copies [<file>...]` |
| `canoa fix [<file>...]` | |
| `canoa fmt [<file>...]` | `--check` |
| `canoa run [-- <args>...]` | `--target <t>`, `--release` |
| `canoa test` | `--target <t>`, `--release`, and `<file>` or `<file>:<line>` for some tests |
| `canoa build`, `canoa watch` | `--target <t>`, `--out-dir <dir>`, `--release` |
| `canoa sync` | `--release` |
| `canoa lsp`, `canoa service --stdio` | |
| `canoa --version`, `--help`, `--exe-path` | |
| all but `lsp` and `service` | `--message-format json`, `--timings` |

`--ownership off` and `--facts conservative` of `run`, `test` and `build` switch optimizations
off. They exist to report a bug: when a program changes its output with one of them, the
compiler is wrong.

| Variable | Effect |
| --- | --- |
| `CANOA_BINARY` | the compiler that plugins, build scripts and editors start |
| `NO_COLOR` | no colours in the messages |

## Exercises

1. A project has the targets `ts` and `kotlin`. Your computer has no JDK. Which commands
   still work, and which form of `run` and `test` do you use?
2. Write a script that prints the number of warnings for each code.
3. A colleague changed a `public` function, and the build of the iOS app fails. Which command
   and which file would have shown the change in the review?

<details>
<summary>Answers</summary>

1. `check`, `fix`, `fmt`, `build`, `watch` and `sync` need no JDK. Use `canoa run --target ts` and
   `canoa test --target ts`.
2. Read the JSON messages:

<!-- test: shell -->
```sh
printf 'fn a(): int {\n  return 1\n}\n\nfn b() {\n  const x = 1\n}\n' > src/unused.cn
canoa check --message-format json | node -e '
  const counts = {};
  for (const line of require("node:fs").readFileSync(0, "utf8").trim().split("\n")) {
    const m = JSON.parse(line);
    if (m.severity === "warning") counts[m.code] = (counts[m.code] ?? 0) + 1;
  }
  console.log(counts);'
```

<!-- test: stdout -->
```text
{ CN5202: 1, CN9006: 2, CN9004: 1 }
```

3. `canoa sync` (or `canoa build`) and the committed file `.canoa/api/swift.txt`. In CI,
   `canoa check` warns with CN4501, and `git diff --exit-code .canoa/api` after a `sync` fails.

</details>

---

[Previous: HTTP](27-http.md) · [Contents](README.md) · [Next: Cookbook](29-cookbook.md)
