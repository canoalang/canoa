# Canoa for Zed

Support for the Canoa language (`.cn` and `.canoa` files) in Zed:

- diagnostics, completion, hover, navigation, rename and formatting from the language server `canoa lsp`
- colors, also of the TypeScript, Rust, Swift and Kotlin text in raw blocks and target attributes
- the outline, breadcrumbs, sticky scroll, text objects for Vim mode, indentation and snippets
- run buttons on `export fn main` and on each `test`, and tasks for `check`, `build`, `test`, `run` and `fmt`

Swift and Kotlin text has colors when the Zed extension of that language is installed.

## The compiler

The extension downloads nothing. It uses the first `canoa` that it finds:

1. the environment variable `CANOA_BINARY`
2. the setting `lsp.canoa.binary.path`
3. the npm package `canoa` of the project, or of a folder above it
4. `canoa` on `PATH`

```json
{
  "lsp": {
    "canoa": { "binary": { "path": "/absolute/path/to/canoa", "arguments": ["lsp"] } }
  }
}
```

## Tasks

The tasks run `canoa` from the `PATH` of the terminal, in the folder of the open file. The compiler finds the
`canoa.json` in that folder or above it. Zed saves all files first. The compiler has no filter for tests, so the button
of one `test` runs all tests of the project.

An extension cannot give a task the compiler of the npm package. For a project that has `canoa` only there, add a
task with the same tag to `.zed/tasks.json`. It takes the place of the task of the extension on the button:

```json
[
  { "label": "canoa run", "command": "npx", "args": ["canoa", "run"], "cwd": "$ZED_DIRNAME", "save": "all", "tags": ["canoa-main"] },
  { "label": "canoa test", "command": "npx", "args": ["canoa", "test"], "cwd": "$ZED_DIRNAME", "save": "all", "tags": ["canoa-test"] }
]
```

## Optional settings

Semantic colors and inlay hints are off by default in Zed, and an extension cannot turn them on:

```json
{
  "languages": {
    "Canoa": { "semantic_tokens": "combined", "inlay_hints": { "enabled": true } }
  }
}
```

To build and install the extension from the repository, see `editors/README.md`.
