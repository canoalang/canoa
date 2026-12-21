# Quick start

This page takes you from a built compiler to a checked, tested and running program.
Every command and file after the install step is run by `ci/test_guides.py`.

## Install

Canoa 0.1 is not released. The npm package `canoa` is not published, so the compiler
does not come from npm yet. Build it from a checkout of this repository, with Rust 1.98
or the current stable:

```sh
cargo build --release -p canoa_cli
export PATH="$PWD/target/release:$PATH"
canoa --version
```

The compiler is one program, `canoa`. To run a program or its tests on a target, you
also need the tools of that target:

| Target | Tools |
| --- | --- |
| `ts` | Node.js with TypeScript type stripping (the repository pins Node.js 26.14.0) |
| `rust` | Cargo and Rust 1.98 or later |
| `swift` | the Swift compiler |
| `kotlin` | a full JDK and Gradle |

For the repository's own tests, `ci/install.sh linux` (or `macos`) installs the pinned
Rust, Swift, Kotlin and Gradle tools and checks the pinned Node.js, Bun and Java. It
does not build `canoa`.

## Create a project

`canoa new` writes a project from a template. It needs no network.

<!-- test: shell -->
```sh
canoa new hello --template library
cd hello
```

| Template | Project |
| --- | --- |
| `web` | a Vite page |
| `api` | a Cargo server on `http.serve` |
| `swift` | a SwiftPM package; `--ios` adds a SwiftUI app |
| `kotlin` | a Gradle project; `--android` adds an Android module |
| `library` | a package for the four targets |
| `workspace` | all of the above around one `shared/` package |

`--ext canoa` gives the source files the extension `.canoa` in place of `.cn`.

The command ends with `npm install` and `npm run dev`. Those steps need the npm
package, which is not published, so call `canoa` directly as below. The `web` template
also needs the npm package for its Vite plugin.

The `library` template has one module, `src/greet.cn`:

<!-- test: same src/greet.cn -->
```canoa
public fn greet(name: string): string {
  return `Hello, ${name}!`
}

test "greet says hello" {
  assertEqual(greet("Ann"), "Hello, Ann!")
}
```

`public` makes `greet` part of the native API, which TypeScript, Rust, Swift and Kotlin
code can call ([the native boundary](native-boundary.md)). The `test` block is left out
of normal builds.

## Run the tests

<!-- test: shell -->
```sh
canoa test --target ts
```

<!-- test: stdout -->
```text
ok greet says hello
```

Standard error gets the summary `1 passed, 0 failed, 0 need the host project`.
Without `--target`, `canoa test` runs the tests on every target of `canoa.json` and
compares the results, so it needs the tools of each target.

## Write a program

A program has an entry module. Add `src/main.cn`:

<!-- test: write src/main.cn -->
```canoa
import { greet } from "./greet"

export fn main(args: string[]) {
  print(greet(args.at(0) ?? "world"))
}
```

Then name it in `canoa.json` with the key `main`:

<!-- test: write canoa.json -->
```json
{
  "name": "hello",
  "src": "src",
  "main": "main.cn",
  "targets": {
    "ts": { "platform": "node" },
    "rust": {},
    "swift": { "module": "AppCore" },
    "kotlin": { "package": "dev.example.hello", "platform": "jvm" }
  }
}
```

`canoa run` builds the program in a scratch project under `.canoa/` and runs it.
Arguments after `--` go to the program.

<!-- test: shell -->
```sh
canoa run --target ts
canoa run --target ts -- Ann
```

<!-- test: stdout -->
```text
Hello, world!
Hello, Ann!
```

Without `--target`, `canoa run` uses the first target of `canoa.json`.

## Check

<!-- test: shell -->
```sh
canoa sync
canoa check
```

`canoa check` parses and checks every module and prints the diagnostics. Its exit
status is 0 with no error, 1 for errors in the program, 2 for an error in the
configuration and 3 for an internal error. Each diagnostic has a code, such as
`CN2122`, and a page under [`website/errors/`](../errors/).

`canoa sync` writes the recorded native API of each target to `.canoa/api/`. Without
it, `canoa check` warns [CN4502](../errors/CN4502.md). When the project has no
`typescript` package, the TypeScript output is not checked, and `canoa check` warns
[CN5202](../errors/CN5202.md).

`canoa fmt` formats the sources: two spaces, 100 columns. `canoa fmt --check` writes
nothing and fails when a file would change. `canoa fix` applies the fixes that the
compiler marks safe.

## Build

`canoa build` writes the code of each target. `--target` picks one target and
`--out-dir` picks the folder:

<!-- test: shell -->
```sh
canoa build --target ts --out-dir generated
node --input-type=module -e 'import { cn_main } from "./generated/src/main.cn.ts"; cn_main()'
```

<!-- test: stdout -->
```text
Hello, world!
```

Each module becomes `generated/src/<name>.cn.ts`, next to the runtime
`generated/cn_rt.ts`. `cn_main` is the entry of the program. Node may warn that the
module type is not specified; `"type": "module"` in `package.json` stops the warning.
For Rust, Swift and Kotlin, the host project includes the generated files:
[the examples](../../examples/README.md) show a Cargo crate, a SwiftPM package and a
Gradle project.

## Editors

Extensions for VS Code and Zed are built from this repository; neither is published.
Both start the language server with `canoa lsp`. See
[the editor guide](../../editors/README.md) to build and install them.

## Next

- [The language](language.md)
- [TypeScript differences](typescript-differences.md)
- [Performance costs](performance.md)
- [The native boundary](native-boundary.md)
