# Grammars

`tree-sitter-canoa/` is the structural token grammar used by the local Zed
extension. Brackets and template interpolation nest; raw target text uses an
external scanner for exact backtick fence lengths. The compiler remains the
source of syntax validation and the keyword/operator tables.

See `../editors/README.md` for generation, build, installation and checks.
