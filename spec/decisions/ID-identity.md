# ID. Identity

"Issue n" names an item of the design lead rulings (`canoa-specs/survey/design-lead-rulings.md`).

## ID1 — Name, repository and site [Owner]

- Name: Canoa (Canoa Language).
- GitHub `canoalang/canoa`.
- Site `canoalang.org`; `canoa-lang.org` redirects to it.

## ID2 — Source files end in `.cn` or `.canoa` [Owner]

A source file ends in `.cn` or `.canoa`. Both are first-class with the same meaning; the developer chooses; a project can mix them.

`util.cn` next to `util.canoa` is error CN2200.

Imports name the module without extension (an explicit extension is also legal).

Cost, shown: every hook, glob and mirror name handles two extensions (FFI8, TOOL10, PRJ2).

The examples use `.cn`; one conformance case in ten uses `.canoa`, and one mixes both.

## ID3 — Tool names, the reserved prefix, the `.canoa/` folder

Fixed names:

- CLI `canoa`;
- project file `canoa.json`;
- language id `canoa`;
- diagnostics `CN####`;
- generated helper names start with `cn_`, or with `Cn` or `cn` and an upper-case letter (`CnMap`; `cnMain` and `cnTestMain` in Swift and Kotlin; `cnMoved` in Swift).

The prefix of the helper names is reserved. A user name that starts with `cn_`, or with `Cn` or `cn` and an upper-case letter, is an error (MOD5). The form `cn` and an upper-case letter covers the start functions of Swift and Kotlin (MOD3, PRJ7) and the Swift names of TGT4.

The folder `.canoa/` inside a project holds only tool files. It is never a source folder of a native build (PRJ1). Its content:

| Path | Content | Decision |
| --- | --- | --- |
| `.canoa/types/` and `.canoa/tsconfig.json` | the declaration mirror of TypeScript and its settings | FFI8, TOOL2 |
| `.canoa/maps/` | the span maps of Rust and Kotlin | TOOL11 |
| `.canoa/test/<target>/` | test scratch: the scratch host of `canoa test` and `canoa run` for each target | MOD4, TOOL5 |
| `.canoa/api/<target>.txt` | the recorded API; the user commits it | MOD2, PRJ6 |
| `.canoa/check/ts/` | the TypeScript files that plain `canoa check` generates for `tsc`, the runtime file, a copy of each hand-written TypeScript file of the source folder, the `tsconfig.json` of the folder, and the build information that `tsc` keeps there (`tsconfig.tsbuildinfo`) | TOOL2, FFI11 |

**Why.** Plain `canoa check` runs `tsc` over generated TypeScript (FFI11). With Vite the generated files are only in memory, and no folder was named for them (issue 7). Generated names use the prefix, and no rule forbade a user name that starts with it (issue 33). The Swift start function `cnMain` (MOD3) and the hidden enum case `cnMoved` (TGT4) start with `cn` and an upper-case letter, so a user name of that form could collide with them. `canoa run` builds the same scratch host as `canoa test` (MOD4).

## ID4 — npm package names

npm: package `canoa`, platform packages `@canoa/cli-<platform>-<arch>`, and `create-canoa` (PRJ3).

If the scope `@canoa` is not free, `@canoalang`. (Open, O1.)
