# Grammars

`tree-sitter-canoa/` is the structural grammar of the Zed extension: brackets, tokens and light
declaration nodes. An external scanner reads target text with its exact fence length, and the words
`type` and `test` in their places. The compiler remains the
source of syntax validation and the keyword/operator tables.

See `../editors/README.md` for generation, build, installation and checks.
