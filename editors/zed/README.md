# Canoa for Zed

Support for the Canoa language (`.cn` and `.canoa` files) in Zed:

- diagnostics, completion, hover, navigation, rename and formatting from the language server `canoa lsp`
- completion of the modules, the names and the members of npm, Rust, Swift and Kotlin packages, and of your own files in these languages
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

The tasks run in the folder of the open file, after Zed saves all files. The compiler finds the `canoa.json` in that
folder or above it. The button of a `test` runs only that test; the task `canoa test` runs all tests of the project.

The compiler is the first of these: the variable `CANOA_BINARY`, the `canoa` of `node_modules` in the folder or above
it, and the `canoa` on the `PATH` of the terminal.

The tasks need `sh`. On Windows, Git for Windows has one in `C:\Program Files\Git\bin`; add that folder to `PATH`.
Without it, put tasks with the same tags in `.zed/tasks.json`. They take the place of the tasks of the extension on the
buttons:

```json
[
  { "label": "canoa run", "command": "canoa", "args": ["run"], "cwd": "$ZED_DIRNAME", "save": "all", "tags": ["canoa-main"] },
  { "label": "canoa test", "command": "canoa", "args": ["test", "$ZED_FILENAME:$ZED_ROW"], "cwd": "$ZED_DIRNAME", "save": "all", "tags": ["canoa-test"] }
]
```

## The icon of a Canoa file

Zed takes the icon of a file only from the icon theme that you choose. The themes `Canoa Light` and `Canoa Dark` add the
Canoa logo to `.cn` and `.canoa` files, and keep the icons of Zed for everything else:

```json
{
  "icon_theme": { "mode": "system", "light": "Canoa Light", "dark": "Canoa Dark" }
}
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
