# Changes

## 0.1.1

- The new Canoa logo on the extension and on `.cn` and `.canoa` files.

## 0.1.0

- Typed completion that also offers the names of other modules and adds their import.
- Completion of the modules, the names and the members of npm, Rust, Swift and Kotlin packages, with the extension
  functions of Kotlin.
- The same for your own files that a module imports by a relative path, such as `"rust:./file.rs"`, `"swift:./file.swift"`,
  `"kotlin:./file.kt"` and `"ts:./file.ts"`.
- Completion of the path in `extern fn … from "./file"`, and go to definition from it to the function in each native file.
  The path finds the files in any spelling: `changeAt`, `ChangeAt`, `change_at` and `change-at` are one name.
- Hover and go to definition on the names of these packages (Kotlin: where the source of the library is on the disk).
- Diagnostics of the whole project, also of the files that are not open, with quick fixes: import a missing name, use the
  nearest name, and all safe fixes on save.
- Test Explorer, a run button on `main`, and tasks for `check`, `build`, `test`, `run`, `watch` and `fmt`.
- Go to definition and to the type, references, rename, symbols of the file and of the project, folding and selection by
  syntax, semantic colors and inlay hints.
- Imports that follow a file or a folder that you move.
- Colors of TypeScript, Rust, Swift and Kotlin in native blocks.
- Completion and checks in `canoa.json`.
