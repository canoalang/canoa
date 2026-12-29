# PRJ. Projects

The chapter `../toolchain/cli-and-projects.md` holds the details of this area: `canoa.json`, packages, folders and build hooks, templates, and generated files.

## PRJ1 — The project file `canoa.json`

`canoa.json` (JSON with comments, with a schema; an unknown key is an error) marks the root of a **package**.

Keys:

- `name`: the name that dependents import.
- `src`: the source folder. The default depends on the ecosystem (the folder table, in PRJ2). The folder must exist. It may be empty: a package with no Canoa file of its own still has one (PRJ4).
- `main`: the entry module of a program, as a path in the source folder (MOD3). Only a program has it.
- `dependencies`: see PRJ4.
- `targets`: only the targets that this package builds or promises, each with its native names. `canoa run` takes the first target of the file by default (TOOL5).
  - `ts`: `platform`, from the closed list of SYN13; and `serverPlatform`, from the same list. `serverPlatform` is the platform that the Vite plugin uses for the Vite environment `server` (TOOL10). Its default is `node`.
  - `rust`: the crate is the Cargo crate that includes the tree.
  - `swift`: `module`.
  - `kotlin`: `package` and `platform`.
  - The values: `platform` of `ts` is one of `browser`, `node`, `bun`, `deno`; `serverPlatform` is one of `node`, `bun`, `deno`; `platform` of `kotlin` is `android` or `jvm`.

Required keys: `targets`, with at least one target; `platform` of `ts`; `module` of `swift`; `package` and `platform` of `kotlin`; and `name` in a package that others use (PRJ4).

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
| Cargo | `src/` | `$OUT_DIR/canoa/` (or `"out": "src/canoa"` on disk, for a crate that must build without Canoa) | | `build.rs` (about 30 lines, from the template) runs `canoa build --target rust --out-dir $OUT_DIR/canoa --message-format json` and prints the `cargo::rerun-if-changed` lines; `src/lib.rs`, the root of the library crate, includes the tree and declares `mod host;` when an `extern fn` of the build unit uses the host form on Rust (FFI2); a program also has `src/main.rs`, the entry file of MOD3, which calls `cn_main` of the entry module through the library crate | the same lines as the crate `canoa-build`, which never contains the compiler |
| SwiftPM, Xcode | `Sources/<Target>/canoa/`, with the one line `exclude: ["canoa"]` in the target | `Sources/<Target>/Generated/` | | files on disk: `canoa build` or `canoa watch`; in Xcode a Run Script phase of the app target, which fails the build with "Build again" when it wrote or removed a generated file (below) | a build tool plugin with an artifact bundle |
| Gradle | `src/main/canoa/` | the folder that Gradle gives to the task | | one task class in the build file runs `canoa build --target kotlin`; wired with `kotlin.srcDir` of the source set `main`, from the output of the task (JVM), or with `addGeneratedSourceDirectory` (Android) | the plugin `org.canoalang.canoa` with the binary as a Maven artifact |

**Xcode [0.1].** The app target depends on the product of the local Swift package. So Xcode is expected to build the package before the build phases of the app target, and the Run Script phase of the app target cannot feed the build that runs it. The phase runs `canoa build --target swift` with the mode of the build (TOOL5). It compares the files of the output folder, the manifest included (PRJ6), before and after that run. When the run wrote or removed a file, the phase fails the build with the message "Build again", and the next build compiles the new files. A generated file that the user edited is written back, so it stops the build too. While `canoa watch` runs, the files are already fresh, so the phase changes nothing and the build goes on. The phase cannot help when the package does not compile with the generated files on disk, because Xcode then stops before the phase. This happens on a fresh clone of a project that does not commit its generated folder, when a host file uses a declaration that the generated files do not have yet or no longer have, and when a generated file was removed by hand. On a fresh clone without a host file, SwiftPM refuses the target, because it has no source file. In these cases `canoa build` runs once before the next Xcode build, as it runs before `swift build`, or `canoa watch` keeps running. The build tool plugin of [next] runs before the package target compiles, so it feeds the same build. Step M6 measures the order of Xcode once on macOS. When M6 shows that Xcode always runs the phase before it compiles the package product, the check goes.

**Why.** For the import of a Canoa module, a plugin or a loader resolves the id `./todos.cn`, and only Vite and Bun have one in 0.1. With files on disk nothing resolves it: the generated file is `todos.cn.ts`, `tsc` keeps the specifier, and the Node loader is [next]. An import of `./todos.cn` then passes the type check and fails at run time with `ERR_UNKNOWN_FILE_EXTENSION`. So with files on disk a TypeScript file imports the generated file (evidence: `canoa-specs/survey/design-lead-rulings.md`, issue 12; `canoa-specs/survey/research-npm-vite.md`, section 17). A Cargo package with `src/lib.rs` and `src/main.rs` holds two crates. Generated code names `crate::host` in the crate that includes the tree, so `mod host;` stands in `src/lib.rs`. With `mod host;` in `src/main.rs`, cargo 1.100.1 rejected the library crate with E0433 ("cannot find `host` in the crate root") (R5-078). The order of Xcode is not measured yet. If the phase runs after the package product is built, a build compiles old generated files without a word, so the phase fails such a build instead. The phase compares the files, not only the manifest: a generated file that the user edited is written back with the bytes that the manifest already lists, so the manifest does not change. SwiftPM 6.4.2 stops a package whose target has no source file with "target 'AppCore' referenced in product 'AppCore' is empty" (measured on Linux; R5-096). The Gradle wiring uses only stable APIs, because the build file belongs to the user. `generatedKotlin` of the Kotlin Gradle plugin is experimental in 2.4.10 and 2.4.21: without an opt-in line the build warns that the API can be removed without replacement. `kotlin.srcDir` with the output of the task gave the same build with no warning: the task ran before `compileKotlin`, and a second run reused the configuration cache (Gradle 9.8.1, Kotlin Gradle plugin 2.4.10; ruling R5-097).

## PRJ3 — Project templates and `canoa init`

`npm create canoa@latest [dir]` asks for a template and an extension and writes a standard project of the ecosystem. The package `create-canoa` only starts `canoa new <dir> --template <name> [--ext cn|canoa]`, so there is one implementation.

Templates:

- `web`: Vite.
- `api`: Cargo, a server on `http.serve`.
- `swift`: a Swift package with a library target, a command-line target and a test target. `--ios` adds the two Swift files of a SwiftUI app and the Run Script of PRJ2 in the folder `App/` of the package, and prints the steps that make the Xcode project around them. In 0.1 no template writes an Xcode project file (`project.pbxproj`).
- `kotlin`: a Gradle project with a JVM application and tests; `--android` adds an Android module with Compose.
- `library`: a shared package.
- `workspace`: all of them around one `shared/`.

Every template has a `package.json` that pins `canoa` and has the scripts `dev`, `build`, `test` and `check`. Every template also sets the release flags of TGT6.

There is no Node or Bun template in 0.1. A TypeScript program on a server platform starts from `src/entry.ts` (MOD3) with `node src/entry.ts` or `bun src/entry.ts`.

`canoa init` adds Canoa to an existing project: it writes `canoa.json` and prints the lines to add to the manifest; it does not edit the manifest (G7). After that the files are the user's.

**Why.** The format of `project.pbxproj` changes with the versions of Xcode, and no machine of this work had Xcode, so a project file that a template wrote could not be built or checked (ruling R5-101).

## PRJ4 — Packages and dependencies [0.1] and [later]

A Canoa **package** is a folder with a `canoa.json` and a source folder. A package that others use has a `name`. A user lists it, `"dependencies": { "shared": "../shared" }`, and imports `import { Todo } from "shared/todo"` (MOD1). The key of the entry is the `name` of that package. Any other key is an error. A package imports only the packages that its own `canoa.json` lists. The path of a dependency is relative to the folder of the `canoa.json` that lists it (PRJ1). The compiler resolves it as text and follows no symbolic link. So every file of the build unit has a path relative to the project folder, also when a link leads to another drive. Only the build service names the files of the build unit by their real paths (TOOL10).

**A dependency is compiled as source into the build unit of its user:** one module tree, one runtime copy (TGT6), one name space. So the packages of one build unit have different names, also after `-` becomes `_` (MOD5). Each package of a build unit lists every target of the root package. A dependency that lacks one is an error.

A dependency writes no output folder of its own. Its generated sources go where those of the root package of its build unit go: into the output folder of that package for the target, or into memory under Vite and Bun (PRJ2). A library is a package without an entry module (MOD3). A library that is the root package of its build unit writes its generated sources where PRJ1 and PRJ2 put those of every package. A library lists the targets that it promises, and `canoa check` checks it for all of them.

A package can hold hand-written native files in its source folder, and its modules import them by a relative path (FFI4). They go into the build unit of the user with its modules.

A dependency cycle is an error.

A native project with no Canoa code of its own uses a library in the same way: it has a `canoa.json` with the dependency, and the `public` declarations of the library are its native API.

A package from the npm registry is such a folder too: `canoa add <package>` installs it and writes the line `"<name>": "./node_modules/<package>"` (TOOL14). A registry of Canoa is not planned.

**Why.** This replaces "a shared folder writes an output folder into each user" of draft 1, which gave two runtime copies in one crate or module. A library that only others use, such as `shared/`, has no native manifest, so a native build tool cannot build it alone. The gate of M4 therefore builds four small host projects under `examples/hosts/` (Vite, Cargo, SwiftPM, Gradle), each with a `canoa.json` that lists `shared` as a dependency (ROAD, TEST5; evidence: `canoa-specs/survey/design-lead-rulings.md`, issue 37). The key, the names and the targets of the packages of a build unit had no rule (R5-084). An import names a package by its first part (MOD1), so the key is the name, and an import reads the same in every package that uses the dependency. One name space cannot hold two packages with one name. A dependency is compiled for the targets of the root, so it must list them. Read as a rule for every library, "a library package has no output folder" contradicted MOD3 and PRJ2: the host projects of the gate of M4 have no entry module, so they are libraries, and their hooks write output folders (R5-095).

## PRJ5 — How a build hook finds the compiler

One rule, in this order:

1. The environment variable `CANOA_BINARY`.
2. From the folder of the manifest upwards, the first `node_modules/canoa`: take its real path, then the file `canoa` (or `canoa.exe`) in the sibling folder `@canoa/cli-<platform>-<arch>`. When that file does not exist, the lookup stops with the message "`<real path>` has no package @canoa/cli-<platform>-<arch>. Run `npm install`." It does not go on to point 3. When TEST4 splits the Linux packages by C library, the lookup takes the file in the sibling folder `@canoa/cli-<platform>-<arch>-musl` when the first folder does not hold it, and it stops only when neither folder holds it.
3. `canoa` on `PATH`.

No hook starts Node.

When nothing is found, the message names the three ways ("Run `npm install`, or put canoa on PATH, or set CANOA_BINARY.").

A hook lists only files that exist as its inputs.

Editors use the same rule (TOOL8). For an editor, the folder of the manifest is the folder of the `canoa.json` that owns the first open Canoa document, else the first folder of the editor. An editor runs a `canoa` that it finds on `PATH` one time with `--exe-path` (TOOL5) and starts the file that this prints, because that `canoa` can be the launcher or a `.cmd` file. An editor starts Node only through a launcher that it finds on `PATH`. An editor that cannot take a real path (Zed) looks for the platform package only at the root of its folder, in the folders where npm, pnpm, Bun and Deno hoist it. Its stop message names `node_modules/canoa` of that folder and adds "or set CANOA_BINARY", because a project that does not hoist the platform package sets `CANOA_BINARY` for such an editor.

## PRJ6 — Files that the compiler writes

Every generated source file starts with one header line: `// Generated by canoa from <source path>. Do not edit.` These files have no header line: the JSON files without comments (`.canoa-manifest.json`, a span map, the `package.json` of a scratch host) and the recorded API (MOD2), which starts with its own first line. A generated `tsconfig.json` has the line, because `tsc` reads that file as JSON with comments. In a scratch host the `Package.swift` has the line second, because SwiftPM reads the tools version from the first line. The `Cargo.toml` of a scratch host writes the line with `#` in place of `//`. A copy of a hand-written file in the check folder `.canoa/check/ts/` keeps its bytes (FFI11). The files of a template are the user's and have no header line (PRJ3).

Each output folder has `.canoa-manifest.json`: the owner project, the compiler version, and the files with a hash. Each folder in the tool folder `.canoa/` that the compiler writes as a whole has one too: the folders of the span maps of Rust and Kotlin (TOOL11), the declaration mirror (FFI8), the check folder (FFI11) and the generated folder of each scratch host (MOD4). The owner is the path of the root `canoa.json` relative to the folder of the manifest, with `/`; when no relative path exists (two drives on Windows), it is the absolute path with `/`. Owners are compared as text. When the manifest of an output folder names another owner, the target stops with `two-output-roots` (TGT6), nothing in the folder is touched, and the other targets still run. A folder with no valid manifest has no owner. An output folder inside a source root of a native module also stops with this error when another `.canoa-manifest.json` lies below that source root, whatever its owner: the native tool compiles both folders, also when the other one is an old output folder of the same project. The source root of a Swift output folder is the nearest folder `Sources/<X>/` above it; a folder whose name starts with `.` does not count there, because SwiftPM skips it. The source root of a Kotlin output folder inside `src/<S>/kotlin/` or `src/<S>/java/` is both of these folders; every folder counts there, because Gradle compiles the Kotlin files of both.

Outside the tool folder `.canoa/` of the project, the compiler removes a file only when the manifest of its folder lists it, the file has the header, and the build does not make it any more; a listed file without the header stays. Outside `.canoa/` it writes over a file only when that manifest lists it or the file has the header; else the target stops before anything is written. It touches no other file outside `.canoa/`. In `.canoa/` only tools write (ID3), so the header test does not apply there: a tool writes over any file in it, removes a file that the manifest of its folder lists when the build does not make it any more, and `canoa sync` removes `.canoa/api/<t>.txt` of a target `t` that the root `canoa.json` does not list when its first line is `canoa-api 1 <t>` (MOD2). The compiler never removes a manifest. Apart from its own temporary files, the compiler removes no other file. An output folder is a source folder of a native build, so it is never the tool folder or a folder inside it (ID3).

A file is written only when its bytes change (native build tools compare times), through a temporary file and a rename.

The `.gitignore` of a template lists `.canoa/` and the generated folders; `.canoa/api/` is the exception and is committed (MOD2).

**Why.** The span maps, the copies of the check folder and the recorded API have no header line. With the header test the compiler could remove none of them: a span map of a removed module, a copy whose source file is gone and the recorded API of a target that is no longer configured stayed. Only the tools write in `.canoa/` (ID3), so there the manifest is enough. The test is the tool folder of the project, not a part of a path named `.canoa`, because the project folder itself may stand under such a folder (R5-093). A JSON file without comments cannot hold the header line. `.canoa/api/` has no manifest, so `canoa sync` removes a file there by its first line. A template file with the header could be written over by a build. `tsc` 6.0.3 and 7.0.2 read a `tsconfig.json` whose first line is the header line (ruling R5-099). Two runtime copies in one module do not compile (TGT6). Swift 6.4.2 refused a module that held an old output folder of the same project (`filename "cn_rt.swift" used twice`) and skipped a folder whose name starts with `.`. Kotlin 2.4.10 under Gradle 9.8.1 refused a second copy in the same source set (`Redeclaration`, `Conflicting overloads`), also in a folder whose name starts with `.` and under `src/main/java/` (ruling R5-102).

## PRJ7 — Project files

Besides one output for each module, a target has files that depend on all modules:

- the runtime (TGT6);
- the module tree of Rust (the entry file is never a user module);
- the declarations of inline record types;
- the declaration mirror of TypeScript (FFI8);
- the entry of the tests (MOD4);
- the recorded API (MOD2).

One pure step writes them from a small record of each module that the build emits (TOOL2, step 7): every module of the build unit, or only the modules of a scratch host (MOD4). No printer of a module looks at another module.

The project files in an output folder have names that start with the reserved prefix (ID3), so no module meets them (MOD5). The Rust root file is `cn_root.rs`. It declares `pub mod canoa` with the module tree inside it. The crate root includes it with `include!` (TGT3): `src/lib.rs` of the user's crate, and the generated `src/main.rs` of the scratch host of MOD4. The runtime is `cn_rt` (TGT6), the module `canoa::cn_rt` in Rust. The declarations of inline record types are `cn_rec` (below). The entry of the tests is `cn_test`: `cn_test.ts`, the module `canoa::cn_test` in Rust, `cn_test.swift`, and `cn_test.kt` in the Kotlin package `<base>`. Step 7 writes it only for the test program of MOD4. It holds the start function of the test program: `cn_test_main` on TypeScript and Rust, and `cnTestMain` on Swift and Kotlin. That function has the signature of the start function of a program on the same target (MOD3; `../language/execution.md`, section 3.5). It is a project file and not a part of the entry module, because a library has tests and no entry module. A conformance build puts these files and names in the name space of its case (TEST1).

On Rust, Swift and Kotlin an inline record type (TYP2) is one generic type for each list of field names. The list has the order that is written in the type. The generic type is named from that list, in that order: `CnRec`, then for each field `_` and the field name, with every `_` of the field name written `_0`. It has one type parameter for each field, in the same order. So `{ x: A, y: B }` is `CnRec_x_y<A, B>`, `{ first_name: A }` is `CnRec_first_0name<A>`, and `{ _id: A }` is `CnRec__0id<A>`. Two lists of field names never give one name, because a field name never starts with a digit. So the name is known from the use alone, and its declaration is written one time for the build unit. Two inline record types with the same fields in another order are two types (TYP2), so they have two generic types (for example `CnRec_x_y<A, B>` and `CnRec_y_x<A, B>`). The declarations stand in one project file: the module `canoa::cn_rec` in Rust, the file `cn_rec.swift` of the Swift module, and the file `cn_rec.kt` in the Kotlin package `<base>` (MOD5). A host function names the type there (FFI2). In TypeScript an inline record type is an object type and has no declaration.

The path of an output file is an injective function of the module path (MOD5). The chapter of each target documents it (`../targets/typescript.md`, `../targets/rust.md`, `../targets/swift.md`, `../targets/kotlin.md`).

**Why.** The order of the fields is part of an inline record type: text, JSON and the native layout use the order that is written in the type, as a TypeScript developer expects (TYP2). So the name of the generic type keeps that order. The name is made by the compiler and does not belong in a native API: an inline record type in a `public` signature is an error, and the fix declares a `public type` (FFI9, rule 6). The name rule: joining the names with `_` and doubling an `_` inside a name gives `CnRec_a___b` both for the fields `a_`, `b` and for the fields `a`, `_b`. With every `_` of a name written `_0`, an `_` followed by `0` belongs to a name, and every other `_` starts the next name (R1-030). The names of the project files are part of this decision, because the crate root includes the Rust root file by its name, and every scratch host and the conformance runner call the test start function by its name (R5-103). Evidence: `canoa-specs/survey/design-lead-rulings.md`, issues 18 and 30.
