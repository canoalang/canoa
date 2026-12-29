# Canoa editor extensions

Local language extensions for VS Code and Zed. Both recognize `.cn` and `.canoa`
and provide syntax colors, comments, bracket pairing, indentation and thirteen snippets (`fn`, `efn`,
`main`, `type`, `enum`, `impl`, `test`, `match`, `for`, `if`, `import`, `extern`, `#if`). VS Code uses
TextMate; Zed uses the structural grammar in `../grammars/tree-sitter-canoa`. Raw target blocks have the
colors of their language when the editor has a grammar for it: Swift and Kotlin need the extension of that
language in Zed, and Kotlin in VS Code. In Zed the text of a target attribute has them too.

Both clients launch the installed compiler with `canoa lsp` over standard input
and output. Semantic capabilities come from that server. Install the compiler separately and keep its
version aligned with the extensions.

## What each editor has

| | VS Code | Zed |
| --- | --- | --- |
| Diagnostics of the open files, quick fixes, all safe fixes | yes, on an explicit save | yes, as code actions |
| Diagnostics of files that are not open | yes | when Zed asks for them |
| Completion with imports, hover, signature help | yes | yes |
| Definition, type definition, references, rename, project symbols | yes | yes |
| Imports that follow a file that moves | yes | yes, from the project panel |
| Outline | from the server | from the grammar |
| Run `main` | button above it, **Canoa: Run Program** | button beside it |
| Tests: one, a file or all | Test Explorer with results | button that runs one test in the terminal, task for all |
| Tasks | `check`, `build`, `test`, `run`, `watch`, `fmt` | `check`, `build`, `test`, `run`, `fmt` |
| Completion and checks in `canoa.json` | yes | no |

A missing name has a quick fix: its import, or the nearest name. In VS Code the tasks use the compiler that
the language server uses, and `canoa.target` sets the target of Run and of the tests (the default is the
first target of `canoa.json`). In Zed the tasks run the `canoa` of the project's `node_modules`, else
the one on `PATH`, in the folder of the open file; they need `sh` (see `zed/README.md` for Windows). Your own VS Code tasks can
use the problem matcher `$canoa`; for a project in a subfolder, write it as
`{ "base": "$canoa", "fileLocation": ["relative", "${workspaceFolder}/<folder>"] }`, because `canoa` prints
paths from the folder of `canoa.json`.

## Build and install

Requirements: Python 3.11+, Node.js, Git, `tree-sitter-cli` 0.27.2, `@vscode/vsce`,
and a WASI SDK (Zed's cached SDK can be reused). Rust and Cargo must be on
`PATH`, with the `wasm32-wasip2` target installed (`rustup target add wasm32-wasip2`).
The build installs the locked VS Code client dependencies and compiles the Zed
server adapter to `extension.wasm`. The Tree-sitter CLI downloads
its WebAssembly optimizer on first build. Run from the Canoa repository:

```sh
python3 editors/build.py --tree-sitter /path/to/tree-sitter --vsce /path/to/vsce --wasi-sdk /path/to/wasi-sdk
python3 editors/install.py
```

The build also accepts tools on `PATH` and `WASI_SDK_PATH`. It generates keyword
lists from `crates/canoa_syntax/src/kind.rs` and creates:

- `dist/editors/canoa-<version>.vsix`, installed with the VS Code CLI.
- `dist/editors/zed`, a local Zed extension with its compiled grammar.
- `dist/editors/grammar-repo`, a local Git snapshot pinned by the built Zed manifest.

The installer adds a symlink at
`~/.local/share/zed/extensions/installed/canoa`, on macOS at
`~/Library/Application Support/Zed/extensions/installed/canoa`. Keep this checkout and its `dist`
folder available while using the Zed extension. Restart Zed after first install;
reload the VS Code window if Canoa does not appear immediately. Neither package
is published. The Git snapshot is only a build artifact, not a project commit.

## Language server configuration

Both editors find the compiler in this order: `CANOA_BINARY`, an explicit editor
executable setting, the owning project's npm platform package, then `canoa` on
`PATH` (resolved through `--exe-path` for launchers). A missing platform package
stops discovery and asks for `npm install`. VS Code starts the server only in a
trusted workspace; syntax support remains available in Restricted Mode.

Set `canoa.server.path` in VS Code user settings to use an absolute executable
path, and the server starts again. The executable path is passed directly, so paths containing
spaces do not need shell quotes. Server errors appear in the Canoa output channel.

Zed also resolves `canoa` from the project environment. To select a compiler, add
this to user settings:

```json
{
  "lsp": {
    "canoa": {
      "binary": { "path": "/absolute/path/to/canoa", "arguments": ["lsp"] }
    }
  }
}
```

The extensions do not download a compiler. Use a trusted compiler installation.
Both clients synchronize unsaved file contents to the server; suggestions use the compiler's implemented Canoa type system.
Unimplemented language features remain compiler limitations.

## References, rename, semantic colors and hints

Both clients ask the server for these with no code in the extensions. A rename changes every
Canoa file of the project, and also the open projects that use the package. It is refused, with the
reason, when it would change what the program means (editors-and-lsp 3.10).

VS Code shows semantic colors and inlay hints with its default settings; `editor.inlayHints.enabled`
turns the hints off. Zed has both off by default, and an extension cannot change that. Add this to
the user settings, then restart the language server:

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

The token types are standard ones, so neither editor needs rules for them. A Zed that is older than
semantic tokens keeps the colors of the grammar.

## Typed suggestions

The suggestions use the types that the compiler infers, also in code that is not finished:

- After a dot: the fields and methods of the inferred type, with its type arguments written in. For
  `const box = wrap(user)`, `box.` shows `value: User`.
- In a record literal: the fields that it does not have yet, first those that it needs. In
  `const { } = user`, the fields of `user`.
- Where an enum is expected: its variants as `.Admin`, also in `? :`, `??`, an arm of `match`, a lambda and a
  generic call. In a `match`, the variants with no arm yet come first.
- Everywhere else: the names whose type fits the place come first. In `take(user, user.` with a parameter
  `role: Role`, `role` is the first field. A name of another type stays in the list, below.
- A name that another module exports, and a `std` name space such as `json`: the suggestion shows the module, and
  accepting it writes the `import`. With no letter typed, only those whose type fits the place are there.

Both editors ask for suggestions as you type a word, and after `.`, `"`, `:` and `/`. In an empty place, such as `{ }` or
after `return `, press Ctrl+Space. VS Code and Zed show the type at the right of each name.

## Suggestions from other languages

The packages of your targets give suggestions too, with nothing to configure:

| Where | What you get |
| --- | --- |
| `import { x } from "ts:` (also `rust:`, `swift:`, `kotlin:`) | the packages of your project, the standard library, and your own files: `"rust:./file.rs"` |
| `import { } from "rust:std::collections"` (also `"kotlin:./file.kt"`) | the names of the module or of your file: types, functions, constants |
| `extern fn f() from "./` | your native files, with no extension; go to definition opens the function in each of them |
| `value as ` | the types that you imported from `ts:` |
| native text, such as `` rust`map.` `` | the parameters, the imports and the names of the language; after a `.` or `::`, the members of the type |

Your own `.ts`, `.rs`, `.swift` and `.kt` files need no tool of their language: save the file, and its names are there. In TypeScript
text, the members after a `.` and names such as `Math` need the package `typescript` 7 in your project: `npm install -D typescript`.

The names come from what is on your disk: `node_modules`, the sources that Cargo downloaded, the Gradle cache and the JDK, and
the Swift toolchain. A package that you did not install yet has no suggestions; build the project one time to get
them. For the names and the members of `std` in Rust, `rustup component add rust-src` gives the best list.

In Rust, Swift and Kotlin text, members appear for a parameter, a type, a local variable, the variable of a loop, the
parameter of a lambda, and the result of a call: `file.readText().lines().map { it.`. A sum such as `a.length + 1`,
an `if`, a `match` and a `when` have them too, when all their parts have one type. The type comes from the
declarations of the packages. When they do not tell it, as for `Math.abs(x)` or for an item of what
`map { }` gives, nothing appears; write the type of the variable, `val sizes: List<Int> = …`, to get the members. In Kotlin
the members include the extension functions that every file has, such as `file.readText()` and `list.map { }`, and
those that the file imports.

Hover shows the declaration and its documentation, and go to definition opens it in the source of the Rust crate, the
Swift package or the npm package. For Kotlin it opens the source that the JDK, the Android SDK, the Kotlin
compiler or Gradle has: Gradle keeps the `-sources.jar` of a library only after an editor for Kotlin asked for it.
Without it hover has only the declaration, and the definition opens a file that Canoa writes with the declarations of
the class.

## Suggestions on TypeScript values

In a project with the target `ts`, the server also starts the TypeScript compiler
of the project (`tsc --api`), the **TypeScript engine**. It answers hover,
definition, completion and signature help on TypeScript values (a `ts:` import, `ts:global`
such as `document`, and what comes from them) and inside raw `ts` text, with
TypeScript's own types and documentation. Canoa answers every other request.

The engine is on when the project has the package `typescript` 7.0 or 7.1 with its
platform package (`@typescript/typescript-<platform>-<arch>`, which `npm install`
adds). It starts when you open a file, while the project has no Canoa error, because it reads the generated files in `.canoa/check/ts`, and it stops with the
server. When it cannot run, the server says so one time and Canoa answers alone: a
TypeScript value then shows the type `{foreign}` and has no completion. The same
answer comes when the function under the cursor has another Canoa error, during the TypeScript check that follows
a save, and when the engine needs more than 2 seconds. An engine that fails stays
off until the server restarts. No setting turns it on or off.

## Verification

```sh
# Requires vscode-textmate and vscode-oniguruma, resolved normally or via NODE_PATH.
node editors/tests/client.cjs
node editors/tests/binary.cjs
node editors/tests/project.cjs
python3 ci/test_lsp.py target/debug/canoa
# The TypeScript engine; requires `npm ci` in tests/conformance. `--typescript` takes other `typescript` packages.
python3 ci/test_lsp_engine.py target/debug/canoa
# Requires an installed VS Code; uses Xvfb when available. Pass the editor executable
# itself (on Linux /usr/share/code/code), not the `code` launcher, which returns at once.
python3 editors/tests/extension_host.py target/debug/canoa --code /path/to/editor-executable
# Requires a built adapter and the native Zed executable; uses an isolated profile.
python3 editors/tests/zed_host.py target/debug/canoa --zed /path/to/zed-editor
node editors/tests/textmate.cjs
cargo check --locked --manifest-path editors/zed/Cargo.toml
cargo build --locked --release --target wasm32-wasip2 --manifest-path editors/zed/Cargo.toml
python3 editors/tests/tree_sitter.py /path/to/tree-sitter
```

The tree-sitter check compiles every Zed query, compares the outline, the injections and the run buttons
of `highlighting.cn` with the expected ones, checks that unfinished code keeps the declarations around it,
and parses the sources of `tests/conformance/run`, `examples` and the prelude. The Zed host check fails when
Zed rejects a query. The Wasm parser can also be checked with
`tree-sitter parse --wasm --quiet ../../editors/tests/highlighting.cn` from the
grammar folder, using the same SDK and cache environment as `build.py`.

The VS Code host check requests real completion items for an imported record and
nested generic `Box<User>` fields, references, a rename over two files, semantic
tokens and inlay hints, edits an unsaved buffer and restarts the server. In a second project it checks a
diagnostic of a closed file, the import fix, a file that moves, folding, tasks, `canoa.json` and a run of the
Test Explorer. The Zed host smoke loads the
WASI component and starts the server through a configured compiler and a pnpm
symlink layout. A third session opens a `.cn` file with an error and a `.canoa`
file through a script that records the LSP traffic, and checks that Zed opens both
as Canoa and receives CN2003 from the pull of diagnostics. It does not automate
Zed's completion popup; shared protocol tests verify the completion responses. Windows host execution remains separate.

A supplemental latency probe creates 500 scalar modules totaling 100,000 lines,
edits a body in the 2,000-line module and waits for published diagnostics:

```sh
cargo build --release -p canoa_cli
python3 ci/bench_lsp.py target/release/canoa --output /tmp/lsp-latency.json
```

It exits with 1 when any measured edit exceeds 50 ms. This includes stdio and
host overhead, but uses a scalar workload; it is separate from the rich generated
fixture and fixed-machine in-memory benchmark required by testing section 12.6.
