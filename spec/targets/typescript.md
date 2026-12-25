# The TypeScript target

This chapter gives the exact text that the TypeScript printer writes, and the TypeScript runtime. It is the target chapter that TGT2, TGT6, TGT7, FFI8, FFI9 and MOD5 name. The chapter is about [0.1]. A rule marked [next] or [later] belongs to a later stage (ROAD).

The order of authority is the order of the README: the decisions in `../decisions/` first, then the foundation chapters (`../language/grammar.md`, `../language/types-and-checking.md`, `../language/values-and-ownership.md`, `../language/numbers-and-text.md`, `../language/execution.md`, `../language/interop.md`, `../language/prelude-and-std.md`, `../toolchain/architecture.md`, `../toolchain/ir.md`, `../decisions/ns-decisions-map.md`). A sentence marked "(CD-ts-n)" is a decision of this chapter: the decisions and the foundation chapters do not fix the point, and this chapter fixes it with the simplest rule that fits the goals. Section 20 lists the chapter decisions. Section 21 lists the problems that this chapter found in the decisions and the other chapters, and what the chapter does with each.

Every TypeScript text in this chapter that is marked "verified" was compiled with `tsc` 7.0.2 and 6.0.3 under the settings of section 2.3 and run with Bun 1.4 and Node 26.14.0. Section 19 gives the commands.

## Contents

1. [Terms and scope](#1-terms-and-scope)
2. [Toolchain and settings](#2-toolchain-and-settings)
3. [Files, paths and names](#3-files-paths-and-names)
4. [Type mapping](#4-type-mapping)
5. [Declarations](#5-declarations)
6. [Derived functions](#6-derived-functions)
7. [Statements and expressions](#7-statements-and-expressions)
8. [Numbers](#8-numbers)
9. [Ownership marks](#9-ownership-marks)
10. [Async](#10-async)
11. [The start function, traps, module state and tests](#11-the-start-function-traps-module-state-and-tests)
12. [The runtime](#12-the-runtime)
13. [The intrinsic table](#13-the-intrinsic-table)
14. [Foreign values (FFI5a)](#14-foreign-values-ffi5a)
15. [The JavaScript flavour, the source map, the mirror and the recorded API](#15-the-javascript-flavour-the-source-map-the-mirror-and-the-recorded-api)
16. [The eight `null` rules](#16-the-eight-null-rules)
17. [Platforms and the entry file](#17-platforms-and-the-entry-file)
18. [Costs](#18-costs)
19. [The shared sample](#19-the-shared-sample)
20. [Index of the chapter decisions](#20-index-of-the-chapter-decisions)
21. [Problems in the decisions and chapters](#21-problems-in-the-decisions-and-chapters)

## 1. Terms and scope

- **Printer.** The function `emit` of the crate `canoa-emit-ts`. It reads one `FileIr` that `legalize` prepared for TypeScript (`legal_for` is `ts`) and writes one TypeScript file (`../toolchain/architecture.md`, section 11; `../toolchain/ir.md`, section 12).
- **Generated file.** The text that the printer writes for one module. Its name ends in `.cn.ts` on disk.
- **Runtime.** The one TypeScript module of a build unit that holds the functions and types of section 12 (TGT6). Its file is `cn_rt.ts`.
- **Output folder.** The folder that holds the generated files of a build unit on disk (`../toolchain/cli-and-projects.md`, section 8.1). `<out>` names it in this chapter.
- **Check folder.** The folder `.canoa/check/ts/` that plain `canoa check` writes for the TypeScript stage (`../language/interop.md`, section 12.2).
- **Layout.** One of the four ways the files of one build unit are named and found: the Vite layout (in memory, served by the Vite plugin), the Bun layout (in memory, served by `canoa/bun`), the disk layout (files in `<out>`), and the check layout (files in the check folder, `EmitOptions::check_layout`). The printed text of a module differs between layouts only in the import specifiers (section 3.2).
- **Server platform.** The value `node`, `bun` or `deno` of `targets.ts.platform` (PRJ1). The platform `browser` is not a server platform.
- **Scratch local, temporary, made name.** As in `../toolchain/ir.md`, sections 9 and 12.5. The printer keeps every number of a made name.
- **Simple.** As in `../toolchain/ir.md`, section 9.1: a literal, or a read of a local with no step.
- **Type text.** The parts of a generated file that only `tsc` reads: section 15.1 lists them. The JavaScript flavour replaces them by spaces.
- **Verified.** Compiled and run as section 19 says.

The chapter covers stage [0.1]. TypeScript is the first target (ROAD): every program of the conformance suite runs on it in [0.1].

## 2. Toolchain and settings

### 2.1 The language version

Generated code and the runtime use ECMAScript 2025 (TGT2). They use only erasable TypeScript syntax: type annotations, type declarations, `import type`, `export type`, `as`, `satisfies`, the non-null `!` and the `?` of an optional parameter. A file with its type text replaced by spaces is a valid ECMAScript 2025 module (section 15.1).

### 2.2 The floors

| Engine | Floor | Status in this chapter |
| --- | --- | --- |
| Node | 24 (TGT2) | verified with Node 26.14.0 and with Node 24.22.1 (the floor), which strip types themselves: the shared sample prints the same four lines on both, through a pipe and into a file, with status 0 and nothing on standard error (section 19.4) |
| Bun | 1.4 (TGT2) | verified with Bun 1.4 |
| Deno | a version that runs ES2025 (TGT2) | not verified here |
| browsers | a browser that runs ES2025 (TGT2) | not verified here; the browser part of the runtime was compiled, not run |
| `tsc` | the oldest and the newest supported version (TEST3, TOOL9) | verified with 6.0.3 and 7.0.2 |

The server runtime needs `process.getBuiltinModule` (Node 22.3 and later, Bun 1.4), `Atomics.wait` on the main thread, and `SharedArrayBuffer` (section 12.3). These hold on Node 24 and Bun 1.4.

### 2.3 The settings that generated code must pass

Every generated file, the runtime and the project files compile with no error and no warning under these settings (TGT1, TEST3). The check folder of `canoa check` does not use this file: its `tsconfig.json` extends the project's own `tsconfig.json`, or holds the options of TEST3 when the package has none (`../language/interop.md`, section 12.2, folder rule 3). This is the `tsconfig.json` of the conformance runner, in full:

```json
{
  "compilerOptions": {
    "target": "es2025",
    "lib": ["es2025"],
    "module": "nodenext",
    "moduleResolution": "nodenext",
    "types": [],
    "noEmit": true,
    "declaration": true,
    "allowImportingTsExtensions": true,
    "strict": true,
    "noUncheckedIndexedAccess": true,
    "exactOptionalPropertyTypes": true,
    "erasableSyntaxOnly": true,
    "verbatimModuleSyntax": true,
    "isolatedDeclarations": true,
    "noImplicitOverride": true,
    "noPropertyAccessFromIndexSignature": true,
    "noImplicitReturns": true,
    "noFallthroughCasesInSwitch": true,
    "noUnusedLocals": true,
    "noUnusedParameters": true
  }
}
```

1. The twelve flags from `strict` to `noUnusedParameters` are the flags of TEST3.
2. `declaration` is on because `isolatedDeclarations` needs it: without it `tsc` 7.0.2 gives error TS5069 (verified). `noEmit` keeps the check from writing files.
3. `lib` is `es2025` alone. The runtime reaches the host through a typed view of `globalThis` (section 12.2), so it needs neither `@types/node` nor the DOM library. A project may add them; generated code compiles with them too. (CD-ts-1)
4. `types` is `[]`, so no package of `node_modules/@types` changes the check.
5. With files on disk, a project that runs `tsc` itself needs `allowImportingTsExtensions` (with `noEmit`) or `rewriteRelativeImportExtensions`, because generated imports end in `.ts` (TGT2).

### 2.4 What generated code never uses

The printer and the runtime never write these forms (TGT2, ERR4, MOD8). (CD-ts-2)

| Form | Why |
| --- | --- |
| `enum`, `namespace`, `module`, parameter properties, decorators, `<T>x` casts, `import x = require()`, `export =` | not erasable (TGT2) |
| a class, `#private`, `instanceof` on a type of the runtime | two copies of a module must work together (TGT2) |
| `any`, `// @ts-ignore`, `// @ts-expect-error`, `// @ts-nocheck` | the check must see every type (TEST3) |
| `switch` | a `match` prints as an `if` chain (section 7.5), so a user `break` never meets a `switch` |
| `var`, `with`, `eval`, `arguments`, `this`, `for...in`, `delete` | not needed; `this` and `arguments` would change meaning inside lambdas |
| `==` and `!=` | a test is `===` or `!==`; the only exceptions are the tests of absence `== null` and `!= null` on a foreign value (section 16, rule 2) and on a value that comes from native code at the boundary (section 5.10) |
| `export default`, `export *` | every name is exported by its name (section 3.6); a user name `default` is the export name `default` of the name table (section 3.4), never an `export default` declaration |
| a top-level expression that names an import, top-level `await` | import cycles stay safe (MOD8, VAL8) |
| a getter, a setter, a `Proxy`, a change of a global or of a prototype | a value is plain data |
| a shared helper function for a check | checks are inline (TGT2) |

## 3. Files, paths and names

### 3.1 A module and its file

One Canoa module is one ES module, and one generated file (MOD5). The path of the generated file in the output folder is the injective function of `../toolchain/cli-and-projects.md`, section 8.2:

| Module | Path in the output folder | Sample |
| --- | --- | --- |
| a module of the root package | its workspace path with `.ts` added | `src/todos.cn` gives `src/todos.cn.ts` |
| a module of a dependency package `<name>` | `cn_deps/<name>/` and its path in that package with `.ts` added | `../shared/src/todo.cn` gives `cn_deps/shared/src/todo.cn.ts` |
| the runtime | `cn_rt.ts` | `cn_rt.ts` |
| the test entry (with `EmitOptions::tests`) | `cn_test.ts` | `cn_test.ts` |

1. The output folder is the folder of `../toolchain/cli-and-projects.md`, section 8.1. On a server platform with no `out` it is the package folder, so `src/todos.cn.ts` stands next to `src/todos.cn`, and `cn_rt.ts` and `cn_deps/` stand in the package folder (PRJ2).
2. The platform `browser` has no output folder by default: the Vite plugin and the Bun loader serve the same paths from memory (`../toolchain/npm-and-vite.md`, section 6.10).
3. The check folder and the scratch host of `canoa run` and `canoa test` use the same paths below their root (`.canoa/check/ts/`, `.canoa/test/ts/out/`).
4. A dependency has the same place in every layout: `cn_deps/<name>/<path in the package>.ts` below the root of the layout. So the disk layout and the check layout differ only in their root. (CD-ts-3)

### 3.2 Import specifiers

A generated file names another generated file by a relative specifier, and the runtime by a fixed specifier. (TGT2; FFI8; lead decision L12)

| Layout | Another module | The runtime |
| --- | --- | --- |
| Vite | `./todo.cn`, `../../shared/src/todo.cn` (the id without `.ts`) | `virtual:canoa/runtime` |
| Bun loader `canoa/bun` | as Vite | `virtual:canoa/runtime` |
| declaration mirror (FFI8) | the relative path to the mirror file of that module, with `.d.cn.ts` replaced by `.cn`: `./todo.cn`, `../cn_deps/shared/src/todo.cn` from `.canoa/types/src/` (`../toolchain/npm-and-vite.md`, section 8.2, rule 5) | the relative path to `.canoa/types/cn_rt.d.ts` with `.d.ts` replaced by `.js`: `../cn_rt.js` from `.canoa/types/src/` (section 15.4) |
| disk | `./todo.cn.ts`, `../cn_deps/shared/src/todo.cn.ts` | the relative path to `<out>/cn_rt.ts`: `../cn_rt.ts` from `src/todos.cn.ts` |
| check (`EmitOptions::check_layout`) | as disk | as disk: `../cn_rt.ts` from `src/todos.cn.ts` |

The printer computes a relative specifier by this algorithm (CD-ts-4):

1. Take the path `F` of the importing file and the path `T` of the imported file in the layout, both relative to the root of the layout. Steps 5 and 6 give these paths for the mirror and for the Vite and Bun layouts.
2. Drop the longest common run of whole folder names from the front of the folder of `F` and of `T`.
3. Write `../` once for each folder of `F` that is left, then the folders of `T` that are left, then the file name of `T`.
4. When no `../` was written, put `./` in front.
5. In the Vite layout and the Bun layout, drop the final `.ts` of a generated module file `<name>.cn.ts`. In the mirror, the root is the package folder, `F` is the mirror file of the importing module, and `T` of an imported module is its mirror file `<name>.d.cn.ts`, written as `<name>.cn`. The host file `<src>/host.ts` keeps its `.ts` in every layout (`../language/interop.md`, section 3.2), and a `ts:` specifier keeps its written file name.
6. In the Vite and Bun layouts, `F` and `T` are workspace paths (a generated module stands at the workspace path of its source with `.ts` added). The one exception is the host file seen from a module of a dependency package: in these two layouts its specifier is the fixed id `virtual:canoa/host`, which the Vite plugin and the Bun loader resolve to `<src>/host.ts` of the root package (`../toolchain/npm-and-vite.md`, sections 6.3 and 7). So no specifier depends on a folder name outside the workspace paths (TOOL12).

A foreign import `ts:./x` or `ts:../x` is relative to the folder of the Canoa source file (`../language/interop.md`, section 5.1, rule 4). The printer writes it as the relative path from the generated file to the same file, by the steps above, with `T` the path of `x` relative to the root of the layout. On disk the generated file stands next to its source, so the specifier is the written one. With an `out` folder (`dist`) the hand-written file stays at its place and is not copied, so the path leaves the folder: `../../src/lib.ts` from `dist/src/main.cn.ts` (`EmitOptions::root` holds the path from `out` to the folder of `canoa.json`). In the check folder the root is `.canoa/check/ts/`. A hand-written file under the source folder has its copy there at the same relative path (`../language/interop.md`, section 12.2, folder rules 2 and 5), so `T` is the path of the copy and the specifier is again the written one (`./host.ts` from `.canoa/check/ts/src/todos.cn.ts`). For a file with no copy (a file outside the source folder, or a file with an extension that folder rule 2 does not name), `T` is its path relative to the package folder. The specifier is again the written one, and `tsc` reaches the file through the `rootDirs` of the check folder (`../language/interop.md`, section 12.2, folder rule 3). Verified with `tsc` 7.0.2 and 6.0.3: from `.canoa/check/ts/src/todos.cn.ts`, `./host.ts` resolves to the copy and `../lib/x.ts` to `lib/x.ts` of the package folder. (CD-ts-5)

The host file `<src>/host.ts` of host-form `extern fn`s is imported in the same way, except as step 6 says (`../language/interop.md`, section 3.2).

Each layout has one form of specifier (TGT2, **Imports**). The disk and check layouts write the extension `.ts` of a generated module file `<name>.cn.ts`. The Vite layout, the Bun layout and the mirror leave it out (step 5). The runtime has the fixed specifier of the table in each layout. The scratch host of `canoa run` and `canoa test` and the native project of the conformance runner use the disk form (`../toolchain/cli-and-projects.md`, section 11.2; `../toolchain/testing.md`, section 6.3). No key of `canoa.json` and no flag chooses the form. (CD-ts-4)

### 3.3 The header line and the files of step 7

1. Every generated file starts with the header line of PRJ6: `// Generated by canoa from <source path>. Do not edit.`, where `<source path>` is the workspace path of the source (`src/shapes.cn`). The runtime and the test entry name `canoa.json` (`../toolchain/cli-and-projects.md`, section 8.3).
2. The project files of step 7 (PRJ7) are, for TypeScript:

| File | Content | Section |
| --- | --- | --- |
| `cn_rt.ts` | the runtime | 12 |
| `cn_test.ts` | the test entry, only with `EmitOptions::tests` | 11.7 |
| `.canoa/types/<path>.d.cn.ts`, `.canoa/types/cn_rt.d.ts`, `.canoa/tsconfig.json` | the declaration mirror of each module and of the runtime, and its settings (FFI8) | 15.4 |
| `.canoa/api/ts.txt` | the recorded API of the build unit (MOD2, ID3) | 15.5 |

3. TypeScript has no module tree file and no declaration file for inline records: an inline record type is an object type in place (section 4).
4. A file is written only when its bytes change, and every output folder has its `.canoa-manifest.json` (PRJ6; `../toolchain/cli-and-projects.md`, sections 8.4 and 8.5).

### 3.4 Names

The TypeScript name of a Canoa name (MOD5; `../toolchain/ir.md`, section 12.5):

| Name | TypeScript name |
| --- | --- |
| a user name of a type, function, field, variable, parameter or variant | the name itself, by the name table below |
| a method `m` of a type `T` | `T_m`, where each `_` inside `T` or `m` is written `_0` (CD-ts-6) |
| a made name of `../toolchain/ir.md`, section 12.5 | its canonical spelling, with its number: `cn_t3`, `cn_l1`, `cn_copy_Item`, `cn_show_4`, `cn_default_greet_1`, `cn_holder_take`, `cn_get_total`, `cn_set_counter`, `cn_p0_copy`, `cn_main`, `cn_check`, `cn_b_shift`, `cn_x_readSetting`, `cn_in1` (CD-ts-7) |
| a name that a printed form adds in its own scope | one of `cn_v`, `cn_o`, `cn_e`, `cn_k`, `cn_a`, `cn_a<i>`, `cn_f<i>`, `CnV` (`../toolchain/ir.md`, section 12.5); this chapter uses `cn_v` for the subject of a `match` statement (section 7.5) and for the value of an entry conversion, `cn_e` for the caught value of `cn_main`, of a native entry and of the ERR5 catch (sections 5.7 and 5.10), `cn_a<i>` for the parameters of a boundary wrapper (section 5.10); it adds `cn_n`, the name argument of the access function of a pattern cell (section 5.6), and `cn_e<d>` and `cn_k<d>`, the loop variables of the entry checks (section 5.10). All of them carry the reserved prefix (ID3), so they meet no user name |

Visibility (MOD2):

| Canoa | TypeScript |
| --- | --- |
| private | no `export`; removed when nothing uses it (TGT7, row 22) |
| `export` | `export` |
| `public` | `export`, the native entry and the body `cn_b_<name>` of `../language/interop.md`, section 10.1, the declaration mirror and the recorded API |

A method has the visibility of its type (SYN12: a function in an `impl` is visible wherever its type is visible).

**The name table.** A user name that is in the table below is written `cn_<name>` in its declaration and at each use in the module. When the declaration is exported, the module adds one line `export { cn_<name> as <name> };`, or `export type { cn_<name> as <name> };` for a type. Another generated module imports it as `import { <name> as cn_<name> }` (MOD5; issue 33). (CD-ts-8)

| Group | Names |
| --- | --- |
| reserved words of ECMAScript 2025 in a module | `await`, `break`, `case`, `catch`, `class`, `const`, `continue`, `debugger`, `default`, `delete`, `do`, `else`, `enum`, `export`, `extends`, `false`, `finally`, `for`, `function`, `if`, `implements`, `import`, `in`, `instanceof`, `interface`, `let`, `new`, `null`, `package`, `private`, `protected`, `public`, `return`, `static`, `super`, `switch`, `this`, `throw`, `true`, `try`, `typeof`, `var`, `void`, `while`, `with`, `yield` |
| names that strict code cannot bind | `arguments`, `eval` |
| TypeScript type keywords (for a type name) | `any`, `bigint`, `boolean`, `never`, `number`, `object`, `string`, `symbol`, `undefined`, `unknown`, `void`, `type`, `as`, `satisfies`, `keyof`, `infer`, `is`, `asserts`, `unique` |
| TypeScript library types that generated code names (for a type name) | `Extract` (section 5.2), `ReadonlyMap` and `ReadonlySet` (section 4, rule 2) |
| globals that generated code and the runtime name | `Array`, `Atomics`, `BigInt`, `Date`, `Error`, `Infinity`, `Int32Array`, `JSON`, `Map`, `Math`, `NaN`, `Number`, `Object`, `Promise`, `RangeError`, `Reflect`, `Set`, `SharedArrayBuffer`, `String`, `Symbol`, `TextDecoder`, `TextEncoder`, `Uint8Array`, `globalThis`, `undefined` |

1. A Canoa keyword cannot be a user name, so the table lists only names that Canoa allows.
2. A field name, a payload field name and a variant name are never in the table: they are property names or string values, and TypeScript allows every word there. A field `__proto__` is written as the computed key `["__proto__"]` in every object literal, the copy functions included, so it makes an own property (R1-033). A read `x.__proto__` then reads that own property.
3. The prefix `cn_` is reserved (ID3), so `cn_<name>` meets no user name and no made name of section 12.5.

### 3.5 Imports and re-exports

1. **Kinds.** Each imported name is a value name or a type-only name (TGT2). A foreign name has the kind of FFI4. Any other name is type-only when the file writes it only in type text (section 15.1); otherwise it is a value name.
2. **Lines.** For each specifier the file has at most one `import { ... } from "<spec>";` with its value names and at most one `import type { ... } from "<spec>";` with its type-only names. No name carries the mark `type` inside braces. The names inside the braces are sorted by the UTF-16 code units of the imported name, the name before `as` (`delete as cn_delete` sorts as `delete`). (TGT2; CD-ts-9)
3. **Order.** The runtime import comes first (the value line, then the type line). The imports of other generated modules follow in the order of `FileIr::imports` (`../toolchain/ir.md`, section 11.3, step 12). Then come the foreign imports of FFI4 in the order of `FileIr::foreign_imports`, in the forms of `../language/interop.md`, sections 5.1 to 5.3 (a default import and a name-space import keep their own forms). The import of the host file `<src>/host.ts` comes last. For each specifier the value line comes before the type line. (CD-ts-9)
4. **Re-exports.** A re-export prints `export { a, b } from "<spec>";` and `export type { T } from "<spec>";`, in the file and in the mirror. The specifier names the declaring module (`./m.cn` in the Vite and Bun layouts and in the mirror, `./m.cn.ts` on disk); a re-export of a host-form `extern fn` also names its declaring module, which exports it by its Canoa name (section 5.7, rule 9). A re-export never renames and has no `as` (lead decisions L5 and L9). A name of the name table (section 3.4) is re-exported by its export name, `export { delete } from "./m.cn.ts";`, which is valid because a re-export makes no local binding (verified with `tsc` 7.0.2 and 6.0.3 on Bun and Node, section 19.5).
5. **The exact import set.** The printer writes the name of a declaration of another module, or of the runtime, at exactly these places. The import set of `../toolchain/ir.md`, section 11.3, step 12 (V17) holds a name exactly when one of these places holds it:
   1. a call or a value use of a function, an `extern fn` or a method (`Type_m`); for a `public` function the name is its body `cn_b_<name>` (section 5.10), for a host-form `extern fn` with `Result<T, Error>` its wrapper `cn_x_<name>` (section 5.7, rule 7), and for any other host-form `extern fn` the host function, which comes from the host file and not from the declaring module (section 5.7, rule 9);
   2. a read of a top-level `const` or a plain `let` (a live binding);
   3. a call of an access function `cn_get_<x>` or a write function `cn_set_<x>` (section 11.4);
   4. a type name in type text: annotations, type arguments, the head of a function, a `satisfies` line, a holder type;
   5. a hidden argument: a derived function `cn_<kind>_<T>` of a type of another module, or a default function `cn_default_...` that `legalize` placed at a call (section 7.7);
   6. a re-export;
   7. a runtime name that a printed form of this chapter writes (sections 7 to 13).
   A JSON item of a type of another module is never imported: each module writes its own copy (TOOL2; section 6.1, rule 3). A variant value and a record literal of a type of another module name no value: only their type annotations name the type.

### 3.6 The order of a generated file

1. The header line.
2. The imports of section 3.5.
3. The re-exports.
4. The top-level raw blocks of the module, in source order (`../language/interop.md`, section 4.2).
5. The items of `FileIr::items` in IR order: the items of the source with the items made for them, then the structural derived items in the order of their numbers, then the JSON items of named types of other modules, then the `cn_from<n>` conversion functions, then the `cn_in<n>` check functions (`../toolchain/ir.md`, section 8.2). A `public` function is its native entry followed by its body `cn_b_<name>` (section 5.10); a host-form `extern fn` with `Result<T, Error>` is its wrapper `cn_x_<name>` (section 5.7, rule 7); a holder type follows its function (section 9.4).
6. The function `cn_check` with the check lines, when the module has a host-form `extern fn` (section 5.7).
7. The export lines of section 3.4 for names of the name table, and the line `export { cn_x_<name> as <name> };` of each `export` or `public` host-form `extern fn` with `Result<T, Error>` (section 5.7, rule 7), in the order of their declarations in `FileIr::items`.

Part 1 follows PRJ6, part 4 `../language/interop.md`, section 4.2, and part 5 `../toolchain/ir.md`, section 8.2; part 2 is section 3.5. The places of the re-exports, of `cn_check` and of the export lines are this chapter's choice: each one is a fixed place that does not depend on the items. (CD-ts-58)

Each item and each line group is separated by one empty line. Before each top-level item stands its position comment `// <source path>:<line>` (TOOL11; `../toolchain/architecture.md`, section 14.2). A made item takes the line of the start of its origin, the span of its `Origin::Made` (`../toolchain/ir.md`, section 4.1, rule 6): a derived item of a named type the line of the type; a structural derived item the line of the node that first needed it, so the type for an item that a derived item of a named type needs (`cn_copy_1` of the shared sample: line 7) and the call for one that a function body needs (`cn_show_8`: line 79, the line of `print(byTag)`); a JSON item of a named type of another module the line of the node that first needed it (`json.encode(x)` or `json.decode<T>(text)`), and so do the structural items that it needs first; `cn_from<n>` the line of the first conversion to its type; `cn_main` the line of `main`; `cn_check` the line of the first host-form `extern fn`. The text of one `State` item (the value variable, the state variable `cn_cell_<x>`, the access function and the write function, section 11.4) is one group after one comment, with no empty line inside it. The native entry and the body of a `public` function, a wrapper `cn_x_<name>` and a holder type are items of their own, each with its comment and the line of its function. (CD-ts-10)

**Parentheses.** The tables of this chapter and of `../language/numbers-and-text.md` write an expression form in parentheses, so that the form stands alone: `(items[0] ?? cn_indexTrap())`. The printer writes a pair of parentheses around a printed expression exactly where the text without that pair parses as another expression, or not at all. The grammar is that of ECMAScript 2025 with the TypeScript operators `as` and `satisfies`, which `tsc` parses with the precedence of `<` (measured: `n < 2 as boolean` is `(n < 2) as boolean`). A pair is needed, for example, around an operand that binds less tightly than its operator (`(a[i] ?? cn_indexTrap()) === b`, `cn_t1 !== (cn_t1 | 0)`), around the right operand of a left-associative operator of the same precedence (`a - (b - c)`), around a unary operand on the left of `**` (`(-a) ** b`), around a unary `-` under a unary `-` (`-(-a)`, because `--` is another token), around a sequence expression that is an argument, an element, a field value, an initializer or an operand (`byTag.set(tag, (cn_t1 = ..., cn_t1))`), around a `??` next to `||` or `&&`, around an arrow, a conditional, an assignment, an `await` or an `as` that is a callee or the object of a member access (`(e as Extract<Shape, { kind: "Circle" }>).radius`), and around an object literal at the start of an expression statement or as the body of an arrow. No pair is written where the text parses the same without it: `rename(items[0] ?? cn_indexTrap(), "wheel");`, `return b.kind === "Circle" && x1 === b.radius;`, the whole condition of `if` and `while` (CD-ts-45), and a sequence expression that is a whole expression statement, a `return` value, an index inside `[ ]` or a hole of a template. One pair always stays: the parentheses around the text of an inline `extern` (`return (text);`, `const cn_v = (text);`, `value: (text)`), because TGT2 and FFI2 fix them and the printer does not parse foreign text. The IR has no node for parentheses (`ExprKind`, `../toolchain/ir.md`, section 4.8), so the parentheses of the source never reach the printer. The fixed text of the runtime (section 12) is not printed by this rule. Checked: each of the 7 pairs of parentheses in the printed module of section 19.2 is needed by this rule, and no needed pair is missing (a script removed each pair and parsed the text again with the parser of TypeScript 6.0.3); a sequence expression as a `return` value and as an index without a pair passes `tsc` 7.0.2 and 6.0.3 and runs on Bun 1.4.5, Node 26.14.0 and Node 24.22.1. (CD-ts-54)

Indentation is two spaces. Each statement ends with `;`. Strings use double quotes. A line is never broken inside an expression, with one exception: an array literal or a record literal whose source text spans more than one line (its `Origin::Source` span holds a line start of `FileIr::source`) puts each element or field on its own line, one level deeper, each followed by `,`, and its closing `]` or `}` on its own line at the level where the literal started; its elements keep the rule. A union type of an enum puts each variant on its own line, and a record type of the source puts each field on its own line (section 4, rule 4). (CD-ts-11)

### 3.7 The name space of a conformance case

With `EmitOptions::namespace` set (TEST1; `../toolchain/testing.md`, section 6.3), every file of the case stands under `cases/<id>/`, including its host files and the modules of its `ts:./` imports. Every import of the runtime names `cn_rt.ts` at the root of the native project by a relative path. The conformance build writes a runtime with every item (CD-ts-40), so all the cases share one text; it depends only on the platform (CD-ts-39), which the runner fixes to `node`.

## 4. Type mapping

Every Canoa type has one TypeScript type (FFI9; TGT2). The printer writes the type of the table in each annotation of section 7.1.

| Canoa type | TypeScript type | Values |
| --- | --- | --- |
| `int` | `number` | a whole number in `[-(2^53 - 1), 2^53 - 1]`, never `-0` (NUM1) |
| `float` | `number` | a binary64 value |
| `i8`, `i16`, `i32`, `u8`, `u16`, `u32` | `number` | a whole number in the range of the type (NUM3) |
| `i64`, `u64` | `bigint` | a value in the range of the type (NUM3) |
| `f32` | `number` | a value that `Math.fround` keeps (NUM3) |
| `bool` | `boolean` | |
| `char` | `number` | the code of a Unicode scalar value (STR2) |
| `string` | `string` | UTF-16 code units; a Canoa string is always well formed (STR1) |
| `Bytes` | `Uint8Array` | a new array for each value; never changed in place (`Bytes` is shared, VAL3) |
| `T?` | `T \| undefined` | one `undefined` for `null` (TGT2, rule 1); a list member of TYP4 is the native union, so `int??` and `T?` with `T = int?` are `number \| undefined` (R3-001) |
| `T[]` | `T[]` | a native array |
| `Map<K, V>` | `Map<K, V>` | a native map; keys are hashable simple types (TYP5), so native key equality is Canoa equality |
| `Set<T>` | `Set<T>` | a native set |
| `[A, B]` | `readonly [A, B]` | a native array of fixed length |
| a named record `R` | `R`, declared `export type R = { f: T; ... }` | an object with every field of the type, in type order (TGT2) |
| an optional field `f?: T` | `f: T \| undefined`; `f?: T \| undefined` on a `public` type (TGT2) | an absent value is the key with the value `undefined` |
| an inline record `{ x: int, y: int }` | `{ x: number; y: number }`, in place | as a named record |
| an enum without payload | a union of string literal types, one per variant: `"Red" \| "Green"` | the name of the variant |
| an enum with payload | a union of object types, one per variant: `{ readonly kind: "Circle"; radius: number }` | an object whose `kind` is the name of the variant, with the payload fields in order |
| a raw-value enum (SYN5) | a union of the raw values: `"left" \| "right"` or `1 \| 2` | the raw value (SYN5) |
| an alias `type Id = int` | `Id`, declared `export type Id = number` | |
| a type parameter `T` | `T`, with no bound (R3-001) | |
| a generic type `Box<int>` | `Box<number>` | |
| a function type `(x: int) => string` | `(x: number) => string` | a function value; with `&` parameters, the type after row 7 of `legalize` (section 9.4) |
| an async function type `async (x: int) => string` | `(x: number) => Promise<string>` | an `async` function value; `await f(x)` awaits the promise (section 10) |
| `void` | `void` | |
| `never` | `never` | |
| `Task<T>` | `CnTask<T>` | section 10 |
| `Result<T, E>` | `CnResult<T, E>` | `{ kind: "Ok", value }` or `{ kind: "Err", error }` |
| `Error` | `CnError` | `{ name, message }`, never changed (ERR5) |
| `TextWriter` | `CnTextWriter` | `{ s: string; t: string; u: number }` (STR4; section 12.8) |
| `Range` | `CnRange` | `{ first, last, stride }` (section 12.9) |
| `json.Value` | `CnJsonValue` | section 12.10 |
| `json.JsonError` | `CnJsonError` | section 12.10 |
| `http.Headers`, `http.Request`, `http.Response`, `http.HttpError`, `http.HttpErrorKind`, `http.FetchOptions`, `http.ServeOptions` | `CnHeaders`, `CnRequest`, `CnResponse`, `CnHttpError`, `CnHttpErrorKind`, `CnFetchOptions`, `CnServeOptions` | section 12.11 |
| ``extern type X { ts`...` }`` | `X`, declared `type X = <text of the ts entry>;`, with `export type` for an `export` or `public` type (`../language/interop.md`, section 3.10, rule 5; CD-interop-9) | a value of the host (`../language/interop.md`, section 3.10) |
| a foreign value (FFI5a) | the TypeScript type of the foreign expression; the printer writes no annotation for it | section 14 |

1. A prelude or `std` type that is not a TypeScript built-in type is a type of the runtime with the prefix `Cn`, so a user type named `Error` or `Request` never meets it (ID3). (CD-ts-12)
2. Inside the project an array, a map and a set are mutable TypeScript types also where Canoa gives a read-only view. A tuple is always `readonly`. The native entry of a `public` function, the declaration mirror and the recorded API use `readonly T[]`, `ReadonlyMap<K, V>` and `ReadonlySet<T>` for a parameter without `&` (`../language/interop.md`, section 9.2); the native entry passes such a parameter to its body with `as T[]`. (CD-ts-13)
3. A type parameter gets no bound in TypeScript. A constraint of TYP13 becomes hidden parameters (section 5.5).
4. A record type of the source with at least one field puts each field on its own line, and each field line ends with `;`. An enum type with payload puts each variant on its own line, starting with `| `, with the fields of the variant on that line (section 5.2). Every other type is written on one line: an empty record `{}`, a made type (the holder of section 9.4), a type of the runtime, and every type inside a signature. The recorded API collapses each run of white space to one space, so there every type is on one line (`../language/interop.md`, section 10.2).

## 5. Declarations

Each sample gives the Canoa text and the exact printed text. The position comments of section 3.6 are left out of the samples of sections 5 to 11; section 19 shows a complete file with them. The samples of this section, with their callers, were compiled and run (verified; section 19.5).

### 5.1 A record with optional fields and defaults

```canoa
export type Config = {
  host: string = "localhost",
  port: int = 8080,
  debug?: bool,
}
```

```ts
export type Config = {
  host: string;
  port: number;
  debug: boolean | undefined;
};

export function cn_default_Config_host(): string {
  return "localhost";
}

export function cn_default_Config_port(): number {
  return 8080;
}
```

1. Each field with a default has its hidden function `cn_default_<Ty>_<field>` with the visibility of the type, `export` for `public` (`../toolchain/ir.md`, section 10.2.7). A literal of the type in its own module copies a constant default in place; a literal in another module calls the function.
2. The literal `{ port: 9000 }` of type `Config` in its own module prints `{ host: "localhost", port: 9000, debug: undefined }`; in another module it prints `{ host: cn_default_Config_host(), port: 9000, debug: undefined }`.
3. On a `public` type the optional field is `debug?: boolean | undefined` (TGT2).

### 5.2 Enums

```canoa
export enum Color { Red, Green, Blue }

export enum Align: string {
  Left = "left",
  Right = "right",
}

export enum Shape {
  Circle(radius: float),
  Rect(width: float, height: float),
  Empty,
}
```

```ts
export type Color = "Red" | "Green" | "Blue";

export type Align = "left" | "right";

export type Shape =
  | { readonly kind: "Circle"; radius: number }
  | { readonly kind: "Rect"; width: number; height: number }
  | { readonly kind: "Empty" };
```

| Canoa | Printed |
| --- | --- |
| `Color.Green`, `.Green` | `"Green"` |
| `Align.Right` | `"right"` |
| `align.raw` | `align` |
| `Align.all` | `(["left", "right"] as Align[])`, a new array each time |
| `Align.from(r)` with `r` simple | `(r === "left" \|\| r === "right" ? r : undefined)` |
| `Shape.Circle(2.0)`, `.Circle(2.0)` | `{ kind: "Circle", radius: 2 }` |
| `.Empty` of `Shape` | `{ kind: "Empty" }` |
| `s is .Circle` | `(s.kind === "Circle")` |
| `c is .Red` | `(c === "Red")` |

1. A variant of an enum with payload is a new object literal each time. The `kind` field comes first, then the payload fields in order.
2. A payload field read inside a branch that narrows the value prints `s.radius`: the IR places each payload step where the value is narrowed (`../toolchain/ir.md`, section 4.8, rule 1), and `tsc` narrows the same reference. `tsc` narrows a local or a parameter, followed by field reads and tuple element reads with a literal index: `item.shape.radius`, `pair[0].radius` (verified). For any other narrowed value `e`, the printer writes `(e as Extract<Shape, { kind: "Circle" }>).radius`. (CD-ts-14)
3. `Align.from(r)` with an `r` that is not simple first stores `r` in its scratch local (`../toolchain/ir.md`, section 11.4, row 20).

### 5.3 An alias and a generic type

```canoa
export type Id = int

export type Box<T> = { value: T }
```

```ts
export type Id = number;

export type Box<T> = {
  value: T;
};

export function cn_copy_Box<T>(x: Box<T>, cn_p0_copy: (v: T) => T): Box<T> {
  return { value: cn_p0_copy(x.value) };
}
```

A derived item of a generic type has the type parameters of the type and one hidden parameter for each derived function that its body calls on a type parameter (`../toolchain/ir.md`, section 8.5). `Box` is owned, so it has a copy item; its other derived items exist only when they are used, because `Box<T>` is `Equatable` or `Display` only when `T` is (section 6.1).

A type parameter of a record or an enum that no field type names is written with the prefix `_`: the head of `type Tag<T> = { name: string }` is `type Tag<_T> = {`. `noUnusedParameters` of section 2.3 rejects the name `T` there (TS6133 or TS6196 with both compilers of section 2.2) and accepts `_T`. A use of the type is unchanged (`Tag<User>`), and a type parameter that a field type names only as the argument of another type (`type Ref<T> = { tag: Tag<T> }`) keeps its name. Both are phantom type parameters (`rust.md`, section 5.1, point 5): a value holds no data of them, so a derived item takes no hidden function for them (`../toolchain/ir.md`, section 8.5, rule 1).

### 5.4 An `impl`

```canoa
export type Counter = { count: int }

impl Counter {
  fn new(): Counter {
    return { count: 0 }
  }
  fn value(self): int {
    return self.count
  }
  fn bump(&self) {
    self.count += 1
  }
}
```

```ts
export type Counter = {
  count: number;
};

export function Counter_new(): Counter {
  return { count: 0 };
}

export function Counter_value(self: Counter): number {
  return self.count;
}

export function Counter_bump(self: Counter): void {
  let cn_t1: number = 0;
  self.count = (cn_t1 = self.count + 1, cn_t1 !== (cn_t1 | 0) && (cn_t1 > 9007199254740991 || cn_t1 < -9007199254740991) && cn_overflowTrap(), cn_t1);
}
```

1. A static function `T.f()`, a method `x.f()` and an `&self` method print as the function `T_f` (TGT2). The receiver is the first parameter `self`. `Counter.new()` prints `Counter_new()`, and `c.bump()` prints `Counter_bump(c)`.
2. `&self` on a record is the object itself (`MutRepr::Native`, section 9.4). On a type whose `&` is stored back (a number, a string, an enum, a tuple), the method returns the new value and the call stores it: `n = Level_raise(n);` (section 9.4).

### 5.5 A generic function with constraints (TYP13)

```canoa
export fn maxOf<T extends Comparable>(xs: T[]): T? {
  let best: T? = null
  for (const x of xs) {
    if (best == null || compare(x, best!) > 0) {
      best = x
    }
  }
  return best
}
```

```ts
export function maxOf<T>(xs: T[], cn_p0_copy: (v: T) => T, _cn_p0_eq: (a: T, b: T) => boolean, cn_p0_cmp: (a: T, b: T) => number): T | undefined {
  let best: T | undefined = undefined;
  for (const x of xs) {
    if (best === undefined || cn_p0_cmp(x, best!) > 0) {
      best = cn_p0_copy(x);
    }
  }
  return best;
}
```

1. The hidden parameters follow the written ones: the copy functions of the type parameters first, then the constraint functions, each group in the order of the type parameters, and for one type parameter in the order of its constraints (TYP13; `../language/interop.md`, section 9.2, note 4).
2. The names and TypeScript types of the hidden parameters of the type parameter at position `i` (CD-ts-15):

| Kind | Name | TypeScript type | Present when |
| --- | --- | --- | --- |
| copy | `cn_p<i>_copy` | `(v: T) => T` | the fact "needs the copy function" holds (VAL; CD-ownership-11), and always for a `public` function, an `extern fn` and a generic function used as a value |
| equality | `cn_p<i>_eq` | `(a: T, b: T) => boolean` | a constraint names `Equatable`, or `Hashable` or `Comparable`, which imply it (TYP7) |
| order | `cn_p<i>_cmp` | `(a: T, b: T) => number` | a constraint names `Comparable` |
| text at the top level | `cn_p<i>_show` | `(v: T) => string` | a constraint names `Display` |
| inner text | `cn_p<i>_inner` | `(v: T) => string` | a constraint names `Display` |
| codec | `cn_p<i>_jsonw`, then `cn_p<i>_jsonr` | `(w: CnJsonWriter, v: T) => void`, `(r: CnJsonReader) => T` | a constraint names `Json` |

3. `best == null` on a `T?` whose `T` cannot be bound to an optional type (here `T` is `Comparable`, and no optional type is) prints the native test `best === undefined` (R4-001). On a `T?` whose `T` can be optional the IR holds no such test (section 16, rule 4).
4. The caller passes the derived function of each type argument, or its own hidden parameter for a type parameter. A type argument with no derived item passes a function of the runtime (section 12.8):

| Type argument | copy | equality | order | text | inner text | codec |
| --- | --- | --- | --- | --- | --- | --- |
| `int`, `i8` to `u32` | `cn_id` | `cn_eqPlain` | `cn_cmpNumber` | `cn_showPlain` | `cn_showPlain` | `cn_jsonw_int`, `cn_jsonr_int` (`cn_jsonw_i8`, `cn_jsonr_i8` and the like) |
| `char` | `cn_id` | `cn_eqPlain` | `cn_cmpNumber` | `cn_showChar` | `cn_quoteChar` | `cn_jsonw_char`, `cn_jsonr_char` |
| `float`, `f32` | `cn_id` | `cn_eqPlain` | `cn_floatCompare` | `cn_showPlain` | `cn_showPlain` | `cn_jsonw_float`, `cn_jsonr_float`; `cn_jsonw_f32`, `cn_jsonr_f32` |
| `i64`, `u64` | `cn_id` | `cn_eqPlain` | `cn_cmpBig` | `cn_showPlain` | `cn_showPlain` | `cn_jsonw_i64`, `cn_jsonr_i64`; `cn_jsonw_u64`, `cn_jsonr_u64` |
| `bool` | `cn_id` | `cn_eqPlain` | `cn_cmpBool` | `cn_showPlain` | `cn_showPlain` | `cn_jsonw_bool`, `cn_jsonr_bool` |
| `string` | `cn_id` | `cn_eqPlain` | `cn_strCompare` | `cn_id` | `cn_quote` | `cn_jsonw_string`, `cn_jsonr_string` |
| a shared or plain type with derived items | `cn_id` | its item | its item | its item | its `cn_inner_<T>` when it has one, else its text item | its items |
| an owned type | its `cn_copy_<T>` | its item | its item | its item | its `cn_inner_<T>` when it has one, else its text item | its items |
| a type of `../toolchain/ir.md`, section 8.1, rule 4 | `cn_id` for a shared type (VAL3), else its runtime copy function | its runtime function | its runtime function | its runtime function | its runtime function | its runtime pair |

   A type argument whose text function is in the runtime (`Error`, `Headers`, `Bytes`; section 6.1, rule 4) passes that function in both text columns. `maxOf<int>([3, 9, 4])` prints `maxOf<number>([3, 9, 4], cn_id, cn_eqPlain, cn_cmpNumber)`. (CD-ts-16) The inner text function of `string` is `cn_quote`, so a `string` part of a value of a type parameter is in quotes, as it is outside generic code (STR7).

A type argument whose function has hidden parameters of its own (a generic named type such as `Box<int>`, a `Result`) passes an arrow that passes them (`../toolchain/ir.md`, section 8.5, rule 4): `json.decode<Box<int>>(text)` prints `cn_jsonDecode(text, (cn_v: CnJsonReader): Box<number> => cn_jsonr_Box(cn_v, cn_jsonr_int), false)`. The arrow uses `cn_v` for one parameter, and `cn_a0` and `cn_a1` for two.

### 5.6 Top-level `const` and `let`

```canoa
export const LIMIT = 3
export let counter = 0
let table = makeTable()
const [low, high] = bounds()
```

```ts
export const LIMIT: number = 3;

export let counter: number = 0;
export function cn_set_counter(cn_v: number): void {
  counter = cn_v;
}

let table: string[];
let cn_cell_table: number = 0;
function cn_get_table(): string[] {
  if (cn_cell_table !== 2) {
    if (cn_cell_table === 1) cn_trap("table is used while it is being initialized");
    if (cn_cell_table === 3) cn_trap("initializer of table failed");
    cn_cell_table = 1;
    try {
      table = makeTable();
      cn_cell_table = 2;
    } finally {
      if (cn_cell_table === 1) cn_cell_table = 3;
    }
  }
  return table;
}

let cn_state_low: readonly [number, number];
let cn_cell_cn_state_low: number = 0;
function cn_get_cn_state_low(cn_n: string): readonly [number, number] {
  if (cn_cell_cn_state_low !== 2) {
    if (cn_cell_cn_state_low === 1) cn_trap(cn_n + " is used while it is being initialized");
    if (cn_cell_cn_state_low === 3) cn_trap("initializer of " + cn_n + " failed");
    cn_cell_cn_state_low = 1;
    try {
      cn_state_low = bounds();
      cn_cell_cn_state_low = 2;
    } finally {
      if (cn_cell_cn_state_low === 1) cn_cell_cn_state_low = 3;
    }
  }
  return cn_state_low;
}
```

The rules are section 11.4. In short: a constant initializer (VAL8) gives a plain binding with its literal; any other initializer gives a lazy cell. The value of a lazy cell is held in a private `let` with the user name and no initializer; its state (0 not started, 1 running, 2 done, 3 failed) is held in `cn_cell_<x>`; every use goes through `cn_get_<x>()` (VAL8; `../language/execution.md`, section 4.7). An exported `let` has the write function `cn_set_<x>` (CD-execution-21).

### 5.7 `extern fn`: the host form and the inline form

```canoa
extern fn deviceName(): string

extern fn nowMs(): int {
  ts`Date.now()`
}
```

```ts
import { deviceName } from "./host.ts";

function nowMs(): number {
  const cn_v = (Date.now());
  return Number.isSafeInteger(cn_v) ? cn_v + 0 : cn_convTrap();
}

export function cn_check(): void {
  deviceName satisfies () => string;
}
```

1. The host function lives in `<src>/host.ts` and is imported by its Canoa name with the specifier of section 3.2: a relative path, or `virtual:canoa/host` from a module of a dependency package in the Vite and Bun layouts (`../language/interop.md`, section 3.2).
2. The inline form is a real function. Its body is `return (text);`, or `const cn_v = (text);`, the statements `checks(T, cn_v)` and `return conv(T, cn_v);` when the result type `T` needs the entry conversion of `../language/interop.md`, section 9.4 (FFI2; section 5.10). An `extern async fn` writes `await (text)`, and the function is `async`.
3. The check line of each host-form `extern fn` stands in the one function `cn_check` of the module, in source order (FFI2). A generic host function is checked with a generic function type and its hidden parameters: `first satisfies <T>(xs: readonly T[], cn_p0_copy: (v: T) => T) => T | undefined;`.
4. Every call of an `extern fn` is preceded by the statement `$Flush()` that lowering put there (`../toolchain/ir.md`, section 10.2.6, CD-ir-43), printed `if (cn_outSize !== 0) cn_flush();` (section 11.3). The printer writes it in every module, also in a library and in a module that `cn_main` never reaches: there the buffer is empty, so the statement is one length test (STR7).
5. **The result of a host-form call.** A call of a host-form `extern fn` names the host function itself (`../toolchain/ir.md`, section 10.2.6, CD-ir-43). When its result type `T` needs work by section 5.10 (`conv(T, v)` is not `v`, or `checks(T, v)` is not empty), the call `c` is printed `((cn_v: T'): T => conv(T, cn_v))(c)`, or `((cn_v: T'): T => { <checks(T, cn_v)> return conv(T, cn_v); })(c)` with checks, where `T'` is the native type of `../language/interop.md`, section 9.2. `extern fn count(): int` called as `count() + 1` prints `((cn_v: number): number => Number.isSafeInteger(cn_v) ? cn_v + 0 : cn_convTrap())(count())` as the left operand. A result `T?` with no other work prints `(c ?? undefined)`. The arrow is called in place, so `c` runs once and no temporary is needed; the printer takes `T` from the head of the `Extern` item (`../toolchain/ir.md`, section 12.3). (CD-ts-49)
6. **`extern async fn`** (`../language/interop.md`, section 3.6). The host form checks `loadNote satisfies (id: number) => Promise<string | undefined>;`, and the call `await loadNote(id)` prints `(await loadNote(id) ?? undefined)`, the form of rule 5 with `c` the awaited call. The inline form is `async function loadNote(id: number): Promise<string | undefined> { const cn_v = await (text); return cn_v ?? undefined; }`, on several lines as every function; the text may hold `await`.
7. **`Result<T, Error>`** (ERR5; `../language/interop.md`, section 3.7). The catch is the same in both forms:

   ```ts
   } catch (cn_e) {
     if (cn_isTrap(cn_e) || cn_isLimit(cn_e)) throw cn_e;
     return { kind: "Err", error: cn_error(cn_e) };
   }
   ```

   The caught value is `cn_e` (ERR5): a name that a printed form adds in its own scope carries the reserved prefix (TGT7, ID3). For the **inline form** the `try` holds the body of rule 2 with the `Ok` literal: `return { kind: "Ok", value: (text) };`, or `const cn_v = (text);`, the checks and `return { kind: "Ok", value: conv(T, cn_v) };`. For the **host form** the printer writes the wrapper `cn_x_<name>` at the place of the `extern fn`, with the visibility of the `extern fn` (`export` for `export` and `public`), and every call of the `extern fn` calls the wrapper; the check line names the host function with its native type, `readSetting satisfies (key: string) => string;`. The `try` of the wrapper holds `return { kind: "Ok", value: name(args) };`, or `const cn_v: T' = name(args);`, the checks and `return { kind: "Ok", value: conv(T, cn_v) };` when `T` needs work. With `extern async fn` the wrapper and the inline function are `async`, return `Promise<CnResult<T, CnError>>`, and the call inside the `try` is `await name(args)` or `await (text)`, so that a rejection reaches the catch. (CD-ts-50) An `export` or `public` host-form `extern fn` with `Result<T, Error>` also gets the line `export { cn_x_<name> as <name> };` in part 7 of section 3.6, so a TypeScript file and a re-export find the wrapper by the Canoa name (`../language/interop.md`, section 3.2, rule 6).
8. A host function that throws in an `extern fn` whose result is not `Result<T, Error>` is not caught there: the exception reaches the next boundary or native entry, where it is the trap `foreign exception` (`../language/interop.md`, section 3.7, rule 6).
9. **Other modules.** A module that calls a host-form `extern fn` of another module (an entry `OtherKind::Extern`) imports the host function from the host file itself, with the specifier of section 3.2 from its own generated file: `import { deviceName } from "./host.ts";`. A host-form `extern fn` that is `export` or `public` and has no `Result` is also re-exported by its declaring module with `export { deviceName } from "./host.ts";` after its imports (section 3.6), so that a TypeScript host, the mirror (section 15.4) and the recorded API (section 15.5) find it by its Canoa name; with `Result` the exports are the wrapper of rule 7 and its line `export { cn_x_readSetting as readSetting };` in part 7 of section 3.6, and other modules import the wrapper from the declaring module. An inline `extern fn` is a function of its module, imported as every function. The host file is one module, so both paths give the same function. Verified: an import from the host file and the re-export of the same name in one generated file, and an import from the host file in a second module, pass `tsc` 7.0.2 and 6.0.3 under the settings of section 2.3 and print the same value on Bun 1.4.5, Node 26.14.0 and Node 24.22.1. Checked for ruling R5-041: a third module that re-exports both names, and a TypeScript file that imports them from it, pass `tsc` 7.0.2 and 6.0.3 under the settings of section 2.3 and run on Node 26.14.0, Node 24.22.1 and Bun 1.4.5. (CD-ts-55)

```canoa
extern fn readSetting(key: string): Result<string, Error>

extern fn parseCount(text: string): Result<int, Error> {
  ts`JSON.parse(text) as number`
}
```

```ts
import { readSetting } from "./host.ts";

function cn_x_readSetting(key: string): CnResult<string, CnError> {
  try {
    return { kind: "Ok", value: readSetting(key) };
  } catch (cn_e) {
    if (cn_isTrap(cn_e) || cn_isLimit(cn_e)) throw cn_e;
    return { kind: "Err", error: cn_error(cn_e) };
  }
}

function parseCount(text: string): CnResult<number, CnError> {
  try {
    const cn_v = (JSON.parse(text) as number);
    return { kind: "Ok", value: Number.isSafeInteger(cn_v) ? cn_v + 0 : cn_convTrap() };
  } catch (cn_e) {
    if (cn_isTrap(cn_e) || cn_isLimit(cn_e)) throw cn_e;
    return { kind: "Err", error: cn_error(cn_e) };
  }
}

export function cn_check(): void {
  readSetting satisfies (key: string) => string;
}
```

With a `host.ts` whose `readSetting` throws `new Error("no such key")` for an unknown key, ``match (readSetting("port")) { .Ok(v) => print(v), .Err(e) => print(`failed: ${e.message}`) }`` prints `failed: no such key` (`../language/execution.md`, section 6.5); `parseCount("4x")` gives an `Err` whose `name` is `SyntaxError`, and `parseCount("1.5")` traps with `canoa: trap: conversion out of range`, because a trap passes the catch. Verified (section 19.5).

**An import alias of a host-form extern.** The alias changes the local name, while the resolved item keeps its native name (CD-ts-59):

```canoa
// device.cn
export extern fn deviceName(): string

// use.cn
import { deviceName as name } from "./device"
export fn label(): string { return name() }
```

```ts
// host.ts
export function deviceName(): string { return "device"; }
```

`device.cn.ts` prints `import { deviceName } from "./host.ts";` and `export { deviceName } from "./host.ts";`. `use.cn.ts` prints `import { deviceName as name } from "./host.ts";` and its call is `name()`. A host-form extern with `Result<T, Error>` instead imports its wrapper from the declaring module (rule 9), for example `import { cn_x_readSetting as name } from "./device.cn.ts";`.

### 5.8 A top-level raw block

````canoa
ts```
function clamp01(x: number): number {
  return Math.min(1, Math.max(0, x));
}
```

extern fn opacity(level: float): float { ts`clamp01(level)` }
````

```ts
function clamp01(x: number): number {
  return Math.min(1, Math.max(0, x));
}

function opacity(level: number): number {
  return (clamp01(level));
}
```

The text between the fences is copied byte for byte after the imports and the re-exports, before the generated declarations, in source order (`../language/interop.md`, section 4.2). The printer adds one line end after it when the text does not end with one.

### 5.9 A test

```canoa
test "max" {
  assertEqual(maxOf([3, 9, 4]), 9)
}
```

```ts
export function cn_test_0(): void {
  const cn_t1: number | undefined = maxOf<number>([3, 9, 4], cn_id, cn_eqPlain, cn_cmpNumber);
  const cn_t2: number | undefined = 9;
  if (!(cn_t1 === cn_t2)) {
    cn_failTest(`expected ${cn_t2 ?? "null"}, got ${cn_t1 ?? "null"}`, 2);
    return;
  }
}
```

1. A test is printed only with `EmitOptions::tests`. Its function is `cn_test_<index>`, where `index` is `Test::index`, the position of the test in its file from 0 (`../toolchain/ir.md`, section 4.3), so the printer decides no number; it is exported, because the test entry `cn_test.ts` calls it (section 11.7). A test whose body holds `await` is `async` and returns `Promise<void>`. `cn_test_<index>` is the spelling of the made name `Test { index }` (`../toolchain/ir.md`, section 12.5). (CD-ts-17)
2. `FailTest` prints `cn_failTest(<message>, <line>); return;` (`../toolchain/ir.md`, section 10.2.11): the runtime records the first failure, and the protocol line is written when the body ends (`../language/execution.md`, section 8.4).

### 5.10 The boundary: the entry conversion and the native entry

**The entry conversion** (`../language/interop.md`, section 9.4; FFI9, rule 5) of a value `v` of the Canoa type `T` that comes from native code has two printed parts: `conv(T, v)`, an expression for the top of the value, and `checks(T, v)`, statements for the parts below the top. `v` is a name, so the text may read it more than once. `MIN` and `MAX` are the decimal literals of the range of the type (NUM3).

| `T` | `conv(T, v)` |
| --- | --- |
| `int` | `Number.isSafeInteger(v) ? v + 0 : cn_convTrap()` (`+ 0` turns `-0` into `0`, NUM1) |
| `i8`, `i16`, `i32`, `u8`, `u16`, `u32` | `Number.isInteger(v) && v >= MIN && v <= MAX ? v + 0 : cn_convTrap()` |
| `i64`, `u64` | `BigInt.asIntN(64, v) === v ? v : cn_convTrap()`; `asUintN` for `u64` |
| `f32` | `Math.fround(v)` |
| `char` | `Number.isInteger(v) && v >= 0 && v <= 1114111 && (v < 55296 \|\| v > 57343) ? v : cn_charTrap()` |
| `U?` | `v == null ? undefined : conv(U, v)`; `v ?? undefined` when `conv(U, v)` is `v` |
| a native function value `(A0, ..., An) => R` that enters at the top of a value (a parameter of a `public` function or of a Canoa function value that native code calls, the result of an `extern fn` or of a native function value), when its `R` needs work or one of its parameter types `Ai` is a function type whose wrapper is not empty | `(cn_a0: A0', ..., cn_an: An'): R => c'`, where `c'` is the text of section 5.7, rule 5, for the call `c` = `v(out(A0, cn_a0), ..., out(An, cn_an))` |
| a Canoa function value `(A0, ..., An) => R` given to native code at the top of a value (an argument of an `extern fn` or of a native function value, the result of a `public` function or of a Canoa function value that native code calls), when its parameter types need work or its `R` is a function type whose wrapper is not empty | `(cn_a0: A0', ..., cn_an: An'): R' => out(R, v(conv(A0, cn_a0), ..., conv(An, cn_an)))`; with checks, the block `{ <checks of each cn_ai> return out(R, v(...)); }` |
| every other type | `v` |

A wrapper reads `v` at each of its calls, so in the two rows of function values `v` is a name. A function value `e` that is not a name (a lambda, a call) is bound first by an arrow called in place: `((cn_v: F'): F' => <the row for cn_v>)(e)`, where `F'` is the native function type. A native entry whose result is such a function value stores it first: `const cn_v: F' = cn_b_<name>(<arguments>);`, then `return <the row for cn_v>;`.

`out(A, x)` is the row of a Canoa function value given to native code, for `x`, when `A` is a function type whose wrapper is not empty, and `x` otherwise (`../language/interop.md`, section 9.4, "The wrappers compose"). When `x` is not a name, the arrow called in place of the paragraph above binds it first.

`checks(T, v)` visits the parts below the top, one statement on each line, in the order of the table. Type arguments are put in before the visit (`../language/interop.md`, section 9.4, rule 6): `checks(Box<int>, b)` checks `Number.isSafeInteger(b.value) || cn_convTrap();`. A part whose type is a type parameter of the boundary function gets no work. `part(P, x)` is the check of a part `x` of type `P`: the statement of the first four rows for a number or a `char`; `if (x != null) { part(U, x) }` for `U?` when `part(U, x)` is not empty; and `checks(P, x)` for every other `P`. A row whose text would be empty prints nothing. `<d>` is the depth of the loop, from 1.

| `T` | `checks(T, v)` |
| --- | --- |
| a part `x` of type `int` | `Number.isSafeInteger(x) \|\| cn_convTrap();` |
| a part `x` of type `i8` to `u32` | `(Number.isInteger(x) && x >= MIN && x <= MAX) \|\| cn_convTrap();` |
| a part `x` of type `i64`, `u64` | `BigInt.asIntN(64, x) === x \|\| cn_convTrap();` (`asUintN` for `u64`) |
| a part `x` of type `char` | `(Number.isInteger(x) && x >= 0 && x <= 1114111 && (x < 55296 \|\| x > 57343)) \|\| cn_charTrap();` |
| a record or an enum that holds itself (`../toolchain/ir.md`, section 4.3, rule 11) | `cn_in<n>(v, <one arrow for each type parameter>);` |
| a part `x` whose type is the type parameter `i` of a check function | `cn_f<i>(x);` |
| a record | `part(F, v.f)` for each field `f`, in declaration order, with the type arguments put in |
| a tuple | `part(A, v[0])`, `part(B, v[1])`, ... |
| `U[]`, `Set<U>` | `for (const cn_e<d> of v) { part(U, cn_e<d>) }` |
| `Map<K, V>` | `for (const [cn_k<d>, cn_e<d>] of v) { part(K, cn_k<d>) part(V, cn_e<d>) }` |
| an enum with payload, `Result<T, E>` | `if (v.kind === "A") { <the parts of A> } else if (v.kind === "B") { ... }`, for the variants that have checks, in declaration order |
| `U?` | `if (v != null) { checks(U, v) }` |
| a number, `char`, `f32`, `string`, `bool`, `Bytes`, an `extern type`, a function value, a part whose type is a type parameter of the boundary function, or a type with no part that needs a check | nothing |

The check function is written on several lines, as every function. Without a type parameter:

```ts
function cn_in1(cn_v: Node): void {
  Number.isSafeInteger(cn_v.id) || cn_convTrap();
  for (const cn_e1 of cn_v.kids) {
    cn_in1(cn_e1);
  }
}

function cn_in2<T>(cn_v: Tree<T>, cn_f0: (cn_v: T) => void): void {
  cn_f0(cn_v.value);
  for (const cn_e1 of cn_v.kids) {
    cn_in2(cn_e1, cn_f0);
  }
}
```

Its body visits the fields of the record or the variants of the enum with `cn_v` as the value. The arrow for a type argument `A` is `(cn_v: A'): void => { part(A, cn_v) }`; it is `(): void => {}` when the part needs no work or is a type parameter of the boundary function. Inside a check function, its own `cn_f<i>` is passed on. The call for `Tree<int>` is `cn_in2(t, (cn_v: number): void => { Number.isSafeInteger(cn_v) || cn_convTrap(); });`. The boundary tests include `Box<int>` with `value` equal to 2^60, `Node` with a child whose `id` is 2^60, and `Tree<int>` with that value two levels down. Each gives `canoa: trap: conversion out of range` (R5-043).

1. Below the top the conversion only checks and writes nothing: a read-only parameter is a view, and an `&` parameter belongs to the caller (`../language/interop.md`, section 9.4, rule 1). So a `-0` element of an `int[]`, an `f32` element that is not a `float32` value and a `null` field stay as they are, and a native function value inside a collection or a record gets no wrapper (FFI9, rule 5). `../language/interop.md`, section 9.5, may-nots 5 and 11 forbid these values to native code. (CD-ts-51)
2. A test of absence below the top is `!= null`, because the value comes from native code; inside Canoa values every test is `=== undefined` (section 16).
3. A native caller passes `undefined` for a parameter of optional type with no value. JavaScript code without types may pass `null` or leave the argument out; `conv` turns `null` into `undefined`, and a left-out argument is `undefined` (`../language/interop.md`, section 10.1, rule 10). Below the top the entry changes nothing, so a `null` there breaks `../language/interop.md`, section 9.5, may-not 5.

| Where | Printed |
| --- | --- |
| a parameter `p` of a `public` function | `checks(T, p)` inside the `try` of the native entry, before the call; the argument `conv(T, p)` |
| the result of an inline `extern fn` | `const cn_v = (text);`, `checks(T, cn_v)`, `return conv(T, cn_v);` (section 5.7, rule 2) |
| the result of a host-form call | the arrow called in place of section 5.7, rule 5 |
| the result inside the wrapper `cn_x_<name>` | section 5.7, rule 7 |
| a function value given to native code | the wrapper row of `conv` |

**The native entry of a `public` function** (`../language/interop.md`, section 10.1, rule 4; CD-interop-37; `../toolchain/ir.md`, section 12.3) has this form (CD-ts-52):

```ts
export function <name><TypeParams>(<native parameters>): <native result> {
  try {
    <checks(T, p) of each parameter p, in parameter order>
    return cn_b_<name><TypeArgs>(<arguments>);
  } catch (cn_e) {
    if (cn_isTrap(cn_e) || cn_isLimit(cn_e)) throw cn_e;
    return cn_trap("foreign exception");
  }
}
```

1. **Head.** The native entry has the `public` name (`cn_<name>` and the export line of section 3.4 for a name of the name table) and the native signature of `../language/interop.md`, section 9.2: `readonly T[]`, `ReadonlyMap<K, V>` and `ReadonlySet<T>` for a read-only parameter (CD-ts-13); the mutable type for an `&` array, map, set or record; the VAL6 holder result for an `&` parameter of a `StoreBack` type (section 9.4); every hidden parameter of section 5.5; no native default; a rest parameter as one read-only array (`../language/interop.md`, section 10.1, rule 10).
2. **Arguments.** Each parameter in order: `conv(T, p)`; a read-only array, map or set with `as T[]`, `as Map<K, V>` or `as Set<T>`; the hidden parameters as they are. The type arguments are the type parameters of the entry, written as section 7.7 writes them.
3. **Body.** The body is the function of sections 5 to 9 with the name `cn_b_<name>`, `export`, with the signature of the project: mutable types and the native defaults of section 7.7. Canoa code calls the body: a call and a value use of a `public` function, in its module and in every other module, print `cn_b_<name>` (`../toolchain/ir.md`, section 12.3), and another module imports that name (section 3.5, rule 5). A method `m` of a `public` type `T` has the entry `T_m` and the body `cn_b_T_m`. The body has the visibility `export` on every target, so every module of the build unit can call it (ruling R5-038). (CD-ts-53)
4. **Async.** For a `public async fn` the entry is `async`, returns `Promise<R'>`, and its `try` holds `return await cn_b_<name>(...);`, so that a rejection of the body reaches the catch.
5. **The catch.** A trap and a limit go on to the native caller unchanged (ERR3, points 3 and 7). Every other exception becomes the trap `foreign exception`: TypeScript generated code relies on no native failure (`../language/execution.md`, section 5.6; section 11.5), so no other line is mapped. The checks stand inside the `try`, so a getter of a host object that throws during a check gives the same trap.
6. **Nothing else.** The entry flushes nothing and starts nothing: a library keeps no buffer (`../language/execution.md`, section 3.7), and under `cn_main` a call from native code is a call inside the program.
7. **Order.** The native entry stands right before its body, at the place of the function (section 3.6, rule 5). A holder type of a `public` function is `export` and follows the body.

```canoa
public type Point = { x: int, y: int }

public fn shift(&p: Point, by: int): int {
  p.x += by
  return p.x
}

public fn total(xs: int[], scale: (v: int) => int): int {
  let sum = 0
  for (const x of xs) {
    sum += scale(x)
  }
  return sum
}
```

```ts
export type Point = {
  x: number;
  y: number;
};

export function shift(p: Point, by: number): number {
  try {
    Number.isSafeInteger(p.x) || cn_convTrap();
    Number.isSafeInteger(p.y) || cn_convTrap();
    return cn_b_shift(p, Number.isSafeInteger(by) ? by + 0 : cn_convTrap());
  } catch (cn_e) {
    if (cn_isTrap(cn_e) || cn_isLimit(cn_e)) throw cn_e;
    return cn_trap("foreign exception");
  }
}

export function cn_b_shift(p: Point, by: number): number {
  let cn_t1: number = 0;
  p.x = (cn_t1 = p.x + by, cn_t1 !== (cn_t1 | 0) && (cn_t1 > 9007199254740991 || cn_t1 < -9007199254740991) && cn_overflowTrap(), cn_t1);
  return p.x;
}

export function total(xs: readonly number[], scale: (v: number) => number): number {
  try {
    for (const cn_e1 of xs) {
      Number.isSafeInteger(cn_e1) || cn_convTrap();
    }
    return cn_b_total(xs as number[], (cn_a0: number): number => ((cn_v: number): number => Number.isSafeInteger(cn_v) ? cn_v + 0 : cn_convTrap())(scale(cn_a0)));
  } catch (cn_e) {
    if (cn_isTrap(cn_e) || cn_isLimit(cn_e)) throw cn_e;
    return cn_trap("foreign exception");
  }
}

export function cn_b_total(xs: number[], scale: (v: number) => number): number {
  let cn_t1: number = 0;
  let sum: number = 0;
  for (const x of xs) {
    sum = (cn_t1 = sum + scale(x), cn_t1 !== (cn_t1 | 0) && (cn_t1 > 9007199254740991 || cn_t1 < -9007199254740991) && cn_overflowTrap(), cn_t1);
  }
  return sum;
}
```

A hand-written `use.ts` that calls `shift(p, 3)` with `p = { x: 1, y: 2 }`, then `total([1, 2, 3], (v) => v * 10)`, `total([1.5], (v) => v)`, `total([1], () => 0.5)`, `total([1], () => { throw new TypeError("boom"); })` and `shift({ x: 9007199254740991, y: 0 }, 1)` prints `4 4`, `60`, two lines `true canoa: trap: conversion out of range`, `true canoa: trap: foreign exception` and `true canoa: trap: integer overflow`, where `true` is `cn_isTrap(e)`. Verified (section 19.5).

## 6. Derived functions

### 6.1 Which items exist

The derived functions are IR items (`../toolchain/ir.md`, section 8). The TypeScript printer prints every kind, because TypeScript has no native derive (TGT7: `copy` is `Function`, `derives` is `None`).

| Kind | Name | Exists for | TypeScript head |
| --- | --- | --- | --- |
| copy | `cn_copy_<T>` | a type of the class owned (VAL3): records, arrays, maps, sets, enums and tuples with a changeable part | `function cn_copy_T(x: T): T` |
| equality | `cn_eq_<T>` | an `Equatable` type | `function cn_eq_T(a: T, b: T): boolean` |
| order | `cn_cmp_<T>` | a `Comparable` type | `function cn_cmp_T(a: T, b: T): number` |
| text | `cn_show_<T>` | a `Display` type other than a number, `bool`, `char` and `string` | `function cn_show_T(x: T): string` |
| inner text | `cn_inner_<T>` | a raw-value enum with `string` raw values; an optional of a `string`, a `char`, such an enum or a type parameter, when a hidden argument needs it | `function cn_inner_T(x: T): string` |
| JSON writer | `cn_jsonw_<T>` | a type that the module encodes, on the paths `Text` and `Value` | `function cn_jsonw_T(w: CnJsonWriter, x: T): void` |
| JSON reader | `cn_jsonr_<T>` | a type that the module decodes | `function cn_jsonr_T(r: CnJsonReader): T` |

1. `<T>` is the name of a named type, or the number of a structural type (`cn_show_4`), as `../toolchain/ir.md`, section 8.2 gives.
2. A derived item of an `export` or `public` type is exported and kept when no code uses it. A derived item of a private type, and every structural item, is private and is in the output only when the module uses it (R2-046; TGT7, row 22).
3. The JSON items are private items of each module that uses them, also for a type of another module (TOOL2; `../toolchain/ir.md`, section 8.1, rule 3). Two modules that encode one type each write their own writer.
4. The derived functions of every type of `../toolchain/ir.md`, section 8.1, rule 4 are runtime functions: `Result`, `Bytes`, `Error`, `TextWriter`, `json.JsonError`, `json.Value` and the types of `std:http` (TGT6) (sections 12.8, 12.10 and 12.11).
5. A generic item takes the hidden parameters of section 5.5 after its written parameters.
6. A body prints by the rules of section 7, as every function. The names of its locals are those of the text form of `../toolchain/ir.md`, section 8.3 (`x1`, `y1`, `c1`, `i`, `j`, `s`, `n`, `k`, `v`, `e`, `xs`, `v1`, `e1`), and its temporaries are numbered as in every function.
7. A template whose only part is one hole prints by section 7.9, rule 1: `s += cn_quote(e);`, not ``s += `${cn_quote(e)}`;``. (CD-ts-18)

The text of the types `Item` and `Shape` of the shared sample follows (section 19). It was compiled and run (verified).

### 6.2 A record: `Item`

`Item` is owned, `Equatable` and `Display`. It is not `Comparable`, because `note` is optional. Its items, in the order of the file:

```ts
export function cn_copy_Item(x: Item): Item {
  return { id: x.id, name: x.name, shape: x.shape, tags: cn_copy_1(x.tags), note: x.note };
}

export function cn_eq_Item(a: Item, b: Item): boolean {
  return a.id === b.id && a.name === b.name && cn_eq_Shape(a.shape, b.shape) && cn_eq_2(a.tags, b.tags) && cn_eq_3(a.note, b.note);
}

export function cn_show_Item(x: Item): string {
  const cn_t1: string | undefined = x.note;
  return `{ id: ${x.id}, name: ${cn_quote(x.name)}, shape: ${cn_show_Shape(x.shape)}, tags: ${cn_show_4(x.tags)}, note: ${cn_t1 === undefined ? "null" : cn_quote(cn_t1!)} }`;
}
```

The structural items that these bodies need (`string[]` copy, equality and text, and `string?` equality):

```ts
function cn_copy_1(x: string[]): string[] {
  return [...x];
}

function cn_eq_2(a: string[], b: string[]): boolean {
  if (a.length !== b.length) {
    return false;
  }
  const cn_t1: number = a.length;
  for (let i: number = 0; i < cn_t1; i++) {
    if (!((a[i] ?? cn_indexTrap()) === (b[i] ?? cn_indexTrap()))) {
      return false;
    }
  }
  return true;
}

function cn_eq_3(a: string | undefined, b: string | undefined): boolean {
  if (a === undefined) {
    return b === undefined;
  }
  if (b === undefined) {
    return false;
  }
  return a! === b!;
}

function cn_show_4(x: string[]): string {
  let s: string = "[";
  for (let i: number = 0; i < x.length; i++) {
    const e: string = x[i]!;
    if (i > 0) {
      s += ", ";
    }
    s += cn_quote(e);
  }
  s += "]";
  return s;
}
```

1. The copy writes every field in type order, and calls the copy of each part that is owned (`tags`). A shared part (`name`, `note`) and a plain part (`id`, `shape`) are the value itself (`../toolchain/ir.md`, section 8.3, `part`).
2. `x.note` is not simple, so the text item stores it in a temporary before the optional test (`../toolchain/ir.md`, section 8.3.3).
3. The range loop `for i in 0..<a.length` reads its bound one time, so lowering stores `a.length` in `cn_t1` (`../toolchain/ir.md`, section 10.2, the row of range loops). Each index read keeps its check (CD-numtext-12).

### 6.3 An enum with payload: `Shape`

`Shape` is plain (VAL3), so it has no copy item. It is `Equatable`, `Comparable` and `Display`:

```ts
export function cn_eq_Shape(a: Shape, b: Shape): boolean {
  if (a.kind === "Circle") {
    const x1: number = a.radius;
    return b.kind === "Circle" && x1 === b.radius;
  } else if (a.kind === "Rect") {
    const x1: number = a.width;
    const x2: number = a.height;
    return b.kind === "Rect" && x1 === b.width && x2 === b.height;
  } else {
    return b.kind === "Empty";
  }
}

export function cn_cmp_Shape(a: Shape, b: Shape): number {
  let cn_t1: number;
  if (a.kind === "Circle") {
    cn_t1 = 0;
  } else if (a.kind === "Rect") {
    cn_t1 = 1;
  } else {
    cn_t1 = 2;
  }
  const i: number = cn_t1;
  let cn_t2: number;
  if (b.kind === "Circle") {
    cn_t2 = 0;
  } else if (b.kind === "Rect") {
    cn_t2 = 1;
  } else {
    cn_t2 = 2;
  }
  const j: number = cn_t2;
  if (i !== j) {
    return i < j ? -1 : 1;
  }
  if (a.kind === "Circle") {
    const x1: number = a.radius;
    if (b.kind === "Circle") {
      const y1: number = b.radius;
      const c1: number = cn_floatCompare(x1, y1);
      if (c1 !== 0) {
        return c1;
      }
      return 0;
    } else {
      cn_unreachable();
    }
  } else if (a.kind === "Rect") {
    const x1: number = a.width;
    const x2: number = a.height;
    if (b.kind === "Rect") {
      const y1: number = b.width;
      const y2: number = b.height;
      const c1: number = cn_floatCompare(x1, y1);
      if (c1 !== 0) {
        return c1;
      }
      const c2: number = cn_floatCompare(x2, y2);
      if (c2 !== 0) {
        return c2;
      }
      return 0;
    } else {
      cn_unreachable();
    }
  } else {
    if (b.kind === "Empty") {
      return 0;
    } else {
      cn_unreachable();
    }
  }
}

export function cn_show_Shape(x: Shape): string {
  if (x.kind === "Circle") {
    const a1: number = x.radius;
    return `Circle(${a1})`;
  } else if (x.kind === "Rect") {
    const a1: number = x.width;
    const a2: number = x.height;
    return `Rect(${a1}, ${a2})`;
  } else {
    return "Empty";
  }
}
```

1. `index(a)` is a `match` value, so `legalize` moves it into a temporary (`cn_t1`, `cn_t2`; `../toolchain/ir.md`, section 11.4, row 1).
2. A `float` part compares with `cn_floatCompare` (`compare` of VAL10) and tests equality with `===`.
3. An arm with the pattern `_` and the body `unreachable` prints `cn_unreachable();` (section 12.4).

### 6.4 JSON

`json.encode(x)` takes the path that lowering writes into `Call::ts_json` (`../toolchain/ir.md`, section 8.3.4):

| Path | When (STD3; lead decision L11) | Printed `json.encode(x)` |
| --- | --- | --- |
| `Stringify` | the type, with its type arguments put in, holds no type parameter of the enclosing declaration, no `Map`, `Set`, `i64`, `u64`, `char`, `Bytes`, `Error`, `Headers` or `json.Value`, no field of an optional type with a default other than `null`, no `public` record type with an optional field (a TypeScript host may leave out its key, `../language/interop.md`, section 9.5, May 9), and no `public` type with a field whose native name is not its Canoa name (MOD5: the object of `user_name` has the key `userName`) | `JSON.stringify(x)`; for a type `T?` at the top, `(JSON.stringify(x) ?? "null")` |
| `Text` | the type holds a type parameter of the enclosing declaration, a `Map`, `Headers` or `json.Value` | `cn_jsonText(x, cn_jsonw_T)` |
| `Value` | every other type: it holds a `Set`, `i64`, `u64`, `char`, `Bytes`, `Error`, a field of an optional type with a default other than `null`, a `public` record type with an optional field or a `public` type with a field whose native name is not its Canoa name, and none of the `Text` cases | `cn_jsonValue(x, cn_jsonw_T)` |

`json.decode<T>(text)` prints `cn_jsonDecode(text, cn_jsonr_T, deep)`, where `deep` is `true` when the type holds itself or `json.Value` (the depth test of STD3, rule 6), and `false` otherwise. It gives a `CnResult<T, CnJsonError>` (section 12.10). (CD-ts-19)

The JSON operations of `../toolchain/ir.md`, section 7.4 print as calls of the runtime functions of section 12.10: `$WriteNull(w)` is `cn_jWriteNull(w)`, `$Key(w, "id")` is `cn_jKey(w, "id")`, and so on for every operation, with one exception: `$IsNull(x)` prints `x === undefined` inline (R4-002). (CD-ts-20)

The module `catalog.cn` imports `Item` from `shapes.cn` (section 19.1), encodes a `Map<string, Item>` and decodes an `Item`:

```canoa
// catalog.cn
import * as json from "std:json"
import { Item } from "./shapes"

export fn save(items: Map<string, Item>): string {
  return json.encode(items)
}

export fn load(text: string): Result<Item, json.JsonError> {
  return json.decode<Item>(text)
}
```

`Map<string, Item>` takes the path `Text`, so the module prints the writers that it needs (section 6.1). The structural items come first, in the order of their numbers, and the JSON items of `Item` and `Shape` follow them, in the order of the first need (`../toolchain/ir.md`, section 4.2, rule 2, and section 8.2). The functions of the printed file, without its header line, its import lines and its position comments (compiled, verified):

```ts
export function save(items: Map<string, Item>): string {
  return cn_jsonText(items, cn_jsonw_1);
}

export function load(text: string): CnResult<Item, CnJsonError> {
  return cn_jsonDecode(text, cn_jsonr_Item, false);
}

function cn_jsonw_1(w: CnJsonWriter, x: Map<string, Item>): void {
  cn_jBeginObject(w);
  for (const [k, v] of x) {
    cn_jKey(w, k);
    cn_jsonw_Item(w, v);
  }
  cn_jEndObject(w);
}

function cn_jsonr_2(r: CnJsonReader): string[] {
  let xs: string[] = [];
  if (cn_jReadArray(r)) {
    while (cn_jNextElem(r)) {
      xs.push(cn_jReadString(r)) > 2147483647 && cn_sizeLimit();
    }
  }
  return xs;
}

function cn_jsonr_3(r: CnJsonReader): string | undefined {
  if (cn_jReadNull(r)) {
    return undefined;
  }
  return cn_jReadString(r);
}

function cn_jsonw_4(w: CnJsonWriter, x: string[]): void {
  cn_jBeginArray(w);
  for (const e of x) {
    cn_jWriteString(w, e);
  }
  cn_jEndArray(w);
}

function cn_jsonr_Item(r: CnJsonReader): Item {
  let v1: number | undefined = undefined;
  let e1: CnJsonError | undefined = undefined;
  let v2: string | undefined = undefined;
  let e2: CnJsonError | undefined = undefined;
  let v3: Shape | undefined = undefined;
  let e3: CnJsonError | undefined = undefined;
  let v4: string[] | undefined = undefined;
  let e4: CnJsonError | undefined = undefined;
  let v5: string | undefined = undefined;
  let e5: CnJsonError | undefined = undefined;
  if (!cn_jReadObject(r)) {
    return { id: 0, name: "", shape: { kind: "Circle", radius: 0 }, tags: [], note: undefined };
  }
  while (true) {
    const k: string | undefined = cn_jNextKey(r);
    if (k === undefined) {
      break;
    }
    if (k! === "id") {
      v1 = cn_jReadWhole(r, -9007199254740991, 9007199254740991);
      e1 = cn_jTakeError(r);
    } else if (k! === "name") {
      v2 = cn_jReadString(r);
      e2 = cn_jTakeError(r);
    } else if (k! === "shape") {
      v3 = cn_jsonr_Shape(r);
      e3 = cn_jTakeError(r);
    } else if (k! === "tags") {
      v4 = cn_jsonr_2(r);
      e4 = cn_jTakeError(r);
    } else if (k! === "note") {
      v5 = cn_jsonr_3(r);
      e5 = cn_jTakeError(r);
    } else {
      cn_jSkip(r);
    }
  }
  if (e1 !== undefined) {
    cn_jPutError(r, e1!);
    return { id: 0, name: "", shape: { kind: "Circle", radius: 0 }, tags: [], note: undefined };
  }
  if (v1 === undefined) {
    cn_jFailMember(r, "id", "missing field");
    return { id: 0, name: "", shape: { kind: "Circle", radius: 0 }, tags: [], note: undefined };
  }
  if (e2 !== undefined) {
    cn_jPutError(r, e2!);
    return { id: 0, name: "", shape: { kind: "Circle", radius: 0 }, tags: [], note: undefined };
  }
  if (v2 === undefined) {
    cn_jFailMember(r, "name", "missing field");
    return { id: 0, name: "", shape: { kind: "Circle", radius: 0 }, tags: [], note: undefined };
  }
  if (e3 !== undefined) {
    cn_jPutError(r, e3!);
    return { id: 0, name: "", shape: { kind: "Circle", radius: 0 }, tags: [], note: undefined };
  }
  if (v3 === undefined) {
    cn_jFailMember(r, "shape", "missing field");
    return { id: 0, name: "", shape: { kind: "Circle", radius: 0 }, tags: [], note: undefined };
  }
  if (e4 !== undefined) {
    cn_jPutError(r, e4!);
    return { id: 0, name: "", shape: { kind: "Circle", radius: 0 }, tags: [], note: undefined };
  }
  if (v4 === undefined) {
    cn_jFailMember(r, "tags", "missing field");
    return { id: 0, name: "", shape: { kind: "Circle", radius: 0 }, tags: [], note: undefined };
  }
  if (e5 !== undefined) {
    cn_jPutError(r, e5!);
    return { id: 0, name: "", shape: { kind: "Circle", radius: 0 }, tags: [], note: undefined };
  }
  return { id: v1!, name: v2!, shape: v3!, tags: v4!, note: v5 };
}

function cn_jsonw_Item(w: CnJsonWriter, x: Item): void {
  cn_jBeginObject(w);
  cn_jKey(w, "id");
  cn_jWriteWhole(w, x.id);
  cn_jKey(w, "name");
  cn_jWriteString(w, x.name);
  cn_jKey(w, "shape");
  cn_jsonw_Shape(w, x.shape);
  cn_jKey(w, "tags");
  cn_jsonw_4(w, x.tags);
  if (x.note !== undefined) {
    cn_jKey(w, "note");
    cn_jWriteString(w, x.note!);
  }
  cn_jEndObject(w);
}

function cn_jsonr_Shape(r: CnJsonReader): Shape {
  const k: string | undefined = cn_jFindKind(r);
  if (k === undefined) { return { kind: "Circle", radius: 0 }; }
  if (k === "Circle") {
    let v1: number | undefined = undefined;
    let e1: CnJsonError | undefined = undefined;
    if (!cn_jReadObject(r)) {
      return { kind: "Circle", radius: 0 };
    }
    while (true) {
      const k: string | undefined = cn_jNextKey(r);
      if (k === undefined) {
        break;
      }
      if (k! === "radius") {
        v1 = cn_jReadFloat(r);
        e1 = cn_jTakeError(r);
      } else {
        cn_jSkip(r);
      }
    }
    if (e1 !== undefined) {
      cn_jPutError(r, e1!);
      return { kind: "Circle", radius: 0 };
    }
    if (v1 === undefined) {
      cn_jFailMember(r, "radius", "missing field");
      return { kind: "Circle", radius: 0 };
    }
    return { kind: "Circle", radius: v1! };
  } else if (k === "Rect") {
    let v1: number | undefined = undefined;
    let e1: CnJsonError | undefined = undefined;
    let v2: number | undefined = undefined;
    let e2: CnJsonError | undefined = undefined;
    if (!cn_jReadObject(r)) {
      return { kind: "Circle", radius: 0 };
    }
    while (true) {
      const k: string | undefined = cn_jNextKey(r);
      if (k === undefined) {
        break;
      }
      if (k! === "width") {
        v1 = cn_jReadFloat(r);
        e1 = cn_jTakeError(r);
      } else if (k! === "height") {
        v2 = cn_jReadFloat(r);
        e2 = cn_jTakeError(r);
      } else {
        cn_jSkip(r);
      }
    }
    if (e1 !== undefined) {
      cn_jPutError(r, e1!);
      return { kind: "Circle", radius: 0 };
    }
    if (v1 === undefined) {
      cn_jFailMember(r, "width", "missing field");
      return { kind: "Circle", radius: 0 };
    }
    if (e2 !== undefined) {
      cn_jPutError(r, e2!);
      return { kind: "Circle", radius: 0 };
    }
    if (v2 === undefined) {
      cn_jFailMember(r, "height", "missing field");
      return { kind: "Circle", radius: 0 };
    }
    return { kind: "Rect", width: v1!, height: v2! };
  } else if (k === "Empty") {
    if (!cn_jReadObject(r)) {
      return { kind: "Circle", radius: 0 };
    }
    while (true) {
      const k: string | undefined = cn_jNextKey(r);
      if (k === undefined) {
        break;
      }
      cn_jSkip(r);
    }
    return { kind: "Empty" };
  } else {
    cn_jFailMember(r, "kind", cn_jUnknown(k!));
    cn_jSkip(r);
    return { kind: "Circle", radius: 0 };
  }
}

function cn_jsonw_Shape(w: CnJsonWriter, x: Shape): void {
  if (x.kind === "Circle") {
    const a1: number = x.radius;
    cn_jBeginObject(w);
    cn_jKey(w, "kind");
    cn_jWriteString(w, "Circle");
    cn_jKey(w, "radius");
    cn_jWriteFloat(w, a1);
    cn_jEndObject(w);
  } else if (x.kind === "Rect") {
    const a1: number = x.width;
    const a2: number = x.height;
    cn_jBeginObject(w);
    cn_jKey(w, "kind");
    cn_jWriteString(w, "Rect");
    cn_jKey(w, "width");
    cn_jWriteFloat(w, a1);
    cn_jKey(w, "height");
    cn_jWriteFloat(w, a2);
    cn_jEndObject(w);
  } else {
    cn_jBeginObject(w);
    cn_jKey(w, "kind");
    cn_jWriteString(w, "Empty");
    cn_jEndObject(w);
  }
}
```

1. The reader of a record follows the five steps of `../toolchain/ir.md`, section 8.3.4: one `v<i>` and one `e<i>` for each field, the key loop as an `if` chain on the key (section 7.5), then the fields in declaration order, then the new value.
2. The plain value of `Item` is `{ id: 0, name: "", shape: { kind: "Circle", radius: 0 }, tags: [], note: undefined }`; the plain value of `Shape` is its first variant with plain payload values.
3. `cn_jsonw_1` is the structural writer of `Map<string, Item>`: one key for each entry, in the order of the map (`../toolchain/ir.md`, section 8.3.4). `cn_jsonr_2` is the structural reader of `string[]`; its growth has the size test of section 7.12. `cn_jsonr_3` is the structural reader of `string?`: JSON `null` gives `undefined` (STD3, the row `T?`; TGT2, `null` rule 1). A missing key leaves `v5` as `undefined` (`../toolchain/ir.md`, section 8.3.4, step 4). `cn_jsonw_4` is the structural writer of `string[]`.
4. A field whose type is a type parameter writes `if (!(x.f === undefined)) { ... }` by `$IsNull` and reads through `cn_jAbsent(r, "f")` when the key is absent (R4-002; `../toolchain/ir.md`, section 8.3.4, step 4). So `Box<int?>` with `{ value: null }` encodes as `{}` and decodes back to `{ value: null }` (case `run/json/generic-optional/`).
5. A field of an optional type with a default other than `null` (`x: int? = 5`) takes the first form of the record row of `../toolchain/ir.md`, section 8.3.4: its key is always written, so a `null` value is written as `null`, and its reader keeps the flag `k<i>` (CD-ir-45), so `{"x":null}` decodes to `null` and a missing key to the default `5` (STD3, rule 1; lead decision L11). A type with such a field never takes the `Stringify` path of `json.encode`, because `JSON.stringify` drops the key of an `undefined` value.
6. A module that encodes a type only on the path `Stringify` prints no writer for it (section 6.1). `JSON.stringify(x)` names none, so `legalize` removes the hidden argument of the call and then every writer that nothing else names (`../toolchain/ir.md`, section 11.3, step 12). The module `store.cn` of `kotlin.md`, section 6.5, encodes an `Item`, so its `save` prints `return JSON.stringify(item);`, and its file holds `save`, `load`, `cn_jsonr_2`, `cn_jsonr_3`, `cn_jsonr_Item` and `cn_jsonr_Shape`. The readers keep the numbers of `kotlin.md`, so the file has no item 1 (TOOL12).

## 7. Statements and expressions

The printer prints the IR after `legalize` (TGT7). The capability table of TypeScript (`../toolchain/ir.md`, section 11.1) has `match_value: Nowhere`, `exit_in_expr: false`, `nested_patterns: false`, `fields_in_written_order: false`, `native_try: false`, `mut_value: StoreBack`, `default_params: NotOptional`, `string_patterns: true`, `copy: Function`, `derives: None`, `template_value: true`, `append_forms: false` and `bound_guards: false`. So the IR that reaches the printer holds no `match` value, no exit inside an expression, no nested pattern, no guard in an arm whose pattern binds a name and no `try`: `legalize` rewrote them (rows 1, 2, 3, 5, 6 and 24), and this section shows the result.

In the tables, `e`, `a` and `b` stand for printed expressions, `T` for a printed type, and `body` for a printed block.

### 7.1 Bindings

| Canoa | Printed |
| --- | --- |
| `const x = e` | `const x: T = e;` |
| `let x = e` | `let x: T = e;` when the IR marks the local `changed`; `const x: T = e;` otherwise (`../toolchain/ir.md`, section 12.4). A local is `changed` when a node assigns it or changes it in place: an `&` access of its root (`rename(&items[0], ...)`, `xs.push(v)`) or a `&self` receiver of its root (`byTag.set(k, v)`) (`../toolchain/ir.md`, section 11.3, step 12). So `let xs = []` followed by `xs.push(1)` prints `let xs: number[] = [];` |
| `const [a, b] = e` | `const cn_t1: readonly [A, B] = e;` then `const a: A = cn_t1[0];` and `const b: B = cn_t1[1];`; with a simple `e`, no temporary |
| `const { x, y: w } = e` | `const cn_t1: R = e;` then `const x: X = cn_t1.x;` and `const w: Y = cn_t1.y;`; with a simple `e`, no temporary |
| a parameter or a loop variable that is never read | its name with the prefix `_`: `_x` (`../toolchain/ir.md`, section 12.4) |
| a pattern parameter `fn f([a, b]: [int, int])` | the parameter `cn_arg0: readonly [number, number]`, then the bindings as for `const [a, b] = cn_arg0` |

1. Every local declaration carries its type. A `for ... of` variable and a lambda parameter of a direct callback carry it as section 7.4 and section 7.6 say. A local that holds a foreign value has no Canoa type, so it carries no type text: `const ready = isReady();` (section 14.2). (CD-ts-21)
2. A scratch local is declared at the start of its function or lambda as `let cn_t<n>: number = 0;` (or `let cn_b<n>: bigint = 0n;`), one declaration for each, in the order of the numbers: `legalize` inserts one `Let` for each (`../toolchain/ir.md`, section 9.4, rule 2), and rule 1 gives it its type. `../language/numbers-and-text.md`, section 1.1 shows the same form.

### 7.2 Assignments

| Canoa | Printed |
| --- | --- |
| `x = e` | `x = e;` |
| `p.f = e` | `p.f = e;` |
| `xs[i] = e`, element type not optional and not a type parameter | `xs[i] ?? cn_indexTrap(); xs[i] = e;` (`../language/numbers-and-text.md`, section 6.6) |
| `xs[i] = e`, element type optional or a type parameter | `if (i < 0 \|\| i >= xs.length) cn_indexTrap(); xs[i] = e;` (TGT2, rule 5) |
| `m.set(k, v)` | section 13 (`map.set`) |
| `x op= e` on `int` with the `Checked` mark | `x = <the form of x op e>;` (`../language/numbers-and-text.md`, section 6.1) |
| `x += e`, `x -= e` on `int` with the mark `In53` | `x += e;`, `x -= e;` |
| `x op= e` on `float`, `string` and the other native forms | `x op= e;` |
| `x++`, `x--` | as `x += 1`, `x -= 1` |
| `m.get(k)!.f = e`, `m.get(k)!.push(e)`: the place `m.get(k)!` (TYP5) | `cn_unwrap<V>(m.get(k)).f = e;`, `cn_unwrap<V>(m.get(k)).push(e);` |
| `p op= e` where the place `p` has an index | `xs[i] = <the form of (xs[i] ?? cn_indexTrap()) op e>;` after lowering hoisted each index that is not simple (VAL12) |
| `x ??= e` | `x ??= e;` |
| a write to a top-level binding of another module | section 11.4 |
| an `&` argument | section 9.4 |

The value of an assignment is never used: Canoa assignments are statements.

Where the place of an assignment with no operator has an `Index`, an `Entry` or an `Unwrap` step that is not proved and the value is not quiet, row 14 of `legalize` has already hoisted the value into a temporary, so the value runs before the check of the store (VAL12, point 2; `../toolchain/ir.md`, section 11.4, row 14): `xs[i] = f()` prints `const cn_t1: number = f();` then `xs[i] ?? cn_indexTrap(); xs[i] = cn_t1;`. The printer prints the statements that it gets. Row 26 does the same for `p.f = f()` where `f` may give the variable of `p` a new value.

### 7.3 `if` and `while`

| Canoa | Printed |
| --- | --- |
| `if (c) { A } else if (d) { B } else { C }` | `if (c) { A } else if (d) { B } else { C }` |
| `while (c) { A }` | `while (c) { A }` |
| `while (true) { A }` | `while (true) { A }` |
| `break`, `continue`, `return`, `return e` | `break;`, `continue;`, `return;`, `return e;` |
| `trap(m)` | `cn_trap(m);` |
| `assert(c)`, `assert(c, m)` outside a test | `cn_assert(c, undefined);`, `cn_assert(c, m);` (section 12.4) |
| `assertEqual(a, e)` outside a test | `cn_assertEqual(a, e, <eq>, <show>, <inner>);` with the hidden arguments of `T` (section 5.5) |
| `assert` and `assertEqual` in a test | `../toolchain/ir.md`, section 10.2.11, then `cn_failTest(m, n); return;` |
| a block `{ A }` that `legalize` made (`Scope`) | `{ A }` |
| a call, an `await`, a `spawn` or a foreign assignment as a statement (`StmtKind::Expr`) | `e;` |
| the same, and `_ = e` below, for an `await` of the type `never` | `return await stop();`: tsc knows that a call of a `never` function leaves, but not that its `await` does (TS2366) |
| `_ = e` (`Drop`, SYN16), also the `Drop` that `legalize` makes of an unused local whose initializer is not quiet (`../toolchain/ir.md`, section 11.3, step 12) | `e;`, also when `e` is quiet; `(e);` when the printed `e` starts with `{` or is a string literal, so that the statement is neither a block nor a directive: `({ kind: "Circle", radius: f() });`. (CD-ts-56) |
| `unreachable` (`Unreachable`) | `cn_unreachable();` (section 12.4) |
| a `native_if` | never in an IR for TypeScript (`../toolchain/ir.md`, section 3.2; validator rule V10) |

### 7.4 Loops and labels

| Canoa | Printed |
| --- | --- |
| `for (const i of a..<b)` | `for (let i: number = a; i < b; i++) { body }` |
| `for (const i of a..=b)` | `for (let i: number = a; i <= b; i++) { body }` |
| `for (const i of (a..<b).reversed())` | `for (let i: number = b - 1; i >= a; i--) { body }` |
| `for (const i of (a..=b).reversed())` | `for (let i: number = b; i >= a; i--) { body }` |
| a range with `.step(s)`, or a range value `r` | `const cn_v: CnRange = <the range>;` then `for (let i: number = cn_v.first; cn_v.stride > 0 ? i <= cn_v.last : i >= cn_v.last; i += cn_v.stride) { body }`, in a block |
| `for (const x of xs)`, array | `for (const x of xs) { body }` |
| `for (const [i, x] of xs.entries())` | `for (let i: number = 0; i < xs.length; i++) { const x: T = xs[i]!; body }`; `(xs[i] as T)` when the element type is optional or a type parameter |
| `for (const [k, v] of m)`, map | `for (const [k, v] of m) { body }` |
| `for (const k of m.keys())`, `for (const v of m.values())` | `for (const k of m.keys()) { body }`, `for (const v of m.values()) { body }` |
| `for (const e of s)`, set | `for (const e of s) { body }` |
| `for (const c of s)`, string | `for (let cn_i<n>: number = 0; cn_i<n> < s.length; ) { const c: number = s.codePointAt(cn_i<n>)!; cn_i<n> += c > 0xffff ? 2 : 1; body }` (`../language/numbers-and-text.md`, section 8.6) |
| `for (&x of xs)`, element of a record, array, map, set or `TextWriter` type | `for (const x of xs) { body }`: the element is changed in place |
| `for (&x of xs)`, any other element type | `for (let cn_i<n>: number = 0; cn_i<n> < xs.length; cn_i<n>++) { body }`, where each read of `x` in `body` prints `(xs[cn_i<n>] as T)` and each write prints `xs[cn_i<n>] = e;` (CD-ts-22) |
| `name: for (...) { ... }`, `break name`, `continue name` | `name: for (...) { ... }`, `break name;`, `continue name;` (the name table of section 3.4 applies); a label that no jump names is not printed (`../toolchain/ir.md`, section 11.4) |
| a label made by `legalize` | `cn_l<n>: { ... }` and `break cn_l<n>;` |

1. A range bound that is not a literal and not a local that the loop does not change is a temporary of lowering (`../toolchain/ir.md`, section 10.2), so the printed bounds are evaluated one time.
2. A counter of a range loop never leaves the range of `int` by more than one step, and every value up to `2^54` is exact, so the test that ends the loop is exact.
3. The loop over a string reads each code point one time; `s` is simple or a temporary (`../toolchain/ir.md`, section 11.4, row 20).

### 7.5 `match`

A `match` statement prints as an `if` chain, never as a `switch` (section 2.4). (CD-ts-23)

1. When the subject is not simple, the chain stands in a block that starts with `const cn_v: T = <subject>;`, and the tests read `cn_v` (CD-ts-23).
2. Each arm prints `if (<test>) { <bindings> <body> }`, joined by `else`. The last arm has no `if`: its test is always true, because the match is exhaustive and an arm with a guard is never the last arm here. An arm whose test is always true ends the chain; later arms are not printed (`../toolchain/ir.md`, section 11.4, rows 3 and 9, point 4).
3. The bindings of an arm are `const` declarations at the start of its block, in pattern order.
4. A guard `if (g)` in an arm whose pattern binds no name prints `<test> && g`, with the parentheses of section 3.6, or `g` when the pattern has no test. A guard in an arm whose pattern binds a name never reaches this chain. Row 24 of `legalize` rewrites the whole `match` into the labeled block of `../toolchain/ir.md`, section 11.4. There the bindings of the arm come first, and the guard is the condition of an inner `if` (rule 3 there). In the test of the chain, such a guard would run before the bindings exist. A guard that reads a binding would read a name of the scope around the `match`: `tsc` 7.0.2 gives TS2304 when there is none, and with a parameter of that name the output compiles and takes the wrong arm. A guard that changes the matched value would change a binding that Canoa copies before the guard (`../language/values-and-ownership.md`, section 9.9). Both are verified. (CD-ts-57)
5. When the subject has an optional type and the test of its pattern reads a member or an element of `v` (a variant of an enum with payload, a tuple pattern, a record pattern), the test starts with `v !== undefined && `. For a tuple or record pattern whose parts are `_` or names, the test is `v !== undefined` alone. `tsc` narrows `v` by it, in the rest of the test and in the arm. Without it `tsc` 7.0.2 gives TS18048 ("'s' is possibly 'undefined'"; verified). (CD-ts-48)

| Pattern | Test of the subject `v` | Bindings |
| --- | --- | --- |
| `.V(p1, ..., pn)` of an enum with payload, each `pi` `_` or a name | `v.kind === "V"` | `const p1: T1 = v.f1;` ... |
| `.V` of an enum with payload | `v.kind === "V"` | |
| `.V` of an enum without payload | `v === "V"` | |
| `.V` of a raw-value enum | `v === <raw value>` | |
| an `int`, `float`, `bool`, `char` or `string` literal | `v === <literal>` | |
| `null` | `v === undefined` | |
| `[a, b]`, each part `_` or a name | none | `const a: A = v[0];` ... |
| `{ x, y: b }`, each part `_` or a name | none | `const x: X = v.x;` ... |
| `p1 \| p2`, each a literal, `null` or `.V` with no payload pattern | `(<test of p1>) \|\| (<test of p2>)` | none: such alternatives bind no name (`../toolchain/ir.md`, section 4.10) |
| `_` | none | |
| a name `x` | none | `const x: T = v;` |
| any other pattern (a nested pattern) | `legalize` rewrote the `match` (row 3) | |

A `match` value, after row 1:

```ts
let cn_t1: number;
if (self.kind === "Circle") {
  const r: number = self.radius;
  cn_t1 = 3.141592653589793 * r * r;
} else if (self.kind === "Rect") {
  const w: number = self.width;
  const h: number = self.height;
  cn_t1 = w * h;
} else {
  cn_t1 = 0;
}
return cn_t1;
```

A nested pattern after rows 3 and 24, for `match (pair) { [.Circle(r), true] if (r > 1.0) => grow(r), _ => reset() }` with the parameter `pair: [Shape, bool]`. The subject is simple and the guard is quiet, so there is no `t`. The arm binds `r` and has a guard, so the binding comes first and the guard is an inner `if` (rule 3 of the rewrite; verified with `tsc` 7.0.2 and 6.0.3, Node 26.14.0 and Bun 1.4.5):

```ts
cn_l1: {
  if (pair[0].kind === "Circle" && pair[1] === true) {
    const r: number = pair[0].radius;
    if (r > 1) {
      grow(r);
      break cn_l1;
    }
  }
  reset();
}
```

The `break cn_l1;` is left out when the arm does not complete. A labeled block that no `break` names becomes its body, or a plain block when a user name is declared directly in it (rule 6 of the rewrite). An arm whose test is always true, with a guard and a binding, puts its bindings and the inner `if` in a plain block (rule 3 of the rewrite).

### 7.6 Lambdas

| Canoa | Printed |
| --- | --- |
| `(x) => e`, direct callback or value | `(x: T): R => e` |
| `(x) => { body }` | `(x: T): R => { body }` |
| `async (x) => { body }` | `async (x: T): Promise<R> => { body }` |
| a lambda with no parameter | `(): R => e` |

1. A lambda always writes its parameter types and its result type, so `tsc` never infers them. The one exception is the element lambda `(cn_e) => ...` of a conversion, whose form is that of `../language/interop.md`, section 6.4 (section 14.2). (CD-ts-21)
2. A capture is the variable itself, except a capture `copied(capture)` or `copied(param-stored)`, which is copied when the lambda value is made (section 9.2; CD-ts-28). A frozen capture is a plain capture on TypeScript: the lambda and the function share the value (VAL7; `../language/values-and-ownership.md`, section 9.13).
3. A lambda never uses `this` or `arguments`, so an arrow function has the meaning of the Canoa lambda.

### 7.7 Calls

| Canoa | Printed |
| --- | --- |
| `f(a, b)` | `f(a, b)` |
| `f(a)` or `f<int>(a)`, `f` a generic function of the program | `f<number>(a, <hidden arguments>)`: the type arguments of the IR (`Call::type_args`), also when the source writes none: `largest(items, (item) => item.shape.area())` prints `largest<Item>(items, (item: Item): number => Shape_area(item.shape), cn_copy_Item)` |
| `x.m(a)` | `T_m(x, a)` |
| `T.m(a)` | `T_m(a)` |
| a call of a function value `g(a)` | `g(a)` |
| a left-out argument whose default runs natively, in the trailing run that `legalize` dropped | nothing: the argument is left out (`../toolchain/ir.md`, section 10.2.6, rule 5) |
| a left-out argument of another parameter with a default | `cn_default_f_<i>()` (`cn_default_T_m_<i>()` for a method) |
| a rest parameter `...xs: int[]` | the parameter `xs: number[]` |
| a call with rest arguments `f(1, 2, 3)`, `f(...ys, 4)` | `f([1, 2, 3])`, `f(cn_sized([...ys, 4]))` (section 7.12) |
| an `&` argument | section 9.4 |
| a call of an `extern fn` | `if (cn_outSize !== 0) cn_flush();` before the statement of the call (section 5.7, rule 4) |

1. A parameter with a default prints `name: T = <lit>` or `name: T = cn_default_f_<i>()` when its type is not optional and not a type parameter (TGT2, rule 4; `../toolchain/ir.md`, section 11.4, row 8). Any other parameter has no native default, and every call passes the value.
2. A rest parameter is one array parameter, also inside the project, and the call builds the array. So a call never uses the native rest and spread of arguments, and the size test of the array is the one of section 7.12. (CD-ts-24)
3. The hidden arguments follow the written arguments by position (section 5.5). So `legalize` drops no left-out argument of a call that has hidden arguments, and it passes each default. For `fn pad<T extends Display>(x: T, n: int = 2): string`, the call `pad(1)` prints `pad<number>(1, cn_default_pad_1(), cn_showPlain, cn_showPlain)`. Leaving the default out would bind the first hidden argument to the default parameter (R5-065; the two text arguments follow R5-015).
4. A call of a runtime function writes type arguments only where a row of this chapter shows them (`new Map<K, V>()`, `new Set<T>()`); `tsc` infers the others from the typed arguments. A named function as a value (`FnRef`) prints its name; lowering gives a generic function as a value an adapter lambda (`../toolchain/ir.md`, section 10.2.8), so its type arguments stand in the call inside that lambda. (CD-ts-21)

### 7.8 Optional values and errors

| Canoa | Printed |
| --- | --- |
| `a?.f` | `a?.f` |
| `a?.[i]` | `(a === undefined ? undefined : <index read of a!>)`, with `a` simple |
| `a?.m(x)` | `(a === undefined ? undefined : T_m(a!, x))`, with `a` simple |
| `a ?? b` | `a ?? b` |
| `x!`, proved by narrowing | `x!` |
| `x!`, not proved | `(x ?? cn_trapNull())` |
| `x!` on a foreign value | `(x ?? cn_trapNull())` (TGT2, rule 2) |
| `a ?? return e` and the other exits | `legalize` row 2: `if (a === undefined) { return e; }` then `a!`; a temporary `cn_t<n>` first when `a` is not simple |
| `try e` | `legalize` row 6: `const cn_t<n>: CnResult<T, E> = e; if (cn_t<n>.kind === "Err") { return { kind: "Err", error: cn_t<n>.error }; }` then `cn_t<n>.value` |
| `.Ok(v)`, `.Err(e)` of `Result` | `{ kind: "Ok", value: v }`, `{ kind: "Err", error: e }` |
| `Error("m")` | `{ name: "Error", message: "m" }` |
| `$ErrorFrom(name, message)` (`RtOp::ErrorFrom`) | `{ name: <name>, message: <message> }`, a `CnError` literal |

`a` in a chain that is not simple is a temporary of the chain node (`../toolchain/ir.md`, section 10.2.10). (CD-ts-25)

`RtOp::ErrorFrom` stands only in the conversion of `try` when the error type `E` of the operand converts to `Error` (ERR1; CD-execution-31; `../toolchain/ir.md`, section 10.2): `try parse(s)` with `parse` returning `Result<int, ParseError>` inside a function returning `Result<T, Error>` prints `const cn_t1: CnResult<number, CnError> = cn_resultMapErr(parse(s), (x: ParseError): CnError => ({ name: "ParseError", message: cn_show_ParseError(x) }));`, then the `try` form of the table on `cn_t1`. The message is the text of `x`, a template with one hole of a user type, which section 7.9, rule 1 prints as the call `cn_show_ParseError(x)`; an object literal that is the body of a lambda stands in parentheses (section 3.6).

### 7.9 Templates and builders

| Canoa | Printed |
| --- | --- |
| `` `text ${e} text` `` | a template literal with the holes of `../language/numbers-and-text.md`, section 11.1: `${e}` for a number, a `bool` and a `string`; `${String.fromCodePoint(e)}` for a `char`; `${e ?? "null"}` for the optional of a number, a `bool` or a `string`; `${e === undefined ? "null" : String.fromCodePoint(e)}` for the optional of a `char`, with a simple `e` (row 20 of `legalize`); `${f(args)}`, `${x.toFixed(d)}` and `${xs.join(sep)}` for these calls that return `string`; `${cn_show_T(e)}` for every other type |
| `string(x)` | the template `` `${x}` `` (`../language/numbers-and-text.md`, section 11.1), printed by rule 1 |
| `s += e` on a builder | `s += e;` (on TypeScript `legalize` sets `Plain` on every builder: row 19) |
| `TextWriter()` | `cn_writer()` |
| `w.write(e)` | `cn_append(w, <the text of e>);` |
| `w.toString()` | `cn_written(w)` |
| `print(e)` | `cn_print(<the text of e>)` (section 12.3), where the text of `e` is the template `` `${e}` `` (`../language/numbers-and-text.md`, section 13.2) printed by rule 1: `cn_print(s)`, ``cn_print(`${n}`)``, `cn_print(cn_show_8(byTag))` |

1. **One hole and no text.** A template whose only part is one hole prints as the expression of that hole, with no template literal, when that expression has the TypeScript type `string`: `e` for a `string`, `String.fromCodePoint(e)` for a `char`, `e ?? "null"` for the optional of a `string`, `e === undefined ? "null" : String.fromCodePoint(e)` for the optional of a `char`, and the call itself for a call that returns `string` (a Canoa function, `x.toFixed(d)`, `xs.join(sep)`, `cn_show_T(e)`, `cn_inner_T(e)`, the hidden text functions `cn_p<i>_show(e)` and `cn_p<i>_inner(e)`, and the inner texts `cn_quote(e)` and `cn_quoteChar(e)` of a derived item). A hole of a number or a `bool`, or of the optional of a number or a `bool`, keeps the template literal (`` `${n}` ``, `` `${o ?? "null"}` ``), because the expression itself is not a `string` and `tsc` rejects it where a `string` is needed (TS2322). So `string(x)` (row 115 of section 13), the text of `print` and the templates that row 19 of `legalize` leaves with one hole (`out += item(name)`) print alike (`../toolchain/ir.md`, section 11.4, row 19; ruling R5-016). (CD-ts-18)

### 7.10 Literals

| Canoa | Printed |
| --- | --- |
| a number, a `bool` | section 8 |
| a `string` | a double-quoted string literal with the escapes of ECMAScript |
| a `char` `'a'` | its code `97` (`../language/numbers-and-text.md`, section 2.4) |
| `null` | `undefined` |
| a record literal `{ id: 1, name: "a" }` | `{ id: 1, name: "a", note: undefined }`: every field of the type in type order, a left-out optional field as `undefined`, a left-out field with a default as section 5.1 says |
| a record literal with a spread `{ ...a, id: 2 }` | the fields of lowering (`../toolchain/ir.md`, section 10.2.7): `{ id: 2, name: a.name, note: a.note }`, never a native spread; the values are evaluated in written order (VAL12), so lowering stores in temporaries the values that the type order would move (R1-073) |
| a field `__proto__` in any object literal | the key `["__proto__"]` (R1-033) |
| an array literal `[a, b]` | `[a, b]` |
| an array literal with a spread `[...xs, y]` | `cn_sized([...xs, y])` |
| an empty array of a known type | `[]` |
| a tuple `[a, b]` | `[a, b]`, typed by its annotation `readonly [A, B]` |
| `Map<K, V>()` | `new Map<K, V>()` |
| `Map([[k1, v1], [k2, v2]])` | `new Map<K, V>([[k1, v1], [k2, v2]])` |
| `Set<T>()`, `Set([a, b])` | `new Set<T>()`, `new Set<T>([a, b])` |
| `a..<b`, `a..=b` as a value | `cn_range(a, b, false)`, `cn_range(a, b, true)` (section 12.9) |
| a variant | section 5.2 |

### 7.11 Narrowing

| Canoa | Printed |
| --- | --- |
| `if (x != null) { f(x) }` | `if (x !== undefined) { f(x!); }` |
| `if (x == null) { return }` then `f(x)` | `if (x === undefined) { return; }` then `f(x!)` |
| `if (s is .Circle) { s.radius }` | `if (s.kind === "Circle") { s.radius }` |
| `x is .Red` | `(x === "Red")` |

A narrowed use is an `Unwrap` with `proved` in the IR (`../toolchain/ir.md`, section 4.8, rule 1), and the printer writes `x!`, which is type text (section 15.1). A payload field of a narrowed value is printed by section 5.2, rule 2.

### 7.12 Growth and the size limit

The size of an array, of `Bytes`, of a `Map` and of a `Set` is at most `2^31 - 1` (TYP5). The runtime tests the length on the path that grows the value, and stops at `2^31` elements (TGT6; note of TYP5). (CD-ts-26)

| Growth | Printed |
| --- | --- |
| `xs.push(a, b)` | `xs.push(a, b) > 2147483647 && cn_sizeLimit();` |
| `xs.unshift(a, b)` | `xs.unshift(a, b) > 2147483647 && cn_sizeLimit();` |
| `xs.push(...ys)`, `xs.unshift(...ys)`, and a rest argument with any spread part | `cn_pushAll(xs, [...ys]);`, `cn_spliceAll(xs, 0, 0, [...ys]);`: the runtime function tests the length before it inserts (CD-ts-42) |
| `xs.splice(i, n, a, b)` | `cn_spliceAll(xs, i, n, [a, b])`, which tests the length before it inserts |
| `m.set(k, v)` | `m.set(k, v).size > 2147483647 && cn_sizeLimit();` |
| `s.add(v)` | `s.add(v).size > 2147483647 && cn_sizeLimit();` |
| `xs.concat(ys)`, `xs.flatMap(f)`, a spread literal | the result goes through `cn_sized(...)`, which tests its length |
| `xs.concat(...yss)` | `cn_concatAll(xs, [...yss])`, which tests the length of its result |
| `Array.filled(n, v)`, `Bytes` from an array, `s.bytes()` | the runtime function tests the length |

`cn_sizeLimit()` ends the process under `cn_main` on a server platform: it flushes standard output, writes `RangeError: Invalid array length` to standard error, and exits with status 70. Otherwise it throws `new RangeError("Invalid array length")`, which `cn_isLimit` accepts (section 11.5). This is the rule of every limit (`../language/execution.md`, section 5.6): the text is `<name>: <message>` of the error, and the status 70 is allowed because G10, point 8 fixes no status for a limit.

## 8. Numbers

The number forms are those of `../language/numbers-and-text.md`: the operator tables of sections 5 and 6, the conversions of section 6.5, the index checks of section 6.6, the literals of section 2.4 and the runtime functions of section 14.1. `MAX` in those tables is printed as the literal `9007199254740991`, and `cn_t`, `cn_p`, `cn_x`, `cn_y` and `cn_b` as the scratch locals that `legalize` numbered (`cn_t1`, `cn_t2`, ..., `cn_b1`, ...). The table shows a form of each kind: checked, proved, index check, conversion and division. The forms come from the number lab through that chapter; the checked add and the index read also stand in the shared sample, which ran on Bun and Node (section 19).

| Form | Canoa | Printed |
| --- | --- | --- |
| checked add | `(byTag.get(tag) ?? 0) + 1` | `(cn_t1 = (byTag.get(tag) ?? 0) + 1, cn_t1 !== (cn_t1 \| 0) && (cn_t1 > 9007199254740991 \|\| cn_t1 < -9007199254740991) && cn_overflowTrap(), cn_t1)` |
| checked add in index position | `xs[i + k]` | `xs[cn_t1 = i + k, cn_t1 !== (cn_t1 \| 0) && (cn_t1 > 9007199254740991 \|\| cn_t1 < -9007199254740991) && cn_indexTrap(), cn_t1] ?? cn_indexTrap()`: the index is the form of the checked add with `cn_indexTrap()` in place of `cn_overflowTrap()` (NUM1; `../language/numbers-and-text.md`, sections 3.3.7 and 6.1), with no pair of parentheses inside `[ ]` (section 3.6); the checked `*` in index position changes its trap in the same way |
| checked multiply by a positive literal | `a * 7` | `(cn_t1 = a * 7, cn_t1 !== (cn_t1 \| 0) && (cn_t1 > 9007199254740991 \|\| cn_t1 < -9007199254740991) && cn_overflowTrap(), cn_t1)`: the product is never `-0`, so the form of `+` serves (`../language/numbers-and-text.md`, section 6.1) |
| checked multiply | `a * b` | `(cn_t1 = Math.imul(a, b), cn_t1 !== (cn_t2 = a * b) && ((cn_t2 > 9007199254740991 \|\| cn_t2 < -9007199254740991) && cn_overflowTrap(), cn_t1 = cn_t2), cn_t1)` in a function with no other temporary: `cn_t1` is the scratch local `t` and `cn_t2` the scratch local `p` of the table, both with the prefix `T` (`../toolchain/ir.md`, sections 9.4 and 11.4, row 20) |
| an add that the interval analysis proves (`In53`, `In32`) | `n + 1`, `i + 1` | `(n + 1)`, `((i + 1) \| 0)` |
| index read | `items[0]` | `(items[0] ?? cn_indexTrap())` |
| index read, element optional or a type parameter | `xs[i]` with `xs: T[]` | `((i < 0 \|\| i >= xs.length) && cn_indexTrap(), xs[i] as T)`; with an optional element `xs[i]` has the element type already, and no `as` is written (CD-ts-27) |
| conversion | `Math.floor(x)` to `int` | `(cn_t1 = Math.floor(x), cn_t1 >= -9007199254740991 && cn_t1 <= 9007199254740991 \|\| cn_convTrap(), cn_t1 + 0)` |
| conversion | `char(n)` | `(cn_t1 = n, (cn_t1 < 0 \|\| cn_t1 > 1114111 \|\| cn_t1 >= 55296 && cn_t1 <= 57343) && cn_charTrap(), cn_t1)` |
| division | `a.div(b)` | `(b === 0 && cn_divTrap(), Math.trunc(a / b) + 0)`; `(b === 0 && cn_divTrap(), (a / b) \| 0)` with the mark `In32` |
| remainder | `a % b` | `(b === 0 && cn_divTrap(), a % b + 0)` |
| remainder of a product beyond 32 bits (`In53`) | `(h * 31 + x) % 10007`, with the dividend in `cn_t1` | `(cn_t1 === (cn_t1 \| 0) ? cn_t1 % 10007 + 0 : cn_t1 - Math.trunc(cn_t1 / 10007) * 10007)` |
| float division | `x / y` | `(x / y)` |

1. A literal `2.0` of type `float` prints `2`, and `4.5` prints `4.5` (NUM5; `../language/numbers-and-text.md`, section 2.4). A `float` or `f32` literal whose value is -0 prints `-0`. An `f32` literal prints the `D` of its binary32 value: `0.10000000149011612` for `0.1` (`../language/numbers-and-text.md`, section 2.4). An `i64` literal prints with the suffix `n`. A `char` literal prints its code.
2. The form `xs[i] as T` is the form of `../language/numbers-and-text.md`, section 6.6: without `as T`, `tsc` 7.0.2 gives error TS2322 ("Type 'T | undefined' is not assignable to type 'T'"; verified).
3. A form that reads an operand two times needs simple operands. `legalize` gives each operand that is not simple a scratch local of the role `x` or `y` (`../toolchain/ir.md`, section 9.4, and section 11.4, row 20). The form then starts by storing these operands, left to right: `(cn_t2 = A, cn_t3 = B, <form>)`, where the tables write `cn_x` and `cn_y` (`../language/numbers-and-text.md`, section 1.1).

## 9. Ownership marks

The ownership pass writes its marks into the IR (`../language/values-and-ownership.md`, section 9.2). The TypeScript printer reads them as this section says (VAL4; `../toolchain/ir.md`, section 12.4).

### 9.1 Stores and arguments

| Mark | Printed |
| --- | --- |
| `move` | the value |
| `alias(place)` | the value: the new name refers to the same object |
| `share` | the value |
| `copy(reason, targets)` on an owned type | the copy entry of `FileIr::copy_fns`: `cn_copy_T(e)`, `cn_copy_<n>(e)`, the hidden `cn_p<i>_copy(e)` for a type parameter, `cn_writer(e)` for a `TextWriter` |
| `copy(...)` on a shared or plain type | the value (`../toolchain/ir.md`, section 12.4) |
| `view` | the value |
| `copy-before(reason)` | the copy entry, at the argument |
| an owned argument that is moved | the value |
| an owned argument that is copied | the copy entry |

The reason of a copy never changes its text. These are the reasons, each with the same printed form: `param-stored`, `cannot-move`, `used-later`, `changes-while-viewed`, `shared-across-call`, `copy-in-out`, `capture`, `unproved` and `boundary` (VAL9). The reason `frozen-capture` prints no copy on TypeScript: the capture is the variable itself (VAL7; section 9.2), and the copy still counts in the record of VAL9 (`../language/values-and-ownership.md`, section 11.2). The reason `swift-payload` has no copy on TypeScript (its targets hold only Swift). A copy with the reason `boundary` on TypeScript is part of the conversion of a foreign value (section 14).

Samples from the shared sample (section 19): `best = cn_p0_copy(item);` (`param-stored`: a view of an element is stored), `{ kind: "Ok", value: cn_copy_Item(item) }` (`param-stored`), and `largest<Item>(items, ..., cn_copy_Item)` (the hidden copy argument).

**A task result.** A value that `await t` or `Task.all` gives is a store with the reason `cannot-move` when its type is not plain and not a handle (VAL4; `../language/values-and-ownership.md`, section 9.14). It prints by the rows above (VAL3): `cn_copy_Item(await cn_await(t))` for an owned type, `cn_p<i>_copy(await cn_await(t))` for a type parameter, and `cn_copy_<n>(await cn_all(ts))` for `Task.all` with an owned element type. A shared heap result (`string`, `Bytes`, `Error`, `Range`, a shared enum with an indirect field) prints the value with no copy. A plain result has no mark, and a handle has `share`: both print the value.

### 9.2 Loops, patterns, matches and lambdas

| Mark | Printed |
| --- | --- |
| `for (const x of P)` with `view` or `consume` | `for (const x of P)` |
| `for (const x of P)` with `snapshot(reason)` | `for (const x of cn_copy_T(P))`, with the copy entry of the type of `P` |
| a pattern binding `view(place)` or `moved` | `const a: A = t.f;` |
| a pattern binding `copied(reason)` | `const a: A = cn_copy_T(t.f);` |
| `consumed` on a `match` | no text |
| a direct lambda, a lambda value, `borrowing`, `keeping` | no text: an arrow function |
| a capture with no mark, `share`, `shared` or `moved` | the variable itself |
| a capture `copied(capture)` or `copied(param-stored)` | the lambda becomes `((cn_f1: T): F => <lambda that reads cn_f1>)(cn_copy_T(x))`, with the copy entry of section 9.1: the copy is made when the lambda value is made, and `cn_f<i>` is the `i`-th capture with one of these two marks, from 1 (CD-ts-28) |
| a capture `copied(frozen-capture)` | the variable itself: the lambda and the function share the value (VAL7; section 7.6, rule 2) |
| `consuming` on a call of a prelude method or on a chain node | no text |
| a binding `owner`, `view(place)`, `cell`, `stack-cell(call)` | no text: a TypeScript closure shares the variable (`../toolchain/ir.md`, section 12.4) |
| `changed` | `let` in place of `const` |
| `split` | no text |
| an adapter of a function value with an owned parameter (VAL5) | `(a: A): R => f(cn_copy_A(a))` |
| a function value with hidden parameters | `(a: A): R => f(a, <hidden arguments>)` |

### 9.3 Parameters

| Parameter | Printed |
| --- | --- |
| a read-only parameter `x: T` | `x: T`; the caller passes the value, or its copy for `copy-before` |
| an owned parameter (VAL5) | `x: T`; the caller passes the value when it moves, and the copy entry otherwise |
| `&x: T` of a record, an array, a map, a set or a `TextWriter` (`MutRepr::Native`) | `x: T`; the caller passes the object itself, and the callee changes it in place |
| `&x: T` of any other type (`MutRepr::StoreBack`) | `x: T`; the function returns the new value or a holder (section 9.4) |
| `&self` | as `&x` |

### 9.4 `&` arguments

Row 7 of `legalize` gives each `&` parameter of a type that is not a record, an array, a map, a set or a `TextWriter` the representation `StoreBack` (`../toolchain/ir.md`, section 11.4, row 7). The printed forms, verified (section 19.5):

| Function | Head | Return | Call `f(&a)`, `g(&a, &b)` |
| --- | --- | --- | --- |
| `fn inc(&n: int)` | `function inc(n: number): number` | `return n;` at each exit and at the end | `const cn_t1: number = inc(n); n = cn_t1;` |
| `fn swapSum(&a: int, &b: int): int` | `function swapSum(a: number, b: number): cn_holder_swapSum` | `return { result: a - b, p0: a, p1: b };` | `const cn_t2: cn_holder_swapSum = swapSum(a, b); a = cn_t2.p0; b = cn_t2.p1;` and the value of the call is `cn_t2.result` |
| `fn push(&xs: int[], v: int)` | `function push(xs: number[], v: number): void` | as written | `push(xs, 1);` |

The holder is a type of the declaring module, printed after its function with the visibility of the function: `type cn_holder_swapSum = { result: number; p0: number; p1: number };`. Each `p<i>` keeps the position `i` of the parameter, from 0.

**Copy-in-out.** For the mark `copy-in-out` the caller stores the value of the place in a temporary, passes the temporary, and assigns it back after the call (`../language/values-and-ownership.md`, section 9.12): `let cn_t1: Item = cn_copy_Item(item); rename(cn_t1, "x"); item = cn_t1;` for a record, and the store-back form above with the temporary in place of the place for a `StoreBack` type. The temporary is `changed` in both forms, because the call changes it in place or the store-back assigns it, so it is declared with `let` (`../toolchain/ir.md`, section 11.3, step 12; section 7.1).

**The order of the checks.** When the place of an `&` argument has an `Index`, an `Entry` or an `Unwrap` step that is not proved, row 15 of `legalize` has already hoisted each later argument that is not quiet into a temporary (VAL12, point 4; `../toolchain/ir.md`, section 11.4, row 15): `bump(&counts[i], next())` gets `const cn_t1: number = next();` before the statement of the call, so the index is checked after every argument is evaluated.

## 10. Async

| Canoa | Printed |
| --- | --- |
| `async fn load(id: int): string` | `async function load(id: number): Promise<string>` |
| `async fn tick()` | `async function tick(): Promise<void>` |
| `await load(id)` | `await load(id)` |
| `const t = spawn load(id)` | `const cn_t1: number = id;` then `const t: CnTask<string> = cn_spawn((): Promise<string> => load(cn_t1));` |
| `const t = spawn load(7)` | `const t: CnTask<string> = cn_spawn((): Promise<string> => load(7));` |
| `spawn tick()` as a statement | `cn_spawn((): Promise<void> => tick());` |
| `await t` | `await cn_await(t)`; `cn_copy_T(await cn_await(t))` for an owned `T` (section 9.1) |
| `await Task.all(ts)` | `await cn_all(ts)`; `cn_copy_<n>(await cn_all(ts))` for an owned element type (section 9.1) |
| `await time.sleep(ms)` | `await cn_sleep(ms)` |
| a `Task<T>` type | `CnTask<T>` |

1. The arguments of `spawn` are evaluated and stored before the task starts (`../language/execution.md`, sections 7.3 and 7.9), but an arrow function reads a variable when its body runs. So lowering hoists the stored parts of each `Spawn` into temporaries `cn_t<n>` before the statement, on every target, by the row of `../toolchain/ir.md`, section 9.5. The ownership pass decides the store into each temporary (a move, a copy or a share). The arrow then reads only literals, declared functions and temporaries that no code changes. This is the shape `const a0 = id; const t = cn_spawn(() => load(a0));` of `../language/execution.md`, section 7.9. A temporary is numbered once in its function (`../toolchain/ir.md`, section 9.4), so two `spawn` forms in one block never declare one name twice; one fixed name for each `spawn`, `const cn_a1` before each, gave TS2451 "Cannot redeclare block-scoped variable" with `tsc` 7.0.2 (verified). (CD-ts-29)
2. The body of the task starts after the current task reaches its next `await`: `cn_spawn` starts it with `Promise.resolve().then(start)` (section 12.6).
3. The supervisor of `../language/execution.md`, section 7.8 is the text of section 12.6. It keeps `live`, `unobserved`, `under_main` and `testing`, and for each task its promise and its count of waiters.
4. A program needs only ECMAScript 2025 promises and the host functions of section 12.2 (`queueMicrotask`, `setTimeout`, `setInterval`, `clearInterval`): no npm package. The timer of `../language/execution.md`, section 3.8 keeps a server process alive while tasks are live (section 11.1).
5. The prototype `tasks.cn.ts` of section 19.5 spawns four tasks, two of them with stored arguments `cn_t1` and `cn_t2` in one block, waits for three with `Task.all`, and awaits one of them again.

## 11. The start function, traps, module state and tests

### 11.1 The start function `cn_main`

The entry module of a program gets the item `Main` named `cn_main` (MOD3; `../language/execution.md`, sections 3.5 and 3.6). It is printed after the function `main`, and it is exported. Its text for each of the eight forms of `main` (CD-ts-30):

| `main` | `cn_main` |
| --- | --- |
| `export fn main()` | `export function cn_main(): void { cn_start(false); try { main(); cn_end(0); } catch (cn_e) { cn_mainTrap(cn_e); } }` |
| `export fn main(): int` | `export function cn_main(): void { cn_start(false); try { cn_end(main()); } catch (cn_e) { cn_mainTrap(cn_e); } }` |
| `export fn main(args: string[])` | as the first row, with `main(cn_args())` |
| `export fn main(args: string[]): int` | as the second row, with `main(cn_args())` |
| `export async fn main()` | `export function cn_main(): void { cn_start(true); main().then((): void => cn_end(0)).catch(cn_mainTrap); }` |
| `export async fn main(): int` | `export function cn_main(): void { cn_start(true); main().then(cn_end).catch(cn_mainTrap); }` |
| `export async fn main(args: string[])` | as the fifth row, with `main(cn_args())` |
| `export async fn main(args: string[]): int` | as the sixth row, with `main(cn_args())` |

The printer writes the function on several lines, as every function (section 19.2 shows one). The steps of `../language/execution.md`, section 3.6 map to the runtime functions of section 12.5:

| Step | Where |
| --- | --- |
| 1, the mark and the terminal test | `cn_start`: `cn_underMain = true`; on a server platform the terminal test of point 2, one time |
| 2, the handlers | `cn_start`: on a server platform `exit` runs `cn_flush`, and `uncaughtException` and `unhandledRejection` run `cn_mainTrap`; in a browser the `error` and `unhandledrejection` events of `globalThis` run `cn_mainTrap` |
| 3, the isolate | the realm of the module: nothing to print |
| 4, the arguments | `cn_args()`: `process.argv.slice(2)`, each element with `toWellFormed()`, on a server platform, `[]` in a browser, a library and a test program |
| 5, the timer | `cn_start(true)` for an async `main`; `cn_spawn` when `live` goes from 0 to 1 (section 12.6) |
| 6, the call of `main` | the text of the table |
| 7, a trap | `cn_mainTrap` (section 11.5) |
| 8, the status | `cn_end(status)`: a status outside `0..=255` is the conversion trap |
| 9 to 12, the end | `cn_end` sets `process.exitCode` to the status, or 70 after an unobserved trap; the timer is cleared when `main` has returned and `live` is 0 |

1. `cn_start(true)` arms the keep-alive timer `setInterval(cn_noop, 2147483647)` at once; `cn_start(false)` arms it only when a task is spawned. `cn_spawn` arms it whenever `live` goes from 0 to 1 and it is not armed. This is the rule of ASY6 and of `../language/execution.md`, section 3.6, step 5. Before the first `spawn` under a `main` that is not `async`, only synchronous code of `main` runs, so the timer cannot keep anything alive, and `cn_end` clears it at the end of `main` when `live` is 0. So TypeScript does not read whether the program uses async, and `EmitOptions::uses_async` is false on TypeScript. (CD-ts-31)
2. The terminal test uses `isatty(1)` of `node:tty`, not `process.stdout.isTTY`: reading `process.stdout` makes Node create the stream object, which can switch a pipe to non-blocking mode. The test is the one of STR7: made one time, when `cn_main` starts. It first asks `fstatSync(1)` of `node:fs`, which `print` needs in any case: only a character device can be a terminal, so a program whose output is a file or a pipe never loads `node:tty`. When `fstatSync` throws, `isatty(1)` decides. On Bun, where `print` does not use `node:fs`, the test is `process.binding("tty_wrap").isTTY(1)`, which loads no module; a host with no such binding takes the test above. (CD-ts-32, CD-ts-60)
3. The runtime installs no handler for `SIGINT` or `SIGTERM` (`../language/execution.md`, section 3.8).
4. `process.exit(code)` prints `cn_exit(code)`: a code outside `0..=255` is the conversion trap; otherwise the runtime flushes standard output and calls `process.exit(code)`.

### 11.2 The entry file

The entry file of a program is a TypeScript file of the host project. It imports `cn_main` and calls it. On a server platform the template writes `src/entry.ts` (issue 10; section 17.2):

```ts
import { cn_main } from "./main.cn.ts";
cn_main();
```

Under Vite and under the Bun loader the specifier is `./main.cn`. The scratch host of `canoa run` and `canoa test` writes its own `cn_entry.ts` (`../toolchain/cli-and-projects.md`, section 11.2). The native entry of a `public` function, which `../language/interop.md`, section 10.1 also calls a native entry, is section 5.10.

### 11.3 Standard output

`print(x)` prints `cn_print(<text>)` (STR7). TypeScript evaluates the argument before the call, so `cn_print` always gets the whole text (STR7). The runtime text is section 12.3. Its rules:

1. In a browser, `cn_print(text)` is `console.log(text)` (STR7, G9).
2. On a server platform the runtime encodes `text + "\n"` with `cn_utf8Encode`.
3. Without `cn_main` (a library) and when standard output is a terminal, the runtime writes the bytes at once (STR7; ERR3, point 7; lead decision L2).
4. Otherwise it keeps the bytes in its buffer of at most 65,536 bytes. A line that does not fit flushes the buffer first. A line longer than 65,536 bytes is written at once, after the flush. When a line goes into an empty buffer, the runtime queues `cn_flush` with `queueMicrotask`, so the buffer is empty before the isolate waits for any event (STR7; CD-execution-60).
5. `cn_flush` writes the buffer with one write. The write calls `fs.writeSync(fd, bytes)` until every byte is written. On `EAGAIN` (standard output is a full pipe in non-blocking mode) it waits 1 ms with `Atomics.wait` on a private `Int32Array` and writes again. Any other error ends the write and is ignored (STR7; ERR3, point 5).
6. **`RtOp::Flush`** prints the statement `if (cn_outSize !== 0) cn_flush();` before the statement of each `extern fn` call (`../toolchain/ir.md`, section 7.4; STR7; lead decision L2). `cn_outSize` is an exported live binding of the runtime. With an empty buffer the statement is one length test. (CD-ts-33)
7. The flush points of `../language/execution.md`, section 3.7 are: the microtask of rule 4; before a trap line (`cn_mainTrap`, `cn_lost`, the test trap); `cn_exit`; the `exit` handler of the process; the end of the test program; each `print` on a terminal (by rule 3); each `RtOp::Flush`.
8. **On Bun** (the global `Bun` exists) the buffer is one string and the write is `console.log(text)`. `node:fs` takes 3.5 MB of memory there and `node:tty` 2.4 MB, so a program that only prints loads neither. The buffer holds fewer than 21,845 UTF-16 units, and a unit is at most 3 bytes, so the bound of rule 4 holds; a text of 21,845 units or more is written at once, after the flush. `console.log` of Bun with one text writes it as it is (a `%` has no meaning), writes to the descriptor before it returns, waits for a full pipe, and ignores an error. A trap line and the other lines of standard error use `fs.writeSync(2, bytes)` of rule 5. (CD-ts-60)
9. **The memory of a start on Bun.** Each part of the engine that a program uses for the first time brings in pages of the program file of Bun, 64 KB at a time, and they count as memory of the process. The first regular expression takes 0.3 MB of a small program, and part of it already when the engine reads the text of a function that is never called. So the runtime items that most programs use (the start, `print`, `int.parse`, the traps) hold no regular expression.

The flush before a wait and the write on `EAGAIN` were run as prototypes on Bun 1.4 and Node 26.14.0 (section 19.5): a line printed before `await cn_sleep(300)` reached a pipe 300 ms before the next line, and 2,020,000 bytes written to a non-blocking pipe with a slow reader arrived complete and in order after 690 to 695 (Bun) and 632 to 633 (Node) `EAGAIN` waits in two runs.

### 11.4 Module state

A top-level `const` or `let` is an item `State` (`../toolchain/ir.md`, section 10.2.11; VAL8; `../language/execution.md`, section 4).

| Item | Printed |
| --- | --- |
| `StateInit::Constant(e)`, `const` | `const x: T = e;` (`export const` when exported) |
| `StateInit::Constant(e)`, `let` | `let x: T = e;` (`export let` when exported) |
| `StateInit::Lazy(block)` | `let x: T;`, `let cn_cell_x: number = 0;` and the access function `cn_get_x` of section 5.6; the initializer is the expression of `return e`, or an arrow function called in place when the block has more statements: `x = ((): T => { <block> })();` |
| an exported `let` (both kinds) | the write function `export function cn_set_x(cn_v: T): void { x = cn_v; }`, and for a lazy cell `{ cn_get_x(); x = cn_v; }` (CD-execution-21) |
| `StateInit::Part { of, steps }` over a constant cell | `const a: A = cn_state_a[0];` or `let a: A = cn_state_a.x;`: the part is its own binding |
| `StateInit::Part` over a lazy cell, private | no declaration: each use reads `cn_get_cn_state_a("a")[0]` |
| `StateInit::Part` over a lazy cell, exported | `export function cn_get_a(): A { return cn_get_cn_state_a("a")[0]; }`; for a part of a `let`, also `export function cn_set_a(cn_v: A): void { cn_get_cn_state_a("a"); (cn_state_a as [A, B])[0] = cn_v; }` (`../language/execution.md`, section 4.7: another module writes a `let` through a function of the declaring module) |

1. The value of a lazy cell is held in a private `let` that has the user name `x`, and its state in `cn_cell_x`; the value of a pattern cell is held in `cn_state_<first>`, and its state in `cn_cell_cn_state_<first>`. So every name is one of `../toolchain/ir.md`, section 12.5, and no other module can read the value before it exists. (CD-ts-34)
2. The access function of a pattern cell over a lazy initializer takes the name of the part that is used, so that the trap names it (`../language/execution.md`, section 4.7). Its texts are `<name> is used while it is being initialized` and `initializer of <name> failed`.
3. `try ... finally` sets the state 3 when the initializer leaves by a trap or a limit, and the exception goes on.

Reads and writes (VAL12: a write uses the binding first, before the indexes and the value):

| Use | Same module, plain | Same module, lazy | Other module, plain | Other module, lazy |
| --- | --- | --- | --- | --- |
| read `x` | `x` | `cn_get_x()` | `x` (a live import) | `cn_get_x()` |
| `x = v` | `x = v;` | `cn_get_x(); x = v;` | `cn_set_x(v);` | `cn_get_x(); cn_set_x(v);` |
| `x op= e` | the form of section 7.2 | `x = <the form of cn_get_x() op e>;` | `cn_set_x(<the form of x op e>);` | `cn_set_x(<the form of cn_get_x() op e>);` |
| `x.f = v`, `x[i] = v` on a record or an array | `x.f = v;` | `cn_get_x().f = v;` | `x.f = v;` | `cn_get_x().f = v;` |
| `f(&x)`, `x` of a `StoreBack` type | `const cn_t1: T = f(x); x = cn_t1;` | `const cn_t1: T = f(cn_get_x()); x = cn_t1;` | `const cn_t1: T = f(x); cn_set_x(cn_t1);` | `const cn_t1: T = f(cn_get_x()); cn_set_x(cn_t1);` |
| `f(&x)`, `x` of a `Native` type | `f(x);` | `f(cn_get_x());` | `f(x);` | `f(cn_get_x());` |
| a part `a` of a lazy `let` pattern, `a = v` | | `cn_get_cn_state_a("a"); (cn_state_a as [A, B])[0] = v;` | | `cn_set_a(v);` |

With a holder the store reads `cn_t1.p<i>`. The write of a part of a pattern cell writes the place of the part in the value of the cell. Each tuple on the path is written as its mutable tuple type, `(cn_state_a as [A, B])[0]`, because a tuple is `readonly` (section 4, rule 2); a record field is written as it is: `cn_state_x.x = v;`. The access function names `cn_get_x`, `cn_set_x` and `cn_cell_x` are those of `../toolchain/ir.md`, section 12.5. (CD-ts-35)

### 11.5 Traps and limits

A trap throws an `Error` whose message is the whole trap line and which carries the own property `Symbol.for("canoa.trap")` with the value `true` (TGT2; `../language/execution.md`, section 5.5). `cn_isTrap(e)` tests that property; it uses no `instanceof`, so a trap of another copy of the runtime is a trap too.

| Kind | Trap line after `canoa: trap: ` | Raised by |
| --- | --- | --- |
| index | `index out of range` | `cn_indexTrap()` in the index forms (section 8) |
| null | `null value` | `cn_trapNull()` in `(x ?? cn_trapNull())` |
| overflow | `integer overflow` | `cn_overflowTrap()` in the checked forms |
| division | `division by zero` | `cn_divTrap()` |
| conversion | `conversion out of range` | `cn_convTrap()` in the number forms, in `cn_end` and `cn_exit`, and in the entry conversions of `../language/interop.md`, section 9.4 |
| exponent | `negative exponent` | `cn_intPow` |
| char | `invalid char` | `cn_charTrap()`, also in the entry conversions |
| argument | `invalid argument` | `cn_argTrap()` and the runtime functions of section 12 |
| assertion | `assertion failed` | `cn_assert`, `cn_assertEqual` |
| foreign | `foreign exception` | not thrown: an exception that is not a trap and not a limit gets this line when the runtime reports it (`cn_line`) |
| thread | `wrong thread` | never on TypeScript: one isolate runs all Canoa code |
| cycle | `<name> is used while it is being initialized` | the access function of a lazy cell |
| failed | `initializer of <name> failed` | the access function of a lazy cell |
| message | the message | `cn_trap(message)` for `trap(message)` |

**Native failures.** The generated code relies on no native failure of TypeScript (`../language/execution.md`, section 5.6): every kind of the table is tested by printed code or by the runtime and thrown by `cn_trap`. So at a boundary and in a native entry (section 5.10) an exception that is neither a trap nor a limit is always a foreign exception, and `cn_line` gives it the line `canoa: trap: foreign exception`.

**Reporting.** Under `cn_main` on a server platform `cn_mainTrap(e)` flushes standard output, writes the trap line and a line feed to file descriptor 2, and calls `process.exit(70)`. In a browser it writes the line with `console.error`, and the page goes on. Without `cn_main` (a library) the runtime catches nothing: the trap reaches the host as the marked `Error` (ERR3, point 7).

**Limits** (`../language/execution.md`, section 5.6). `cn_isLimit(e)` is true for a `RangeError` whose message starts with `Maximum call stack size exceeded` or is one of `Invalid string length`, `Invalid array length`, `Map maximum size exceeded`, `Set maximum size exceeded`, `Array buffer allocation failed` and `Out of memory`, and for an `Error` named `InternalError` with the message `too much recursion`. A limit is not a trap. Under `cn_main` on a server platform the runtime flushes standard output, writes `<name>: <message>` of the error to standard error, and exits with status 70. Otherwise it throws the error again from a microtask, so the host sees it as an uncaught error.

**The library case** (`../language/execution.md`, section 5.8). A host imports `cn_isTrap` and the type `CnTrap` from the runtime by the specifier of its layout: `./cn_rt.ts` or the relative path to `<out>/cn_rt.ts` on disk, and `virtual:canoa/runtime` under Vite and the Bun loader (section 3.2). (CD-ts-36) `tsc` finds the types of `virtual:canoa/runtime` through the `paths` of `.canoa/tsconfig.json`: the runtime mirror, or the runtime file of the check folder (section 15.4; FFI8).

```ts
import { mean } from "./stats.cn.ts";
import { cn_isTrap } from "./cn_rt.ts";

try {
  mean([]);
} catch (e) {
  if (cn_isTrap(e)) console.error((e as Error).message); // canoa: trap: division by zero
}
```

### 11.6 `cn_error`

`cn_error(e: unknown): CnError` turns a caught native exception into a Canoa `Error` (`../language/interop.md`; ERR5): for `e instanceof Error` it gives `{ name: e.name, message: e.message }`; for any other value `{ name: "Error", message: String(e) }`. So a host function that throws `new Error("no such key")` gives the text `failed: no such key` in `` `failed: ${error.message}` ``. (CD-ts-37)

### 11.7 Tests

With `EmitOptions::tests` the printer writes each test as `cn_test_<index>` (section 5.9) and the project file `cn_test.ts`. For the module `counter.cn` of `../language/execution.md`, section 8.5:

```ts
// Generated by canoa from canoa.json. Do not edit.
import { cn_runTests } from "./cn_rt.ts";
import * as cn_m1 from "./src/counter.cn.ts";

export function cn_test_main(): void {
  void cn_runTests([
    { name: "first", file: "counter.cn", line: 8, run: cn_m1.cn_test_0 },
    { name: "second", file: "counter.cn", line: 12, run: cn_m1.cn_test_1 },
    { name: "traps", file: "counter.cn", line: 16, run: cn_m1.cn_test_2 },
    { name: "fresh", file: "counter.cn", line: 21, run: cn_m1.cn_test_3 },
  ]);
}
```

1. The modules are imported as name spaces `cn_m1`, `cn_m2`, ... in the order of `../language/execution.md`, section 8.3, rule 2; the tests follow in that order. `file` is the path relative to the source folder; `line` is the line of the keyword `test` (8, 12, 16 and 21 in `counter.cn`, so a trap in "traps" writes `at counter.cn:16`, as section 8.5 of that chapter expects). These names belong to the project file. (CD-ts-38)
2. `cn_runTests` follows `../language/execution.md`, sections 8.3 to 8.5: it sets `testing`, runs `cn_start(true)`, starts at the test that `process.argv[2]` names (or writes `canoa: unknown test <name>` to standard error and exits with status 2), runs each body and then `cn_waitAll()`, writes `ok <name>` or the `FAILED` line through the buffer of `print`, and at the end flushes, clears the timer and sets the status 0. A trap in a test writes the `FAILED` line with the trap line without `canoa: ` and the line of the keyword `test`, flushes, writes the trap line to standard error and exits with status 70. The text is section 12.7.

## 12. The runtime

### 12.1 The file

The runtime is one module, `cn_rt.ts`, for each build unit (TGT6). Its place and its specifier in each layout are section 3.2. It starts with the header line `// Generated by canoa from canoa.json. Do not edit.`

1. Its text depends only on the platform: the only line that differs is `const cn_server: boolean = true;`, which is `false` for the platform `browser` (CD-ts-39).
2. A build that writes files gives the runtime only the items that the build unit uses: `RuntimeNeeds` has one bit for each item that a module imports, `canoa test` adds `cn_runTests`, a module with a generic `public` function adds the functions of section 5.5 that a native caller passes for a type with no derived item (`cn_id` to `cn_quoteChar`, `cn_quote`, `cn_strCompare` and `cn_floatCompare`; CD-ts-61), and the text keeps each item that a kept item names. Every exported type and `cn_isTrap` stay, because a host may import them. Two builds write every item, used or not. In memory (the Vite plugin and the Bun loader), the loader asks for the runtime before it compiles the first module (`../toolchain/npm-and-vite.md`, section 7), so the text cannot depend on the modules; there a bundler drops the exports that no module imports. The conformance build shares one runtime between its cases. (CD-ts-40)
3. The runtime has no class, no `#private` field and no `instanceof` on a type of its own (TGT2). It needs no npm package and no type package (section 2.3).
4. TypeScript needs no map and no set of its own: the keys of `Map` and `Set` are hashable simple types, whose native equality is Canoa equality (TYP5). The runtime declares no `CnMap`, `CnSet` and `CnTuple2` to `CnTuple6`; these names of `../language/interop.md`, section 9.5 belong to other targets.

The core of the runtime follows in full, in the order of the file (sections 12.2 to 12.8). The shared sample and the prototypes of section 19 were verified with this runtime; rulings R5-015 and R5-044 update the hidden text functions and environment conversion below. Sections 12.9 to 12.13 list the other items with their signatures; their bodies follow the algorithms of the chapters that each row names.

### 12.2 Host access

```ts
// Generated by canoa from canoa.json. Do not edit.
type CnFs = { writeSync(fd: number, data: Uint8Array): number };
type CnTty = { isatty(fd: number): boolean };
type CnProcess = {
  readonly argv: string[];
  readonly env: Record<string, string | undefined>;
  exitCode: number | undefined;
  exit(code: number): never;
  on(event: string, listener: (value: unknown) => void): unknown;
  getBuiltinModule(id: string): unknown;
};
type CnHost = {
  readonly process: CnProcess;
  readonly console: { log(text: string): void; error(text: string): void };
  readonly performance: { now(): number };
  queueMicrotask(f: () => void): void;
  setTimeout(f: () => void, ms: number): unknown;
  setInterval(f: () => void, ms: number): unknown;
  clearInterval(id: unknown): void;
  addEventListener(type: string, f: (event: { readonly error?: unknown; readonly reason?: unknown }) => void): void;
  readonly TextEncoder: new () => { encode(text: string): Uint8Array };
  readonly TextDecoder: new (label: string, options: { fatal: boolean; ignoreBOM: boolean }) => { decode(bytes: Uint8Array): string };
};
const cn_g: CnHost = globalThis as unknown as CnHost;
const cn_server: boolean = true;
```

The runtime reaches the host only through `cn_g`, a typed view of `globalThis`, and through `process.getBuiltinModule` for `node:fs` and `node:tty`. So it compiles with `lib` set to `es2025` alone, and a browser never loads a Node module (CD-ts-1).

### 12.3 Text and standard output

```ts
const cn_encoder = new cn_g.TextEncoder();
const cn_decoder = new cn_g.TextDecoder("utf-8", { fatal: true, ignoreBOM: true });
let cn_flat: number = 0;
export function cn_utf8Encode(s: string): Uint8Array {
  cn_flat ^= s.charCodeAt(0);
  return cn_encoder.encode(s);
}
export function cn_utf8Decode(b: Uint8Array): string | undefined {
  try {
    return cn_decoder.decode(b);
  } catch {
    return undefined;
  }
}
export function cn_quote(s: string): string {
  return "\"" + s.replace(/["\\\u0000-\u001f]/g, cn_escape) + "\"";
}
function cn_escape(c: string): string {
  if (c === "\"") return "\\\"";
  if (c === "\\") return "\\\\";
  if (c === "\n") return "\\n";
  if (c === "\r") return "\\r";
  if (c === "\t") return "\\t";
  return "\\u{" + c.charCodeAt(0).toString(16) + "}";
}
let cn_underMain: boolean = false;
let cn_tty: boolean = false;
let cn_out: Uint8Array[] = [];
export let cn_outSize: number = 0;
let cn_fs: CnFs | undefined;
let cn_sleeper: Int32Array | undefined;
function cn_write(fd: number, b: Uint8Array): void {
  const fs = (cn_fs ??= cn_g.process.getBuiltinModule("node:fs") as CnFs);
  let done = 0;
  while (done < b.length) {
    try {
      done += fs.writeSync(fd, done === 0 ? b : b.subarray(done));
    } catch (e) {
      if ((e as { code?: unknown } | null)?.code !== "EAGAIN") return;
      Atomics.wait((cn_sleeper ??= new Int32Array(new SharedArrayBuffer(4))), 0, 0, 1);
    }
  }
}
export function cn_flush(): void {
  if (cn_outSize === 0) return;
  const parts = cn_out;
  const all = parts.length === 1 ? parts[0]! : new Uint8Array(cn_outSize);
  cn_out = [];
  cn_outSize = 0;
  if (parts.length > 1) {
    let at = 0;
    for (const p of parts) {
      all.set(p, at);
      at += p.length;
    }
  }
  cn_write(1, all);
}
export function cn_print(text: string): void {
  if (!cn_server) {
    cn_g.console.log(text);
    return;
  }
  const b = cn_utf8Encode(text + "\n");
  if (!cn_underMain || cn_tty) {
    cn_write(1, b);
    return;
  }
  if (cn_outSize + b.length > 65536) cn_flush();
  if (b.length > 65536) {
    cn_write(1, b);
    return;
  }
  if (cn_outSize === 0) cn_g.queueMicrotask(cn_flush);
  cn_out.push(b);
  cn_outSize += b.length;
}
function cn_writeErr(line: string): void {
  if (cn_server) cn_write(2, cn_utf8Encode(line + "\n"));
  else cn_g.console.error(line);
}
```

`cn_flat` keeps the result of the read that flattens a rope (`../language/numbers-and-text.md`, section 11.6). `cn_quote` is the inner text of a `string`, and `cn_quoteChar` (section 12.8) is the inner text of a `char` (STR7; `$Quote`). The output rules are section 11.3; on Bun `cn_print` and `cn_flush` first take the path of its rule 8.

### 12.4 Traps, limits and errors

```ts
export type CnTrap = Error;
const cn_mark: symbol = Symbol.for("canoa.trap");
export function cn_trap(text: string): never {
  const e = new Error("canoa: trap: " + text);
  Object.defineProperty(e, cn_mark, { value: true });
  throw e;
}
export function cn_isTrap(e: unknown): boolean {
  return typeof e === "object" && e !== null && Reflect.get(e, cn_mark) === true;
}
export function cn_indexTrap(): never { return cn_trap("index out of range"); }
export function cn_trapNull(): never { return cn_trap("null value"); }
export function cn_overflowTrap(): never { return cn_trap("integer overflow"); }
export function cn_divTrap(): never { return cn_trap("division by zero"); }
export function cn_convTrap(): never { return cn_trap("conversion out of range"); }
export function cn_charTrap(): never { return cn_trap("invalid char"); }
export function cn_argTrap(): never { return cn_trap("invalid argument"); }
export function cn_unreachable(): never { throw new Error("canoa: unreachable"); }
function cn_line(e: unknown): string {
  return cn_isTrap(e) ? (e as Error).message : "canoa: trap: foreign exception";
}
const cn_limitTexts: readonly string[] = ["Invalid string length", "Invalid array length", "Map maximum size exceeded", "Set maximum size exceeded", "Array buffer allocation failed", "Out of memory"];
export function cn_isLimit(e: unknown): boolean {
  if (e instanceof RangeError) return e.message.startsWith("Maximum call stack size exceeded") || cn_limitTexts.includes(e.message);
  return e instanceof Error && e.name === "InternalError" && e.message === "too much recursion";
}
function cn_limit(e: unknown): void {
  if (cn_server && cn_underMain) {
    cn_flush();
    cn_writeErr(e instanceof Error ? e.name + ": " + e.message : String(e));
    cn_g.process.exit(70);
  }
  cn_g.queueMicrotask(() => {
    throw e;
  });
}
export function cn_sizeLimit(): never {
  const e = new RangeError("Invalid array length");
  if (cn_server && cn_underMain) cn_limit(e);
  throw e;
}
export type CnError = { readonly name: string; readonly message: string };
export function cn_error(e: unknown): CnError {
  return e instanceof Error ? { name: e.name, message: e.message } : { name: "Error", message: String(e) };
}
export function cn_show_CnError(x: CnError): string {
  return x.message === "" ? x.name : x.name === "" ? x.message : x.name + ": " + x.message;
}
```

`cn_unreachable` stands where the IR holds `Unreachable`; it never runs.

### 12.5 Start and end

```ts
let cn_mainDone: boolean = false;
let cn_unobserved: boolean = false;
let cn_testing: boolean = false;
let cn_live: number = 0;
let cn_timer: unknown;
function cn_noop(): void {}
function cn_arm(): void {
  if (cn_server && cn_timer === undefined) cn_timer = cn_g.setInterval(cn_noop, 2147483647);
}
function cn_disarm(): void {
  if (cn_timer === undefined) return;
  cn_g.clearInterval(cn_timer);
  cn_timer = undefined;
}
export function cn_start(keepAlive: boolean): void {
  cn_underMain = true;
  if (cn_server) {
    const p = cn_g.process;
    cn_tty = (p.getBuiltinModule("node:tty") as CnTty).isatty(1);
    p.on("exit", cn_flush);
    p.on("uncaughtException", cn_mainTrap);
    p.on("unhandledRejection", cn_mainTrap);
    if (keepAlive) cn_arm();
  } else {
    cn_g.addEventListener("error", (event) => cn_mainTrap(event.error));
    cn_g.addEventListener("unhandledrejection", (event) => cn_mainTrap(event.reason));
  }
}
export function cn_args(): string[] {
  if (!cn_server || !cn_underMain || cn_testing) return [];
  const args = cn_g.process.argv.slice(2);
  for (let i = 0; i < args.length; i++) args[i] = args[i]!.toWellFormed();
  return args;
}
export function cn_end(status: number): void {
  if (status < 0 || status > 255) cn_convTrap();
  cn_mainDone = true;
  if (cn_server) cn_g.process.exitCode = cn_unobserved ? 70 : status;
  if (cn_live === 0) cn_disarm();
}
export function cn_mainTrap(e: unknown): void {
  if (cn_isLimit(e)) return cn_limit(e);
  if (cn_testing) return cn_testTrap(e);
  cn_flush();
  cn_writeErr(cn_line(e));
  if (cn_server) cn_g.process.exit(70);
}
export function cn_exit(code: number): never {
  if (code < 0 || code > 255) cn_convTrap();
  cn_flush();
  return cn_g.process.exit(code);
}
```

### 12.6 The supervisor

```ts
export type CnTask<T> = { readonly p: Promise<T>; waiters: number };
let cn_idle: (() => void)[] = [];
export function cn_spawn<T>(start: () => T | Promise<T>): CnTask<T> {
  cn_live += 1;
  if (cn_underMain) cn_arm();
  const t: CnTask<T> = { p: Promise.resolve().then(start), waiters: 0 };
  t.p.then(() => cn_finish(t, false, undefined), (e: unknown) => cn_finish(t, true, e));
  return t;
}
function cn_finish(t: CnTask<unknown>, failed: boolean, e: unknown): void {
  cn_live -= 1;
  if (failed && t.waiters === 0) cn_lost(e);
  if (cn_live !== 0) return;
  const idle = cn_idle;
  cn_idle = [];
  for (const f of idle) f();
  if (cn_mainDone) cn_disarm();
}
function cn_lost(e: unknown): void {
  if (cn_isLimit(e)) return cn_limit(e);
  if (cn_testing) return cn_testTrap(e);
  cn_flush();
  cn_writeErr(cn_line(e));
  cn_unobserved = true;
  if (cn_server && cn_underMain) cn_g.process.exitCode = 70;
}
export function cn_await<T>(t: CnTask<T>): Promise<T> {
  t.waiters += 1;
  return t.p;
}
export async function cn_all<T>(ts: readonly CnTask<T>[]): Promise<T[]> {
  for (const t of ts) t.waiters += 1;
  const results = await Promise.allSettled(ts.map((t) => t.p));
  const values: T[] = [];
  for (const r of results) {
    if (r.status === "rejected") throw r.reason;
    values.push(r.value);
  }
  return values;
}
export function cn_waitAll(): Promise<void> {
  return cn_live === 0 ? Promise.resolve() : new Promise<void>((resolve) => { cn_idle.push(() => resolve()); });
}
export function cn_sleep(ms: number): Promise<void> {
  return new Promise<void>((resolve) => { cn_timeout(resolve, ms); });
}
function cn_timeout(done: () => void, ms: number): void {
  const step = ms <= 0 ? 0 : ms > 2147483647 ? 2147483647 : ms;
  cn_g.setTimeout(() => (ms - step > 0 ? cn_timeout(done, ms - step) : done()), step);
}
```

This is the contract of `../language/execution.md`, section 7.8: `cn_spawn`, `finish` (`cn_finish`), `cn_await`, `cn_all`, `cn_wait_all` (`cn_waitAll`), `cn_trap`, `cn_flush` and `cn_exit`. A task is a record of its promise and its count of waiters; the handler of its end is attached when the task is made, so no rejection is ever unhandled. An unobserved trap is `cn_lost`. `cn_sleep` is `time.sleep`: a `ms` of 0 or less still waits for one timer turn, and a long wait runs in steps of at most `2^31 - 1` ms (`../language/prelude-and-std.md`, `time`).

### 12.7 Tests

```ts
export type CnTest = { readonly name: string; readonly file: string; readonly line: number; readonly run: () => void | Promise<void> };
let cn_test: CnTest = { name: "", file: "", line: 0, run: cn_noop };
let cn_failure: string | undefined;
export function cn_failTest(message: string, line: number): void {
  cn_failure ??= message.replaceAll("\n", "\\n") + " at " + cn_test.file + ":" + line;
}
function cn_testTrap(e: unknown): void {
  const line = cn_line(e);
  cn_print("FAILED " + cn_test.name + ": " + line.slice(7).replaceAll("\n", "\\n") + " at " + cn_test.file + ":" + cn_test.line);
  cn_flush();
  cn_writeErr(line);
  cn_g.process.exit(70);
}
export async function cn_runTests(tests: readonly CnTest[]): Promise<void> {
  cn_testing = true;
  cn_start(true);
  const first = cn_g.process.argv[2];
  let i = first === undefined ? 0 : tests.findIndex((t) => t.name === first);
  if (i < 0) {
    cn_writeErr("canoa: unknown test " + first);
    cn_g.process.exit(2);
  }
  for (; i < tests.length; i++) {
    cn_test = tests[i]!;
    cn_failure = undefined;
    try {
      await cn_test.run();
    } catch (e) {
      cn_mainTrap(e);
    }
    await cn_waitAll();
    cn_print(cn_failure === undefined ? "ok " + cn_test.name : "FAILED " + cn_test.name + ": " + cn_failure);
  }
  cn_flush();
  cn_disarm();
  cn_g.process.exitCode = 0;
}
```

### 12.8 Values and the functions for type arguments

```ts
export type CnResult<T, E> = { readonly kind: "Ok"; value: T } | { readonly kind: "Err"; error: E };
export type CnKnown<V> = 0 extends 1 & V ? never : unknown;
export function cn_known<CnV>(cn_v: CnV & CnKnown<CnV>): CnV {
  return cn_v;
}
export function cn_envGet(name: string): string | undefined {
  if (name === "" || name.includes("=") || name.includes("\u0000")) return undefined;
  let v: string | undefined;
  try {
    v = cn_g.process.env[name];
  } catch (e) {
    if (e instanceof Error && e.name === "InvalidData") return undefined;
    throw e;
  }
  return typeof v === "string" ? v.toWellFormed() : undefined;
}
export function cn_monotonic(): number {
  return cn_g.performance.now();
}
export function cn_floatCompare(a: number, b: number): number {
  if (a < b) return -1;
  if (a > b) return 1;
  if (a === b) return 0;
  return a === a ? -1 : b === b ? 1 : 0;
}
export function cn_assert(condition: boolean, _message: string | undefined): void {
  if (!condition) cn_trap("assertion failed");
}
export function cn_assertEqual<T>(actual: T, expected: T, eq: (a: T, b: T) => boolean, _show: (v: T) => string, _inner: (v: T) => string): void {
  if (!eq(actual, expected)) cn_trap("assertion failed");
}
export function cn_id<T>(v: T): T {
  return v;
}
export function cn_eqPlain<T>(a: T, b: T): boolean {
  return a === b;
}
export function cn_cmpNumber(a: number, b: number): number {
  return a < b ? -1 : a > b ? 1 : 0;
}
export function cn_cmpBig(a: bigint, b: bigint): number {
  return a < b ? -1 : a > b ? 1 : 0;
}
export function cn_cmpBool(a: boolean, b: boolean): number {
  return a === b ? 0 : a ? 1 : -1;
}
export function cn_showPlain(v: number | bigint | boolean): string {
  return String(v);
}
export function cn_showChar(c: number): string {
  return String.fromCodePoint(c);
}
export function cn_quoteChar(c: number): string {
  return cn_quote(String.fromCodePoint(c));
}
export function cn_sized<T>(xs: T[]): T[] {
  return xs.length > 2147483647 ? cn_sizeLimit() : xs;
}
export function cn_intPow(a: number, b: number): number {
  if (b < 0) cn_trap("negative exponent");
  let r = 1;
  let x = a;
  let n = b;
  while (n > 0) {
    if (n % 2 === 1) {
      r *= x;
      if (r > 9007199254740991 || r < -9007199254740991) cn_overflowTrap();
    }
    n = Math.floor(n / 2);
    if (n > 0) {
      x *= x;
      if (x > 9007199254740991) cn_overflowTrap();
    }
  }
  return r + 0;
}
/** The text is `s + t`. */
export type CnTextWriter = { s: string; t: string; u: number };
export function cn_writer(from?: CnTextWriter): CnTextWriter {
  return { s: from === undefined ? "" : cn_written(from), t: "", u: 0 };
}
export function cn_append(w: CnTextWriter, text: string): void {
  w.t += text;
  if (w.t.length > 16384) {
    w.u = w.t.charCodeAt(0);
    w.s += w.t;
    w.t = "";
  }
}
export function cn_written(w: CnTextWriter): string {
  w.s += w.t;
  w.t = "";
  return w.s;
}
export type CnRange = { readonly first: number; readonly last: number; readonly stride: number };
export function cn_range(a: number, b: number, closed: boolean): CnRange {
  return { first: a, last: closed ? b : b - 1, stride: 1 };
}
export function cn_rangeReversed(r: CnRange): CnRange {
  return { first: r.last, last: r.first, stride: -r.stride };
}
export function cn_rangeStep(r: CnRange, n: number): CnRange {
  if (n <= 0) cn_argTrap();
  const stride = r.stride * n;
  if (stride > 9007199254740991 || stride < -9007199254740991) cn_overflowTrap();
  const count = Math.floor((r.last - r.first) / stride);
  return { first: r.first, last: count < 0 ? r.first - r.stride : r.first + count * stride, stride };
}
export function cn_resultMap<T, E, U>(r: CnResult<T, E>, f: (v: T) => U): CnResult<U, E> {
  return r.kind === "Ok" ? { kind: "Ok", value: f(r.value) } : r;
}
export function cn_resultMapErr<T, E, F>(r: CnResult<T, E>, f: (e: E) => F): CnResult<T, F> {
  return r.kind === "Err" ? { kind: "Err", error: f(r.error) } : r;
}
export function cn_resultOk<T, E>(r: CnResult<T, E>): T | undefined {
  return r.kind === "Ok" ? r.value : undefined;
}
export function cn_resultErr<T, E>(r: CnResult<T, E>): E | undefined {
  return r.kind === "Err" ? r.error : undefined;
}
export function cn_probe(func: string, line: number, name: string, text: string): void {
  cn_writeErr("canoa: probe: " + func + ":" + line + " " + name + " = " + text);
}
```

The functions `cn_id` to `cn_quoteChar`, with `cn_quote` of section 12.3, are the hidden arguments of section 5.5 for type arguments that have no derived item. A `char` is a `number`, so its text needs `String.fromCodePoint` and not `String` (STR7). `$Quote(c)` of a `char` prints `cn_quoteChar(c)`, and `$Quote(s)` of a `string` prints `cn_quote(s)`. `cn_assertEqual` takes `_inner` after `_show`. Its body calls neither, because the trap line `assertion failed` holds no value (section 11.5). `cn_sized` is the size test of section 7.12. `cn_intPow` is the `**` of `int` (`../language/numbers-and-text.md`, section 6.1). The `Range` functions are those of section 12.9. `cn_probe` prints `RtOp::Probe` (`../toolchain/ir.md`, section 7.4).

The runtime also exports `cn_copy_CnResult`, `cn_eq_CnResult`, `cn_cmp_CnResult`, `cn_show_CnResult`, `cn_jsonw_CnResult` and `cn_jsonr_CnResult`. Each takes the hidden parameters of `T` and `E` after its arguments, with the names and types of section 5.5. Their results follow the enum bodies of `../toolchain/ir.md`, section 8.3: `Ok` precedes `Err`, payloads follow their variant, and the text is `Ok(<inner>)` or `Err(<inner>)` (STR7). The reader uses `cn_jFindKind` (R5-045).

The name test of `cn_envGet` comes first: `process.env["A=B"]` may find a value when variable `A` contains `B=x`. The `typeof` test rejects inherited members of `Object.prototype` such as an unset `constructor`, `toString` or `__proto__`. Node and Bun already decode invalid environment bytes with U+FFFD; `toWellFormed()` also keeps STR1 if a host supplies an unpaired surrogate. Deno may throw `InvalidData`, which gives `undefined`; every other exception goes on as `foreign exception`, including `NotCapable` without environment permission (STD4; CD-prelude-33; R5-044).

### 12.9 Ranges

| Item | Signature | Rule |
| --- | --- | --- |
| `CnRange` | `type CnRange = { readonly first: number; readonly last: number; readonly stride: number }` | the first value, the last value and the stride of `../language/prelude-and-std.md`, section 11.2; empty when `first` lies past `last` in the direction of `stride` |
| `cn_range` | `(a: number, b: number, closed: boolean): CnRange` | `a..<b`, `a..=b` |
| `cn_rangeReversed` | `(r: CnRange): CnRange` | `range.reversed` |
| `cn_rangeStep` | `(r: CnRange, n: number): CnRange` | `range.step`; `invalid argument` for `n <= 0`, `integer overflow` when the stride leaves `int` |

### 12.10 JSON and Base64

| Item | Signature |
| --- | --- |
| `CnJsonError` | `type CnJsonError = { message: string; path: string }` (the record `json.JsonError`) |
| `CnJsonValue` | `type CnJsonValue = { readonly kind: "Null" } \| { readonly kind: "Bool"; value: boolean } \| { readonly kind: "Number"; value: number } \| { readonly kind: "String"; value: string } \| { readonly kind: "Array"; items: CnJsonValue[] } \| { readonly kind: "Object"; fields: Map<string, CnJsonValue> }` |
| `CnJsonWriter` | `type CnJsonWriter = { text: boolean; s: string; sep: boolean; stack: unknown[]; key: string \| undefined }`: the text writer (`text` true) appends to `s`; the value writer builds a plain value on `stack` |
| `CnJsonReader` | `type CnJsonReader = { readonly root: unknown; path: string[]; error: CnJsonError \| undefined; failed: boolean }`: the walk reader over the value of `JSON.parse` |
| writer operations | `cn_jWriteNull(w)`, `cn_jWriteBool(w, x: boolean)`, `cn_jWriteWhole(w, x: number)`, `cn_jWriteWholeText(w, x: bigint)`, `cn_jWriteFloat(w, x: number)`, `cn_jWriteChar(w, x: number)`, `cn_jWriteString(w, x: string)`, `cn_jBeginObject(w)`, `cn_jKey(w, name: string)`, `cn_jEndObject(w)`, `cn_jBeginArray(w)`, `cn_jEndArray(w)`, each `: void` |
| reader operations | `cn_jReadNull(r): boolean`, `cn_jReadBool(r): boolean`, `cn_jReadWhole(r, lo: number, hi: number): number`, `cn_jReadWholeText(r, unsigned: boolean): bigint`, `cn_jReadFloat(r): number`, `cn_jReadChar(r): number`, `cn_jReadString(r): string`, `cn_jReadObject(r): boolean`, `cn_jNextKey(r): string \| undefined`, `cn_jNextMapKey(r): string \| undefined`, `cn_jSkip(r): void`, `cn_jReadArray(r): boolean`, `cn_jNextElem(r): boolean`, `cn_jFindKind(r): string \| undefined`, `cn_jFail(r, message: string): void`, `cn_jFailMember(r, name: string, message: string): void`, `cn_jTakeError(r): CnJsonError \| undefined`, `cn_jPutError(r, error: CnJsonError): void`, `cn_jAbsent(r, name: string): CnJsonReader` |
| `Unknown` | `cn_jUnknown(t: string \| number): string`: `"unknown variant " + JSON.stringify(t)` |
| `IsNull` | no function: `x === undefined` inline (R4-002) |
| encode | `cn_jsonText<T>(x: T, write: (w: CnJsonWriter, v: T) => void): string`, `cn_jsonValue<T>(x: T, write: (w: CnJsonWriter, v: T) => void): string` |
| decode | `cn_jsonDecode<T>(text: string, read: (r: CnJsonReader) => T, deep: boolean): CnResult<T, CnJsonError>`: `JSON.parse` in a `try`, then `read` and the kept error (STD3; `../language/prelude-and-std.md`, section 17.8). When the text holds `\u` followed by `d` or `D`, the walk tests each string that it reads with `isWellFormed()`: a string value, the last member `kind`, and a key that `cn_jNextMapKey` reads. When `deep` is `true`, `cn_jReadObject`, `cn_jReadArray` and `cn_jFindKind` test the depth of the value that they read. No test covers a value that the walk does not read (STD3, rules 5 and 6; R1-058). |
| builtin items | `cn_jsonw_int`, `cn_jsonr_int`, and the pair for `float`, `f32`, `bool`, `char`, `string`, `i8` to `u32`, `i64`, `u64` (section 5.5); `cn_jsonw_CnBytes`, `cn_jsonr_CnBytes`, `cn_jsonw_CnError`, `cn_jsonr_CnError`, `cn_jsonw_CnHeaders`, `cn_jsonr_CnHeaders`, `cn_jsonw_CnJsonValue`, `cn_jsonr_CnJsonValue` |
| other builtin items | `cn_bytesEq(a: Uint8Array, b: Uint8Array): boolean`; `cn_eq_CnError(a: CnError, b: CnError): boolean`; `cn_show_CnError(x: CnError): string`; `cn_copy_CnHeaders`, `cn_eq_CnHeaders`, `cn_show_CnHeaders`; `cn_copy_CnJsonValue`, `cn_eq_CnJsonValue`, `cn_show_CnJsonValue`; `cn_copy_CnJsonError`, `cn_eq_CnJsonError`, `cn_cmp_CnJsonError`, `cn_show_CnJsonError`, `cn_jsonw_CnJsonError`, `cn_jsonr_CnJsonError` |
| Base64 | `cn_base64Encode(b: Uint8Array): string`; `cn_base64Decode(s: string): Uint8Array \| undefined` |

`cn_jFindKind` has the meaning of `FindKind` of `../toolchain/ir.md`, section 7.4, on the walk. For a value that is not an object, a depth above 512, a missing `kind`, a `kind` that is not a string, and a `kind` with half of a surrogate pair, it keeps its error with the path of that section, passes the value and gives `undefined`. `cn_jNextMapKey` writes the step `["key"]` as `"[" + JSON.stringify(key) + "]"`, and keeps a key with half of a pair as the error of its object. A printed `Map<string, V>` reader reads every key with `cn_jNextMapKey`. `cn_jPutError` does not replace an error that the reader already has.

The JSON operations follow the table of `../toolchain/ir.md`, section 7.4: a reader operation never throws; a grammar error keeps `invalid JSON` and later reads give plain values. A `Bytes` value is a Base64 string on the wire (STD3).

**The strict Base64 decoder** `cn_base64Decode` (CD-prelude-28) gives `undefined`, and the reader of `Bytes` keeps the error `invalid Base64`, unless all of these hold: the length is a multiple of 4; every character is one of `A`-`Z`, `a`-`z`, `0`-`9`, `+`, `/`, `=`; `=` stands only in the last two places and at most twice, and a `=` in the second-last place is followed by `=`; the unused bits of the last group are zero. The decoder never uses `atob`, which accepts white space and missing padding. (CD-ts-41)

### 12.11 http

| Item | Signature |
| --- | --- |
| `CnHeaders` | `type CnHeaders = { entries: [string, string][]; index: Map<string, number> }`: `entries` holds the names as stored, in insertion order; `index` maps each name, with the ASCII letters `A` to `Z` in lower case, to its position in `entries`, so `get` and `set` take `O(1)` (STD4; CD-prelude-38) |
| `CnRequest`, `CnResponse` | `{ method: string; path: string; query: string; headers: CnHeaders; body: Uint8Array }`, `{ status: number; headers: CnHeaders; body: Uint8Array }` |
| `CnHttpErrorKind`, `CnHttpError` | `"Network" \| "Timeout" \| "InvalidUrl"`, `{ kind: CnHttpErrorKind; message: string }` |
| `CnFetchOptions`, `CnServeOptions` | `{ url: string; method: string \| undefined; headers: CnHeaders \| undefined; body: Uint8Array \| undefined; timeoutMs: number \| undefined }`, `{ port: number; host: string \| undefined; maxBodyBytes: number \| undefined }` |
| headers | `cn_headers(entries: (readonly [string, string])[]): CnHeaders`, `cn_headersGet(h: CnHeaders, name: string): string \| undefined`, `cn_headersSet(h: CnHeaders, name: string, value: string): void`, `cn_headersEntries(h: CnHeaders): (readonly [string, string])[]` |
| bodies | `cn_requestJson<T>(r: CnRequest, read: (r: CnJsonReader) => T, deep: boolean): CnResult<T, CnJsonError>`, `cn_responseText(status: number, text: string): CnResponse`, `cn_responseHtml(status: number, text: string): CnResponse`, `cn_responseJson(status: number, json: string): CnResponse`, `cn_responseJsonRead<T>(r: CnResponse, read: (r: CnJsonReader) => T, deep: boolean): CnResult<T, CnJsonError>`; the two `text()` members are `cn_utf8Decode(r.body)` inline; a body that is not UTF-8 gives the error `invalid UTF-8` with the path `$` in the two `json` functions (CD-prelude-39) |
| derived items | Every kind of section 6.1 that TYP7 and VAL3 give each type, with the names of that section (`cn_cmp_CnHttpErrorKind`). `CnRequest`, `CnResponse` and `CnFetchOptions`: copy, equality and the JSON pair. `CnHttpErrorKind`: equality, order, text and the JSON pair. `CnHttpError`: copy, equality, order, text and the JSON pair. `CnServeOptions`: copy, equality, text and the JSON pair. |
| fetch | `cn_fetch(options: CnFetchOptions): Promise<CnResult<CnResponse, CnHttpError>>`, with the steps of `../language/prelude-and-std.md`, section 19 (`invalid URL`, `timeout`) over the global `fetch` of the host view |

The texts, statuses and content types are those of `../language/prelude-and-std.md`, section 19. `http.serve` has no TypeScript form (section 13).

### 12.12 Numbers and strings

Every function of `../language/numbers-and-text.md`, sections 14.1 and 14.2 that has a TypeScript column is a runtime function with that signature (TGT2, `null` rule 1):

| Group | Functions |
| --- | --- |
| traps | `cn_overflowTrap`, `cn_divTrap`, `cn_convTrap`, `cn_charTrap`, `cn_argTrap`, `cn_indexTrap` (section 12.4) |
| numbers | `cn_intPow(a: number, b: number): number`, `cn_floatCompare(a: number, b: number): number`, `cn_parseInt(text: string): number \| undefined`, `cn_parseFloat(text: string): number \| undefined` |
| strings | `cn_strCompare(a: string, b: string): number`, `cn_strCount(s: string): number`, `cn_strChars(s: string): number[]`, `cn_strAt(s: string, i: number): number \| undefined`, `cn_strSlice(s: string, a: number, b?: number): string`, `cn_strIndexOf(s: string, t: string): number \| undefined`, `cn_strLastIndexOf(s: string, t: string): number \| undefined`, `cn_strBefore`, `cn_strAfter`, `cn_strBeforeLast`, `cn_strAfterLast`, `cn_strStripPrefix`, `cn_strStripSuffix` (each `(s: string, t: string): string \| undefined`), `cn_strSplitOnce(s: string, t: string): readonly [string, string] \| undefined`, `cn_strSplit(s: string, t: string): string[]`, `cn_strLines(s: string): string[]`, `cn_strReplaceAll(s: string, t: string, r: string): string`, `cn_strPadStart(s: string, n: number, f: string): string`, `cn_strPadEnd`, `cn_joinChars(xs: number[], sep: string): string` |
| bytes and text | `cn_utf8Encode(s: string): Uint8Array`, `cn_utf8Decode(b: Uint8Array): string \| undefined`, `cn_bytesEq(a: Uint8Array, b: Uint8Array): boolean`, `cn_quote(s: string): string`, `cn_quoteChar(c: number): string` |

The index forms are inline (`../language/numbers-and-text.md`, section 6.6): the runtime has no index function. The checks of section 8 are inline too (TGT2).

### 12.13 Arrays, maps, time, environment and process

| Function | Signature | Use |
| --- | --- | --- |
| `cn_filled` | `<T>(n: number, v: T, copy: (v: T) => T): T[]` | `array.filled`; `invalid argument` for `n < 0`; the size limit for `n > 2^31 - 1` |
| `cn_pushAll` | `<T>(xs: T[], items: T[]): void` | `push` with a spread part: the size test, then one native `push` for each element of `items` (CD-ts-42) |
| `cn_spliceAll` | `<T>(xs: T[], start: number, deleteCount: number, items: T[]): T[]` | `splice` with items, and `unshift` with a spread part: resolve `start` by the rule of `slice`, remove with the native `splice(s, deleteCount)`, test the new length, then push `items` and the old tail one element at a time; returns the removed elements |
| `cn_concatAll` | `<T>(xs: T[], others: T[][]): T[]` | `concat` with a spread part: a copy of `xs`, then each element of each array of `others`, then the size test |
| `cn_swap` | `<T>(xs: T[], i: number, j: number): void` | `array.swap`; `index out of range` |
| `cn_index` | `(n: number): number \| undefined` | `n < 0 ? undefined : n`, for `findIndex`, `findLastIndex`, `indexOf`, `lastIndexOf` |
| `cn_count` | `<T>(xs: T[], f: (x: T, i: number) => boolean): number` | `array.count` |
| `cn_sort` | `<T>(xs: T[], cmp: (a: T, b: T) => number): void` | a stable merge sort that writes `xs` only when it ends (R1-064; TGT2, rule 6) |
| `cn_sortBy` | `<T, K>(xs: T[], key: (x: T) => K, cmp: (a: K, b: K) => number): void` | `array.sortBy`: one call of `key` for each element, then a stable sort |
| `cn_toSorted` | `<T>(xs: T[], cmp: (a: T, b: T) => number): T[]` | `array.toSorted` with an optional or type-parameter element |
| `cn_min`, `cn_max` | `<T>(xs: T[], cmp: (a: T, b: T) => number): T \| undefined` | the first of equal elements |
| `cn_monotonic` | `(): number` | `time.monotonic` |
| `cn_sleep` | `(ms: number): Promise<void>` | `time.sleep` (section 12.6) |
| `cn_envGet` | `(name: string): string \| undefined` | `env.get` (section 12.8) |
| `cn_exit` | `(code: number): never` | `process.exit` (section 12.5) |
| `cn_args` | `(): string[]` | `process.args` (section 12.5) |
| `cn_htmlEscape` | `(s: string): string` | `html.escape`: `&`, `<`, `>`, `"`, `'` become `&amp;`, `&lt;`, `&gt;`, `&quot;`, `&#39;`; the input itself when nothing changes |

## 13. The intrinsic table

The keys of `../language/prelude-and-std.md`, Appendix A and Appendix B, are the intrinsics (STD2). The table below has one row for each of the 232 keys, in the order of the appendices. The printer matches the enum `Intrinsic` with no `_` arm (`../toolchain/ir.md`, section 7.1), so a key without a row is a compile error of `canoa_emit_ts`.

The column "Printed" gives the TypeScript form of one use of the key. `xs`, `s`, `m`, `b`, `w`, `r`, `h`, `e` and `c` stand for the receiver, and the other letters for the arguments in the order of the signature. The column "Runtime items" names the items of section 12 that the form uses; "none" means that the form is native or inline.

Rules for every row:

1. **Operands.** A form that reads an operand two times gets a simple operand: `legalize` stores any other operand first (`../toolchain/ir.md`, section 11.4, row 20). `cn_t<n>` and `cn_b<n>` are the scratch locals of section 8.
2. **Functions of a type.** `<equality of T>`, `<order of T>`, `<text of T>`, `<inner text of T>` and `<copy of T>` are the derived item of `T` (section 6.1), the hidden parameter of a type parameter (section 5.5), or the runtime function of the table in section 5.5, rule 4. `<inner text of T>` is the function of the column 'inner text' of the table in section 5.5, rule 4, or the hidden parameter `cn_p<i>_inner` of a type parameter. `<order of T>` is the function of the row `core.compare`. `<text of x>` is the text of section 7.9.
3. **Left-out arguments.** A left-out argument prints the default of its declaration as a literal: `int.MAX` as `9007199254740991`, `" "` for the fill of `padStart` and `padEnd`, `","` for the separator of `join`. A row can say otherwise.
4. **Rest arguments.** The rest argument of `push`, `unshift`, `splice` and `concat` is one IR array (`../toolchain/ir.md`, section 10.2.6). With elements only, the printer writes the elements as native arguments. With a spread part, it writes the array as an array literal and calls a runtime function that takes the array. The native spread of arguments has a limit of the engine: on Node 26.14.0 a `push` of 300,000 spread elements throws `RangeError: Maximum call stack size exceeded`, where Bun 1.4 accepts it (verified, section 19.5). So a call never depends on that limit, as for the calls of section 7.7 (CD-ts-24). (CD-ts-42)
5. **Absent values.** A member that returns `T?` gives the native `undefined` both for "absent" and for a stored `null` (TGT2, rule 8; `../language/prelude-and-std.md`, section 8.2, rule 10).
6. **Callbacks.** A callback is passed as it is. The native `map`, `filter`, `forEach` and the other members call it with one more argument, the array, than the Canoa type names. No printed function reads it: a function value has the parameters of its type, and lowering wraps a function with fewer parameters (`../language/types-and-checking.md`, section 5.1, rule 3).
7. **Configurations.** A key whose declaration stands inside `#if` exists only in its configurations (`../language/prelude-and-std.md`, section 2.4): `env.get`, `process.exit` and `process.args` are absent on the platform `browser`, and `http.serve` on the `ts` target. The printer never meets such a key there.
8. **Native members.** The native members are those of ES2025 (section 2.1). `at`, `findLast`, `findLastIndex`, `toSorted` and `toReversed` of arrays exist on both floors of section 2.2.

| # | Key | Printed | Runtime items |
| --- | --- | --- | --- |
| 1 | `core.print` | `cn_print(<text of x>)` (section 11.3) | `cn_print` |
| 2 | `core.assert` | `cn_assert(c, m)`, with `undefined` for a left-out `m`; directly in a `test` block the failure form of section 5.9 | `cn_assert`; `cn_failTest` in a test |
| 3 | `core.assertEqual` | `cn_assertEqual(a, e, <equality of T>, <text of T>, <inner text of T>)`; directly in a `test` block the form of section 5.9 | `cn_assertEqual`; `cn_failTest` in a test |
| 4 | `core.trap` | `cn_trap(m)` | `cn_trap` |
| 5 | `core.compare` | `cn_cmpNumber(a, b)` for `int`, `char` and `i8` to `u32`; `cn_floatCompare(a, b)` for `float` and `f32`; `cn_cmpBig(a, b)` for `i64` and `u64`; `cn_cmpBool(a, b)`; `cn_strCompare(a, b)`; `cn_cmp_T(a, b)` for a type with a derived order; `cn_p<i>_cmp(a, b)` for a type parameter | the function of the row |
| 6 | `type.Error` | the type `CnError` | `CnError`, `cn_eq_CnError`, `cn_show_CnError` |
| 7 | `error.construct` | `{ name: "Error", message: m }` | none |
| 8 | `error.name` | `e.name` | none |
| 9 | `error.message` | `e.message` | none |
| 10 | `result.map` | `cn_resultMap(r, f)` | `cn_resultMap` |
| 11 | `result.mapErr` | `cn_resultMapErr(r, f)` | `cn_resultMapErr` |
| 12 | `result.ok` | `cn_resultOk(r)` | `cn_resultOk` |
| 13 | `result.err` | `cn_resultErr(r)` | `cn_resultErr` |
| 14 | `type.Task` | the type `CnTask<T>` | `CnTask` |
| 15 | `task.all` | `cn_all(ts)`, with the `await` of the source (section 10) | `cn_all` |
| 16 | `type.TextWriter` | the type `CnTextWriter` | `CnTextWriter`, `cn_writer` |
| 17 | `textwriter.construct` | `cn_writer()` | `cn_writer` |
| 18 | `textwriter.write` | `cn_append(w, <text of x>);` (section 7.9) | `cn_append` |
| 19 | `textwriter.toString` | `cn_written(w)` | `cn_written` |
| 20 | `type.Bytes` | the type `Uint8Array` | `cn_bytesEq`, `cn_jsonw_CnBytes`, `cn_jsonr_CnBytes` |
| 21 | `bytes.from` | `Uint8Array.from(xs)` | none |
| 22 | `bytes.toArray` | `Array.from(b)` | none |
| 23 | `bytes.length` | `b.length` | none |
| 24 | `bytes.slice` | `b.slice(a, e)`, with the arguments as written (`../language/numbers-and-text.md`, section 12) | none |
| 25 | `type.Range` | the type `CnRange` | `CnRange`, `cn_range` |
| 26 | `range.reversed` | in the head of a loop the form of section 7.4; else `cn_rangeReversed(r)` | `cn_rangeReversed` |
| 27 | `range.step` | in the head of a loop the form of section 7.4; else `cn_rangeStep(r, n)` | `cn_rangeStep` |
| 28 | `int.construct` | the rows `int(x)` of `../language/numbers-and-text.md`, section 6.5: `x` from `i8` to `u32`; the tested form with `cn_b<n>` from `i64` and `u64` | `cn_convTrap` |
| 29 | `int.parse` | `cn_parseInt(s)` | `cn_parseInt` |
| 30 | `int.MIN` | `-9007199254740991` | none |
| 31 | `int.MAX` | `9007199254740991` | none |
| 32 | `int.div` | `(b === 0 && cn_divTrap(), Math.trunc(a / b) + 0)`; `(b === 0 && cn_divTrap(), (a / b) \| 0)` with the mark `In32`; without the zero test when the interval analysis proves `b != 0` (section 8) | `cn_divTrap` |
| 33 | `float.construct` | `x` from `int`, `i8` to `u32` and `f32`; `Number(x)` from `i64` and `u64` | none |
| 34 | `float.parse` | `cn_parseFloat(s)` | `cn_parseFloat` |
| 35 | `float.NaN` | `NaN` | none |
| 36 | `float.Infinity` | `Infinity` | none |
| 37 | `float.MAX` | `1.7976931348623157e+308` | none |
| 38 | `float.EPSILON` | `2.220446049250313e-16` | none |
| 39 | `float.isNaN` | `Number.isNaN(x)` | none |
| 40 | `float.isFinite` | `Number.isFinite(x)` | none |
| 41 | `float.toFixed` | `x.toFixed(d)` for an `int` literal `d` from 0 to 100; else `((cn_t<n> = d) < 0 \|\| cn_t<n> > 100 ? cn_argTrap() : x.toFixed(cn_t<n>))` (`../language/numbers-and-text.md`, section 7.3) | `cn_argTrap` |
| 42 | `i8.construct` | the rows `T(x)` of `../language/numbers-and-text.md`, section 6.5: the tested form when the bit `fitTest` is set, else `x`, `BigInt(x)` or `Number(x)` | `cn_convTrap` |
| 43 | `i8.wrap` | the rows `T.wrap(x)` of `../language/numbers-and-text.md`, section 6.5, with `K_i8(e)` = `(e) << 24 >> 24` | none |
| 44 | `i8.MIN` | `-128` | none |
| 45 | `i8.MAX` | `127` | none |
| 46 | `i8.div` | `(b === 0 && cn_divTrap(), (((a / b) \| 0) << 24 >> 24))`; `(((a / b) \| 0) << 24 >> 24)` alone for a literal `b` other than `0` (`../language/numbers-and-text.md`, section 6.3) | `cn_divTrap` |
| 47 | `i16.construct` | the rows `T(x)` of `../language/numbers-and-text.md`, section 6.5: the tested form when the bit `fitTest` is set, else `x`, `BigInt(x)` or `Number(x)` | `cn_convTrap` |
| 48 | `i16.wrap` | the rows `T.wrap(x)` of `../language/numbers-and-text.md`, section 6.5, with `K_i16(e)` = `(e) << 16 >> 16` | none |
| 49 | `i16.MIN` | `-32768` | none |
| 50 | `i16.MAX` | `32767` | none |
| 51 | `i16.div` | `(b === 0 && cn_divTrap(), (((a / b) \| 0) << 16 >> 16))`; `(((a / b) \| 0) << 16 >> 16)` alone for a literal `b` other than `0` (`../language/numbers-and-text.md`, section 6.3) | `cn_divTrap` |
| 52 | `i32.construct` | the rows `T(x)` of `../language/numbers-and-text.md`, section 6.5: the tested form when the bit `fitTest` is set, else `x`, `BigInt(x)` or `Number(x)` | `cn_convTrap` |
| 53 | `i32.wrap` | the rows `T.wrap(x)` of `../language/numbers-and-text.md`, section 6.5, with `K_i32(e)` = `(e) \| 0` | none |
| 54 | `i32.MIN` | `-2147483648` | none |
| 55 | `i32.MAX` | `2147483647` | none |
| 56 | `i32.div` | `(b === 0 && cn_divTrap(), ((a / b) \| 0))`; `((a / b) \| 0)` alone for a literal `b` other than `0` (`../language/numbers-and-text.md`, section 6.3) | `cn_divTrap` |
| 57 | `i64.construct` | the rows `T(x)` of `../language/numbers-and-text.md`, section 6.5: the tested form when the bit `fitTest` is set, else `x`, `BigInt(x)` or `Number(x)` | `cn_convTrap` |
| 58 | `i64.wrap` | the rows `T.wrap(x)` of `../language/numbers-and-text.md`, section 6.5, with `K_i64(e)` = `BigInt.asIntN(64, e)` | none |
| 59 | `i64.MIN` | `-9223372036854775808n` | none |
| 60 | `i64.MAX` | `9223372036854775807n` | none |
| 61 | `i64.div` | `(b === 0n && cn_divTrap(), BigInt.asIntN(64, a / b))`; `BigInt.asIntN(64, a / b)` alone for a literal `b` other than `0n` (`../language/numbers-and-text.md`, section 6.3) | `cn_divTrap` |
| 62 | `u8.construct` | the rows `T(x)` of `../language/numbers-and-text.md`, section 6.5: the tested form when the bit `fitTest` is set, else `x`, `BigInt(x)` or `Number(x)` | `cn_convTrap` |
| 63 | `u8.wrap` | the rows `T.wrap(x)` of `../language/numbers-and-text.md`, section 6.5, with `K_u8(e)` = `(e) & 255` | none |
| 64 | `u8.MIN` | `0` | none |
| 65 | `u8.MAX` | `255` | none |
| 66 | `u8.div` | `(b === 0 && cn_divTrap(), ((a / b) >>> 0))`; `((a / b) >>> 0)` alone for a literal `b` other than `0` (`../language/numbers-and-text.md`, section 6.3) | `cn_divTrap` |
| 67 | `u16.construct` | the rows `T(x)` of `../language/numbers-and-text.md`, section 6.5: the tested form when the bit `fitTest` is set, else `x`, `BigInt(x)` or `Number(x)` | `cn_convTrap` |
| 68 | `u16.wrap` | the rows `T.wrap(x)` of `../language/numbers-and-text.md`, section 6.5, with `K_u16(e)` = `(e) & 65535` | none |
| 69 | `u16.MIN` | `0` | none |
| 70 | `u16.MAX` | `65535` | none |
| 71 | `u16.div` | `(b === 0 && cn_divTrap(), ((a / b) >>> 0))`; `((a / b) >>> 0)` alone for a literal `b` other than `0` (`../language/numbers-and-text.md`, section 6.3) | `cn_divTrap` |
| 72 | `u32.construct` | the rows `T(x)` of `../language/numbers-and-text.md`, section 6.5: the tested form when the bit `fitTest` is set, else `x`, `BigInt(x)` or `Number(x)` | `cn_convTrap` |
| 73 | `u32.wrap` | the rows `T.wrap(x)` of `../language/numbers-and-text.md`, section 6.5, with `K_u32(e)` = `(e) >>> 0` | none |
| 74 | `u32.MIN` | `0` | none |
| 75 | `u32.MAX` | `4294967295` | none |
| 76 | `u32.div` | `(b === 0 && cn_divTrap(), ((a / b) >>> 0))`; `((a / b) >>> 0)` alone for a literal `b` other than `0` (`../language/numbers-and-text.md`, section 6.3) | `cn_divTrap` |
| 77 | `u64.construct` | the rows `T(x)` of `../language/numbers-and-text.md`, section 6.5: the tested form when the bit `fitTest` is set, else `x`, `BigInt(x)` or `Number(x)` | `cn_convTrap` |
| 78 | `u64.wrap` | the rows `T.wrap(x)` of `../language/numbers-and-text.md`, section 6.5, with `K_u64(e)` = `BigInt.asUintN(64, e)` | none |
| 79 | `u64.MIN` | `0n` | none |
| 80 | `u64.MAX` | `18446744073709551615n` | none |
| 81 | `u64.div` | `(b === 0n && cn_divTrap(), (a / b))`; `(a / b)` alone for a literal `b` other than `0n` (`../language/numbers-and-text.md`, section 6.3) | `cn_divTrap` |
| 82 | `f32.construct` | `Math.fround(x)`; `Math.fround(Number(x))` from `i64` and `u64` | none |
| 83 | `math.E` | `2.718281828459045` | none |
| 84 | `math.LN10` | `2.302585092994046` | none |
| 85 | `math.LN2` | `0.6931471805599453` | none |
| 86 | `math.LOG10E` | `0.4342944819032518` | none |
| 87 | `math.LOG2E` | `1.4426950408889634` | none |
| 88 | `math.PI` | `3.141592653589793` | none |
| 89 | `math.SQRT1_2` | `0.7071067811865476` | none |
| 90 | `math.SQRT2` | `1.4142135623730951` | none |
| 91 | `math.abs` | `Math.abs(x)` for `int`, `float` and `f32`; `K_T(Math.abs(x))` for a signed type of 32 bits or less; `x` for an unsigned type; `(x < 0n ? K_T(-x) : x)` for `i64` (`../language/numbers-and-text.md`, section 6.3) | none |
| 92 | `math.sign` | `Math.sign(x)` for every type held in a `number`; `(x > 0n ? 1n : x < 0n ? -1n : 0n)` for `i64`; `(x > 0n ? 1n : 0n)` for `u64` | none |
| 93 | `math.min` | `Math.min(a, b)` for every type held in a `number`; `(a < b ? a : b)` for `i64` and `u64`; more than two arguments nest from the left | none |
| 94 | `math.max` | `Math.max(a, b)` for every type held in a `number`; `(a > b ? a : b)` for `i64` and `u64`; more than two arguments nest from the left | none |
| 95 | `math.floor` | `(cn_t<n> = Math.floor(x), cn_t<n> >= -9007199254740991 && cn_t<n> <= 9007199254740991 \|\| cn_convTrap(), cn_t<n> + 0)` (the result is an `int`; section 8) | `cn_convTrap` |
| 96 | `math.ceil` | `(cn_t<n> = Math.ceil(x), cn_t<n> >= -9007199254740991 && cn_t<n> <= 9007199254740991 \|\| cn_convTrap(), cn_t<n> + 0)` (the result is an `int`; section 8) | `cn_convTrap` |
| 97 | `math.trunc` | `(cn_t<n> = Math.trunc(x), cn_t<n> >= -9007199254740991 && cn_t<n> <= 9007199254740991 \|\| cn_convTrap(), cn_t<n> + 0)` (the result is an `int`; section 8) | `cn_convTrap` |
| 98 | `math.round` | `(cn_t<n> = Math.round(x), cn_t<n> >= -9007199254740991 && cn_t<n> <= 9007199254740991 \|\| cn_convTrap(), cn_t<n> + 0)` (the result is an `int`; section 8) | `cn_convTrap` |
| 99 | `math.sqrt` | `Math.sqrt(x)` | none |
| 100 | `math.sin` | `Math.sin(x)` | none |
| 101 | `math.cos` | `Math.cos(x)` | none |
| 102 | `math.tan` | `Math.tan(x)` | none |
| 103 | `math.asin` | `Math.asin(x)` | none |
| 104 | `math.acos` | `Math.acos(x)` | none |
| 105 | `math.atan` | `Math.atan(x)` | none |
| 106 | `math.atan2` | `Math.atan2(y, x)` | none |
| 107 | `math.exp` | `Math.exp(x)` | none |
| 108 | `math.log` | `Math.log(x)` | none |
| 109 | `math.log2` | `Math.log2(x)` | none |
| 110 | `math.log10` | `Math.log10(x)` | none |
| 111 | `math.cbrt` | `Math.cbrt(x)` | none |
| 112 | `math.hypot` | `Math.hypot(a, b)` | none |
| 113 | `char.construct` | `(cn_t<n> = n, (cn_t<n> < 0 \|\| cn_t<n> > 1114111 \|\| cn_t<n> >= 55296 && cn_t<n> <= 57343) && cn_charTrap(), cn_t<n>)` (section 8) | `cn_charTrap` |
| 114 | `char.code` | `c` | none |
| 115 | `string.construct` | the template `` `${x}` `` printed by section 7.9, rule 1: `x` for a `string`, `String.fromCodePoint(x)` for a `char`, `` `${x}` `` for a number or a `bool`, `` `${x ?? "null"}` `` for the optional of a number or a `bool`, `x ?? "null"` for the optional of a `string`, `cn_show_T(x)` for another type | none |
| 116 | `string.fromUtf8` | `cn_utf8Decode(b)` | `cn_utf8Decode` |
| 117 | `string.isEmpty` | `(s.length === 0)` | none |
| 118 | `string.count` | `cn_strCount(s)` | `cn_strCount` |
| 119 | `string.chars` | `cn_strChars(s)` | `cn_strChars` |
| 120 | `string.bytes` | `cn_utf8Encode(s)` | `cn_utf8Encode` |
| 121 | `string.at` | `cn_strAt(s, i)` | `cn_strAt` |
| 122 | `string.slice` | `s` for `s.slice()`; `cn_strSlice(s, a)`; `cn_strSlice(s, a, b)`, with `(b ?? 9007199254740991)` for an end of type `int?` | `cn_strSlice` |
| 123 | `string.indexOf` | `cn_strIndexOf(s, t)` | `cn_strIndexOf` |
| 124 | `string.lastIndexOf` | `cn_strLastIndexOf(s, t)` | `cn_strLastIndexOf` |
| 125 | `string.includes` | `s.includes(t)` | none |
| 126 | `string.startsWith` | `s.startsWith(t)` | none |
| 127 | `string.endsWith` | `s.endsWith(t)` | none |
| 128 | `string.split` | `s.split(t)` for a non-empty literal `t`; else `cn_strSplit(s, t)` | `cn_strSplit` when it is printed |
| 129 | `string.lines` | `cn_strLines(s)` | `cn_strLines` |
| 130 | `string.trim` | `s.trim()` | none |
| 131 | `string.trimStart` | `s.trimStart()` | none |
| 132 | `string.trimEnd` | `s.trimEnd()` | none |
| 133 | `string.replaceAll` | `s.replaceAll(t, r)` for a non-empty literal `t`; else `cn_strReplaceAll(s, t, r)` | `cn_strReplaceAll` when it is printed |
| 134 | `string.toUpperCase` | `s.toUpperCase()` | none |
| 135 | `string.toLowerCase` | `s.toLowerCase()` | none |
| 136 | `string.padStart` | `cn_strPadStart(s, n, f)` | `cn_strPadStart` |
| 137 | `string.padEnd` | `cn_strPadEnd(s, n, f)` | `cn_strPadEnd` |
| 138 | `string.repeat` | `s.repeat(n)` for an `int` literal `n >= 0`; else `((cn_t<n> = n) < 0 ? cn_argTrap() : s.repeat(cn_t<n>))` | `cn_argTrap` |
| 139 | `string.before` | `cn_strBefore(s, t)` | `cn_strBefore` |
| 140 | `string.after` | `cn_strAfter(s, t)` | `cn_strAfter` |
| 141 | `string.beforeLast` | `cn_strBeforeLast(s, t)` | `cn_strBeforeLast` |
| 142 | `string.afterLast` | `cn_strAfterLast(s, t)` | `cn_strAfterLast` |
| 143 | `string.stripPrefix` | `cn_strStripPrefix(s, t)` | `cn_strStripPrefix` |
| 144 | `string.stripSuffix` | `cn_strStripSuffix(s, t)` | `cn_strStripSuffix` |
| 145 | `string.splitOnce` | `cn_strSplitOnce(s, t)` | `cn_strSplitOnce` |
| 146 | `array.filled` | `cn_filled(n, v, <copy of T>)`, with `cn_copy_T` for an owned `T` and `cn_id` otherwise | `cn_filled` |
| 147 | `array.length` | `xs.length` | none |
| 148 | `array.at` | `xs.at(i)` | none |
| 149 | `array.first` | `xs[0]` | none |
| 150 | `array.last` | `xs.at(-1)` | none |
| 151 | `array.push` | `xs.push(a, b) > 2147483647 && cn_sizeLimit();`; with a spread part `cn_pushAll(xs, [a, ...ys]);` (section 7.12) | `cn_sizeLimit`; `cn_pushAll` |
| 152 | `array.pop` | `xs.pop()` | none |
| 153 | `array.shift` | `xs.shift()` | none |
| 154 | `array.unshift` | `xs.unshift(a, b) > 2147483647 && cn_sizeLimit();`; with a spread part `cn_spliceAll(xs, 0, 0, [a, ...ys]);` | `cn_sizeLimit`; `cn_spliceAll` |
| 155 | `array.splice` | `xs.splice(i, n)` with no items, and `xs.splice(i)` for a left-out `deleteCount`; `cn_spliceAll(xs, i, n, [a, b])` with items, where a left-out `deleteCount` is `9007199254740991` | `cn_spliceAll` |
| 156 | `array.clear` | `xs.length = 0;` | none |
| 157 | `array.swap` | `cn_swap(xs, i, j);` | `cn_swap` |
| 158 | `array.slice` | `xs.slice(a, e)`, with the arguments as written | none |
| 159 | `array.concat` | `cn_sized(xs.concat(a, b))`; with a spread part `cn_concatAll(xs, [a, ...yss])` | `cn_sized`; `cn_concatAll` |
| 160 | `array.find` | `xs.find(f)` | none |
| 161 | `array.findIndex` | `cn_index(xs.findIndex(f))` | `cn_index` |
| 162 | `array.findLast` | `xs.findLast(f)` | none |
| 163 | `array.findLastIndex` | `cn_index(xs.findLastIndex(f))` | `cn_index` |
| 164 | `array.filter` | `xs.filter(f)` | none |
| 165 | `array.map` | `xs.map(f)` | none |
| 166 | `array.flatMap` | `cn_sized(xs.flatMap(f))` | `cn_sized` |
| 167 | `array.forEach` | `xs.forEach(f)` | none |
| 168 | `array.some` | `xs.some(f)` | none |
| 169 | `array.every` | `xs.every(f)` | none |
| 170 | `array.count` | `cn_count(xs, f)` | `cn_count` |
| 171 | `array.reduce` | `xs.reduce(f, init)` | none |
| 172 | `array.entries` | `Array.from(xs.entries())`; in the head of a loop the form of section 7.4 | none |
| 173 | `array.reverse` | `xs.reverse();` | none |
| 174 | `array.toReversed` | `xs.toReversed()` | none |
| 175 | `array.sort.cmp` | `xs.sort(f);`; `cn_sort(xs, f);` for an optional or type-parameter element (TGT2, rule 6) | `cn_sort` when it is printed |
| 176 | `array.sortBy` | `cn_sortBy(xs, key, <order of K>);` | `cn_sortBy` |
| 177 | `array.toSorted.cmp` | `xs.toSorted(f)`; `cn_toSorted(xs, f)` for an optional or type-parameter element | `cn_toSorted` when it is printed |
| 178 | `array.includes` | `xs.includes(v)` for `int`, `i8` to `u64`, `bool`, `char`, `string` and an enum without payload; `(xs.indexOf(v) >= 0)` for `float` and `f32`, so that NaN is never found; `xs.some((cn_e: T): boolean => <equality of T>(cn_e, v))` for every other `T`, with a simple `v` | none |
| 179 | `array.indexOf` | `cn_index(xs.indexOf(v))` for the types of the first two cases of `includes`; `cn_index(xs.findIndex((cn_e: T): boolean => <equality of T>(cn_e, v)))` otherwise | `cn_index` |
| 180 | `array.lastIndexOf` | as `indexOf`, with `lastIndexOf` and `findLastIndex` | `cn_index` |
| 181 | `array.join` | `xs.join(sep)`; `cn_joinChars(xs, sep)` for `char[]` (`../language/numbers-and-text.md`, section 10.13) | `cn_joinChars` when it is printed |
| 182 | `array.sort` | `xs.sort(<order of T>);`, with the function of `core.compare`; `cn_sort(xs, <order of T>);` for a type-parameter element | `cn_sort` when it is printed |
| 183 | `array.toSorted` | `xs.toSorted(<order of T>)`; `cn_toSorted(xs, <order of T>)` for a type-parameter element | `cn_toSorted` when it is printed |
| 184 | `array.min` | `cn_min(xs, <order of T>)` | `cn_min` |
| 185 | `array.max` | `cn_max(xs, <order of T>)` | `cn_max` |
| 186 | `type.Map` | the type `Map<K, V>` | none |
| 187 | `map.construct` | `new Map<K, V>()` | none |
| 188 | `map.construct.entries` | `new Map<K, V>(entries)` | none |
| 189 | `map.size` | `m.size` | none |
| 190 | `map.get` | `m.get(k)`: one `undefined` for an absent key and for a stored `null` (TGT2, rule 8) | none |
| 191 | `map.set` | `m.set(k, v).size > 2147483647 && cn_sizeLimit();` | `cn_sizeLimit` |
| 192 | `map.has` | `m.has(k)` | none |
| 193 | `map.delete` | `m.delete(k)` | none |
| 194 | `map.clear` | `m.clear();` | none |
| 195 | `map.keys` | `Array.from(m.keys())`; in the head of a loop `m.keys()` | none |
| 196 | `map.values` | `Array.from(m.values())`; in the head of a loop `m.values()` | none |
| 197 | `map.entries` | `Array.from(m.entries())`; in the head of a loop `m` | none |
| 198 | `map.forEach` | `m.forEach(f)` | none |
| 199 | `type.Set` | the type `Set<T>` | none |
| 200 | `set.construct` | `new Set<T>()` | none |
| 201 | `set.construct.values` | `new Set<T>(xs)` | none |
| 202 | `set.size` | `s.size` | none |
| 203 | `set.has` | `s.has(v)` | none |
| 204 | `set.add` | `s.add(v).size > 2147483647 && cn_sizeLimit();` | `cn_sizeLimit` |
| 205 | `set.delete` | `s.delete(v)` | none |
| 206 | `set.clear` | `s.clear();` | none |
| 207 | `set.values` | `Array.from(s)`; in the head of a loop `s` | none |
| 208 | `set.forEach` | `s.forEach(f)` | none |
| 209 | `json.encode` | by the path of section 6.4: `JSON.stringify(x)`, `cn_jsonText(x, cn_jsonw_T)` or `cn_jsonValue(x, cn_jsonw_T)` | `cn_jsonText`, `cn_jsonValue` and the writer operations, by the path |
| 210 | `json.decode` | `cn_jsonDecode(text, cn_jsonr_T, deep)` (section 6.4) | `cn_jsonDecode` and the reader operations |
| 211 | `json.Value` | the type `CnJsonValue` (section 12.10) | `CnJsonValue`, `cn_copy_CnJsonValue`, `cn_eq_CnJsonValue`, `cn_show_CnJsonValue`, `cn_jsonw_CnJsonValue`, `cn_jsonr_CnJsonValue` |
| 212 | `time.now` | `Date.now()` | none |
| 213 | `time.monotonic` | `cn_monotonic()` | `cn_monotonic` |
| 214 | `time.sleep` | `cn_sleep(ms)`, with the `await` of the source | `cn_sleep` |
| 215 | `env.get` | `cn_envGet(name)` (section 12.8) | `cn_envGet` |
| 216 | `process.exit` | `cn_exit(code)` | `cn_exit` |
| 217 | `process.args` | `cn_args()` | `cn_args` |
| 218 | `html.escape` | `cn_htmlEscape(s)` | `cn_htmlEscape` |
| 219 | `http.Headers` | the type `CnHeaders` | `CnHeaders`, `cn_copy_CnHeaders`, `cn_eq_CnHeaders`, `cn_show_CnHeaders` |
| 220 | `http.headers.construct` | `cn_headers(entries)`, with `[]` for a left-out argument | `cn_headers` |
| 221 | `http.headers.get` | `cn_headersGet(h, name)` | `cn_headersGet` |
| 222 | `http.headers.set` | `cn_headersSet(h, name, value);` | `cn_headersSet` |
| 223 | `http.headers.entries` | `cn_headersEntries(h)` | `cn_headersEntries` |
| 224 | `http.request.text` | `cn_utf8Decode(r.body)` | `cn_utf8Decode` |
| 225 | `http.request.json` | `cn_requestJson(r, cn_jsonr_T, deep)` | `cn_requestJson` |
| 226 | `http.response.text` | `cn_responseText(status, text)` | `cn_responseText` |
| 227 | `http.response.html` | `cn_responseHtml(status, text)` | `cn_responseHtml` |
| 228 | `http.response.json` | `cn_responseJson(status, <json.encode of value>)` | `cn_responseJson` |
| 229 | `http.response.text.read` | `cn_utf8Decode(r.body)` | `cn_utf8Decode` |
| 230 | `http.response.json.read` | `cn_responseJsonRead(r, cn_jsonr_T, deep)` | `cn_responseJsonRead` |
| 231 | `http.fetch` | `cn_fetch(options)`, with the `await` of the source | `cn_fetch` |
| 232 | `http.serve` | no form: the declaration stands inside `#if (rust)` (Appendix B.6), so a use in a `ts` configuration is an error of `canoa check`, and the printer never meets the key (STD4) | none |

Notes on the rows:

- `array.includes`, `array.indexOf` and `array.lastIndexOf` compare with Canoa `==` (`../language/prelude-and-std.md`, section 8.2, rule 6). The native `includes` uses SameValueZero, which finds `NaN`; the native `indexOf` uses `===`, which does not. So `float` and `f32` elements take `indexOf`, and the other types held in a `number`, a `bigint`, a `boolean` or a `string` take the native member directly. (CD-ts-47)
- `array.sort` and `array.toSorted` with a comparator, and without one, never use the native sort on an array whose element type is optional or a type parameter (TGT2, rule 6): the native sort puts `undefined` at the end without a call of the comparator.
- `math.floor`, `math.ceil`, `math.trunc` and `math.round` return an `int` (`../language/numbers-and-text.md`, section 4.3), so they always take the tested form. The native `Math.round` is the rounding of NUM2.
- `string.split` and `string.replaceAll` use the native member only when the emitter sees a non-empty literal: an empty separator at run time traps with `invalid argument` in `cn_strSplit` (`../language/numbers-and-text.md`, section 10.4).
- `time.now` is `Date.now()`, a whole number of milliseconds, so it needs no conversion.
- `env.get` on Node and Bun: both hosts decode the environment as UTF-8 and replace an invalid sequence with U+FFFD before the runtime sees the value (verified: the bytes `61 ED A0 80 62` give `"a\u{FFFD}\u{FFFD}\u{FFFD}b"` on Node 26.14.0 and on Bun 1.4). This is the rule of STD4, so `cn_envGet` gives the decoded string.

## 14. Foreign values (FFI5a)

`../language/interop.md`, section 6 is the language part of foreign values: which values are foreign, which operations they accept and where they become Canoa values. This section gives what the TypeScript printer writes for them. Foreign values exist only on this target.

### 14.1 Operations on a foreign value

`f` is a foreign value, and `v` any operand.

| Canoa | Printed |
| --- | --- |
| `f.name`, `f?.name`, `f?.[v]`, `f?.(v)`, `f(v, w)`, `f.m(v)`, `new F(v)`, `await f`, `f[v]` | the same text |
| `f<T>(v)` | `f<T'>(v)`, where `T'` is the TypeScript type of `T` (section 4) |
| `f.name = v`, `f[k] = v` | the same text, as a statement |
| `f as Name`, `f as ns.Name` | the same text (type text, section 15.1) |
| `f!` | `(f ?? cn_trapNull())` |
| `a?.b!.c` | `(a == null ? undefined : (a.b ?? cn_trapNull()).c)`, with `a` in a temporary when it is not stable |
| `f` as a condition, a guard or an operand of `&&` and `\|\|` | `(f === true)` |
| `!f` | `(f !== true)` |
| `f == null`, `f != null` | `f == null`, `f != null` |
| an object literal, an array literal or a lambda in a foreign argument position | a TypeScript literal or arrow function, as written, with no Canoa type; a spread inside it as written |
| `null` in a foreign argument position | `null` |

1. The operands are evaluated left to right (VAL12), and the printed text keeps that order.
2. A form that is the whole condition of `if` or `while` has no outer parentheses of its own: `if (ready === true) { ... }`, as `if (s.kind === "Circle") { ... }` in section 7.11. (CD-ts-45)
3. `cn_trapNull` traps with `canoa: trap: null value`; its result type `never` makes the printed expression the `NonNullable` of the type of `f` (`../language/interop.md`, section 6.2, rule 5).
4. Every operation of `../language/interop.md`, section 6.3 on a foreign operand is an error of the checker, so the printer never meets it.

### 14.2 Conversions to a Canoa type

At a conversion position (`../language/interop.md`, section 6.4) the printer writes a conversion of the foreign expression `e` to the Canoa type `T`:

| `T` | Printed |
| --- | --- |
| `string`, `float`, `bool`, an enum without payload, a raw-value enum, an `extern type` | `cn_known(e)` |
| the optional of one of these | `cn_known(e) ?? undefined` |
| every other `T` | `cn_fromN(e)`, a private function of the module |

1. `cn_known<CnV>(cn_v: CnV & CnKnown<CnV>): CnV` returns its argument (section 12.8). For `CnV = any` its parameter type is `never`, so a TypeScript `any` gives the error TS2345 "Argument of type 'any' is not assignable to parameter of type 'never'" at the Canoa position (the `any` rule, FFI5a, point 4). Verified with `tsc` 7.0.2 and 6.0.3 on `const data: string = cn_known(JSON.parse("1"));`.
2. The functions `cn_from1`, `cn_from2`, ... are numbered in IR order of the first conversion to each `T` (`../language/interop.md`, section 6.4). Each has the head `function cn_fromN<CnV extends L(T)>(cn_v: CnV & CnKnown<CnV>): T`, where `L(T)` is the loose type of that section, and the body of its table.
3. A record body reads into a local `cn_f<n>` each field that its body reads two times. These locals stand before the `return`, in the order of the fields, and each one carries the type `CnV["<field>"]` (section 7.1, rule 1). So the getters of these fields run first, in declaration order, and the other fields are read in place in the object literal, in declaration order. (CD-ts-43)
4. The `int` body uses `cn_convTrap` and the `char` body `cn_charTrap` (`../language/interop.md`, section 6.11).

A conversion of a record from a hand-written file, compiled with `tsc` 7.0.2 and 6.0.3 and run on Node 26.14.0 and Bun 1.4 (verified):

```canoa
import { loadTodo, isReady } from "ts:./lib.ts"

type Todo = { id: int, title: string, note?: string, tags: string[] }

export fn main() {
  const t: Todo = loadTodo()
  const title: string = loadTodo().title
  const ready = isReady()
  if (ready) {
    print(`${t.id} ${t.title} ${t.note ?? "null"} ${t.tags.join(",")} ${title}`)
  }
}
```

```ts
function cn_from1<CnV extends { readonly id: number; readonly title: string; readonly note?: string | null | undefined; readonly tags: readonly string[] }>(cn_v: CnV & CnKnown<CnV>): Todo {
  const cn_f1: CnV["id"] = cn_v.id;
  const cn_f2: CnV["note"] = cn_v.note;
  return {
    id: Number.isSafeInteger(cn_f1) ? cn_f1 + 0 : cn_convTrap(),
    title: cn_v.title,
    note: cn_f2 == null ? undefined : cn_f2,
    tags: Array.from(cn_v.tags, (cn_e) => cn_e),
  };
}

export function main(): void {
  const t: Todo = cn_from1(loadTodo());
  const title: string = cn_known(loadTodo().title);
  const ready = isReady();
  if (ready === true) {
    cn_print(`${t.id} ${t.title} ${t.note ?? "null"} ${t.tags.join(",")} ${title}`);
  }
}
```

The hand-written `lib.ts` returns `{ id: 7, title: "milk", note: null, tags: ["a", "b"] }`, and the program prints `7 milk null a,b milk`. The binding `ready` has no written type, so it holds a foreign value and has no type annotation; its condition is `ready === true`. The lambda `(cn_e) => cn_e` and the local `cn_v` keep the forms of `../language/interop.md`, section 6.4.

### 14.3 Canoa values given to foreign code

A Canoa value in a position of `../language/interop.md`, section 6.5 is a store:

1. It is moved when it is dead after the store, and copied otherwise: `cn_copy_Todo(todo)`. A value of a shared type (VAL3) and a value of an `extern type` are passed as they are.
2. A function value that `../language/interop.md`, section 6.5, rule 4 wraps is passed as the lambda that lowering writes (`../toolchain/ir.md`, section 10.2.8), for example `(cn_t1, cn_t2) => f(cn_from1(cn_t1), cn_known(cn_t2))`, with the conversion of section 14.2 for each parameter type of `f`. Its parameters have the type `ForeignValue`, so they have no type text: their types come from the library (rule 3). Any other function value is passed as it is. A function value that would reach foreign code with no wrapper is the error `foreign-unwrapped-function` (`../language/interop.md`, section 6.5, rule 6).
3. A lambda in a foreign argument position is printed by section 7.6, except that a parameter with no written type has no type text: its type comes from the library. A parameter with a written Canoa type gets the made name `cn_arg<i>`, and the body starts with its conversion: `(cn_arg0) => { const t: Todo = cn_from1(cn_arg0); return li(t.title); }` (`../language/interop.md`, section 6.6).

### 14.4 `null` at the border

A foreign value can hold `null` or `undefined`. The printer keeps both outside Canoa values, by the rules 2 and 3 of section 16: a test of absence is `== null`, `x!` is `(x ?? cn_trapNull())`, a conversion to `T?` writes `cn_v == null ? undefined : ...` or `cn_known(e) ?? undefined`, and the literal `null` in a foreign argument position is `null`. Inside Canoa values there is only `undefined`.

## 15. The JavaScript flavour, the source map, the mirror and the recorded API

### 15.1 The JavaScript flavour

Vite and the Bun loader take JavaScript. The JavaScript text of a generated file is its TypeScript text with each byte of a type range replaced by a space; line ends stay, so every byte keeps its offset and its line (TGT2; `../toolchain/architecture.md`, section 11.6). The function is `canoa_emit_ts::javascript`. The printer wraps each of these ranges in `CodeWriter::type_text` (CD-ts-44):

1. each type annotation, from its `:` to the end of the type: `: number`, `): T | undefined`;
2. each type parameter list and each type argument list, with `<` and `>`: `<T>`, `<number>`;
3. each type declaration, from `export` (or `type` when it is not exported) to the `;` that ends it: the types of sections 4 and 5, the holder types of section 9.4, and the types of the runtime;
4. each `import type` and `export type` declaration, from `import` or `export` to its `;`;
5. `as` and its type, and `satisfies` and its type;
6. the `!` of a non-null assertion: `x!` becomes `x` and a space;
7. the `?` of an optional parameter with its annotation: `b?: number` in `cn_strSlice` becomes `b` and spaces.

This is the list of `../toolchain/architecture.md`, section 14.2, rule 3. Without rules 3, 6 and 7 the JavaScript text would hold an `export` with no declaration after it, `x!` or `b?`, and Node 26.14.0 rejects each one ("Unexpected token 'export'", "Unexpected token '!'", "Unexpected token '?'"). Raw text (FFI3) is copied as it stands.

A sample, the function `largest` of the shared sample (section 19.2) and its JavaScript text:

```ts
function largest<T>(items: T[], size: (item: T) => number, cn_p0_copy: (v: T) => T): T | undefined {
  let best: T | undefined = undefined;
  let bestSize: number = -1;
  for (const item of items) {
    const s: number = size(item);
```

```text
function largest   (items     , size                     , cn_p0_copy             )                {
  let best                = undefined;
  let bestSize         = -1;
  for (const item of items) {
    const s         = size(item);
```

Verified on the whole printed file of the shared sample: the type stripper of Node 26.14.0 in its strip mode (`module.stripTypeScriptTypes(text, { mode: "strip" })`) blanks ranges of these kinds and no other byte. Its result has the 7,816 bytes and the 298 lines of the TypeScript text, every changed byte is a space, and the `!` of `cn_t1!` and `big!` is blanked. The stripped runtime and module, with the specifier `.ts` changed to `.js`, run as plain JavaScript under `node --no-experimental-strip-types` and print the four expected lines (section 19.4).

### 15.2 The source map

The source map of the JavaScript text is a Source Map v3 file, made by `canoa_emit_ts::source_map` with the algorithm of `../toolchain/npm-and-vite.md`, section 5.8. A type range keeps its bytes, so the span map of the TypeScript text is the span map of the JavaScript text. Only a column in UTF-16 code units can differ between the two texts, where a type holds a character outside ASCII; so the map is computed from the JavaScript text and the span map (CD-architecture-26). The service answers a `transform` with `{ code, map, diagnostics }`: `code` is the JavaScript text and `map` its source map (`../toolchain/npm-and-vite.md`, section 5.4.2). The runtime has no span map entry, so the answer of `runtime` has no map.

### 15.3 Vite and Bun

Under Vite and the Bun loader the files are in memory. A generated module imports another one as `./m.cn` and the runtime as `virtual:canoa/runtime` (section 3.2). A TypeScript file of the project imports `./main.cn`, and `tsc` reads its types from the mirror (section 15.4). With files on disk (Node, Deno, `tsc`) the imports are `./m.cn.ts` and the relative path of `cn_rt.ts`, and a TypeScript file imports `./main.cn.ts` (FFI8; `../language/interop.md`, section 10.4).

### 15.4 The declaration mirror (FFI8)

For each module `x.cn`, the mirror is `.canoa/types/<path>/x.d.cn.ts`, with the rules of `../toolchain/npm-and-vite.md`, section 8.2: the header line, the type-only imports that its text names, and one declaration for each export of the module, with no body:

| In the generated module | In the mirror |
| --- | --- |
| `export function f<T>(a: A, b: B = d): R { ... }` | `export declare function f<T>(a: A, b?: B): R;` |
| `export async function f(a: A): Promise<R> { ... }` | `export declare function f(a: A): Promise<R>;` |
| `export const x: T = ...;` | `export declare const x: T;` |
| `export let x: T = ...;` | `export declare let x: T;` |
| `export type T = ...;` | the same text |
| `export { a } from "./m.cn.ts";` | `export { a } from "./m.cn";`; `export type { a } from "./m.cn";` when `a` is only a type |
| `export { cn_x_readSetting as readSetting };` | the same text |

The exports are the `export` and `public` declarations (for a `public` function its native entry and its body `cn_b_<name>`), the wrappers `cn_x_<name>` of exported `extern fn`s, the re-export of an exported host-form `extern fn` without `Result` (section 5.7, rule 9), the line `export { cn_x_<name> as <name> };` of an exported host-form `extern fn` with `Result<T, Error>` (part 7 of section 3.6), the derived items and the methods `Type_method` of exported types, `cn_check`, `cn_set_<x>` and `cn_get_<x>` of exported state, the tests `cn_test_<n>` under `EmitOptions::tests`, and `cn_main`. The specifier of the re-export of a host function is the relative path from the folder of the mirror file to the host file, with its extension: `export { deviceName } from "../../../src/host.ts";` in `.canoa/types/src/` (`../toolchain/npm-and-vite.md`, section 8.2, rule 5; section 3.2, step 5). Verified with `tsc` 7.0.2 and 6.0.3, under a `tsconfig.json` that extends `.canoa/tsconfig.json` with `moduleResolution: "bundler"`: a file `src/use.ts` that imports `deviceName` from `./dev.cn`, whose mirror holds this line, passes, and a wrong use of the result gives TS2322. The file `types/cn_rt.d.ts` is the mirror of the runtime: the same forms for every export of section 12, with `export declare let cn_outSize: number;`. A mirror file names the runtime as `../cn_rt.js` from `types/src/` (`../toolchain/npm-and-vite.md`, section 8.2, rule 5).

`.canoa/tsconfig.json` has these two lines (`../toolchain/npm-and-vite.md`, section 8.4):

```jsonc
// Generated by canoa from canoa.json. Do not edit.
{ "compilerOptions": { "allowArbitraryExtensions": true, "rootDirs": ["..", "./types"], "paths": { "virtual:canoa/runtime": ["./types/cn_rt.d.ts", "./check/ts/cn_rt.ts"] } } }
```

The mirror of the shared sample, `.canoa/types/src/shapes.d.cn.ts`:

```ts
// Generated by canoa from src/shapes.cn. Do not edit.
export type Shape =
  | { readonly kind: "Circle"; radius: number }
  | { readonly kind: "Rect"; width: number; height: number }
  | { readonly kind: "Empty" };
export declare function cn_eq_Shape(a: Shape, b: Shape): boolean;
export declare function cn_cmp_Shape(a: Shape, b: Shape): number;
export declare function cn_show_Shape(x: Shape): string;
export type Item = {
  id: number;
  name: string;
  shape: Shape;
  tags: string[];
  note: string | undefined;
};
export declare function cn_copy_Item(x: Item): Item;
export declare function cn_eq_Item(a: Item, b: Item): boolean;
export declare function cn_show_Item(x: Item): string;
export declare function Shape_area(self: Shape): number;
export declare function main(): void;
export declare function cn_main(): void;
```

Verified with `tsc` 7.0.2 and 6.0.3: a file `src/use.ts` that writes `import { cn_main, Shape_area } from "./shapes.cn";` and `import type { Item } from "./shapes.cn";`, under a `tsconfig.json` that extends `.canoa/tsconfig.json` with `moduleResolution: "bundler"`, passes; the line `const wrong: string = Shape_area(item.shape);` gives TS2322 "Type 'number' is not assignable to type 'string'".

### 15.5 The recorded API

`.canoa/api/ts.txt` has the format of `../language/interop.md`, section 10.2: the first line `canoa-api 1 ts`, then for each module with a `public` declaration an empty line, `module <path>` and one entry line `<kind> <name>: <native text>` for each `public` declaration, with the marks `[free]` and `[if <condition>]`. `print_api` prints the native text with the function that prints the head in the module (`../toolchain/architecture.md`, section 11.5). The head of each kind (CD-ts-46):

| Kind | Native text |
| --- | --- |
| `fn` | the native entry up to its body: `export function addTodo(list: Todo[], title: string): Todo`; `export async function load(id: number): Promise<Page>` for an `async fn`; a method is `fn Todo.label: export function Todo_label(self: Todo): string` |
| `fn` of a `public extern fn` | the head of its inline function; for the host form the re-export line `export { deviceName } from "./host.ts"` without its final `;`, or with `Result<T, Error>` the head of the wrapper: `export function cn_x_readSetting(key: string): CnResult<string, CnError>` (section 5.7, rules 7 and 9) |
| `type`, record or alias | the type declaration without its final `;`: `export type Todo = { id: number; title: string; done: boolean; note?: string \| undefined }` |
| `type`, `extern type` | `export type Handle = <the text of its ts entry>` |
| `enum` | the type declaration without its final `;`: `export type Color = "Red" \| "Green" \| "Blue"` |
| `const` | `export const limit: number` |

A read-only parameter of an array, a map or a set has the `readonly` form of section 4, rule 2 (CD-ts-13). The sample library of `../language/interop.md`, section 10.2:

```text
canoa-api 1 ts

module todo
type Todo: export type Todo = { id: number; title: string; done: boolean; note?: string | undefined }
fn addTodo: export function addTodo(list: Todo[], title: string): Todo [free]
fn summary: export function summary(list: readonly Todo[]): string [free]
```

An `extern` declaration that is not `public` has no line in the recorded API. The hover prints its entry with `ApiDecls::One`, using the native text of `../language/interop.md`, section 10.2, rule 6: for an inline `extern fn`, the head of its generated function as the module file holds it; for a host-form `extern fn`, the head of its host function; for an `extern type`, its alias. For the host forms `extern fn deviceName(): string` and `extern fn readSetting(key: string): Result<string, Error>`, the heads are `export function deviceName(): string` and `export function readSetting(key: string): string`.

## 16. The eight `null` rules

TGT2 has eight rules for `null` on TypeScript. This table gives the printed form of each one.

| Rule | Canoa | Printed |
| --- | --- | --- |
| 1. A Canoa `null` is `undefined`. | `let n: int? = null`, `n == null`, `n != null` | `let n: number \| undefined = undefined;`, `n === undefined`, `n !== undefined` |
| 2. A value from foreign code or from `JSON.parse` is normalized at the border. | `const s: string? = input.value`; a JSON field `null`; `f == null` on a foreign value; `f(null)`; `f!` | `cn_known(input.value) ?? undefined`; the reader of a `T?` gives `undefined` when `cn_jReadNull(r)` is true; `f == null`; `f(null)`; `(f ?? cn_trapNull())` |
| 3. A record writes every field; an absent optional field is `undefined`. | `{ id: 1 }` of `type R = { id: int, note?: string }` | `{ id: 1, note: undefined }`, of the type `{ id: number; note: string \| undefined }`; `note?: string \| undefined` on a `public` type |
| 4. A parameter of optional type or of a type parameter has no native default. | `fn keep<U>(u: U = trap("no value")): U`, called `keep<int?>(null)` and `keep<int>()` | `function keep<U>(u: U): U`, called `keep<number \| undefined>(undefined)` and `keep<number>(cn_default_keep_0())` |
| 5. An index on an array of optional or type-parameter elements tests the length. | `xs[i]` with `xs: T[]` | `((i < 0 \|\| i >= xs.length) && cn_indexTrap(), xs[i] as T)` (section 8, CD-ts-27) |
| 6. Such an array is never sorted natively. | `xs.sort((a, b) => f(a, b))` with `xs: int?[]` | `cn_sort(xs, (a: number \| undefined, b: number \| undefined): number => f(a, b));` |
| 7. A template hole and `string(x)` print `null`; `json.encode` writes `null` at the top and inside an array. | `` `${n}` ``, `string(n)` with `n: int?`; `json.encode(n)`; `json.encode(xs)` with `xs: int?[]` | `` `${n ?? "null"}` ``; `(JSON.stringify(n) ?? "null")`; `JSON.stringify(xs)`, where the native writer turns `undefined` in an array into `null` |
| 8. `Map<K, V?>.get` gives one `null` for an absent key and for a stored `null`. | `m.get(k)` | `m.get(k)`, whose `undefined` stands for both |

1. Rule 2 is also the rule of the inline `extern fn`: its result goes through the entry conversion of `../language/interop.md`, section 9.4.
2. Inside Canoa values `null` never occurs, so every generated test is `=== undefined` or `!== undefined`, and derived equality uses `===` (TGT2, rule 2).
3. Rule 4 is row 8 of `legalize` (`../toolchain/ir.md`, section 11.4): the call passes the value of the default function `cn_default_<f>_<i>()` (section 7.7).

## 17. Platforms and the entry file

### 17.1 The platforms

The platform is the `platform` of the `ts` target in `canoa.json`. Only the line `const cn_server: boolean = ...;` of the runtime depends on it (CD-ts-39).

| Platform | `cn_server` | Standard output | Trap | Run here |
| --- | --- | --- | --- | --- |
| `node` | `true` | `fs.writeSync(1, bytes)` through the buffer of section 11.3 | the line on standard error, exit status 70 | verified on Node 26.14.0 |
| `bun` | `true` | `console.log(text)` through the buffer of section 11.3, rule 8 | the same | verified on Bun 1.5 |
| `deno` | `true` | the same, through `process` of the Node compatibility of Deno | the same | not verified here |
| `browser` | `false` | `console.log(text)` for each line | the line on the console; no exit status | not verified here |

1. The runtime reaches the host only through the host view `cn_g` of section 12.2: `process` (with `getBuiltinModule("node:fs")` and `getBuiltinModule("node:tty")`), `console`, `TextEncoder`, `TextDecoder`, `setInterval`, `clearInterval`, `setTimeout`, `queueMicrotask`, `performance` and `addEventListener`. It imports no module of a platform, so one text serves every platform, and `tsc` checks it with `types: []`.
2. On `browser` there is no output folder: the Vite plugin serves the files from memory (`../toolchain/cli-and-projects.md`, section 8.1). `std:env` and `std:process` are absent there (section 13, rule 7).
3. The floors are those of section 2.2. A platform below its floor is not supported, and the runtime does not test the version.

### 17.2 The entry file

The generated module of `main` exports `cn_main` and has no top-level call (MOD3; issue 10 of `canoa-specs/survey/design-lead-rulings.md`). The entry is a hand-written file of the template:

| Template | Entry file | Named in |
| --- | --- | --- |
| `web` (platform `browser`, Vite) | `src/entry.ts`: `import { cn_main } from "./main.cn"; cn_main();` | `index.html`: `<script type="module" src="/src/entry.ts"></script>` |
| a server platform, files on disk | `src/entry.ts`: `import { cn_main } from "./main.cn.ts"; cn_main();` | the script `"start": "canoa build && node src/entry.ts"` of `package.json` (`../toolchain/cli-and-projects.md`, section 10.2) |
| `canoa run` and `canoa test` | `.canoa/test/ts/cn_entry.ts`, with the header line: `import { cn_main } from "./out/src/main.cn.ts"; cn_main();` or `import { cn_test_main } from "./out/cn_test.ts"; cn_test_main();` | the command itself (`../toolchain/cli-and-projects.md`, section 11.2) |

So a module that is imported never runs `main`: not from the test entry, not from a hand-written file, not through an import cycle (MOD3, MOD8, VAL8). The shared sample uses the second form (section 19.4).

## 18. Costs

Every number of this section comes from a run of a lab: `canoa/labs/number-tower` and `canoa/labs/ownership-model`, on an Intel Core i9-10850K with Linux 7.3, Node 26.14.0 (V8 14.6) and Bun 1.4.5. A ratio is the time of the measured form divided by the time of the reference form. The forms of this chapter are the forms that the labs chose.

### 18.1 Numbers

| Form | Node | Bun | Source |
| --- | --- | --- | --- |
| `int` with its checks after the interval proof, geometric mean of eight kernels, against wrapping 32-bit code | 1.31 | 1.32 | number lab, section 1 |
| the rejected design, a 32-bit `int` with checks | 1.46 | 1.18 | number lab, section 1 |
| the checked `+` in the form "int32 first" (section 8), a sum of small values, against no check | 1.10 | 1.00 | number lab, section 4 |
| the same check as two comparisons | 3.3 | 2.0 | number lab, section 4 |
| the checked `*` (`Math.imul` first, then the exact product) | 1.55 | 2.8 | number lab, section 4 |
| the index check `(xs[i] ?? cn_indexTrap())`, in `dot` and in `matmul` | 1.0 and 1.0 | 1.0 and 1.35 | number lab, section 4 |
| an index check by comparison with `xs.length`, in `dot` and in `matmul` | 2.1 and 3.4 | 1.02 and 1.17 | number lab, section 4 |
| a check through a shared helper in place of the inline form | 3.0 (`sum`), 5.0 (`matmul`) | 7.9 (`matmul`) | number lab, section 5 |
| a shared generic helper `at(xs, i)`: code that never calls it, against the same code alone | 2.2 (`dot`), 3.15 (`matmul`) | 2.3 (`matmul`) | number lab, section 5 |
| a proved `.div` `((x / 2) \| 0)` against `Math.trunc(x / 2)` in `bsearch` | 1.7 times faster | 1.5 times faster | number lab, section 3 |
| a sum of one million values above 2^31 as `i64` (`bigint`) against `int` | 2.8 | 14 | number lab, section 1 |
| the `u64` hash loop against the three native targets | 5 | 65 | number lab, section 1 |

So the checks are inline (TGT2), the index check is `??` (ERR4), and `i64` and `u64` are for programs that need 64 bits.

### 18.2 Ownership

Times in µs for one action, generated against hand-written code (ownership lab, section 5):

| Task | Node | Bun |
| --- | --- | --- |
| a reducer over 10,000 records, change in place | 0.29 against 0.36 | 0.20 against 0.20 |
| the same reducer in the immutable style, with the marks of the ownership pass, against hand-written `map` and spread | 80.10 against 80.60 (0.99) | 72.20 against 72.22 (1.00) |
| the same, with a copy at every store (the first draft) | 179.71 (2.2) | 199.63 (2.8) |
| a reducer with a history (every old state kept), in place, against hand-written `map` | 485.78 against 81.57 (6.0) | 170.08 against 68.81 (2.5) |
| `recount` (a loop over one field, a change of another), against hand-written code | 19.97 against 13.38 (1.49) | 20.01 against 17.72 (1.13) |
| a state machine with a large payload, one event: the payload moves | 0.06 (12.66 with a copy) | 0.01 (12.36 with a copy) |
| one deep copy of 10,000 records | 486 | 170 |
| a page of 1,000 rows rendered with escapes, against hand-written `+=` | 259.3 against 206.7 (1.25) | 291.0 against 221.1 (1.32) |

The reducer with a history copies one state at each step, because two live bindings need a value; the immutable record types of VAL11 are [next]. In the page, no row and no field is copied; the rest of the gap is the writer object and the escape test.

### 18.3 Budgets

TEST4 bounds the generated code against hand-written TypeScript with these start values: a reducer in place 1.1; the immutable reducer 1.2; `recount` 1.5; the state machine 1.1; rendering 1.4; JSON encode 1.3 and decode 1.5; a numeric loop 1.1 with `i32` or `float` and 2.0 with `int`; a map cache 1.5; a text scan 1.5; module state 1.2; a derived list 1.5; a tree walk that stores only leaves 1.5. CI runs them on Node and Bun.

### 18.4 Other costs of the forms of this chapter

1. `cn_known` returns its argument; the conversion of a type of the first row of section 14.2 does no work at run time.
2. A lazy cell costs one comparison `cn_cell_x !== 2` at each use (section 5.6).
3. `RtOp::Flush` costs one length test when the buffer is empty (section 11.3).
4. A copy of a record is one object literal with every field; a copy of an array of records is one `map` with the copy item.
5. `print` under `cn_main` encodes each line once and writes at most one `writeSync` for each 65,536 bytes of output.
6. The documentation states the cost of `i64` and `u64` (NUM3).
7. Canoa code calls the body `cn_b_<name>` of a `public` function, so a call inside the program pays no check and no `try`. A call from native code pays the `try` of the native entry and the checks of section 5.10: one test for each number at the top, and one loop for each collection whose elements need a check.
8. A `spawn` stores each argument that is not a literal in one `const` before it starts the task (section 10, rule 1).

## 19. The shared sample

The shared sample is the same program on the four targets. This section gives its Canoa text, the complete printed file, the runtime items it uses, and the commands that compiled and ran it.

### 19.1 The Canoa text

The project has one module, the entry module. `canoa.json`:

```json
{
  "main": "shapes.cn",
  "targets": { "ts": { "platform": "node" } }
}
```

`src/shapes.cn`:

```canoa
export enum Shape {
  Circle(radius: float),
  Rect(width: float, height: float),
  Empty,
}

export type Item = {
  id: int,
  name: string,
  shape: Shape,
  tags: string[],
  note?: string,
}

impl Shape {
  fn area(self): float {
    return match (self) {
      .Circle(r) => Math.PI * r * r,
      .Rect(w, h) => w * h,
      .Empty => 0.0,
    }
  }
}

fn largest<T>(items: T[], size: (item: T) => float): T? {
  let best: T? = null
  let bestSize = -1.0
  for (const item of items) {
    const s = size(item)
    if (s > bestSize) {
      best = item
      bestSize = s
    }
  }
  return best
}

fn rename(&item: Item, name: string) {
  item.name = name
  item.tags.push("renamed")
}

fn describe(item: Item): string {
  const note = item.note ?? "no note"
  return `#${item.id} ${item.name}: ${item.shape.area()} (${note})`
}

fn check(item: Item): Result<Item, Error> {
  if (item.id < 0) {
    return .Err(Error("negative id"))
  }
  return .Ok(item)
}

fn firstValid(items: Item[]): Result<string, Error> {
  const first = items.at(0) ?? return .Err(Error("empty"))
  const item = try check(first)
  return .Ok(describe(item))
}

export fn main() {
  let items: Item[] = [
    { id: 1, name: "disc", shape: .Circle(2.0), tags: [] },
    { id: 2, name: "card", shape: .Rect(3.0, 4.5), tags: ["flat"], note: "blue" },
  ]
  rename(&items[0], "wheel")

  let byTag = Map<string, int>()
  for (const item of items) {
    for (const tag of item.tags) {
      byTag.set(tag, (byTag.get(tag) ?? 0) + 1)
    }
  }

  const big = largest(items, (item) => item.shape.area())
  if (big != null) {
    print(describe(big))
  }
  print(byTag)

  match (firstValid(items)) {
    .Ok(text) => print(text),
    .Err(error) => print(`error: ${error.message}`),
  }
  match (firstValid([])) {
    .Ok(text) => print(text),
    .Err(error) => print(`error: ${error.message}`),
  }
}
```

`src/entry.ts`, the entry file of section 17.2:

```ts
import { cn_main } from "./shapes.cn.ts";
cn_main();
```

`package.json` is `{"type":"module","private":true}`, and `tsconfig.json` is the file of section 2.3 with `"include": ["cn_rt.ts", "src/**/*.ts"]`.

### 19.2 The printed file

`src/shapes.cn.ts`, as the printer writes it for the layout of files on disk, with `cn_rt.ts` in the project folder:

```ts
// Generated by canoa from src/shapes.cn. Do not edit.
import { cn_end, cn_floatCompare, cn_indexTrap, cn_mainTrap, cn_overflowTrap, cn_print, cn_quote, cn_sizeLimit, cn_start, cn_unreachable } from "../cn_rt.ts";
import type { CnError, CnResult } from "../cn_rt.ts";

// src/shapes.cn:1
export type Shape =
  | { readonly kind: "Circle"; radius: number }
  | { readonly kind: "Rect"; width: number; height: number }
  | { readonly kind: "Empty" };

// src/shapes.cn:1
export function cn_eq_Shape(a: Shape, b: Shape): boolean {
  if (a.kind === "Circle") {
    const x1: number = a.radius;
    return b.kind === "Circle" && x1 === b.radius;
  } else if (a.kind === "Rect") {
    const x1: number = a.width;
    const x2: number = a.height;
    return b.kind === "Rect" && x1 === b.width && x2 === b.height;
  } else {
    return b.kind === "Empty";
  }
}

// src/shapes.cn:1
export function cn_cmp_Shape(a: Shape, b: Shape): number {
  let cn_t1: number;
  if (a.kind === "Circle") {
    cn_t1 = 0;
  } else if (a.kind === "Rect") {
    cn_t1 = 1;
  } else {
    cn_t1 = 2;
  }
  const i: number = cn_t1;
  let cn_t2: number;
  if (b.kind === "Circle") {
    cn_t2 = 0;
  } else if (b.kind === "Rect") {
    cn_t2 = 1;
  } else {
    cn_t2 = 2;
  }
  const j: number = cn_t2;
  if (i !== j) {
    return i < j ? -1 : 1;
  }
  if (a.kind === "Circle") {
    const x1: number = a.radius;
    if (b.kind === "Circle") {
      const y1: number = b.radius;
      const c1: number = cn_floatCompare(x1, y1);
      if (c1 !== 0) {
        return c1;
      }
      return 0;
    } else {
      cn_unreachable();
    }
  } else if (a.kind === "Rect") {
    const x1: number = a.width;
    const x2: number = a.height;
    if (b.kind === "Rect") {
      const y1: number = b.width;
      const y2: number = b.height;
      const c1: number = cn_floatCompare(x1, y1);
      if (c1 !== 0) {
        return c1;
      }
      const c2: number = cn_floatCompare(x2, y2);
      if (c2 !== 0) {
        return c2;
      }
      return 0;
    } else {
      cn_unreachable();
    }
  } else {
    if (b.kind === "Empty") {
      return 0;
    } else {
      cn_unreachable();
    }
  }
}

// src/shapes.cn:1
export function cn_show_Shape(x: Shape): string {
  if (x.kind === "Circle") {
    const a1: number = x.radius;
    return `Circle(${a1})`;
  } else if (x.kind === "Rect") {
    const a1: number = x.width;
    const a2: number = x.height;
    return `Rect(${a1}, ${a2})`;
  } else {
    return "Empty";
  }
}

// src/shapes.cn:7
export type Item = {
  id: number;
  name: string;
  shape: Shape;
  tags: string[];
  note: string | undefined;
};

// src/shapes.cn:7
export function cn_copy_Item(x: Item): Item {
  return { id: x.id, name: x.name, shape: x.shape, tags: cn_copy_1(x.tags), note: x.note };
}

// src/shapes.cn:7
export function cn_eq_Item(a: Item, b: Item): boolean {
  return a.id === b.id && a.name === b.name && cn_eq_Shape(a.shape, b.shape) && cn_eq_2(a.tags, b.tags) && cn_eq_3(a.note, b.note);
}

// src/shapes.cn:7
export function cn_show_Item(x: Item): string {
  const cn_t1: string | undefined = x.note;
  return `{ id: ${x.id}, name: ${cn_quote(x.name)}, shape: ${cn_show_Shape(x.shape)}, tags: ${cn_show_4(x.tags)}, note: ${cn_t1 === undefined ? "null" : cn_quote(cn_t1!)} }`;
}

// src/shapes.cn:16
export function Shape_area(self: Shape): number {
  let cn_t1: number;
  if (self.kind === "Circle") {
    const r: number = self.radius;
    cn_t1 = 3.141592653589793 * r * r;
  } else if (self.kind === "Rect") {
    const w: number = self.width;
    const h: number = self.height;
    cn_t1 = w * h;
  } else {
    cn_t1 = 0;
  }
  return cn_t1;
}

// src/shapes.cn:25
function largest<T>(items: T[], size: (item: T) => number, cn_p0_copy: (v: T) => T): T | undefined {
  let best: T | undefined = undefined;
  let bestSize: number = -1;
  for (const item of items) {
    const s: number = size(item);
    if (s > bestSize) {
      best = cn_p0_copy(item);
      bestSize = s;
    }
  }
  return best;
}

// src/shapes.cn:38
function rename(item: Item, name: string): void {
  item.name = name;
  item.tags.push("renamed") > 2147483647 && cn_sizeLimit();
}

// src/shapes.cn:43
function describe(item: Item): string {
  const note: string = item.note ?? "no note";
  return `#${item.id} ${item.name}: ${Shape_area(item.shape)} (${note})`;
}

// src/shapes.cn:48
function check(item: Item): CnResult<Item, CnError> {
  if (item.id < 0) {
    return { kind: "Err", error: { name: "Error", message: "negative id" } };
  }
  return { kind: "Ok", value: cn_copy_Item(item) };
}

// src/shapes.cn:55
function firstValid(items: Item[]): CnResult<string, CnError> {
  const cn_t1: Item | undefined = items.at(0);
  if (cn_t1 === undefined) {
    return { kind: "Err", error: { name: "Error", message: "empty" } };
  }
  const first: Item = cn_t1!;
  const cn_t2: CnResult<Item, CnError> = check(first);
  if (cn_t2.kind === "Err") {
    return { kind: "Err", error: cn_t2.error };
  }
  const item: Item = cn_t2.value;
  return { kind: "Ok", value: describe(item) };
}

// src/shapes.cn:61
export function main(): void {
  let cn_t1: number = 0;
  let items: Item[] = [
    { id: 1, name: "disc", shape: { kind: "Circle", radius: 2 }, tags: [], note: undefined },
    { id: 2, name: "card", shape: { kind: "Rect", width: 3, height: 4.5 }, tags: ["flat"], note: "blue" },
  ];
  rename(items[0] ?? cn_indexTrap(), "wheel");
  let byTag: Map<string, number> = new Map<string, number>();
  for (const item of items) {
    for (const tag of item.tags) {
      byTag.set(tag, (cn_t1 = (byTag.get(tag) ?? 0) + 1, cn_t1 !== (cn_t1 | 0) && (cn_t1 > 9007199254740991 || cn_t1 < -9007199254740991) && cn_overflowTrap(), cn_t1)).size > 2147483647 && cn_sizeLimit();
    }
  }
  const big: Item | undefined = largest<Item>(items, (item: Item): number => Shape_area(item.shape), cn_copy_Item);
  if (big !== undefined) {
    cn_print(describe(big!));
  }
  cn_print(cn_show_8(byTag));
  {
    const cn_v: CnResult<string, CnError> = firstValid(items);
    if (cn_v.kind === "Ok") {
      const text: string = cn_v.value;
      cn_print(text);
    } else {
      const error: CnError = cn_v.error;
      cn_print(`error: ${error.message}`);
    }
  }
  {
    const cn_v: CnResult<string, CnError> = firstValid([]);
    if (cn_v.kind === "Ok") {
      const text: string = cn_v.value;
      cn_print(text);
    } else {
      const error: CnError = cn_v.error;
      cn_print(`error: ${error.message}`);
    }
  }
}

// src/shapes.cn:61
export function cn_main(): void {
  cn_start(false);
  try {
    main();
    cn_end(0);
  } catch (cn_e) {
    cn_mainTrap(cn_e);
  }
}

// src/shapes.cn:7
function cn_copy_1(x: string[]): string[] {
  return [...x];
}

// src/shapes.cn:7
function cn_eq_2(a: string[], b: string[]): boolean {
  if (a.length !== b.length) {
    return false;
  }
  const cn_t1: number = a.length;
  for (let i: number = 0; i < cn_t1; i++) {
    if (!((a[i] ?? cn_indexTrap()) === (b[i] ?? cn_indexTrap()))) {
      return false;
    }
  }
  return true;
}

// src/shapes.cn:7
function cn_eq_3(a: string | undefined, b: string | undefined): boolean {
  if (a === undefined) {
    return b === undefined;
  }
  if (b === undefined) {
    return false;
  }
  return a! === b!;
}

// src/shapes.cn:7
function cn_show_4(x: string[]): string {
  let s: string = "[";
  for (let i: number = 0; i < x.length; i++) {
    const e: string = x[i]!;
    if (i > 0) {
      s += ", ";
    }
    s += cn_quote(e);
  }
  s += "]";
  return s;
}

// src/shapes.cn:79
function cn_show_8(x: Map<string, number>): string {
  let s: string = "Map {";
  let n: number = 0;
  for (const [k, v] of x) {
    s += n === 0 ? " " : ", ";
    n += 1;
    s += `${cn_quote(k)}: ${v}`;
  }
  s += n === 0 ? "}" : " }";
  return s;
}
```

Notes on the file:

1. Lowering numbers the structural items in the order of the first need (`../toolchain/ir.md`, section 8.2): `cn_copy_1` copies `string[]`, `cn_eq_2` and `cn_eq_3` compare `string[]` and `string?`, `cn_show_4` writes `string[]`, the JSON writer and reader of `Item` need the items 5 to 7 (the writer of `string[]` and the readers of `string[]` and `string?`), and `cn_show_8` writes `Map<string, int>`. `legalize` removes the JSON items of `Shape` and `Item` and the items 5 to 7, because no item that stays names them (`../toolchain/ir.md`, section 11.3, step 12), and it keeps the other numbers (TOOL12). So this file skips 5 to 7, and `rust.md`, `swift.md` and `kotlin.md` print `cn_show_8` too.
2. `largest` takes the hidden copy parameter `cn_p0_copy`, and the call passes `cn_copy_Item` (section 5.5).
3. `rename` changes its record in place (`MutRepr::Native`), so `rename(&items[0], "wheel")` passes the element itself after the index check (section 9.4).
4. `firstValid` shows rows 2 and 6 of `legalize`: `?? return` and `try` become statements (section 7.8).
5. `main` holds the checked add of section 8 with the scratch local `cn_t1`, the size test of `byTag.set`, and two `match` statements on a `Result` (section 7.5).

### 19.3 The runtime items it uses

The file imports these items of `cn_rt.ts`:

```text
cn_end, cn_floatCompare, cn_indexTrap, cn_mainTrap, cn_overflowTrap, cn_print, cn_quote, cn_sizeLimit, cn_start, cn_unreachable
CnError, CnResult (types)
```

Through them the run uses these other items:

```text
cn_g, cn_server, cn_encoder, cn_flat, cn_utf8Encode, cn_escape, cn_underMain, cn_tty, cn_out, cn_outSize, cn_fs,
cn_sleeper, cn_write, cn_flush, cn_writeErr, cn_trap, cn_mark, cn_isTrap, cn_convTrap, cn_line, cn_limitTexts, cn_isLimit,
cn_limit, cn_mainDone, cn_unobserved, cn_testing, cn_test, cn_live, cn_timer, cn_noop, cn_arm, cn_disarm, cn_testTrap
CnHost, CnProcess, CnFs, CnTty, CnTest (types)
```

This list is the closure of the imported items over the text of section 12: an item is in it when the text of an item already in the list names it.

The runtime of a build on disk holds only this closure, the exported types and the items of a host (CD-ts-40); the runtime of a loader holds every item of section 12, and a bundler drops the exports that no module imports.

### 19.4 Commands and results

The sample was compiled with the settings of TEST3 (section 2.3) and run on Node and Bun. The commands, from the project folder:

```text
$ bunx tsc --version
Version 7.0.2
$ bunx tsc -p tsconfig.json
(no output, exit status 0)
$ bunx -p typescript@6.0.3 tsc -p tsconfig.json
(no output, exit status 0)
$ bun run src/entry.ts | cat > out-bun.txt
$ node src/entry.ts | cat > out-node.txt
$ bun run src/entry.ts > out-bun-file.txt
$ node src/entry.ts > out-node-file.txt
$ node24 src/entry.ts | cat > out-node24.txt
$ node24 src/entry.ts > out-node24-file.txt
$ for f in out-*.txt; do cmp "$f" expected.txt; done
(no output: the six files are equal to expected.txt)
```

`node` is Node 26.14.0, `node24` is Node 24.22.1 (the floor of TGT2), and `bun` is Bun 1.4.5. Each run ends with the exit status 0, writes nothing to standard error, and prints these four lines, to a pipe and to a file:

```text
#2 card: 13.5 (blue)
Map { "renamed": 1, "flat": 1 }
#1 wheel: 12.566370614359172 (no note)
error: empty
```

### 19.5 Prototypes

These prototypes ran with the same runtime and the same settings. Each one is a scratch program, not a part of the output of the compiler.

| Prototype | What it shows | Result |
| --- | --- | --- |
| the forms of sections 5 to 11 (`forms.cn.ts`, `state.cn.ts` and the host file `host.ts`) | enums, a generic function, module state with `cn_set_<x>`, lazy cells, tasks with `cn_all`, an `extern fn`, `&` arguments with a holder | the same three lines on Bun and Node: `1 42 2 1 1 Green right 3`, `9 3 9`, `1 5 test-device item 1,item 2 item 1 9 true`; this run came before the change of section 10, rule 1, whose form `tasks.cn.ts` below runs |
| a line printed before `await cn_sleep(300)`, read from a pipe | the flush before a wait (section 11.3) | the second line came 300 ms (Bun) and 301 ms (Node) after the first, so the first line was not held in the buffer |
| 20,000 lines of 100 bytes printed to a non-blocking pipe whose reader waits 0.5 ms after each 4,096 bytes | the write loop on `EAGAIN` (section 12.3) | 2,020,000 bytes, complete and in order, exit status 0, after 690 to 695 waits on Bun and 632 to 633 waits on Node (two runs) |
| `xs.push(...big)` with 300,000 elements | the limit of the native spread (section 13, rule 4) | Node: `RangeError: Maximum call stack size exceeded`; Bun: no error; `cn_pushAll`: 300,000 elements on both |
| `cn_spliceAll` against the native `splice`, 20,000 random cases | the algorithm of section 12.13 | no difference on Bun and Node |
| a conversion `cn_from1` and `cn_known` (section 14.2) | the foreign conversions | passes `tsc` 7.0.2 and 6.0.3, prints `7 milk null a,b milk`; `cn_known(JSON.parse("1"))` gives TS2345 |
| the JavaScript flavour of the sample (section 15.1) | blanked types run as plain JavaScript | the four expected lines under `node --no-experimental-strip-types` |
| the mirror of the sample (section 15.4) | `tsc` reads the types of `./shapes.cn` | passes `tsc` 7.0.2 and 6.0.3; a wrong use gives TS2322 |
| a mirror `.canoa/types/src/dev.d.cn.ts` with `export { deviceName } from "../../../src/host.ts";`, and `src/use.ts` that imports `deviceName` from `./dev.cn` | the re-export of a host function in the mirror (section 15.4) | passes `tsc` 7.0.2 and 6.0.3; a wrong use of the result gives TS2322 |
| a check folder with a copy of `src/host.ts` and a generated `src/todos.cn.ts` that imports `./host.ts` and `../lib/x.ts`, under the `tsconfig.json` of `../language/interop.md`, section 12.2, folder rule 3, which extends a project `tsconfig.json` with the settings of section 2.3 | the `ts:` specifiers in the check folder (section 3.2) | passes `tsc` 7.0.2 and 6.0.3; `./host.ts` resolves to the copy, and `../lib/x.ts` to `lib/x.ts` of the package folder |
| `env X=$'a\xed\xa0\x80b'` and `process.env.X` | how the hosts decode the environment | `"a\u{FFFD}\u{FFFD}\u{FFFD}b"` on Node and Bun (STD4; ruling R5-044) |
| the second sample of section 5.7 (`ext.cn.ts`, with a `host.ts` whose `readSetting` throws `new Error("no such key")` except for `"host"`) and a `main` that matches `readSetting("port")`, `readSetting("host")`, `parseCount("4x")`, `parseCount("12")` and `parseCount("1.5")` | the ERR5 wrapper `cn_x_readSetting`, the inline catch, and a trap that passes the catch | passes `tsc` 7.0.2 and 6.0.3; on Bun and Node `failed: no such key`, `localhost`, `SyntaxError`, `12`, then `canoa: trap: conversion out of range` on standard error and status 70 |
| the sample of section 5.10 (`geo.cn.ts`) with the hand-written `use.ts` described there | the native entry, the body `cn_b_<name>`, the checks below the top, the wrapper of a native function value, the catch | passes `tsc` 7.0.2 and 6.0.3; the six lines of section 5.10 on Bun and Node |
| the `try` conversion with `RtOp::ErrorFrom` (section 7.8), the arrow called in place for a host-form `int` result and `(await loadNote(id) ?? undefined)` (section 5.7, rules 5 and 6) | the forms compile and keep one evaluation of the call | passes `tsc` 7.0.2 and 6.0.3; `{"kind":"Err","error":{"name":"ParseError","message":"at 0"}}`, `{"kind":"Ok","value":3}`, `42`, `first`, `undefined` on Bun and Node |
| `tasks.cn.ts`: an async `main` with `let n = 1`, `spawn load(n)`, `n += 1`, `spawn load(n + 1)`, `spawn load(7)`, a `spawn load(8)` statement, `Task.all` of the first three, then `await` of the first again; `load` sleeps 5 ms | the temporaries `cn_t1` and `cn_t2` of section 10, rule 1, in one block, `cn_all`, `cn_await` and the keep-alive timer | passes `tsc` 7.0.2 and 6.0.3; `item 1,item 3,item 7` and `item 1` on Bun and Node, exit status 0; the same file with `const cn_a1` before each `spawn` gives TS2451 |
| `pairs.cn.ts` with an exported `let [lo, hi] = bounds()` over a lazy cell, and `use.cn.ts` that calls `cn_set_lo(5)` and a function of `pairs` that writes `hi`, then prints both | the access and write functions of an exported part (section 11.4) | passes `tsc` 7.0.2 and 6.0.3; `5 20` on Bun and Node |
| `a.cn.ts` that exports `cn_delete as delete`, `b.cn.ts` with `export { delete } from "./a.cn.ts";`, and `c.cn.ts` that imports `delete as cn_delete` from `b` | the re-export of a name of the name table (section 3.5, rule 4) | passes `tsc` 7.0.2 and 6.0.3; runs on Bun and Node with status 0 |
| the list of section 19.3 against the text of section 12 | the closure of the imported items | equal: no item is missing and none is extra |

The `EAGAIN` prototype counted the waits in a copy of `cn_write` with a counter; the runtime of section 12.3 has no counter. The shared sample (section 19.4), the samples of sections 5.7 and 5.10, the conversion of section 14.2, the JavaScript flavour (types blanked with `stripTypeScriptTypes` of `node:module` in the mode `strip`, run with `node --no-experimental-strip-types` and with Bun), the mirror, the forms of section 7.8 and of section 5.7, rules 5 and 6, `tasks.cn.ts`, `pairs.cn.ts` and the closure of section 19.3 were run again after the last change of the runtime and of the printed forms (the `if` chain of `cn_escape`); the R5 updates are recorded in sections 12.8 and 12.10.

## 20. Index of the chapter decisions

Each row is a point that the decisions and the foundation chapters leave open, with the simplest rule that fits the goals. The section is the place of the rule.

| ID | Rule | Reason | Section |
| --- | --- | --- | --- |
| CD-ts-1 | `lib` is `es2025` alone; the runtime reaches the host only through `cn_g`, a typed view of `globalThis`, and `process.getBuiltinModule` for `node:fs` and `node:tty`. | The output compiles with no `@types/node` and no DOM library, and a browser never loads a Node module. | 2.3, 12.2 |
| CD-ts-2 | The closed table of forms that the printer and the runtime never write. | TGT2 asks for erasable syntax, and TEST3 for a check that sees every type; a closed list can be checked. | 2.4 |
| CD-ts-3 | A dependency module is `cn_deps/<name>/<path in the package>.ts` below the root of every layout. | One place for every layout keeps the specifiers equal; the disk and check layouts differ only in their root. | 3.1 |
| CD-ts-4 | The relative specifier algorithm: drop the common folders, `../` for each folder left, `./` when none; no final `.ts` of a generated module file in the Vite and Bun layouts, and the mirror file `<name>.d.cn.ts` written as `<name>.cn` in the mirror; the host file keeps `.ts`. The Vite and Bun layouts use workspace paths, and, by TGT2, the fixed id `virtual:canoa/host` for the host file seen from a module of a dependency package. Each layout has one form; no key of `canoa.json` and no flag chooses it (TGT2). | L12 and FFI8 fix the two forms of a specifier but not how a path becomes one; Vite and Bun resolve a specifier from the real folder of the importing module, so a relative path from a dependency module to the host file would name folders that no workspace path holds (R5-041). | 3.2 |
| CD-ts-5 | A `ts:./x` specifier is the relative path from the generated file to the same file; in the check folder it reaches the copy of the file, or the file itself through `rootDirs`, so it is the written one. | A foreign import is relative to the source file (interop.md, section 5.1), and the check folder holds a copy of each hand-written TypeScript file of the source folder at its own path (interop.md, section 12.2). | 3.2 |
| CD-ts-6 | A method `m` of `T` is the function `T_m`, with each `_` inside `T` or `m` written `_0`. | TGT2 writes methods as functions; the escape keeps `A_b.c` and `A.b_c` apart. | 3.4 |
| CD-ts-7 | A made name is its canonical spelling of `../toolchain/ir.md`, section 12.5, with its number. | The printer decides no name (TGT7). | 3.4 |
| CD-ts-8 | A name of the name table is `cn_<name>`, exported with `export { cn_<name> as <name> };` and imported with `import { <name> as cn_<name> }`; the table holds the reserved words, `arguments` and `eval`, the type keywords and the library types `Extract`, `ReadonlyMap` and `ReadonlySet` (for a type name), and the globals that generated code names. | MOD5 escapes reserved words; a module export can carry any name, a binding cannot; a user type `Extract` would break the form of CD-ts-14. | 3.4 |
| CD-ts-9 | One value import line and one `import type` line for each specifier, names sorted by the UTF-16 code units of the imported name (the name before `as`); the runtime import first, then the generated modules in `FileIr::imports` order, then the foreign imports in `FileIr::foreign_imports` order, then the host file. | TGT2 splits the kinds; a fixed order makes the output byte-stable (TOOL12). | 3.5 |
| CD-ts-10 | A made item takes the line of the start of its `Origin::Made` span for its position comment: the type for a derived item of a named type, the node that first needed it for a structural item (the type when a derived item of a named type needs it), the node that first needed a JSON item of another module's named type and its structural dependencies, the first conversion to the type for `cn_from<n>`, `main` for `cn_main`, the first host-form `extern fn` for `cn_check`; the parts of one `State` item are one group after one comment. | TOOL11 asks for a comment before every top-level item; made items need a line, and `../toolchain/ir.md`, section 4.1, rule 6 gives each one a span. | 3.6 |
| CD-ts-11 | Two-space indent, `;`, double quotes, no line break inside an expression except a multi-line array or record literal of the source; one variant or field on each line in an enum union and a record type of the source. | One layout keeps the output byte-stable and readable. | 3.6, 4 |
| CD-ts-12 | A prelude or `std` type that is not a TypeScript built-in type is a runtime type with the prefix `Cn`. | A user type named `Error` or `Request` must not meet it (ID3). | 4 |
| CD-ts-13 | Inside the project, arrays, maps and sets are mutable types; the native entry, the mirror and the recorded API write `readonly T[]`, `ReadonlyMap` and `ReadonlySet` for a read-only parameter, and the entry passes it with `as T[]`. | interop.md 9.2 asks for the read-only forms at the boundary only; inside, views and owned values share one type. | 4, 5.10, 15.5 |
| CD-ts-14 | A narrowed payload read is `s.radius`; a value that `tsc` cannot narrow reads `(e as Extract<Shape, { kind: "Circle" }>).radius`. | `tsc` narrows only a local or parameter path. | 5.2 |
| CD-ts-15 | The names `cn_p<i>_<kind>` and the TypeScript types of the hidden parameters of TYP13. | interop.md 9.2, note 4 leaves the native types to the target chapters. | 5.5 |
| CD-ts-16 | A type argument with no derived item passes a runtime function (`cn_id`, `cn_eqPlain`, `cn_cmpNumber`, `cn_floatCompare`, `cn_cmpBig`, `cn_cmpBool`, `cn_strCompare`, `cn_showPlain`, `cn_showChar`, `cn_quote`, `cn_quoteChar`, `cn_jsonw_int`, ...). | A built-in type has no generated item to pass. | 5.5 |
| CD-ts-17 | A test is the exported function `cn_test_<index>`, the made name `Test { index }` of `../toolchain/ir.md`, section 12.5, `async` when it awaits. | The test entry `cn_test.ts` calls it from another module (section 11.7); the IR gives the name (rulings R5-028 and R5-032). | 5.9 |
| CD-ts-18 | A template with no text and one hole prints as the expression of the hole when that expression is a `string` (a `string`, a `char` through `String.fromCodePoint`, the optional of a `string` or a `char`, a call that returns `string`); a number, a `bool` and their optionals keep the template literal. | The template literal adds nothing to a string; a number in place of a `string` is TS2322, so row 19 of `legalize` prints only a hole of the TypeScript type `string` alone (ruling R5-016). | 6.1, 7.9, 13 |
| CD-ts-19 | `json.decode` prints `cn_jsonDecode(text, cn_jsonr_T, deep)`, with `deep` true for a type that holds itself or `json.Value`. | The depth test of STD3 is needed only where a value can nest without bound. | 6.4 |
| CD-ts-20 | Each JSON operation is a call of a `cn_j*` runtime function; `$IsNull(x)` is `x === undefined` inline. | One function for each operation of `../toolchain/ir.md`, section 7.4 keeps the codecs small; R4-002 fixes `IsNull`. | 6.4 |
| CD-ts-21 | Every local and every lambda parameter and result carries its type; a local of a foreign value and the element lambda of a conversion carry none. A call of a generic function of the program writes the type arguments of the IR, also when the source writes none; a call of a runtime function writes them only where a row shows them. | `tsc` then infers nothing from generated code, and an error stays at its place. | 7.1, 7.6, 7.7 |
| CD-ts-22 | A `for (&x of xs)` over a `StoreBack` element type is an index loop that reads `(xs[cn_i<n>] as T)` and writes `xs[cn_i<n>] = e;`. | A `for ... of` variable cannot store back. | 7.4 |
| CD-ts-23 | A `match` statement is an `if` chain, never a `switch`; a subject that is not simple is `const cn_v: T = <subject>;` at the start of a block around the chain, and the bindings of an arm are `const` declarations at the start of its block, in pattern order. | A user `break` inside an arm must not meet a `switch`; one shape of the chain keeps the output byte-stable. | 7.5 |
| CD-ts-24 | A rest parameter is one array parameter, also inside the project; a call never uses the native spread of arguments. | The native spread has an engine limit (Node), and the size test of TYP5 needs the array. | 7.7, 13 |
| CD-ts-25 | A part of an optional chain that is not simple is a temporary of the chain node. | The chain reads it twice. | 7.8 |
| CD-ts-26 | The size limit `2^31 - 1` is tested on the path that grows a value. | TYP5 fixes the limit; a test on growth costs nothing elsewhere. | 7.12 |
| CD-ts-27 | An index read of a type-parameter element is `xs[i] as T` after the length test. | Under `noUncheckedIndexedAccess`, `xs[i]` is `T \| undefined` (TS2322). | 8, 16 |
| CD-ts-28 | Copied captures, except a frozen capture, are made by an arrow called in place: `((cn_f1: T): F => ...)(cn_copy_T(x))`. | The copy must be made when the lambda value is made, with no statement around the expression. | 9.2 |
| CD-ts-29 | Lowering hoists the stored parts of a `Spawn` into temporaries `cn_t<n>` (ir.md 9.5). | execution.md 7.3 stores the arguments at the `spawn`, and 7.9 prints a numbered temporary; an arrow reads a variable only when it runs, and a numbered temporary cannot clash with a second `spawn` (ruling R5-027). | 10 |
| CD-ts-30 | The texts of `cn_main` for the eight forms of `main`. | MOD3 fixes the signature, not the body. | 11.1 |
| CD-ts-31 | `cn_start(true)` arms the timer at once; `cn_start(false)` lets `cn_spawn` arm it, as ASY6 says. | Before the first `spawn` under a `main` that is not `async` only synchronous code runs, so the process lifetime is the same, and the printer of the entry module reads no fact of another module (ruling R5-028). | 11.1 |
| CD-ts-32 | The terminal test is `isatty(1)` of `node:tty`, asked only when `fstatSync(1)` says that the output is a character device. | Reading `process.stdout` can switch a pipe to non-blocking mode. Loading `node:tty` costs start time and memory, and a file or a pipe is never a terminal. | 11.1 |
| CD-ts-33 | `RtOp::Flush` is `if (cn_outSize !== 0) cn_flush();`, with `cn_outSize` an exported live binding. | One length test when the buffer is empty (L9). | 11.3 |
| CD-ts-34 | A lazy cell keeps its value in a private `let` with the user name and its state in `cn_cell_x`; a pattern cell uses `cn_state_<first>` and `cn_cell_cn_state_<first>`. | execution.md 4.7 asks for a state field apart from the value; the names come from `../toolchain/ir.md`, section 12.5. | 11.4 |
| CD-ts-35 | Reads and writes of module state across modules go through `cn_get_<x>` and `cn_set_<x>`. | An ES module cannot assign an imported binding (execution.md 4.7, CD-execution-21). | 11.4 |
| CD-ts-36 | A host imports `cn_isTrap` and `CnTrap` from the runtime specifier of its layout. | execution.md 5.8 leaves the import path of the runtime to this chapter. | 11.5 |
| CD-ts-37 | `cn_error(e)` gives `{ name: e.name, message: e.message }` for an `Error`, else `{ name: "Error", message: String(e) }`. | interop.md 3.7, rule 5 leaves the exact rule to the target runtime. | 11.6 |
| CD-ts-38 | The test entry `cn_test.ts` imports the modules as `cn_m1`, `cn_m2`, ... and lists each test with its name, file and line. | The test program needs one table of tests (execution.md 8.3). | 11.7 |
| CD-ts-39 | The runtime text depends only on the platform, through the line `const cn_server: boolean = true;`. | One text for each platform keeps the runtime byte-stable. | 12.1, 17.1 |
| CD-ts-40 | A build on disk writes the runtime items that the build unit uses; a loader and the conformance build write every item. | Node and Bun load and compile the whole file at each start: with the test of CD-ts-32, the used items brought the memory of numeric-loop-i32 on Node from 1.17 to 1.03 times that of its reference (a host that is not qualified). The Bun loader asks for the runtime before it compiles a module, and there a bundler drops unused exports. | 12.1, 19.3 |
| CD-ts-41 | The strict Base64 decoder, with no `atob`. | CD-prelude-28 asks for strict input; `atob` accepts white space and missing padding. | 12.10 |
| CD-ts-42 | `cn_pushAll`, `cn_spliceAll` and `cn_concatAll` for spread parts of `push`, `unshift`, `splice` and `concat`. | The native spread has an engine limit, and the size test must run first. | 7.12, 12.13, 13 |
| CD-ts-43 | A record conversion reads each field that it reads two times into a typed local `cn_f<n>` first, in field order. | Getters of a foreign value run once and in declaration order. | 14.2 |
| CD-ts-44 | The list of the type ranges that the JavaScript flavour blanks; it is the list of `../toolchain/architecture.md`, section 14.2, rule 3. | Every byte keeps its offset, and the text parses as JavaScript. | 15.1 |
| CD-ts-45 | A form that is the whole condition of `if` or `while` has no outer parentheses of its own; this is a case of CD-ts-54. | The `if` already has them; one form keeps the output stable. | 3.6, 14.1 |
| CD-ts-46 | The head of each kind of entry in `.canoa/api/ts.txt`. | interop.md 10.2 leaves the exact head to the target chapter. | 15.5 |
| CD-ts-47 | `includes`, `indexOf` and `lastIndexOf` take the native member, and `float` and `f32` elements take `indexOf`. | Canoa `==` finds no `NaN`; native `includes` uses SameValueZero. | 13 |
| CD-ts-48 | The test of an optional match subject starts with `v !== undefined && `. | Without it `tsc` gives TS18048. | 7.5 |
| CD-ts-49 | A host-form call whose result needs the entry conversion is an arrow called in place: `((cn_v: T'): T => conv(T, cn_v))(c)`; a `T?` with no other work is `(c ?? undefined)`. | The call runs once and the printer makes no temporary; the IR has no node for this conversion; the printer writes it (`../toolchain/ir.md`, section 12.3; R5-039). | 5.7 |
| CD-ts-50 | The ERR5 forms: the caught value `cn_e`; the wrapper `cn_x_<name>` at the place of the `extern fn` with its visibility; the `Ok` and `Err` literals; `await` inside the `try` for `extern async fn`. | ERR5 and interop.md 3.7 give the shape and the name `cn_e` (TGT7, ID3); a rejection must reach the catch. | 5.7 |
| CD-ts-51 | Below the top of a value the entry conversion only checks and writes nothing: `-0`, an `f32` value and a `null` stay, and a nested native function value gets no wrapper; the test of absence there is `!= null`. | interop.md 9.4, rule 1: the conversion copies nothing, and a view cannot be written (FFI9, rule 5; R5-037). | 5.10 |
| CD-ts-52 | The native entry of a `public` function: the checks and the call inside one `try`; the catch passes a trap and a limit on and throws the trap `foreign exception` for anything else; `return await` for an `async` entry. | interop.md 10.1, rule 4 fixes what the entry does, not its text; TypeScript relies on no native failure (section 11.5). | 5.10 |
| CD-ts-53 | The body `cn_b_<name>` is `export`; every Canoa call and value use of a `public` function names it; a method body is `cn_b_T_m`. | Other modules call the body (`../toolchain/ir.md`, section 12.3), so it must be importable (ruling R5-038). | 5.10 |
| CD-ts-54 | Parentheses stand exactly where the text without them parses as another expression or not at all (ECMAScript 2025, with `as` and `satisfies` at the precedence of `<`); the parentheses around the text of an inline `extern` always stay. | The tables write each form in parentheses; one exact rule keeps the output byte-stable, and the shared sample follows it. | 3.6, 8 |
| CD-ts-55 | A module that calls a host-form `extern fn` of another module imports the host function from the host file; an exported host-form `extern fn` without `Result` is also re-exported by its module, in the module and in the mirror, with `export { name } from` the specifier of the host file (`"./host.ts"` from `src/`, `"../../../src/host.ts"` from `.canoa/types/src/`); with `Result<T, Error>` the module exports its wrapper by the Canoa name, `export { cn_x_<name> as <name> };`. | interop.md 3.2 imports host functions from the host file; a TypeScript host and the mirror need the Canoa name on the module (FFI2, FFI8; ruling R5-041). | 3.5, 5.7, 15.4, 15.5 |
| CD-ts-56 | `Drop(e)` prints `e;`, and `(e);` when the printed `e` starts with `{` or is a string literal. | An object literal at the start of a statement is a block, and a string literal there is a directive (`"use strict"` in a function with a default parameter is a syntax error on Node 26.14.0). | 7.3 |
| CD-ts-57 | A `match` with a guard in an arm whose pattern binds a name reaches the printer as the labeled block of `../toolchain/ir.md`, section 11.4 (row 24): the bindings of the arm, then the guard as the condition of an inner `if`. | In the test of an `if` chain the guard runs before the bindings exist: it reads an outer name (TS2304, or a wrong arm), and a guard that changes the matched value changes a binding. In the inner `if` the guard reads the bindings as written, also inside a lambda. | 7.5 |
| CD-ts-58 | The order of a generated file: the header line, the imports, the re-exports, the raw blocks, the items, `cn_check`, the export lines of the name table and of the ERR5 wrappers (`export { cn_x_<name> as <name> };`). | A fixed place for each part keeps the output byte-stable (TOOL12). | 3.6 |

| CD-ts-59 | An import alias of another module's host-form extern keeps the native export name on the left and the local alias on the right; a Result wrapper is imported from the declaring module. | Import aliases name resolved items; the native host export keeps its own spelling (FFI2). | 5.7 |
| CD-ts-60 | On Bun `print` writes with `console.log`, and the terminal test is `isTTY(1)` of `process.binding("tty_wrap")`. | A program that prints one line used 24.9 MB with `node:fs`, 23.2 MB with `console.log`, and the hand-written program 21.2 MB: 1.17 and 1.09 against the limit of 1.1. Order, flush points and bytes are the same. | 11.1, 11.3 |
| CD-ts-61 | The runtime on disk holds `cn_id`, `cn_eqPlain` and the other hidden functions of the plain types when the build unit has a generic `public` function. A module of Canoa may write an arrow with the same text in their place. | Only a native caller names them, so the rule of CD-ts-40 left them out, and a host in TypeScript had nothing to pass for `int` or `string`. A type of `../toolchain/ir.md`, section 8.1, rule 4 gets an arrow of the caller. | 5.5, 12.1 |

## 21. Problems in the decisions and chapters

Each problem names the place, what is wrong or missing, what this chapter does, and a proposal.

1. **P1. The inner text of a type parameter.** Closed by ruling R5-015: `Display` now names two text functions, the text at the top level and the text inside another value (TYP13). A part of a type parameter calls the hidden `cn_p<i>_inner`, and the caller passes `cn_quote` for a `string` and `cn_quoteChar` for a `char` (section 5.5).
2. **P2. Two names for two traps.** Closed by ruling R5-026: one pair stays, `cn_convTrap` and `cn_charTrap`, in every chapter. The runtime holds no `cn_trapConversion` and no `cn_trapChar` (section 12.4).
3. **P3. The entry conversion below the top of a value.** Closed by rulings R5-037 and R5-040: FFI9, rule 5 now changes only the top of a value and only checks below it, and `../language/interop.md`, section 9.5 forbids native code the four cases below the top (section 5.10, rule 1; CD-ts-51).
4. **P4. The visibility of the body of a `public` function.** Closed by ruling R5-038: the body `cn_b_<name>` has the visibility `export` on every target (`pub(crate)` in Rust), and CD-ts-53 stands.
5. **P5. The copy of a task result.** Closed by ruling R5-023: VAL4 now says that TypeScript and Kotlin print no copy for a result of a shared type, and the generated copy function for a result of every other type.
6. **P6. No IR node for the conversion of a host-form result.** Closed by ruling R5-039: no node is added. The conversion is a fixed form of the boundary, which the printer writes from the head of the `Extern` item, as `../toolchain/ir.md`, section 12.3 and TGT7 now say (section 5.7, rule 5; CD-ts-49).
7. **P7. `null` for an optional parameter of a native entry.** Closed by ruling R5-040: a native caller passes the absent value of the row `T?` of the FFI9 table, `undefined` on TypeScript. The native entry still turns a `null` at the top into `undefined` (section 5.10, rule 3).
8. **P8. `env.get` and an environment value that is not Unicode.** Settled by ruling R5-044: STD4 gives such a value with U+FFFD, the text that Node and Bun give; Deno gives `null`.
9. **P9. The declaration of the scratch locals.** `../language/numbers-and-text.md`, section 1.1 writes the scratch locals as one declaration without types; `../toolchain/ir.md`, section 9.4, rule 2 inserts one `Let` for each, and CD-ts-21 gives each one its type. This chapter writes `let cn_t1: number = 0;` for each (section 7.1, rule 2). Proposal: numbers-and-text.md 1.1 shows the form of the IR chapter.
10. **P10. No row for the stored arguments of `spawn`.** Closed by ruling R5-027: lowering hoists the stored parts of each `Spawn` into numbered temporaries on every target, by a row of `../toolchain/ir.md`, section 9.5, and the ownership pass decides each store (section 10, rule 1; CD-ts-29).

11. **P11. Row 19 and a template with one hole.** Closed by ruling R5-016: the rule of section 7.9, rule 1 (CD-ts-18) stands. `../toolchain/ir.md`, section 11.4, row 19 says the same: the hole prints alone only when its expression has the TypeScript type `string`.
12. **P12. The IR does not say whether a program uses async.** Closed by ruling R5-028: ASY6 defines "uses async", and `build` passes the fact as `EmitOptions::uses_async` to the start function on Rust, Swift and Kotlin. On TypeScript `cn_spawn` arms the timer when `main` is not `async`, as ASY6 says, so the option is false there (section 11.1, rule 1; CD-ts-31).
13. **P13. The import of a host function of another module.** Closed by ruling R5-041: FFI2, `../language/interop.md`, section 3.2 and `../toolchain/ir.md`, section 4.2 now say that each module that calls a host function imports it from the host file. The declaring module exports an `export` or `public` host-form `extern fn` by its Canoa name: the re-export from the host file, or with `Result<T, Error>` the line `export { cn_x_<name> as <name> };` (section 5.7, rules 7 and 9; CD-ts-55).
14. **P14. The configurable `.ts` extension.** **Settled** (R5-053): TGT2 names the form of each place, and no key and no flag chooses it.
15. **P15. The host file seen from a dependency module under Vite and Bun.** Closed by ruling R5-041: in the Vite and Bun layouts a module of a dependency package names the host file by the fixed id `virtual:canoa/host`, which the Vite plugin and the Bun loader resolve to `<src>/host.ts` of the root package (TGT2; section 3.2, step 6). The `EmitOptions` field that this problem proposed is not added (`../toolchain/architecture.md`, section 11.3 stays).
