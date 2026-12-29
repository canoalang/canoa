# Canoa for VS Code

Language support for [Canoa](https://github.com/canoalang/canoa) (`.cn` and `.canoa`).

- **Completion from the inferred types**: members, missing fields, enum variants, values that fit the place first, and names of other modules with their `import`.
- **Completion from your packages**: the modules of npm, Cargo, Gradle and Swift in an `import`, their types and functions, and their members inside native text. The same for your own `.ts`, `.rs`, `.swift` and `.kt` files, imported as `"rust:./file.rs"`.
- **Diagnostics of the whole project** while you type, with quick fixes: import a missing name, use the nearest name. An explicit save applies all safe fixes.
- **Navigation**: definition, type definition, references, rename, outline, project symbols, folding and selection.
- **Files that move** keep their imports.
- **Tests** in the Test Explorer, a **Run** button above `main`, and tasks for `check`, `build`, `test`, `run`, `watch` and `fmt`.
- **Hints** for types, parameter names and copies, and colors by meaning. Native blocks have the colors of TypeScript, Rust and Swift, and of Kotlin with an extension for it.
- **`canoa.json`** with completion and checks.

The extension uses the `canoa` of your project (`npm install`), else the one on `PATH`. The setting `canoa.server.path` names another one. **Canoa: Restart Language Server** starts it again.

| Setting | |
| --- | --- |
| `canoa.server.path` | The compiler to use |
| `canoa.target` | The target of Run and of the tests; the default is the first target of `canoa.json` |
| `canoa.trace.server` | Writes the messages of the language server into the Canoa output |

Build and install instructions are in the [editor guide](https://github.com/canoalang/canoa/blob/main/editors/README.md) of the repository.
