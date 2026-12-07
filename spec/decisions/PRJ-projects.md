# PRJ. Projects

The chapter `../toolchain/cli-and-projects.md` holds the details of this area: `canoa.json`, packages, folders and build hooks, templates, and generated files.

## PRJ1 — The project file `canoa.json`

`canoa.json` (JSON with comments, with a schema; an unknown key is an error) marks the root of a **package**.

Keys:

- `name`: the name that dependents import.
- `src`: the source folder. The default depends on the ecosystem (the folder table, in PRJ2).
- `main`: the entry module of a program, as a path in the source folder (MOD3). Only a program has it.
- `dependencies`: see PRJ4.
- `targets`: only the targets that this package builds or promises, each with its native names. `canoa run` takes the first target of the file by default (TOOL5).
  - `ts`: `platform`, from the closed list of SYN13; and `serverPlatform`, from the same list. `serverPlatform` is the platform that the Vite plugin uses for the Vite environment `server` (TOOL10). Its default is `node`.
  - `rust`: the crate is the Cargo crate that includes the tree.
  - `swift`: `module`.
  - `kotlin`: `package` and `platform`.
  - The values: `platform` of `ts` is one of `browser`, `node`, `bun`, `deno`, and it is required; `serverPlatform` is one of `node`, `bun`, `deno`; `platform` of `kotlin` is `android` or `jvm`, and it is required.

The path of `main` is relative to the source folder and cannot leave it. Every other path is relative to the file. `out` in a target overrides the default place of generated sources.

`.canoa/` holds only tool files and is never a source folder of a native build (ID3).

The file is small on purpose; everything else belongs to the ecosystem's own manifest.

The sample is below. The folder table is in PRJ2.

`canoa.json` (PRJ1):

```jsonc
{
  "name": "web",                               // the name that dependents import
  "src": "src",                                // default by ecosystem, see the table
  "main": "main.cn",                           // only for a program
  "dependencies": { "shared": "../shared" },
  "targets": {                                 // only the targets this package builds or promises
    "ts":     { "platform": "browser", "serverPlatform": "node" },
    "rust":   {},
    "swift":  { "module": "AppCore" },
    "kotlin": { "package": "dev.example.app", "platform": "android" }
  }
}
```

**Why.** The Vite plugin reads the server platform from `canoa.json` (TOOL10). An unknown key is an error, so the schema must have the key `serverPlatform`. `canoa run` had no rule for its target; TOOL5 takes the first target of the file (evidence: `canoa-specs/survey/design-lead-rulings.md`, issue 40).

## PRJ2 — Build hooks [0.1], [next] and [later]

The build of the ecosystem calls the one compiler of the project (the npm binary, found with PRJ5). Each hook is a short file that the template writes and the user owns. The hooks of **[0.1]** and of **[next]** are in the table below.

"Files written to disk before the native build" works in every ecosystem, is the first thing implemented, and the files can be committed; a Swift package or a crate that others build without Canoa commits them.

The compiler as a library inside `build.rs` is **[later]**: Cargo compiles a build script with no optimization (the same lexer ran 5.0 times slower there), and it would be a second compiler version in one project.

The table also gives the import that a TypeScript file writes for a Canoa module (FFI8). The form of the import depends on the hook.

Folders (PRJ1) and build hooks (PRJ2):

| Ecosystem | Canoa sources | Generated sources | A TypeScript file imports (FFI8) | Hook in [0.1] | Hook in [next] |
| --- | --- | --- | --- | --- | --- |
| Vite | `src/` | in memory | `./todos.cn`, with the declaration mirror | the plugin `canoa/vite` (TOOL10) | |
| Node, Bun, Deno, `tsc` | `src/` | `x.cn.ts` next to `x.cn` | With files on disk (Node, Deno, `tsc`): the generated file, `./todos.cn.ts`; it has explicit types, so no mirror is needed; the `tsconfig.json` setting is in FFI8. With Bun and the loader `canoa/bun`: `./todos.cn`, with the declaration mirror | `canoa build` and `canoa watch` write files; the loader `canoa/bun` | a Node loader |
| Cargo | `src/` | `$OUT_DIR/canoa/` (or `"out": "src/canoa"` on disk, for a crate that must build without Canoa) | | `build.rs` (about 30 lines, from the template) runs `canoa build --target rust --out-dir $OUT_DIR/canoa --message-format json` and prints the `cargo::rerun-if-changed` lines; `src/lib.rs` includes the tree | the same lines as the crate `canoa-build`, which never contains the compiler |
| SwiftPM, Xcode | `Sources/<Target>/canoa/`, with the one line `exclude: ["canoa"]` in the target | `Sources/<Target>/Generated/` | | files on disk: `canoa build` or `canoa watch`; in Xcode a Run Script phase | a build tool plugin with an artifact bundle |
| Gradle | `src/main/canoa/` | the folder that Gradle gives to the task | | one task class in the build file runs `canoa build --target kotlin`; wired with `generatedKotlin.srcDir` (JVM) or `addGeneratedSourceDirectory` (Android) | the plugin `org.canoalang.canoa` with the binary as a Maven artifact |

**Why.** For the import of a Canoa module, a plugin or a loader resolves the id `./todos.cn`, and only Vite and Bun have one in 0.1. With files on disk nothing resolves it: the generated file is `todos.cn.ts`, `tsc` keeps the specifier, and the Node loader is [next]. An import of `./todos.cn` then passes the type check and fails at run time with `ERR_UNKNOWN_FILE_EXTENSION`. So with files on disk a TypeScript file imports the generated file (evidence: `canoa-specs/survey/design-lead-rulings.md`, issue 12; `canoa-specs/survey/research-npm-vite.md`, section 17).

## PRJ3 — Project templates and `canoa init`

`npm create canoa@latest [dir]` asks for a template and an extension and writes a standard project of the ecosystem. The package `create-canoa` only starts `canoa new <dir> --template <name> [--ext cn|canoa]`, so there is one implementation.

Templates:

- `web`: Vite.
- `api`: Cargo, a server on `http.serve`.
- `swift`: a Swift package with a library target, a command-line target and a test target; `--ios` adds a SwiftUI app.
- `kotlin`: a Gradle project with a JVM application and tests; `--android` adds an Android module with Compose.
- `library`: a shared package.
- `workspace`: all of them around one `shared/`.

Every template has a `package.json` that pins `canoa` and has the scripts `dev`, `build`, `test` and `check`. Every template also sets the release flags of TGT6.

There is no Node or Bun template in 0.1. A TypeScript program on a server platform starts from `src/entry.ts` (MOD3) with `node src/entry.ts` or `bun src/entry.ts`.

`canoa init` adds Canoa to an existing project: it writes `canoa.json` and prints the lines to add to the manifest; it does not edit the manifest (G7). After that the files are the user's.

## PRJ4 — Packages and dependencies [0.1] and [later]

A Canoa **package** is a folder with a `canoa.json` and a source folder. A package that others use has a `name`. A user lists it, `"dependencies": { "shared": "../shared" }`, and imports `import { Todo } from "shared/todo"` (MOD1).

**A dependency is compiled as source into the build unit of its user:** one module tree, one runtime copy (TGT6), one name space.

A library package has no output folder. It lists the targets that it promises, and `canoa check` checks it for all of them.

A dependency cycle is an error.

A native project with no Canoa code of its own uses a library in the same way: it has a `canoa.json` with the dependency, and the `public` declarations of the library are its native API.

A registry is **[later]**.

**Why.** This replaces "a shared folder writes an output folder into each user" of draft 1, which gave two runtime copies in one crate or module. A library package has no output folder and no native manifest, so a native build tool cannot build it alone. The gate of M4 therefore builds four small host projects under `examples/hosts/` (Vite, Cargo, SwiftPM, Gradle), each with a `canoa.json` that lists `shared` as a dependency (ROAD, TEST5; evidence: `canoa-specs/survey/design-lead-rulings.md`, issue 37).

## PRJ5 — How a build hook finds the compiler

One rule, in this order:

1. The environment variable `CANOA_BINARY`.
2. From the folder of the manifest upwards, the first `node_modules/canoa`: take its real path, then the file `canoa` (or `canoa.exe`) in the sibling folder `@canoa/cli-<platform>-<arch>`.
3. `canoa` on `PATH`.

No hook starts Node.

When nothing is found, the message names the three ways ("Run `npm install`, or put canoa on PATH, or set CANOA_BINARY.").

A hook lists only files that exist as its inputs.

Editors use the same rule (TOOL8).

## PRJ6 — Files that the compiler writes

Every generated file starts with one header line: `// Generated by canoa from <source path>. Do not edit.`

Each output folder has `.canoa-manifest.json`: the owner project, the compiler version, and the files with a hash.

`canoa build`, `canoa watch` and `canoa sync` remove a file only when it is in the manifest, has the header, and the build does not make it any more. They touch no other file.

A file is written only when its bytes change (native build tools compare times), through a temporary file and a rename.

The `.gitignore` of a template lists `.canoa/` and the generated folders; `.canoa/api/` is the exception and is committed (MOD2).

## PRJ7 — Project files

Besides one output for each module, a target has files that depend on all modules:

- the runtime (TGT6);
- the module tree of Rust (the entry file is never a user module);
- the declarations of inline record types;
- the declaration mirror of TypeScript (FFI8);
- the entry of the tests (MOD4);
- the recorded API (MOD2).

One pure step writes them from a small record of each module (TOOL2, step 7). No printer of a module looks at another module.

On Rust, Swift and Kotlin an inline record type (TYP2) is one generic type for each list of field names. The list has the order that is written in the type. The generic type is named from that list, in that order: `CnRec`, then for each field `_` and the field name, with every `_` of the field name written `_0`. It has one type parameter for each field, in the same order. So `{ x: A, y: B }` is `CnRec_x_y<A, B>`, `{ first_name: A }` is `CnRec_first_0name<A>`, and `{ _id: A }` is `CnRec__0id<A>`. Two lists of field names never give one name, because a field name never starts with a digit. So the name is known from the use alone, and its declaration is written one time for the build unit. Two inline record types with the same fields in another order are two types (TYP2), so they have two generic types (for example `CnRec_x_y<A, B>` and `CnRec_y_x<A, B>`). The declarations stand in one project file: the module `canoa::cn_rec` in Rust, the file `cn_rec.swift` of the Swift module, and the file `cn_rec.kt` in the Kotlin package `<base>` (MOD5). A host function names the type there (FFI2). In TypeScript an inline record type is an object type and has no declaration.

The path of an output file is an injective function of the module path (MOD5). The chapter of each target documents it (`../targets/typescript.md`, `../targets/rust.md`, `../targets/swift.md`, `../targets/kotlin.md`).

**Why.** The order of the fields is part of an inline record type: text, JSON and the native layout use the order that is written in the type, as a TypeScript developer expects (TYP2). So the name of the generic type keeps that order. The name is made by the compiler and does not belong in a native API: an inline record type in a `public` signature is an error, and the fix declares a `public type` (FFI9, rule 6). The name rule: joining the names with `_` and doubling an `_` inside a name gives `CnRec_a___b` both for the fields `a_`, `b` and for the fields `a`, `_b`. With every `_` of a name written `_0`, an `_` followed by `0` belongs to a name, and every other `_` starts the next name (R1-030). Evidence: `canoa-specs/survey/design-lead-rulings.md`, issues 18 and 30.
