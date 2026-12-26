# Canoa for VS Code

Recognizes `.cn` and `.canoa`, with syntax highlighting, template interpolation, raw target blocks, comments, brackets, indentation and snippets.

The extension launches `canoa lsp` and uses the compiler's semantic capabilities for typed suggestions (members, missing record fields, enum variants, values that fit the expected type first, and names of other modules with their import), references, rename, semantic colors, inlay hints (types, parameter names and copies) and other language services. Install the Canoa compiler on `PATH`, or set `canoa.server.path` in user settings. Run **Canoa: Restart Language Server** after changing the executable. Raw target blocks are highlighted as strings, without embedded target highlighting.

Build and install instructions are in the [editor guide](https://github.com/canoalang/canoa/blob/main/editors/README.md) of the repository.
