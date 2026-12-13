# Canoa editor extensions

Local syntax extensions for VS Code and Zed. Both recognize `.cn` and `.canoa`
and provide syntax colors, comments, bracket pairing, indentation and six snippets
(`fn`, `main`, `type`, `for`, `if`, `test`). VS Code uses TextMate; Zed uses the
structural token grammar in `../grammars/tree-sitter-canoa`.

The language server is planned for M4 and is not implemented. These extensions
provide no semantic completion, diagnostics, formatting or navigation. Raw target
blocks are opaque strings; embedded target language highlighting is not included.
The grammar groups brackets and tokens for editing, rather than validating the
full Canoa syntax.

## Build and install

Requirements: Python 3.11+, Node.js, Git, `tree-sitter-cli` 0.27.2, `@vscode/vsce`,
and a WASI SDK (Zed's cached SDK can be reused). The Tree-sitter CLI downloads
its WebAssembly optimizer on first build. Run from the Canoa repository:

```sh
python3 editors/build.py --tree-sitter /path/to/tree-sitter --vsce /path/to/vsce --wasi-sdk /path/to/wasi-sdk
python3 editors/install.py
```

The build also accepts tools on `PATH` and `WASI_SDK_PATH`. It generates keyword
lists from `crates/canoa_syntax/src/kind.rs` and creates:

- `dist/editors/canoa-0.1.0.vsix`, installed with the VS Code CLI.
- `dist/editors/zed`, a local Zed extension with its compiled grammar.
- `dist/editors/grammar-repo`, a local Git snapshot pinned by the built Zed manifest.

The installer adds a symlink at
`~/.local/share/zed/extensions/installed/canoa`. Keep this checkout and its `dist`
folder available while using the Zed extension. Restart Zed after first install;
reload the VS Code window if Canoa does not appear immediately. Neither package
is published. The Git snapshot is only a build artifact, not a project commit.

## Verification

```sh
# Requires vscode-textmate and vscode-oniguruma, resolved normally or via NODE_PATH.
node editors/tests/textmate.cjs
python3 editors/tests/tree_sitter.py /path/to/tree-sitter
```

These check documentation comments, numbers, escapes, nested interpolation, raw
blocks with exact fence lengths, recovery after raw blocks, all Zed queries and
the existing conformance run sources. The Wasm parser can also be checked with
`tree-sitter parse --wasm --quiet ../../editors/tests/highlighting.cn` from the
grammar folder, using the same SDK and cache environment as `build.py`.
