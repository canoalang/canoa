# Names, types and checks

Status: chapter of the Canoa specification, stage [0.1]. Normative.

This chapter says how the compiler checks a Canoa program. It defines how a name finds its declaration, which types exist, how each expression gets a type, how a test narrows a type, when a `match` is complete, what a type parameter allows, and which rules hold for functions and declarations. It also fixes the content of the summary of a module and of the signatures, the control-flow graph that step 3 builds, and the list of local facts that step 3 gives to step 4. It makes the decisions TYP1 to TYP13 exact, with the parts of SYN, NUM, ERR, ASY, MOD, VAL, FFI and TOOL that the checker needs.

Other chapters hold rules that this chapter uses and does not repeat:

- `grammar.md`: tokens, the grammar, precedence, the end of a statement. Every form that this chapter names has the syntax of that chapter.
- `values-and-ownership.md`: places, views, stores, overlap, the errors X1 to X6, the no-cycle rule, the dead-change error, the facts and their solver.
- `execution.md`: what a program does when it runs: traps, `try` at run time, tasks, module state, the start of a program, tests.
- `prelude-and-std.md`: the declaration of every prelude and `std` name, and the prelude dialect.
- `numbers-and-text.md`: the meaning of each number and text operation, and the text of a value.
- `interop.md`: `extern`, raw text, foreign imports, foreign values, `#if` and its configurations, the boundary.
- `typescript-forms.md`: the table of TypeScript forms (SYN14), with the message and the fix of each row.
- `diagnostics.md`: the code of each diagnostic.

A sentence marked "(CD-types-n)" is a chapter decision: the decisions do not fix the point, and this chapter fixes it with the simplest rule that fits the goals. Section 18 lists all chapter decisions. A name marked **[next]** comes in the first releases after 0.1, **[later]** after them (ROAD).

## Contents

1. [Terms and notation](#1-terms-and-notation)
2. [The checker in the pipeline](#2-the-checker-in-the-pipeline)
3. [Names and scopes](#3-names-and-scopes)
4. [Types](#4-types)
5. [Implicit conversions and literals](#5-implicit-conversions-and-literals)
6. [Inference](#6-inference)
7. [Places and assignment](#7-places-and-assignment)
8. [Narrowing](#8-narrowing)
9. [`match` and patterns](#9-match-and-patterns)
10. [Generics and capabilities](#10-generics-and-capabilities)
11. [Functions](#11-functions)
12. [Declarations](#12-declarations)
13. [The summary of a module and the signatures](#13-the-summary-of-a-module-and-the-signatures)
14. [The control-flow graph of step 3](#14-the-control-flow-graph-of-step-3)
15. [Warnings and lints of the checker](#15-warnings-and-lints-of-the-checker)
16. [Local facts](#16-local-facts)
17. [Diagnostics of this chapter](#17-diagnostics-of-this-chapter)
18. [Chapter decisions](#18-chapter-decisions)

## 1. Terms and notation

### 1.1 Terms

These terms have one meaning in this chapter.

- **Module.** One source file, `.cn` or `.canoa` (MOD1, ID2).
- **Declaration.** A top-level form of SYN4: `fn`, `type`, `enum`, `impl`, `const`, `let`, `import`, `export { ... } from`, `extern fn`, `extern type`, `test`. A function inside an `impl` is a declaration too.
- **Body.** The block of a `fn`, of a function of an `impl` and of a `test`; the initializer of a top-level `const` or `let`; and the default value of a parameter or of a field, which is a hidden function of its module (SYN11). A lambda body is a part of the body that holds it.
- **Binding.** A name for a value: a top-level or local `const` or `let`, a parameter, a name that a pattern binds, a loop variable. A binding **can change** when it is a `let`, an `&` parameter, `&self`, or the variable of `for (&x of ...)`. Every other binding is **read-only** (VAL2, VAL6, TYP3).
- **Expected type.** The type that the context of an expression asks for, or none (TYP8). Section 6.2 lists the contexts that give one.
- **Found type.** The type that the checker gives an expression.
- **Fits.** A type `A` fits a type `B` when `A` and `B` are the same type (section 4.3), when `A` is `never` or `{error}`, when `B` is `{error}`, or when an implicit conversion of section 5.1 turns a value of `A` into a value of `B`.
- **Context form.** An expression that has no type without an expected type: a number literal (with a `-` in front of it, NUM4), the literal `null`, the empty array literal `[]`, the empty collections `Map()` and `Set()` without type arguments, a leading-dot form `.V` or `.V(...)`, and a lambda with a parameter that has no written type. Every other expression is a **standalone form**.
- **Place.** An expression that names storage (section 7.1).
- **Path.** A root binding followed by zero or more field steps (TYP9; section 8.1).
- **Shared variable.** The definition of VAL1. **Direct lambda** and **lambda value**: the classes of VAL7. All three are syntax: they read no fact.
- **Narrowing fact.** What a test tells about a path at a point of a body (TYP9). It is not a fact.
- **Fact.** One of the inferred properties of a function that MOD7 lists. **Local fact**: what step 3 records about one function for the solver of step 4 (section 16). No error reads a fact (G11).
- **Configuration** and **configuration set**: section 2.4.
- **Summary** and **signatures**: section 13.
- **Foreign value.** A value that comes from a `ts:` import, or from an operation on such a value (FFI5a).

### 1.2 Notation

- Types are written in Canoa syntax. `T`, `U`, `A` and `B` stand for types, and `E` for an expected type.
- Three internal types cannot be written in a program: the error type `{error}` (section 2.2), the foreign type `{foreign}` (section 4.10), and the inference variables `?1`, `?2`, ... (section 6.4).
- `type(e, E)` is the type that the checker gives expression `e` when its expected type is `E`. `E` is a type or `none`. Computing `type(e, E)` also reports the diagnostics of `e`. Section 6 defines it for each form.
- **Check `e` against `E`** means: compute `A = type(e, E)`; when `A` does not fit `E`, report the error `type-mismatch`. After a check the type of `e` is `E`.
- Algorithms are numbered steps. "The error `name`" names a row of section 17 by its short name. The codes are in `diagnostics.md`.
- In samples, the comment `// error: name` marks the line of an error and `// warning: name` the line of a warning.

## 2. The checker in the pipeline

### 2.1 The three steps of the checker

The checker is steps 1 to 3 of the pipeline (TOOL2). Every error of a program comes from these steps; the one exception is an error of target text (G6, FFI11).

| Step | Input | Output | Sections |
| --- | --- | --- | --- |
| 1, each file | the text of one file | tokens, the lossless tree, the HIR, the summary, and the errors that need only the tree of the file (`exported-lambda`, `top-level-statement`) | 13.1 |
| 2, the project | all summaries | the signatures | 13.2 |
| 3, each file | the HIR of one file and the signatures | the types of all expressions, a control-flow graph for each body, the diagnostics, the local facts | 3 to 12, 14 to 16 |

Step 3 reads the signatures and the HIR of its own file. It never reads a body of another file, and it never reads a fact (TYP9, point 6; G11). So an edit inside a body changes the diagnostics of its own file and nothing else (MOD6). One case in `tests/check/` proves that a callee that starts to store its callback gives no error in a caller (TYP9, VAL13).

Step 2 records the errors that it finds (section 13.3) with the signatures. A recorded error names its declaration and the part of the declaration, because the summary holds no span (section 13.1). Each of them is reported with the diagnostics of the file that holds the declaration, at the span that the HIR of that file gives the part (`../toolchain/architecture.md`, section 8, CD-architecture-59). So every step stays a pure function with one output type. (CD-types-1)

W1, W2, W3 and the lints and hints of VAL9 come from step 5 (TOOL2). The comparison with the recorded API (MOD2) and the warning for an initializer with an effect (`execution.md`, section 4.5) come from the stage that runs step 4. They are not diagnostics of this chapter.

The checker meets the budgets of TEST4: 0.5 s for a cold run of steps 1 to 3, and 50 ms from an edit of one body to the diagnostics of its file. The linear-time contract of TEST4 holds for its four hard inputs; sections 6.9 and 8.7 say how inference and narrowing meet it.

### 2.2 The error type: one diagnostic for each mistake

One mistake gives one diagnostic (TOOL5).

1. When the checker finds an error in an expression, it reports one diagnostic and gives the expression the type `{error}`.
2. `{error}` fits every type, and every type fits `{error}`.
3. An operation, a call, a member access or a test with an operand of type `{error}` has the type `{error}` and reports nothing.
4. `{error}` has every capability (section 10.2), and a path of type `{error}` has no narrowing fact.
5. A declaration with an error in its signature keeps the parts that have no error. A use sees `{error}` in place of each part with an error.
6. A context form (section 1.1) whose expected type is `{error}` has the type `{error}` and reports nothing of its own. A lambda there follows section 6.5, point 1.

`{error}` is not the prelude type `Error` of ERR5.

### 2.3 The order of work in step 3

For one file, step 3 does this:

1. Resolve the names of every declaration and body (section 3).
2. Type the private top-level bindings that have no written type, in the order of their dependencies (section 12.6).
3. For each body, in source order: build its control-flow graph (section 14), type its expressions and compute its narrowing facts together (sections 6 to 8), then check its patterns (section 9), its returns and its reachable code (section 11.4), and the ownership errors (section 14.3).
4. Record the local facts of each body (section 16).
5. Report the diagnostics in the order of their primary spans.

The result of step 3 never depends on the order in which an implementation does this work: the diagnostics come from the final types and the final narrowing facts (section 8.7).

### 2.4 Configurations and `#if`

A **configuration** is one build that a condition of `#if` can test: for `ts` and `kotlin` a platform of the package and a build mode, for `swift` and `rust` a system name and a value of `debug`. `interop.md`, section 7.2, lists them (CD-interop-28).

The **configuration set** of a declaration or a statement is the set of configurations in which it exists:

1. The configuration set of a file is every configuration of its package.
2. Inside `#if (cond) { A } #else { B }`, `A` has the configurations of the enclosing set for which `cond` is true, and `B` the others (SYN13). The checker evaluates `cond` for each configuration: a target name is true for its target, a platform name for its platform, `debug` for its value.
3. A declaration from a foreign import exists only for the target of its prefix: `ts:` for `ts` (FFI4).
4. An `extern type` exists only for the targets that have an entry in it (FFI2). An `extern fn` exists in the set of its `#if` branches (FFI2).
5. A declaration of a `std` module has the set that its declaration file gives (`prelude-and-std.md`, section 2.4).

The checker checks each `#if` branch one time, with its configuration set (FFI4). A use of a name is legal only when the configuration set of the use is a subset of the configuration set of the declaration (`interop.md`, section 7.3, rule 1). Otherwise it is the error `missing-in-configuration`, which names the configurations that lack the name, grouped by target, and gives the fix "put the use inside `#if`". This is the one rule for a name that exists only on some targets (FFI2, STD4).

```canoa
// a module of a package with the targets ts and swift
import { document } from "ts:global"

export fn title(): string {
  #if (ts) {
    return document.title
  }
  return "app"
}
```

**One name in two branches.** A name can be declared more than once at module scope only when each declaration stands in an `#if` branch, the configuration sets of the declarations are disjoint, and the declarations have equal signatures (SYN3; `interop.md`, section 7.3, rule 2; CD-interop-31). This chapter applies the rule to every kind of declaration: the declarations have the same kind, the same visibility, the same type parameters and constraints, the same parameter types, modes and default marks, the same result type and `async` mark, the same fields with their optional and default marks, or the same variants with their payload fields. (CD-types-3) An inline and a host-form `extern fn` have the same kind. Overlapping sets are the error `duplicate-name`; different signatures are an error of `interop.md`, section 7.3. Two declarations in one list of items (`grammar.md`, section 5.4, rule 4) always overlap, also when the set of that list is empty. The name then exists in the union of the sets, and a use is checked one time, against that one signature. The same rule holds for two functions of one type (section 3.7), and for a name that is imported in one branch and imported or declared in another (`interop.md`, section 7.3, rule 2; CD-interop-51).

```canoa
#if (ts) {
  extern fn nowMs(): int { ts`Date.now()` }
} #else {
  extern fn nowMs(): int
}

export fn elapsed(start: int): int {
  return nowMs() - start
}
```

## 3. Names and scopes

### 3.1 Two name spaces

Each scope has two name spaces.

- The **type space** holds the names of records, enums and aliases (`type`, `enum`), of `extern type`s, of type parameters, the primitive type names of TYP1, the prelude types, and the prelude name spaces `Math` and `Array` (`prelude-and-std.md`, section 2.2).
- The **value space** holds the names of functions (`fn`, `extern fn`), of top-level and local bindings, of parameters, of pattern bindings and loop variables, and the module aliases of `import * as m`.

An imported name enters the space of its declaration.

In one scope a name has at most one declaration, across both spaces: `type Point` and `fn Point` in one module are the error `duplicate-name`, and so are a type parameter `T` and a parameter `T` of one function. The one exception is section 2.4. (CD-types-4)

The two spaces matter for a hidden name: a type expression searches only the type spaces, so a local value `Todo` does not hide the type `Todo` in `const t: Todo = ...`.

### 3.2 Scopes

The scopes, from the outermost:

1. **The prelude scope**: the prelude names (`prelude-and-std.md`).
2. **The module scope**: the declarations of the module, the imported names and the module aliases. Every declaration of the module is visible in the whole module, also above its line.
3. **The scope of type parameters** of a generic `fn`, `type`, `enum` or `impl`: its type parameters. The type parameters of an `impl` are visible in all its functions.
4. **Block scopes.** Each block `{ ... }` of a body, of a lambda, of a statement and of a `match` arm has a scope (SYN3). In addition:
   - the parameters of a function or a lambda belong to the outermost block of its body; an expression body of a lambda is a block of one expression;
   - the bindings of a `for` head belong to the block of the loop body;
   - the bindings of a pattern of a `match` arm belong to its guard and its body, and for a block arm to its outermost block, so `.Circle(r) => { const r = 1 }` is `duplicate-name`;
   - a branch of an `#if` at the top level or inside `impl` makes no scope: its declarations belong to the module scope, and its functions are members of the type (sections 2.4 and 3.7); a branch of an `#if` inside a block is a block scope (SYN13).

**Lookup of a name in an expression.**

1. Search the value spaces of the scopes, from the innermost to the outermost. The first declaration found is the result.
2. If no value space has the name, search the type spaces in the same order.
3. A name found in a type space is legal in an expression in two places only: as the callee of a call, when the type declares a `construct` in the prelude (`int(x)`, `Error("no file")`, `Set([1, 2])`; `prelude-and-std.md`, section 2.2, point 4), and as the qualifier of a member access `T.name` (section 3.7). Anywhere else it is the error `type-as-value`. (CD-types-6)
4. If no scope has the name, it is the error `unknown-name`. Its message gives the first fix that applies: an enum in scope with a variant of that name gives the fix of SYN5 (`.Circle(2.0)` when the expected type is that enum, `Shape.Circle(2.0)` otherwise); a known `std` name space gives the import (MOD1); a row of SYN14 gives the message of that row (`typescript-forms.md`); a method of the type of the first argument gives "`name` is a method. Call it as `value.name()`" (SYN12); the callee of `nameof(x)` gives "Canoa has no `nameof`. Write the name as a string: `"x"`." (TYP1, STD1).

**Lookup of a name in a type expression.** Search the type spaces from the innermost scope out. `m.T` names the exported type `T` of the module of the alias `m`. A name that is not found is the error `unknown-type`. For a TypeScript type name (`Partial`, `Record`, `number`, ...), `unknown-type` gives the message of its row of SYN14 (`typescript-forms.md`), as `unknown-name` does at lookup point 4. A name from a `ts:` import in a type expression is the error `foreign-name-as-type`, whose fix declares an `extern type` (FFI5b, which writes foreign types in signatures, is **[next]**). (CD-types-7) A type argument of a foreign call is a type expression too, so the fix there puts `as` on the result. The operand of `as` on a foreign value is not a type expression: it names a `ts:` import (`interop.md`, section 6.2, rules 2 and 3; CD-interop-17).

### 3.3 One declaration of a name in a scope

SYN3 gives the scopes, and SYN15 rejects two declarations of one name in one scope. So:

1. Two declarations of one name in one scope are the error `duplicate-name` (except section 2.4).
2. The parameters of a function and the declarations of the outermost block of its body are in one scope: `fn f(x: int) { const x = 1 }` is an error, as in TypeScript.
3. The names that one pattern binds are in one scope: `const [a, a] = pair` is an error.
4. The bindings of a `for` head and the declarations of the outermost block of the loop body are in one scope: `for (const x of xs) { const x = 1 }` is `duplicate-name`, unlike TypeScript, and the message names the line of the `for`.

A declaration in an inner scope may hide a name of an outer scope: a block in a block, a lambda in a body, a body in the module. A declaration or an import of a module hides a prelude name (`prelude-and-std.md`, CD-prelude-5); a local declaration may hide a prelude name too. Methods of built-in types are not names of a scope and are never hidden. (SYN3)

```canoa
export fn total(xs: int[]): int {
  let total = 0          // hides the function `total` inside this body
  for (const x of xs) {
    total += x
  }
  return total
}
```

### 3.4 Use before the declaration

The scope of a local binding is its whole block. A use of a local binding above the end of its declaration is the error `use-before-declaration`. This holds also for a use inside a lambda that is written above the declaration, and for a use inside the initializer of the binding itself. (CD-types-9)

So a local lambda cannot call itself. The fix of SYN19 makes it a private function of the module.

```canoa
export fn run(n: int): int {
  const fact = (k: int) => k == 0 ? 1 : k * fact(k - 1)   // error: use-before-declaration
  return fact(n)
}
```

The module scope has no order: a top-level declaration may name a declaration below it. A cycle of top-level initializers is found at run time (VAL8, MOD8); a cycle of inference is an error (section 12.6).

### 3.5 Imports and re-exports

The forms are those of MOD1 and FFI4.

1. `import { a, b as c } from "./todo"` names a module by its path, with or without its extension (ID2), or a module of a dependency package (`"shared/todo"`, PRJ4). Each name must be declared with `export` or `public` in that module, or re-exported by it; otherwise it is the error `name-not-exported`, and when the declaration exists and is private the fix adds `export` to it. `b as c` declares the name `c`.
2. `import * as m from "./todo"` declares the module alias `m`. `m.x` names the exported declaration `x`, and `m.T` in a type expression the exported type `T`.
3. A `std` module is imported only as a name space: `import * as json from "std:json"` (MOD1). A named import from a `std` module is the error `std-named-import`, and the fix writes the name-space form and qualifies each use: `decode` becomes `json.decode` (MOD1).
4. A name from a foreign import exists only for its target (section 2.4). A name from a `ts:` import is a foreign value in an expression (section 4.10). A name from a `swift:`, `kotlin:` or `rust:` import can be used only in raw text and in the entries of an `extern type`; a use in an expression or a type expression is the error `foreign-name-use` (FFI4; `interop.md`, section 5.3). A name imported from `ts:global` cannot be renamed: `as` in such an import is the error `global-rename`. A global whose name breaks a Canoa name rule is read as a member of `globalThis`, because a member name can be any word (SYN4): `import { globalThis } from "ts:global"`, then `globalThis.self` (FFI4; `interop.md`, section 5.2).
5. A specifier that names no module is the error `module-not-found`. A relative specifier that leaves the source folder of its package is the error `import-leaves-source` (MOD1). The forms of TypeScript that MOD1 lists (a default import or export, `import type`, `export *`, the import of a folder, `require`) are rows of SYN14.
6. `export { a, b } from "./todo"` re-exports names. Each name must be exported by that module; otherwise it is the error `name-not-exported`. An importer of the re-exporting module can import a re-exported name as if that module declared it with `export`. The name still denotes the original declaration: a `public` declaration stays `public` in its own module, and a re-export adds no name to the native API (MOD2). The name does not enter the scope of the re-exporting module, as in TypeScript. (CD-types-10) The TypeScript output still writes the re-export, also in its declaration mirror. So a TypeScript file of the package can import the name from the re-exporting module. Rust, Swift and Kotlin print nothing for it (FFI8; `../toolchain/ir.md`). A re-export from a `std` module (`export { decode } from "std:json"`) is the error `std-named-import`, with no fix (MOD1).
7. Two exported names with one name in one module (two re-exports, or a re-export and a declaration) are the error `duplicate-name`, except in `#if` branches with disjoint sets (section 2.4).
8. Import cycles are legal (MOD8).
9. Two files that name one module, `util.cn` next to `util.canoa`, are the error `same-module-name`, whose code is CN2200 (ID2).
10. **Broken imports.** A name binds to no declaration when its import, or a re-export on the way to the declaration, names a module that is missing or outside the source folder (rule 5) or one of two files of one module (rule 9), names a name that the module does not export (rules 1 and 6), or stands on a cycle of re-exports (`reexport-cycle`). Such a name has the type `{error}` in the importer, as a value and as a type. So has the alias `m` of `import * as m` when its module is missing, outside the source folder, or one of two files of one module. Its uses report nothing (section 2.2), and no warning names it. The error at that import or that re-export, or `same-module-name` at the file, is the one diagnostic of the mistake: an importer further on gets no `name-not-exported` for such a name.

### 3.6 Visibility

A declaration is private to its file; `export` makes it visible to the project and to the packages that depend on it; `public` makes it part of the native API (MOD2). A `public` declaration is also exported. (CD-types-11)

The **signature** of a declaration is: the parameter and result types of a function; the field types of a record; the payload field types of an enum; the target of an alias; the type of a top-level `const` or `let`.

1. **Export rule.** The signature of an `export` declaration names only types that an importer can name: the exported and `public` types of the package, the prelude types, the types of `std` modules, the exported types of dependency packages, exported `extern type`s, and the type parameters of the declaration. Another type is the error `private-type-in-export`, and the fix adds `export` to the type. (CD-types-12)
2. **Public rule.** The signature of a `public` declaration names only `public` types, prelude types and `extern type`s (FFI9, rule 6). A type of a `std` module is none of these in 0.1. The checker tests each type of the signature, at any depth, and reports the first of these errors that applies, so one type gives one error:
   1. an inline record type is the error `inline-record-in-public`, and the fix declares a `public type` (TYP2; `interop.md`, section 9.2, note 5);
   2. a type that the boundary table has no row for is the error `boundary-type` (`interop.md`, section 9.2, note 8; section 12.4). These types are `Task<T>`, `TextWriter`, `Range`, `never`, and in 0.1 every type of a `std` module: `json.JsonError`, `http.Request`, `http.Headers`. For a `std` type the fix declares a `public type` with the fields that native code needs;
   3. a type that is not `public`, not a prelude type and not an `extern type` is the error `non-public-type-in-public`. After point 2, such a type is a type of the packages of the build.

   A `public` function takes no pattern parameter, no `&` parameter of function type and no `Json` constraint (`interop.md`, section 10.1, rules 10, 12 and 13). A `public` top-level binding is a `const` with one name (MOD2). Its type, after aliases, is `bool`, `int`, `float`, a fixed-width number type, `char`, `string` or a `public` enum without payload. Its initializer is one literal of that type (section 12.6, rule 1) or one variant of that enum. Any other `public` top-level binding is the error `public-binding` (`interop.md`, section 10.1, rule 11): a `let`, a pattern, an initializer that is not one literal or one variant, or a type that this rule does not list. For a top-level binding, `public-binding` takes the place of the errors of points 1 and 2, so `public const mode: Mode = .Fast` with an `export` enum `Mode` gets only `public-binding`. A `public` binding gets at most one of three errors, the first that applies: `exported-lambda` (section 12.6, rule 1), `public-binding`, `export-needs-type` (section 12.6, rule 1). So `public const n = 2 * 3` gets only `public-binding`, and `public const mode = Mode.Fast` gets only `export-needs-type`.
3. **Functions of an `impl`** have the visibility of their type (SYN12) and take no visibility word: `export` or `public` on a function of an `impl` is the error `visibility-in-impl`. (CD-types-13)
4. A foreign value never stands in the signature of an exported declaration (FFI5a, point 9). Its type cannot be written (section 4.10), so a signature in which every type is written never holds one. Of the top-level declarations, only a private binding with no written type can hold a foreign value.

### 3.7 Members: fields, methods, static functions, variants

**The member names of a type.** The fields of a record, the payload fields of the variants of an enum, the functions of its `impl` blocks (methods and static functions), its variants, and for a raw-value enum the members `raw`, `from` and `all` are the member names of the type. A method and a field cannot have one name (SYN12). More generally, two members of one type with one name are the error `duplicate-member`; payload fields of two different variants may share a name. (CD-types-14) Two functions of one type with one name are legal when their configuration sets are disjoint and their signatures are equal, by the rule of section 2.4 (CD-types-3). The `#if` can stand inside the `impl` or around the `impl` block. A function in a branch has the configuration set of the branch, and section 2.4 checks each use of it (`missing-in-configuration`). Overlapping sets are `duplicate-member`.

**Lookup of `q.name`.** The checker finds the member in this order.

1. **Module alias.** When `q` is a module alias, the result is the exported declaration `name` of that module.
2. **Static member.** When `q` names a type `T` or a prelude name space (section 3.2), the result is, in this order: a variant `name` of the enum `T`; `from` or `all` of a raw-value enum (SYN5); a static function of an `impl` of `T` (`Point.origin()`, `int.parse(s)`, `Array.filled(n, 0)`, `Task.all(tasks)`, `Math.floor(x)`); a static constant of the prelude (`int.MAX`, `Math.PI`, `float.NaN`). A static function without a call is a function value, as a named function is (section 10.6). (CD-types-15) Otherwise it is the error `unknown-member`.
3. **Value.** Otherwise `q` is a value of type `A`.
   - `A` is `{error}`: the result is `{error}`.
   - `A` is `{foreign}`: the result is a foreign value (section 4.10).
   - `A` is an optional `T?` that is not narrowed to a value (section 8): the error `optional-member` ("`q` can be `null`. Write `q?.name`, or test `q != null` first").
   - `A` is a type parameter: it has no member; the error `unknown-member`. A constraint gives operators and prelude functions, not members (section 10).
4. **Field.** A field of the record `A`. For an enum `A` that is narrowed to exactly one variant `V`, a payload field of `V` (TYP3). For a value of a raw-value enum, `raw` (SYN5). When `A` is an enum that is not narrowed to one variant and a variant has a payload field `name`, it is the error `payload-needs-narrowing`, which shows `if (shape is .Circle) { ... }` and `match`. A read of a payload field needs exactly one variant, also when several variants have a field with that name and type. To read such a field from several variants, bind it in a `match` arm with alternatives: `.Circle(r) | .Ring(r) => r` (section 9.1). (CD-types-16)
5. **Method.** A method of an `impl` of the declaration of `A`, or a method of the prelude `impl` of a built-in type. It is called as `q.name(args)`. A prelude method marked `@property` is read as `q.name` with no parentheses (`xs.length`, `s.isEmpty`; `prelude-and-std.md`, section 2.2). When `A` is `int` and `float` has the method and `int` has not, the receiver converts to `float` (NUM6).
6. **Errors.** A method read with no call (and no `@property`) is the error `method-without-call`; the fix writes a lambda (SYN12). A static function called on a value (`q.origin()`) is the error `static-called-as-method` (SYN12). When the first parameter of the static function has the type of `q`, the fix writes `T.name(q, args)`: `p.distance(o)` becomes `Point.distance(p, o)`. Otherwise the fix writes `T.name(args)`: `p.origin()` becomes `Point.origin()`. A module function called on a value (`todo.save()` where `save` is a plain function) is the error `function-called-as-method`; the fix writes `save(todo)` (SYN12). Any other name is the error `unknown-member`; its message uses a row of SYN14 when one exists (`s.length`, STR2; `xs.size`).

A call `q.name(args)` with an argument that is a `TsForm` of the row `ts-regex` gives no `unknown-member` for `name`, and the call has the type `{error}`. So the call gives only `ts-regex` (`typescript-forms.md`, section 13).

A field whose type is a function type can be called: `q.onClick(event)` calls the function value in the field.

### 3.8 The leading dot

A leading-dot form `.V` or `.V(args)` is a context form (SYN5). `type(.V(args), E)` is:

1. If `E` is `{error}`, the result is `{error}`, with no diagnostic.
2. Let `D` be `E` without its outer `?`: `D` is `U` when `E` is `U?`, else `E`.
3. If `D` is an enum: when it has a variant `V`, the form is `D.V(args)` (section 6.6); otherwise it is the error `unknown-variant`.
4. Otherwise (no expected type, or a type that is not an enum or its optional) it is the error `variant-no-type` with the message of SYN5: "Cannot tell which enum `.Circle` belongs to. Write `Shape.Circle`." The fix writes the enum name when exactly one enum in scope has the variant `V`.

The positions that give an expected type are listed in section 6.2. They include every position that SYN5 lists: an argument, a typed binding, `return`, both sides of `==`, `!=`, `<`, `<=`, `>` and `>=`, a record field, an array element, a default value, the branches of `? :` and `??`, the result of an arm, a pattern.

**Raw values.** A string or `int` literal where a raw-value enum is expected is the error `literal-for-enum`; when a variant has that raw value, the fix replaces the literal with the variant (`"left"` becomes `.Left`, SYN5). An operand of `==` or `!=` whose other operand has a raw-value enum type or its optional is such a place, for a string literal and for an `int` literal (section 6.6, "Equality"). An operand of any other operator is not such a place: there the literal keeps its own type (section 6.6, rule 2) (R5-009).

```canoa
enum Shape { Circle(radius: float), Rect(width: float, height: float), Empty }

fn area(s: Shape): float {
  return match (s) {
    .Circle(r) => Math.PI * r * r,
    .Rect(w, h) => w * h,
    .Empty => 0.0,
  }
}

export fn main() {
  print(area(.Circle(2.0)))
  const s = .Empty        // error: variant-no-type
}
```

### 3.9 Reserved names and generated names

1. A name that a program declares (a declaration, a field, a variant, a parameter, a local, a label) and that starts with `cn_`, or with `Cn` or `cn` followed by an upper-case letter, is the error `reserved-prefix` (ID3, MOD5).
2. The reserved words of SYN4 (`interface`, `class`, `defer`, `worker`, `readonly`) are errors of `grammar.md` when they stand as names. `this` is the error `this-keyword`, and the fix writes `self` (SYN12).
3. Step 2 checks the rules of MOD5 that need all summaries. The conversion of a name for each target is in the target chapters.
   - `public-name-collision`: two `public` names of a build unit are equal after the conversion of MOD5, or a `public` top-level name is not unique in a build unit that has the Swift target.
   - `allcases-variant`: a raw-value enum has a variant `AllCases` in a build unit that has the Swift target.
   - `rust-reserved-public`: a `public` name is `self`, `super`, `crate` or `Self`.
   - `bad-module-name`: a module file name or a folder name on its path does not match `[A-Za-z_][A-Za-z0-9_-]*`, has a dot before the extension, or is `self`, `super`, `crate` or `Self`; or two modules are equal after `-` becomes `_`; or a path part (a folder name, the module file name, or the package name of a dependency) starts with the reserved prefix after `-` becomes `_`: `cn_rec.cn`, `cn-rt/x.cn`, a dependency named `cn_rec` (MOD5). The runtime of TGT6 and the project files of PRJ7 stand beside the modules under such names (`canoa::cn_rt` and `canoa::cn_rec` in Rust). `reserved-prefix` (point 1) stays the error of declared names.
   - The target names of MOD5, in a build unit that has the target: `rust-name-collision`, `rust-local-name` (step 3 for a local in a body), `rust-child-module-name`, `swift-variant-collision`, `swift-name-collision`, `swift-reserved-name` and `kotlin-reserved-name`. The conversions, the lists and the messages are in `../targets/rust.md` (sections 3.1, 3.5, 3.6), `../targets/swift.md` (sections 3.4, 3.5) and `../targets/kotlin.md` (sections 3.5 and 5.4).

### 3.10 Labels

Labels form a third name space of a body (SYN7, as in TypeScript). A label stands on a `for` or `while` statement; a label on another statement is the error `label-not-on-loop`. (CD-types-17) `break L` and `continue L` name an enclosing loop of the same function or lambda with the label `L`; another label is the error `unknown-label`. `break` and `continue` outside a loop, or across the border of a lambda, are the error `break-outside-loop`. Two nested loops with one label are the error `duplicate-name`.

## 4. Types

### 4.1 The list of types

This list is complete. An alias is not in it: an alias is a second name for a type of the list (TYP11).

| Type | Written | Decision |
| --- | --- | --- |
| `bool`, `int`, `float`, `char`, `string` | the name | TYP1, NUM1, NUM2, STR1 |
| the fixed-width numbers | `i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64`, `f32` | NUM3 |
| `void`, `never` | the name | TYP1; section 4.11 |
| the opaque prelude types | `Bytes`, `Error`, `TextWriter`, `Range`, `Task<T>`, `Map<K, V>`, `Set<T>` | TYP1, TYP5, STR4, STR6, ERR5, ASY1 |
| the prelude enum `Result` | `Result<T, E>` | TYP3, ERR1 |
| optional | `T?` | TYP4 |
| array | `T[]` | TYP5 |
| tuple | `[A, B]`, two to six elements | TYP5 |
| function | `(a: A, b: B) => R`, `async (a: A) => R` | TYP6 |
| named record | `Name` or `Name<A, B>` | TYP2 |
| inline record | `{ a: A, b?: B }` | TYP2 |
| enum | `Name` or `Name<A, B>` | TYP3, SYN5 |
| foreign type | the name of an `extern type` | TYP12 |
| a type of a `std` module | `json.JsonError`, `http.Request`, `http.Headers` | STD4 |
| type parameter | `T` | TYP7 |
| the internal types | cannot be written: `{error}`, `{foreign}`, `?1` | sections 2.2, 4.10, 6.4 |

There is no general union type (TYP10), and no `any`, `unknown`, `object`, `number` or `undefined`: each is a row of SYN14.

### 4.2 Type expressions

A type expression names a type of section 4.1. The checker applies these rules to every type expression:

1. A generic type takes all its type arguments: `Box<int>`. A missing type argument is the error `missing-type-arguments`; a wrong number is the error `type-argument-count`. Such a type is then the error type (section 4.1), so a value of it gives no second error. A type expression never infers a type argument; only a call does (TYP5, section 6.4). (CD-types-18)
2. Each type argument meets the constraint of its type parameter (section 10.3). So `Map<float, int>` is an error that says "A `float` is never a key" (TYP5).
3. `T??` is the error `nested-optional` (TYP4). This holds also after the replacement of an alias: with `type MaybeInt = int?`, the type `MaybeInt?` is an error.
4. A tuple type with fewer than two or more than six elements is the error `tuple-size`. For more than six the fix declares a record (TGT4, TGT5); for one element the fix writes an array.
5. A function type writes the name of each parameter: `(int) => int` is the error `function-type-names`, and the fix adds names (TYP6).
6. `void` stands only where section 4.11 allows it.
7. A `ts:` name is not a type (section 3.2).

### 4.3 Type identity

The checker replaces every alias by its target first. Then two types are the same type exactly when one of these holds:

1. Both are the same primitive type.
2. Both name the same declaration (a record, an enum, an opaque prelude type, a type of a `std` module, an `extern type`) with the same type arguments in order. Named records and enums are nominal: two record declarations with the same fields are two types (TYP2).
3. Both are inline record types with the same field names in the same order, the same field types and the same optional marks (TYP2).
4. Both are optionals, arrays, `Map`s or `Set`s of the same types.
5. Both are tuples with the same number of elements and the same element types in order.
6. Both are function types with the same number of parameters, the same parameter types in order and the same result type, and both are `async` or neither is. The names of the parameters do not count. (CD-types-19)
7. Both are the same type parameter.

Generic types are invariant: `Box<int>` and `Box<float>` are two types, and no conversion turns one into the other (section 5.1).

Where one inline record type is expected and another inline record type with the same fields in another order is found, the error is `field-order`, and the fix reorders the fields (TYP2). Where a named record is expected and an inline record is found, the error is `inline-to-named` with the message of TYP2, "Write the type where it is made: `const todo: Todo = { ... }`", and the fix adds the type at the literal. Two named records convert only by a spread written by hand, `{ ...a }` (TYP2, section 6.7).

### 4.4 Records

A `type` declaration whose right side is a record type `{ ... }` declares a named record. Every other right side declares an alias (section 4.9). (CD-types-20)

```canoa
export type Todo = {
  title: string,
  done: bool = false,
  note?: string,
}
```

1. The field names of a record are unique (`duplicate-member`).
2. `name?: T` is a field of type `T?` with the default `null` (TYP2). `T` itself must not be optional (`nested-optional`).
3. `name: T = value` is a field with a default. The checker checks `value` against `T`. A field default follows the rules of a parameter default (SYN11): it has no `await`, names no field and no local, and resolves its names in the module that declares the record. It is evaluated at each literal that leaves the field out (VAL12, point 5).
4. A field may hold the record itself, directly or through other types (`next: Node?`). Step 2 marks such a field as indirect (VAL10, MOD8; section 13.2).
5. A generic record declares its type parameters: `type Box<T> = { value: T }`. A record or an enum may hold itself with its own type parameters (`Tree<T>?`), in another order, or with types that name none of them (`Tree<int>?`). It must not hold itself, directly or through other types, with type arguments that grow at each step: `type Nest<T> = { value: T, next: Nest<T[]>? }` names `Nest<T>`, `Nest<T[]>`, `Nest<T[][]>` and so on with no end, and the generated copy functions need the whole list. That is the error `growing-type-arguments`, at the declaration. (CD-types-80)
6. The order of the fields is the order of the declaration. Text, JSON, comparison and the native layout use it (TYP2).

An **inline record type** is written in a type expression: `{ x: int, y?: int }`. It may have optional fields and has no defaults: a default there is the error `inline-record-default`. It is legal in every signature except a `public` one (TYP2; section 3.6). (CD-types-22)

### 4.5 Enums

```canoa
export enum Shape { Circle(radius: float), Rect(width: float, height: float), Empty }
export enum Align: string { Left = "left", Right = "right" }
export enum Tree<T> { Leaf(value: T), Node(left: Tree<T>, right: Tree<T>) }
```

1. An enum has at least one variant. The variant names are unique, and the payload field names of one variant are unique (`duplicate-member`).
2. A payload field is written `name: Type`, with no `?` mark and no default. Its type may be optional. (CD-types-23) A payload field named `kind` is the error `payload-field-kind`, at the declaration of the enum, also when the enum is never encoded (STD3; `prelude-and-std.md`, section 17.3, CD-prelude-23).
3. A raw-value enum (SYN5) writes `: string` or `: int` after its name. Every variant has a raw value; the raw value is a string literal with no hole, or an `int` literal with an optional `-`; no two raw values are equal; the variants have no payload; the enum has no type parameter. Each violation is the error `raw-value-enum`. (CD-types-23) Its members are `E.from(raw)` of type `E?`, `e.raw` of the raw type, and `E.all` of type `E[]` in declaration order (SYN5).
4. A variant with a payload is built with one argument for each payload field, by position: `Shape.Circle(2.0)`, `.Rect(1.0, 2.0)`. A variant without a payload is written without parentheses: `Shape.Empty`, `.Empty`. A wrong number of arguments, `()` after a variant without a payload, and a variant with a payload written without arguments are the error `variant-args`. The one exception is a payload field of type `void` (section 4.11).
5. Payload fields are read by name after narrowing to one variant (section 3.7) and can change in place on a place that can change (TYP3; section 7).
6. A variant with the mark `from` takes a value without its name: `from Words(text: string)`. Section 5.4 gives the conversion and the errors of the mark. (CD-types-87)
7. Enums can be generic. `Result<T, E>` is the prelude enum `{ Ok(value: T), Err(error: E) }` (TYP3).

### 4.6 Optional

`T?` holds the values of `T` and the one value `null` (TYP4).

1. `T??` is the error `nested-optional`.
2. **One `null` in generic code.** TYP4 has two parts. Both give the error `optional-type-argument`, at the use, and section 10.4 gives the set of the type parameters that count as written `T?`, and the type parameters that can be bound to an optional type (TYP4):
   - A type parameter that the signature of a generic declaration writes as `T?` cannot be bound to an optional type. The error names the `T?`. A type parameter that the signature passes to such a type parameter of a generic type counts as written `T?`.
   - Inside a generic body, a type parameter `U` of the enclosing declaration that can be bound to an optional type (section 10.4) is never the type argument, written or inferred, of a type parameter written `T?`. The fix writes `U?` in the signature of the enclosing declaration.
3. Inside a generic body, `T?` can be written only for a type parameter that cannot be bound to an optional type (section 10.4). Another `T?` is the error `optional-of-type-parameter` (TYP4).
4. The members of `Array`, `Map` and `Set` that return `T?` or `V?` return one `null` (TYP4). For them the checker uses `opt(X)`: `X` when `X` is optional, else `X?`. So `first()` on an `int?[]` has the type `int?`. `?.` uses `opt` too (section 6.6). When `X` is a type parameter that can be bound to an optional type, point 6 applies.
5. `Result<int?, E>` and `int?[]` are legal.
6. **An optional of a type parameter.** Inside a generic body, no value of the type `U?` is used when `U` is a type parameter of the enclosing declaration that can be bound to an optional type (section 10.4; TYP4). Each form that would give such a value, after the replacement of aliases, is the error `optional-of-type-parameter` at that form, and the form has the type `{error}` (section 2.2). The forms are: a member of point 4 on a collection whose element or value type is `U`; an optional chain whose last part has the type `U` (section 6.6); a join whose result would be `U?` (section 5.3). The fix writes `U?` in the signature of the enclosing declaration. Such a form is legal when its value is dropped, and its type is then `U?`. A value is dropped by a call statement or by `_ = e` (section 11.6), and as the expression body of a lambda whose result type is `void` (section 6.5, point 3). The left operand of `??` never gets the expected type `U?` (section 6.6). This point does not apply to the place `m.get(k)!` (section 7.1, kind 5) on a `Map<K, U>` when it is the target of `=` or an `&` argument (lead decision L10). The store and the `&` access only check that the key is present, and they read no `U?` (VAL12; `values-and-ownership.md`, section 5.1, rule 2; the `Entry` step of `../toolchain/ir.md`, section 4.9). `m.get(k)! ??= v` stays an error by point 7, because it tests the old value. The flatten that makes these forms legal is **[next]** (TYP4).
7. **A test of `null` on a type parameter.** Inside a generic body, no value whose type is a type parameter `U` of the enclosing declaration that can be bound to an optional type is tested for `null` (section 10.4; TYP4). Each of these forms is the error `optional-of-type-parameter` at its operator or at its pattern. In each form, `e` has the type `U` after the replacement of aliases:
   - the test of `null` of section 6.6: `e == null`, `e != null`, `null == e` and `null != e`;
   - `e ?? b`, with any `b`, also `return`, `break`, `continue` and a call of a `never` function (section 6.6);
   - `e!`, also inside an optional chain and as a step of a place (sections 6.6 and 7.1);
   - `p ??= v`, where the declared type of the place `p` is `U` (section 7.4);
   - the pattern `null` whose matched type is `U`, also inside a record, tuple or variant pattern and as an alternative (section 9.1).

   An expression of these forms has the type `{error}` (section 2.2). The right operand of `??` and the value of `??=` are checked against `{error}`. Such a `null` pattern is a pattern with an error: it matches no value, `unreachable-arm` never names an arm or an alternative that holds it, and a `match` that holds it gives no `non-exhaustive` (section 9.4). So each form gives one diagnostic. The fix writes `U?` in the signature of the enclosing declaration, at the type that gives `e`: `u: U?` for a parameter, `xs: U?[]` for an element, `b: Box<U?>` for a field. For `e!` outside an optional chain, removing the `!` also fixes the error: TypeScript erases `!`, so `e` keeps the meaning of the TypeScript text. A test decides which code runs. So a form of this point is an error also when its value is dropped (`_ = u ?? trap("no value")`), and the exemption of point 6 does not apply. On a type parameter that cannot be bound to an optional type, the forms of this list follow the rules of a type that is not optional (sections 6.6, 7.4 and 9.1), because its values are never `null`. `?.` after a value of any type parameter needs no rule. A type parameter has no member, no index and no call (sections 3.7, 6.4 and 6.6). So the part after `?.` gives the one diagnostic, and `?.` gives no warning. The test that makes these forms legal is **[next]** (TYP4).

```canoa
export type Box<T> = { value: T }

export fn firstOr<U>(xs: U[], d: U): U {
  return xs.first() ?? d                  // error: optional-of-type-parameter
}

export fn firstOrNull<U>(xs: U[]): U? {
  return xs.first()                       // U? in the signature
}

export fn firstOrElse<U>(xs: U[], d: U): U {
  return xs.length > 0 ? xs[0] : d        // an index after a length test
}

export fn findOr<U>(xs: U[], keep: (x: U) => bool, d: U): U {
  const i = xs.findIndex((x) => keep(x))  // findIndex, then an index
  return i != null ? xs[i] : d
}

export fn hasAny<U>(xs: U[], keep: (x: U) => bool): bool {
  return xs.some((x) => keep(x))          // some for a test, not find(...) != null
}

export fn popTop<U>(&stack: U[], d: U): U {
  if (stack.length == 0) {
    return d
  }
  const top = stack[stack.length - 1]     // a read by index
  stack.pop()                             // the value is dropped
  return top
}

export fn valueOr<U>(m: Map<string, Box<U>>, k: string, d: U): U {
  const b = m.get(k)                      // a Box<U>?, not a U?
  if (b == null) {
    return d
  }
  return b.value
}

export fn largest<T extends Comparable>(xs: T[]): T {
  return xs.max()!                        // legal: T cannot be bound to an optional type
}

export fn orElse<U>(u: U, d: U): U {
  return u ?? d                           // error: optional-of-type-parameter
}

export fn orDefault<U>(u: U?, d: U): U {
  return u ?? d                           // U? in the signature: orDefault(null, 7) is 7
}

export fn countNulls<U>(xs: U?[]): int {
  let n = 0
  for (const x of xs) {
    if (x == null) {                      // x is a U?
      n++
    }
  }
  return n
}
```

**Tests.** `tests/check/` (TEST2) has one case for each form of point 6, and one case for `(c ? u : null) ?? d` with the expected type `U`, which gives one diagnostic, at the join. Cases with no mark show that these forms are legal:

- `xs.max()` on a `T[]` with `T extends Comparable & Display`;
- `T?` written in the body of `fn f<T extends Comparable>`;
- `stack.pop()`, `_ = xs.shift()` and `xs.forEach((x) => stack.pop())` on a `U[]`.

A case for `m.get(k) ?? u` with `m: Map<string, int?>` and the expected type `U` gives one diagnostic, `branch-types`. One conformance case (TEST1) runs on the four targets. It runs these dropped calls on a `U[]` with `U` = `int?`, and `xs.max()` on a `T[]` with `T extends Comparable`.

- For point 7, `tests/check/` has one case for each form, each with one diagnostic: `u == null`, `null != u`, `u ?? d`, `u ?? return d`, `_ = u ?? trap("no value")`, `u!`, `xs[i]!` on a `U[]`, `x ??= d` on a `let x: U`, `match (u) { null => 0, _ => 1 }`, `match (u) { null | _ => 0 }`, the pattern `{ value: null }` against a `Box<U>`, `b.value ?? d` on a `Box<U>`, `xs[i] ?? d` on a `U[]`, and `x != null` in a lambda over a `U[]`.
- Cases with no mark run the same tests with `U?` at the type that gives the value: `u: U?`, `xs: U?[]`, `b: Box<U?>`. For `??=`, the signature writes `U?`, and the body declares `let x: U?` (point 3).
- On `T extends Comparable`, `t ?? d` and `t!` give the warning `redundant-null-check`, `t == null` gives `never-null`, and the pattern `null` gives `pattern-type`.
- `u?.name` gives one diagnostic, `unknown-member`, and no warning.
- The conformance case (TEST1) also runs these on the four targets: `orDefault(null, 7)`, which gives `7`, and `countNulls` on the `int?[]` `[1, null, 3]`, which gives `1`.

### 4.7 Collections and tuples

1. `T[]`, `Map<K, V>` and `Set<T>` are the collections of TYP5. A key of a `Map` and an element of a `Set` is `Hashable` (TYP5, TYP7); the prelude declares the constraint.
2. `map[k]` is the error `map-index`, which names `get` and `set` (TYP5). On a `let` or `&` map, `m.get(k)!` is a place that can change (section 7.1).
3. A tuple `[A, B]` has two to six elements and no member (`prelude-and-std.md`, section 11.1). A tuple is read with a tuple pattern (`const [name, count] = pair`), or with an `int` literal index in range, from 0 to the number of elements minus 1 (`pair[0]`), which has the type of that element (TYP5). `t?.[k]` on an optional tuple follows section 6.6. Any other index is `tuple-index`, and the fix writes the pattern. A tuple is replaced as a whole (TYP3).
4. The forms that build a collection are those of TYP5: `[]` with an expected type, `Map<string, int>()`, `Set<int>()`, `Set()` with an expected type, `Map([["a", 1]])`, `Set([1, 2])`, `Array.filled(n, value)`. `[]` with no expected type is the error `empty-array-no-type` (TYP5).

### 4.8 Function types

1. A function type is `(a: A, b: B) => R` or `async (a: A) => R` (TYP6). Section 4.2 requires the names.
2. A function type has no `&` parameter, no default and no rest parameter. A function with an `&` parameter cannot be used as a value; such a use is the error `amp-function-value`. A function with a default or a rest parameter used as a value has the function type of all its parameters, the rest parameter as an array. (TYP6; CD-types-25)
3. A function value has no equality and no other capability (TYP6, TYP7).
4. A function value with fewer parameters fits a function type with more parameters (TYP6; section 5.1).
5. An `async` function type is met only by an `async` function, and a function type that is not `async` only by a function that is not `async`. A lambda that is not `async` where an `async` function type is expected is the error `async-mismatch`, and the fix adds `async`. (CD-types-26)

### 4.9 Aliases and the missing union type

`type Name = OtherType` is an alias: a second name, not a new type (TYP11). An alias may have type parameters (`type Pair<T> = [T, T]`); each use writes all type arguments, and the checker replaces the alias by its target with the arguments (CD-types-20). A cycle of aliases is the error `alias-cycle`, found by step 2 (TYP11, MOD8). An `impl` names a declared record or enum, not an alias (section 12.3).

`type X = A | B` is the error `union-type`. Its message shows the `enum` form, and the fix writes the enum (TYP10). For a union of string literals the fix writes a raw-value enum. Untagged unions are **[later]**.

### 4.10 Foreign types and foreign values

**Foreign types.** `extern type Name { ts`HTMLElement` swift`UIView` }` declares a foreign type (TYP12, FFI2):

1. It is nominal and opaque, and it has no type parameter in 0.1 (`interop.md`, section 3.10; CD-interop-10).
2. It has no capability, no member and no literal (TYP7, TYP12). A value of it is a handle: a second binding names the same native object, and Canoa never copies it.
3. It is used through `extern fn`s. It is not a foreign value: the operations of FFI5a are not allowed on it (TYP12). In TypeScript a value of it may be an argument of a foreign operation, and a foreign value converts to it at a conversion position (point 4 below; `interop.md`, section 3.10, rule 6).
4. It exists only for the targets that have an entry (section 2.4).

**Foreign values.** A foreign value has the internal type `{foreign}` (FFI5a). `interop.md`, section 6, gives the operations, the printed forms and the conversions; the checker applies them with these rules:

1. A name from a `ts:` import in an expression is a foreign value, and so is the result of each operation of point 2 on a foreign value.
2. The operations on a foreign value are those of `interop.md`, section 6.2 (FFI5a, point 1): `.name`, `?.name`, `?.[i]` and `?.(args)`; a call, also with type arguments; `new F(args)`; `await`; indexing `f[i]`; `=` to a member or an index (a statement); `f as Name`; `f!`; a use as a condition, also as an operand of `!`, `&&` and `||`. Their result is a foreign value. `!f`, `&&` and `||` with a foreign operand, `f == null` and `f != null` are tests of type `bool`. `? :` and `??` follow section 6.6: with an expected type, a foreign branch or right operand is checked against it (point 4); without one, the join gives a foreign value for two foreign operands and `branch-types` for a foreign operand with a Canoa one (CD-interop-20).
3. In a foreign argument position (`interop.md`, section 6.2, rule 10), an object or array literal is a **foreign literal**: its type is `{foreign}`, and its fields and elements are typed with no expected type. A lambda there is a lambda value; a parameter without a written type is a foreign value (FFI5a, point 7). The literal `null` there is a foreign value.
4. A foreign value fits a Canoa type `T` that holds no type parameter and no inference variable at a **conversion position**: a position that gets the expected type `T` from the table of section 6.2, except a condition, an operand of an operator, the operand of `try` and the subject of `match` (`interop.md`, section 6.4; CD-interop-22). For an argument, `T` is the parameter type after the written type arguments, the binding by the receiver, and the types that the expected type of the call gives (section 6.4, step 5): in `return .Ok(input.count)` of a function that returns `Result<int, string>`, `T` is `int`. (CD-types-81) There the value becomes a Canoa value; the generated code carries `T`, and `tsc` checks it (FFI5a, point 3; FFI11). `interop.md`, section 6.4, excludes `Task`, `TextWriter`, `Range` and `http.Headers` as `T`. Where the expected type holds a type parameter or an inference variable, a foreign value is the error `foreign-needs-type`.
5. Elsewhere a foreign value stays a foreign value. A binding with no written type whose initializer is a foreign value has the type `{foreign}`. A `let` of type `{foreign}` takes only foreign values; an assignment of a Canoa value to it is an error of `interop.md`, section 6.1 (CD-interop-16). `{foreign}` is never a part of another type: it is never an element, a field, an optional or a type argument. A literal outside a foreign argument position that would hold a foreign value with no expected type is the error `foreign-needs-type`. (CD-types-28)
6. Every other operation needs a Canoa type first (FFI5a, point 5). FFI5a, point 5 names `interop.md`, section 6.3, as the full list; this point repeats it: `==` and `!=` except with the literal `null`, a comparison, arithmetic, unary `-`, a bit operator, `**`, `+`, `op=`, `++`, `--`, a template hole, `for`, `match`, `is`, a pattern, `??` with a foreign left operand (also `?? return`), `try`, `spawn` of a foreign call, a Canoa method, and an argument whose parameter type holds a type parameter of the callee that neither the written type arguments, nor the receiver, nor the expected type of the call gives. Each is the error `foreign-needs-type`: "`input.value` is a TypeScript value with no Canoa type. Give it one first: `const value: string = input.value`."
7. `as` and `new` on a Canoa value are the errors `as-on-canoa-value` and `new-on-canoa-value`, with the fixes of SYN14 (FFI7).

```canoa
// a module of a package whose only target is ts
import { document } from "ts:global"

export fn setTitle(text: string) {
  const el = document.getElementById("title")   // a foreign value
  if (el != null) {
    el.textContent = text
  }
  const width: int = document.body.clientWidth   // becomes a Canoa `int`
  print(width)
}
```

### 4.11 `void` and `never`

**`void`** is the result type of a function that writes no result type or writes `: void` (TYP8). It stands in three places only: as the result type of a function or a function type, as the `T` of `Task<T>`, and as the `T` of `Result<T, E>`. Anywhere else it is the error `void-value`: the type of a binding, a parameter, a field, an element, another type argument, also one that inference finds (`xs.map((x) => print(x))` gives `void[]`, and the fix writes `forEach`). A parameter or a payload field of type `void` takes no argument: `.Ok()` builds the `.Ok` of a `Result<void, E>`, and the patterns `.Ok` and `.Ok(_)` match it. `await` of a `Task<void>` and `try` of a `Result<void, E>` are statements. (CD-types-29)

**`never`** is the type of an expression that does not end normally: a call of a function whose result type is `never` (`trap`, `process.exit`), and `return`, `break` and `continue` as the right operand of `??` (ERR1). `never` fits every type. A function with the result type `never` ends on no path (section 11.4). The control-flow graph has no normal edge after `return`, `break`, `continue` and a call whose callee is a named function with the declared result type `never` (section 14.2, CD-types-76), so code after them is not reachable. The call of a `spawn` has that edge: only the task never returns. (CD-types-30)

## 5. Implicit conversions and literals

### 5.1 The implicit conversions

Where a value of type `A` is found and a type `B` is expected, the checker converts the value only by one of these rules. The list is complete (TYP8).

| Rule | From | To | Decision |
| --- | --- | --- | --- |
| 1 | `int` | `float` (exact) | NUM2 |
| 2 | a value of a type `T` that is not optional. TYP8 also lists the literal `null` to `T?`: that is the literal rule of section 5.2, with the same result | `T?` | TYP4, TYP8 |
| 3 | a function value with `n` parameters | a function type with more than `n` parameters whose first `n` parameter types, result type and `async` mark are the same; the extra arguments are dropped | TYP6; TYP8 for the condition |
| 4 | a named generic function | a function type, by instantiation (section 10.6) | TYP13 |
| 5 | a foreign value | a Canoa type, where section 4.10, point 4 allows it | FFI5a |
| 6 | an error value whose type is `Display` | the prelude `Error`, only in `try` (`execution.md`, section 6.1) | ERR1 |
| 7 | a value of a kind that a variant with the mark `from` takes | the enum of that variant (section 5.4) | SYN5, TYP8 |

Rule 2 can follow rule 1, 3 or 4. Rule 3 can follow rule 4: `xs.forEach(show)` with `fn show<T extends Display>(x: T)` is legal, because section 10.6 pairs only the parameters of the generic function (section 6.4, step 4). No other two rules chain (TYP8). So an `int` where a `float?` is expected becomes a `float`, then a `float?`; and a function value with one parameter where `((a: int, b: int) => bool)?` is expected gets the second parameter, then becomes an optional. Rule 5 converts a foreign value to the expected Canoa type in one step, also to an optional type (`interop.md`, section 6.4). Rule 6 applies only to the operand of `try`. Rule 7 applies the other rules to the payload field, makes the variant, and can be followed by rule 2; it never follows another rule 7, so a value goes into one enum and not into an enum inside an enum. It converts no operand of an operator (section 6.6). Rule 1 also applies to the receiver of a `float` method (section 3.7) and to an operand of an operator whose other operand is a `float` (section 6.6). The literals `null` and number literals are not converted: they take a type (section 5.2).

Rule 3 reads only the found type and the expected type, never the form of the expression: a local, a parameter, a field, an element, a call, `x!`, and each branch of `? :`, `match` and the right operand of `??` with an expected type can be the value. A value of an optional type `F?` is not a function value, so `F?` does not fit `G?` where `G` has more parameters: test it first (`if (f != null)`), or write a lambda. (CD-types-84)

Lowering writes rule 3 for a value that is not a lambda as a wrap, on every target (TYP6; `../toolchain/ir.md`, section 10.2.8).

No other conversion exists (TYP8). In particular:

- no conversion inside a type (TYP8): `int[]` does not fit `float[]` or `int?[]`, `Box<int>` does not fit `Box<int?>`, `(x: int) => int` does not fit `(x: int) => float`;
- no conversion between two fixed-width types, or between a fixed-width type and `int` or `float` (NUM3);
- no conversion between `char` and `string` (SYN10), and no number to `string` (SYN8);
- no value to `bool` (SYN17);
- no inline record to a named record, and no reorder of fields (TYP2, TYP8);
- no value to a raw-value enum, and no value to an enum without the mark `from` of rule 7 (SYN5, TYP8).

Where `A` does not fit `B`, the error is `type-mismatch`, or one of these errors with its own message and fix:

- `division-gives-float`: a `float` from `/` where an `int` is expected. "`/` gives a `float`. Write `n.div(2)` (toward zero) or `Math.floor(n / 2)` (down)." (NUM2)
- `start-as-float`: a `float` given to a `let` whose declared type is `int` because its initializer is a whole literal. "Start it as `0.0`." (NUM2)
- `fixed-width-mismatch`: two different number types where neither rule applies. The fix converts with `int(x)` or `T(x)` (NUM3, NUM6).
- `char-string`: a `char` where a `string` is expected, or the reverse; the fix writes the other literal form (SYN10).
- `inline-to-named` and `field-order` (section 4.3).

### 5.2 Literals

**Number literals** (NUM4). A number literal is a whole literal, or a literal with `.` or an exponent. A `-` in front of a literal belongs to it for its type and its range, never for precedence (NUM4, SYN8). `type(n, E)` is:

1. If `E` is `{error}`, the result is `{error}`.
2. Let `D` be `E` without its outer `?`. If `D` is `float` or `f32` and the literal has `.` or an exponent, the literal is rounded to the nearest value of `D`, ties to even, and takes `D` when the result is finite (`const x: f32 = 0.1`). Else, if `D` is a number type, the literal takes `D` when `D` holds its value exactly: `const b: u8 = 255`, `const n: int = 1e3`, `const x: float = 1`. Otherwise it is the error `literal-out-of-range`, which names the range of `D` (`numbers-and-text.md`, section 2.2).
3. If `D` is an inference variable, section 6.4 decides.
4. Otherwise (no expected type, or a type that is not a number) the literal takes its own type: `float` for a literal with `.` or an exponent, whose nearest `float` must be finite; `int` for a whole literal, which must be in the range of `int`. A literal that breaks this is `literal-out-of-range`. Then the usual check against `E` applies.

**Other literals.**

| Literal | Type |
| --- | --- |
| `"text"` | `string` |
| `` `a ${e} b` `` | `string`; each hole is `Display` (TYP7, STR7), else the error `not-display`, which names the part that has no text |
| `'c'` | `char` (SYN10) |
| `true`, `false` | `bool` |
| `null` | with an expected optional type `E`: `E`; in a foreign argument position: a foreign value; with the expected type `{error}`: `{error}` (section 2.2); with no expected type: the error `null-no-type`, "Cannot tell the type of `null`. Write the type: `let name: string? = null`" (CD-types-32); with any other expected type: `type-mismatch`. The operand `null` of `==` and `!=` is not typed by this row (section 6.6). |
| `[]` | with an expected type `T[]` or `T[]?`: `T[]` (section 6.7); with an expected `Set` or `Map`: the error `array-for-collection`, whose fix writes `Set()` or `Map()` (CD-types-33); with the expected type `{error}`: `{error}`; with no expected type: `empty-array-no-type` (TYP5) |
| `Map()`, `Set()` | with an expected `Map<K, V>` or `Set<T>`, or the optional of one: that type without its `?`; with the expected type `{error}`: `{error}`; else the error `cannot-infer`, whose text writes `Map<K, V>()` or `Set<T>()` (CD-types-82) |

### 5.3 The join of several expressions

The **join** gives one type to several expressions that must have one type. The checker uses it where there is no expected type: for the elements of an array literal (TYP5), the two branches of `? :`, the expression arms of a `match` used as a value, the two operands of `??`, and the `return` values of a lambda. The same rule in all places makes the result independent of the order of the expressions: `[null, 1]` and `[1, null]` are both `int?[]`, and `c ? 2.5 : 1` and `c ? 1 : 2.5` are both `float`. (CD-types-34)

**`joinTypes(t1, ..., tk)`** on types:

1. Drop each `never`. If a type is `{error}`, the result is `{error}`.
2. If no type is left, the result is "none".
3. Let `N` be true when some type is optional. Replace each `U?` by `U`.
4. If all types are the same type `B`, the base is `B`. Else, if each type is `int` or `float`, the base is `float`. Else the join fails.
5. The result is `B?` when `N` is true, else `B`.

**`join(e1, ..., en)`** on expressions:

1. Type each standalone form with no expected type, and let `J = joinTypes` of their types. If that join fails, the join fails.
2. If `J` is `{error}`, type each context form with the expected type `{error}` (section 2.2). The result is `{error}`.
3. If `J` is none and there is no context form, the result is `never`: every expression has the type `never`.
4. If `J` is none, each context form is a number literal or `null`, and at least one is a number literal: `J` is `float` when a literal has `.` or an exponent, else `int`. If `J` is still none, report the error of the first context form that is not a number literal (`null-no-type`, `empty-array-no-type`, `cannot-infer` of `Map()` and `Set()`, `variant-no-type`, `lambda-parameter-type`). The result is `{error}`, and the join does not fail.
5. If `J` without its outer `?` is `int` and a context form is a number literal with `.` or an exponent, `int` becomes `float` in `J`: `[n, 0.5]` with `n: int` is a `float[]` (TYP5), and `c ? n : 0.5` is a `float`.
6. If a context form is `null` and `J` is a Canoa type that is not optional, `J` becomes `J?`. In a generic body, when `J` is now `U?` for a type parameter `U` of the enclosing declaration that can be bound to an optional type (section 10.4), the join is the error `optional-of-type-parameter` at the expression whose type it gives, unless the value of that expression is dropped (section 4.6, point 6). The result is then `{error}`, and each context form is typed with the expected type `{error}`, as in step 2. The join does not fail, so `[u, null]` is not a tuple (section 6.7).
7. **Trial.** Each context form must accept `J`. The trial reports no diagnostic:
   - a number literal accepts `J` when `J` without its outer `?` is a number type; step 8 then checks its range (section 5.2, point 2), so `c ? x : 300` with `x: u8` is `literal-out-of-range`;
   - `null` accepts an optional `J`;
   - `[]` accepts `J` when `J` without its outer `?` is an array type;
   - `Map()` and `Set()` accept `J` when `J` without its outer `?` is a `Map` or a `Set`;
   - `.V` and `.V(...)` accept `J` when `J` without its outer `?` is an enum with the variant `V`;
   - a lambda accepts `J` when `J` without its outer `?` is a function type with at least as many parameters as the lambda.

   When one context form does not accept `J`, the join fails.
8. Check each context form against `J`. The result is `J`. Each standalone form converts to `J` (section 5.1). When the type of one does not fit `J`, the join fails: `int?` and `float` have the `joinTypes` `float?`, and no rule of section 5.1 makes a `float?` from an `int?`.

When the join fails, the error is `branch-types` ("The branches give `int` and `string`"), except for an array literal, which is a tuple then (section 6.7). The trial of step 7 makes this choice before any diagnostic: `[1, "a"]` is the tuple `[int, string]` with no error, and `c ? "a" : null` is a `string?`.

### 5.4 A value takes a variant with the mark `from`

```canoa
enum Text { from Words(text: string?), from Number(n: float) }
enum Child {
  from Part(view: View),
  from Words(text: string?),
  from Number(n: float),
  from Live(text: () => Text),
  Comment(text: string),
}
fn page(name: string, done: bool, rows: View[]): View {
  return div("Total: ", 3, () => name, span("y"), done ? "yes" : null, .Comment("c"), ...rows)
}
```

Here `div` is a `fn div(...children: Child[]): View`, and `View` is a foreign type or an enum.

The mark stands in the declaration of the enum. Where the enum is expected (section 6.2), a value takes the marked variant of its **kind**, and the checker writes the variant: `"Total: "` is `.Words("Total: ")`, `() => name` is `.Live(() => .Words(name))`, and `...rows` with `rows: View[]` is `...rows.map((x) => .Part(x))`. A variant without the mark, here `Comment`, is always written.

1. **The kinds** are: `null`; `bool`; number (`int`, `float` and the fixed-width types are one kind); `char`; `string`; `Bytes`; function (all function types are one kind); record (all record types, named and inline, are one kind); list (arrays and tuples); `Map`; `Set`; each enum; each foreign type. A payload field of the type `T?` takes the kinds of `T` and `null`. A field of the type `E[]`, where `E` is an enum, takes lists and records (section 5.5). A type parameter has no kind.
2. **The declaration.** A marked variant has one payload field, or the form of section 5.5, point 4. No two marked variants of an enum take one kind. An enum with raw values has no mark. Each violation is the error `from-variant`, at the variant. Two fields of the same type parameter, `from A(a: T)` and `from B(b: T?)`, violate the rule too. So the kind of a value alone gives the variant. A new mark, on an old or on a new variant, takes only values that were errors before, and it never changes the variant of a value in a program that compiled. In a generic enum it can make a value an error (point 6), and it never changes one in silence. The names of a record literal follow another rule: a new variant takes the entries that write its name in quotes (section 5.5, point 4).
3. **The expression.** The form of a literal, a template, a lambda, `[...]`, `{...}`, `Map()` and `Set()` shows its kind. The payload field of the variant of that kind is then its expected type: the parameters and the result of a lambda come from the field, and an error inside the lambda is reported inside it. `.V` and `.V(...)` belong to the enum itself. The branches of `? :`, the arms of a `match` and the two sides of `a ?? b` are each checked against the enum, the left side against `E?` (section 6.6). A call, also the call of an `await`, has the enum as its expected type, as without the mark, so the enum binds a type parameter that no argument binds (section 6.4): `pick(on, .V, .W)`, `first([])`, `run(() => { return .V })`. One step is new. When the result type of the callee is a type parameter `T` or its `T?`, and an argument for `T` is a number literal or has a type that does not fit the enum, the argument binds `T` and the enum does not: `same("a")` is a `string`, and it takes `.Words`. When an argument of such a call is a `.V` that needs its enum, only the enum binds `T`: `pick(on, "a", .V)` is `pick(on, .Words("a"), .V)`. Every other expression has the type that it has without the enum. The kind of that type gives the variant. Its value then fits the payload field by section 5.1, or it is an error. An expression is checked one time, and no step tries a variant.
4. A spread `...xs` where `E[]` is expected, and `xs` is a `T[]` with another `T`: each element takes the variant of the kind of `T`. An array literal and a lambda that gives the elements, as in `xs.map((x) => ...)`, see the expected type instead, so they can give values of more than one kind; a named function keeps its own type in `xs.map(row)`. A generic function sees the expected type too when its result is the enum itself or a type parameter that none of its parameters names: `...xs.map(none)` with `fn none<T>(name: string): Opt<T>` where `Opt<int>[]` is expected. Each value of a choice is a spread itself: `...(on ? xs : [.V])`, `...xs ?? []`. A call follows point 3, with the result type `T[]` in the place of `T`. The rest parameters of `push`, `unshift` and `splice` take such a spread too. Without the spread, `T[]` does not fit `E[]` (no conversion inside a type), and the error shows the `...` when the elements fit: "`Child` takes no `View[]`. Write `...` in front of the list.", or "Expected `Child[]`, found `View[]`. Write `[...rows]`." where a list of the enum is expected.
5. **`null`.** The literal `null` where `E?` is expected is `null`, also when a variant of `E` takes `null`. A value of the type `T?` takes the variant of the kind of `T`. Its `null` is the `null` of the place when the place takes `E?`, also when the payload takes `null`. Where `E` is expected, its `null` goes into the payload when the payload takes `null`, and else it takes the marked variant of the kind `null`: with the enum above and `rows: View?[]`, `...rows` is `...rows.map((x) => x == null ? .Words(null) : .Part(x))`. The value is computed one time. Without such a variant it is the error of point 6.
6. **No variant** takes the value: the error `type-mismatch`, which lists the types that the enum takes: "`Child` takes `View`, `string?`, `float` or `() => Text`, found `Todo`." A value whose type is a type parameter has no kind, so the error shows the variant: "`Opt<T>` takes `T`, found `T`. A type parameter has no kind. Write the variant: `.Some(x)`." No conversion exists inside a function type, so a function without parameters whose result needs one is an error, and the error shows the lambda when the lambda is right: "Expected `() => Text`, found `() => string`. Write a lambda: `() => name()`." **More than one** variant: only a generic enum can have this, when a type argument gives a second variant the same kind, as `Value<() => int>` does with `enum Value<T> { from Fixed(value: T), from Live(value: () => T) }`. It is the error `variant-ambiguous`, and the program writes the variant.
7. Inference does not look through the conversion: a type parameter that only the payload of a marked variant names is found from the other arguments or is written.

Lowering, the facts and the targets see the written variant, so the conversion is one constructor on every target. It runs no code of the user, so it is no call node of section 8.2, and it ends no fact. (CD-types-87)

### 5.5 A record literal that lists variants

```canoa
enum Css { color(value: string), padding(value: string), hover(style: Css[]) }
enum Attribute { id(value: string), onClick(run: () => void), style(style: Css[]), from Named(name: string, value: string) }

const attributes: Attribute[] = {
  id: "a",
  onClick: () => {},
  "data-id": "7",
  style: { color: "red", hover: { color: "blue" } },
}
```

1. A record literal where `E[]` is expected, and `E` is an enum, is the list of its entries in the written order. The entry `name: e` is `.name(e)`, and `name` alone is `.name(name)`. The literal above is `[.id("a"), .onClick(() => {}), .Named("data-id", "7"), .style([.color("red"), .hover([.color("blue")])])]`. So a type with many names, of which a value gives a few, costs only what is given.
2. Each entry names a variant of `E` with one payload field, and its value is checked against that field. An unknown name is the error `unknown-variant`, which names the nearest variant with one payload field: "`Attribute` has no variant `onclick`. Did you mean `onClick`?" With no near name, and with the variant of point 4, it shows the quoted name, unless the value is a record literal. A variant with no payload field or with more than one is the error `variant-args`.
3. A name is written one time (`duplicate-field`). A spread takes a list of the same type, `{ ...base, id: "a" }`, and is the spread of an array literal: `[...base, .id("a")]`. A name that `base` also has then stands in the list two times, and the code that reads the list says what this means.
4. An entry with a quoted name, `"data-id": e`, is the marked variant with two payload fields, of which the first is a `string`: `.Named("data-id", e)`. An enum has at most one such variant (`from-variant`). Without one, the entry is the error `quoted-field`. A quoted name that is the name of a variant is that variant: when a library adds a variant `popover`, the entry `"popover": e` takes it, and `e` is checked against its field.
5. The rule needs no mark on the other variants, because their names are written. (CD-types-88)

## 6. Inference

### 6.1 Two directions

Inference is local, in two directions (TYP8). An expected type flows into an expression; a found type flows out of it. A `fn` writes its parameter types and its result type, so no inference crosses a function border: a call reads only the signature of its callee. A lambda infers its parameter types from its expected type and its result type from its body (TYP8). The types of top-level bindings follow section 12.6.

### 6.2 Where an expected type comes from

These contexts give an expected type. Every other context gives none.

| Context | Expected type |
| --- | --- |
| the initializer of a binding with a written type | that type |
| the value of an assignment `p = e` | the declared type of the place `p` (not its narrowed type) |
| an argument of a call | the type of its parameter (section 6.4) |
| `return e` | the result type of the enclosing function or lambda; the awaited type for `async` |
| the expression body of a lambda | the result type of its expected function type |
| a field of a record literal of a known record type | the type of the field |
| an element of an array literal | `T` when the literal expects `T[]`; the element type at its position when it expects a tuple |
| the branches of `? :`, the arms of a `match` used as a value | the expected type of the whole expression |
| the left operand of `a ?? b` | `opt(E)` when `a ?? b` has the expected type `E`; none when it has none, or when `E` is `{error}` or a type parameter that can be bound to an optional type (section 6.6, step 1) |
| the right operand of `??`; an operand of `==`, `!=`, an arithmetic or a comparison operator | section 6.6 |
| the operand of `try` | `Result<_, E>` with the error type of the enclosing function (ERR1) |
| a default value of a parameter or a field | the type of the parameter or the field |
| a pattern | the type of the matched value |
| a payload argument of a variant | the type of the payload field |
| a condition | `bool` |
| an index | `int` |

### 6.3 The rule for each expression form

`type(e, E)` for each form. A form with its own section points to it.

| Form | Rule |
| --- | --- |
| a name `x` | The type of the binding at this point: its declared type, narrowed by section 8. A named function: its function type (section 10.6 for a generic one). |
| a literal | Section 5.2. |
| `(e)` | `type(e, E)`. |
| `.V`, `.V(args)` | Section 3.8. |
| `T.V`, `T.V(args)` | A call of the variant (section 6.4); the type arguments of a generic enum come from `E` or from the arguments. |
| `q.name` | Section 3.7. |
| `q?.name`, `q?.[i]`, `q?.(args)`, `x!`, `q[i]` | Section 6.6. |
| a call, `T(args)` | Section 6.4. |
| a lambda | Section 6.5. |
| a record, array or tuple literal | Section 6.7. |
| an operator, `? :`, `??`, `is`, a range | Section 6.6. |
| `match (v) { ... }` | Section 9; as a value, section 9.6. |
| `await e` | `e` is a call of an `async` function, method or function value, and the type is its awaited type; or `e` is a `Task<T>`, and the type is `T`; or `e` is a foreign value, and the type is `{foreign}` (FFI5a). Another operand is an error of `execution.md`, section 7.1 (CD-execution-34). `await` stands only in an `async fn`, an `async` lambda or a `test` block (MOD4, ASY1). |
| `spawn e` | `e` is a call of an `async` function, method or function value with the awaited type `T`; the type is `Task<T>` (ASY1; `execution.md`, section 7.3). |
| `try e` | `e` is checked against `Result<_, E>`, and the type is the `T` of its `Result<T, E2>` (ERR1; the steps are in `execution.md`, section 6.1). |
| `return e`, `return`, `break`, `continue` as the right operand of `??` | `never` (ERR1). |
| `e as Name`, `new F(args)` | A foreign value when `e` or `F` is a foreign value (FFI5a); else the errors of section 4.10, point 7. |

### 6.4 Calls and generic inference

A call is `f(args)`, `q.m(args)`, `T.f(args)`, `T(args)` (a `construct`), or a variant with a payload `E.V(args)` or `.V(args)`. A type argument list may follow the callee: `f<int>(x)`, `q.m<int>(x)` (SYN1).

**Step A: the callee.** The checker finds the signature of the callee: a function, a method (its type parameters from the `impl` are bound by the type of the receiver: on a `Box<int>`, the `T` of `impl Box<T>` is `int`), a static function, a `construct` of the prelude, a variant (one parameter for each payload field; the result is the enum with its type parameters), or a value of a function type. When the prelude declares two functions of one name, the checker takes the one whose number of parameters fits the number of arguments, a parameter with a default counting as optional (`prelude-and-std.md`, section 2.2, point 7); user code has no overloads (SYN15). A foreign value as the callee makes a foreign call: each argument is typed with no expected type (section 4.10, point 3), and the result is a foreign value. Any other callee is the error `not-callable`.

**Step B: arguments and parameters.**

1. Arguments match parameters by position. Parameters with a default, also `name?: T`, may be left out at the end (SYN11).
2. A rest parameter `...xs: T[]` takes every remaining argument, each checked against `T`. Each of them may be a spread `...e` of the type `T[]`, which gives its elements at that place: `f(a, ...xs, b)`. A spread for another parameter, or for a rest parameter of the core library, except as its last argument, is the error `spread-argument`. (CD-types-35)
3. Too many arguments, or a missing argument for a parameter without a default, is the error `argument-count`, which names the parameter.
4. An `&` parameter takes an argument written `&place` (section 7.3). A missing `&` is the error `amp-missing`, and the fix adds it. `&` before an argument whose parameter has no `&` is the error `amp-not-expected`.
5. There are no named arguments (SYN11).

**Step C: generic inference.** When the signature has type parameters that the receiver does not bind, the checker infers them with this algorithm. It reads the signature, the expected type and the arguments, and no body. (CD-types-36)

1. **Written type arguments.** When the call writes type arguments, their number must be the number of type parameters (`type-argument-count`). They bind the type parameters; go to step 8.
2. **Variables.** Make one inference variable `?T` for each type parameter `T`, and put the variables into the parameter types and the result type.
3. **Arguments with a known type.** Check each argument whose parameter type has no variable against that type.
4. **Standalone arguments.** For each other argument that is a standalone form, except a lambda and except a record literal whose parameter type is a named record, compute `A = type(arg, none)` and **collect** candidates from the parameter type `P` and `A`:
   - `P` is a variable `?T`: `A` is a **loose** candidate of `?T`.
   - `P` is `X?` and `A` is `U?`: collect from `X` and `U`. `P` is `X?` and `A` is not optional: collect from `X` and `A`.
   - `P` and `A` have the same type constructor (an array, a `Map`, a named type, a tuple, a function type): collect from each pair of parts; a variable found inside a part gets a **tight** candidate. For a function value with fewer parameters, only its parameters are paired (rule 3 of section 5.1).
   - Otherwise nothing is collected; step 8 reports the error.
5. **The expected type.** When the call has an expected type `E` (not `{error}`), collect from the result type and `E` in the same way, and mark each candidate as one from `E`. For a variant, `E` loses its outer `?` first (section 3.8, point 2): with the expected type `Result<int, string>?`, `.Ok(1)` binds `T` and `E` of `Result`. For a result type `T[]`, `E` loses its outer `?` too. Section 5.4, point 3, changes this step for an enum with marked variants. A tight candidate from `E` counts in step 6, point 1, with the tight candidates from the arguments. A loose candidate from `E` counts only in step 6, point 3. Then each argument of step 4 that is a foreign value collects: when each variable of its parameter type has a candidate from `E`, the parameter type with these types is its type `A`; otherwise it is the error `foreign-needs-type` (section 4.10). No other argument gives a foreign value its type.
   When the call is the callback of a prelude method whose type parameter only the callback gives (`map`, `flatMap` and `sortBy` of an array, `map` and `mapErr` of a `Result`), `E` is the function type of the callback with an **open** result: no other argument and no expected type of the method tells it. A candidate from `E` that holds the open result binds nothing. When it is a function type for the variable `?T` itself, a lambda argument whose parameter type is `?T` or `?T?`, with no other candidate for `?T`, is typed in step 7, point 2, as a lambda of that function type, and the type of the lambda is a loose candidate of `?T`: `xs.map(same((x, i) => x * i))` with `fn same<T>(value: T): T` gives `T` the type `(x: int, i: int) => int`. A variable that nothing else gives is the error `cannot-infer`: `xs.map(none())` with `fn none<T>(): T`. The open value of the `Result` below a `try` follows the same rule. (CD-types-85)
6. **Bind.** For each variable that has candidates:
   1. If it has tight candidates, they must all be the same type, and the variable is bound to it. Two different tight candidates are the error `conflicting-type-arguments`, which names both and where each comes from.
   2. Else, if it has loose candidates from arguments, the variable is bound to their `joinTypes` (section 5.3). A failed join is the error `conflicting-type-arguments`.
   3. Else it is bound to its loose candidate from `E`.
7. **Context forms and lambdas.**
   1. Each number literal whose parameter type is a variable that is still unbound, or the optional of one, gives the type of section 5.2, point 4, as a loose candidate. A number literal with `.` or an exponent whose parameter type is a variable that step 6, point 2, bound to `int`, or the optional of one, gives the loose candidate `float`, and the variable is unbound again. When all these literals have given their candidates, step 6 binds the unbound variables. So `largest(1, 2.5)`, and `largest(n, 2.5)` with `n: int`, bind `T` to `float`, and `n` converts (section 5.1).
   2. Lambdas are typed in rounds. In each round, type every lambda whose parameter types have no unbound variable, with the expected function type after the bindings (section 6.5); a result type that still holds an unbound variable gives the body no expected type. Collect from the result part of the parameter type and the result type of the lambda; then bind as in step 6. Stop when a round types no lambda. A lambda that is never typed is the error `cannot-infer-lambda-parameter`: "Cannot tell the type of `x`. Write it: `(x: int) => ...`."
   3. A variable that is still unbound is the error `cannot-infer`: "Cannot infer `T`. Write it: `parse<int>(...)`." For a variant the fix writes the type of the binding: `const r: Result<int, string> = .Ok(5)`.
8. **Check.** Check each argument that is not yet checked against its parameter type with the bindings. Check each binding against the constraints of its type parameter (section 10.3) and against the rule of section 4.6, point 2. The type of the call is the result type with the bindings. A lambda whose body step 7, point 2, typed with no expected type keeps that body: each value that it returns converts to the result type with the bindings (section 5.1). Only when one does not convert, or the body has an error, is the lambda typed once more, with the parameter type with the bindings as its expected type; this gives the errors, and a context form in the body can take its type there. So with `fn one<T>(f: () => T): T`, `one(() => c ? xs.reduce((a, x) => a + x, 0) : 1.5)` adds `int` values, and only the sum becomes a `float`. The adapter of a named function converts nothing (section 10.6).

```canoa
fn largest<T extends Comparable>(a: T, b: T): T {
  return a < b ? b : a
}

export fn main() {
  const x: u8 = 7
  print(largest(x, 200))         // T is u8; 200 is checked against u8
  print(largest(1, 2.5))         // T is float, the join of int and float
  const n = 3
  print(largest(n, 2.5))         // T is float; n converts
  const zs: float[] = Array.filled(3, 0)   // T is float, from the expected type
  const ys = [1, 2].map((v) => v * 2)      // U is int, from the lambda
  print(zs.length + ys.length)
}
```

Step 4 types each argument one time, and step 8 does not type it again: a check after inference only tests the found type. So a call is linear in the size of its arguments; the rounds of step 7 are at most the number of lambda arguments. (Measured on 2026-12-26: the compiler does not hold this when a narrowing makes it type a call again (section 8.7). Then the time of some generic calls nested through lambdas grows with the square of their depth, for example `use(k, (v) => use(k, (w) => k))` with `fn use<T>(x: T, f: (v: T) => T): T`. The depth has a bound, because the parser takes at most 256 levels of the tree (`grammar.md`, section 9.5), and each such call takes more than one. A cache of the results made it linear, but it lost true errors, so it is not in the compiler.)

### 6.5 Lambdas

`type(lambda, E)` is:

1. If `E` is `{error}`: each parameter without a written type has the type `{error}`, the body is typed with no expected result type, and the lambda has the type `{error}`. The lambda itself reports nothing; its body reports its own errors (section 2.2).
2. In a foreign argument position (section 4.10, point 3): a parameter without a written type is a foreign binding of type `{foreign}` (FFI5a, point 7). A parameter with a written type has that type, and the value that foreign code passes converts to it (`interop.md`, section 6.6, rule 3). The body has no expected result type: the result is the type of an expression body, or the `join` of the `return` values of a block body (`interop.md`, section 6.6, rule 4). The lambda is a store into foreign code (`interop.md`, section 6.5), and no rule of this chapter reads its type.
3. Otherwise let `D` be `E` without its outer `?`. If `D` is a function type `F`:
   1. The lambda has at most as many parameters as `F` (TYP6); more is the error `lambda-parameter-count`.
   2. A parameter without a written type gets the parameter type of `F` at its position. A parameter with a written type must have exactly that type, else `type-mismatch`.
   3. An `async` lambda needs an `async` function type, and the reverse (`async-mismatch`, section 4.8).
   4. An expression body is checked against the result type `R` of `F`. When `R` is `void`, the body must be a form that is legal as a statement (section 11.6), and its value is dropped; another body is the error `dropped-value`. (CD-types-37) A block body checks each `return e` against `R`; `return` without a value is legal only when `R` is `void`; when `R` is not `void`, every path returns (section 11.4).
   5. When `R` holds an inference variable that is still unbound (section 6.4, step 7), the body is typed as in point 4 below, with no expected result: the result type is the type of an expression body, or the `join` of the `return` values of a block body.
   6. The type of the lambda is `F`, with the result type of point 5 when point 5 applies.
4. Otherwise each parameter needs a written type; a parameter without one is the error `lambda-parameter-type`, "Write the type of `x`: `(x: int) => ...`". The result type is the type of an expression body, or the `join` of the `return` values of a block body (section 5.3; `void` when no `return` has a value). An `async` lambda has the type `async (...) => R`, where `R` is the awaited type. Then the usual check against `E` applies.
5. The class of the lambda is syntax (VAL7): it is **direct** when it is written as an argument of a prelude parameter marked `@called` (`prelude-and-std.md`, section 2.2), and a **lambda value** otherwise. A lambda in a foreign argument position is a lambda value (FFI5a).
6. A name in the body that resolves to a binding of an enclosing body is a **capture** (VAL7).
7. `return` and `try` in a lambda belong to the lambda (ERR1). `await` stands only in an `async` lambda.

### 6.6 Operators and other forms

**The operands of a binary operator.** For an arithmetic, bit, comparison or equality operator, and for the operator of a compound assignment (section 7.4), the checker types the operands in this way (`numbers-and-text.md`, section 2.2, gives samples):

1. When both operands are standalone forms, type each with no expected type.
2. When one operand is a context form, type the other first, with type `A`. Then type the context form with the expected type `A`: `x == .Empty` works when `x` is a `Shape?` (section 3.8). A number literal with `.` or an exponent whose other operand is an `int` takes `float` instead, and rule 1 of section 5.1 converts the `int` operand: `n + 0.5` is a `float`. (CD-types-73) A number literal whose other operand has a type `A` that is not a number type, not the optional of a number type and not `{error}` is typed with no expected type. It takes its own type by section 5.2, point 4, and the operator checks the pair. So `"Total: " + 5` is `string-plus`, and `f + 1` with a foreign `f` is `foreign-needs-type` (section 4.10, point 6). When `prio` has an `int` raw-value enum type, `prio + 1`, `prio < 2` and `prio == 1.5` are `operator-types`. The one exception is an `int` literal, with or without a unary `-`, that is an operand of `==` or `!=` whose other operand has a raw-value enum type or its optional. The paragraph "Equality" checks it against that enum type (R5-009). An operand `null` of `==` or `!=` does not follow this rule: it makes the test of `null` of the paragraph "Equality" below.
3. When both are context forms, number literals take the types of section 5.2, point 4. The expected type of the whole operation does not reach them: `200 + 100` is an `int`, so `const x: u8 = 200 + 100` is an error. Any other pair is the error of its form (`null == null` is `null-no-type`, `.A == .B` is `variant-no-type`).
4. The count of a shift is typed alone, with no expected type: a literal count is an `int` (NUM3).
5. An operand takes no variant with the mark `from` (rule 7 of section 5.1): with `t: Text` of section 5.4, `t == "a"` is the error `operator-types`, and `t == .Words("a")` compares. Only a context form that is not a number literal takes one, because step 2 gives it the type `A`: `t == Map()`, where a variant of `A` takes a `Map`.

**Arithmetic** (`+`, `-`, `*`, `/`, `%`, `**`; NUM1 to NUM3, SYN8):

| Operand types | Result |
| --- | --- |
| one number type `N` for `+ - * %` | `N` |
| `int` and `float`, in either order | `float`; the `int` converts |
| `int` and `int` for `/` | `float` (NUM2) |
| `float` and `float`, or `f32` and `f32`, for `/` | the same type |
| a whole-number type `i8` to `u64` for `/` | the error `whole-division`, whose fix writes `a.div(b)` (NUM3) |
| `int` and `int` for `**` | `int` (NUM2) |
| `float` and `float` for `**` | `float` |
| a fixed-width type for `**` | the error `fixed-width-power` (NUM3) |
| `string` and `string` for `+` | `string` |
| `string` and another type for `+` | the error `string-plus`: "`+` never converts a number to text. Write a template `` `${n}` `` or `string(n)`." (SYN8) |
| an optional operand | the error `optional-operand`: "`x` can be `null`. Test it first, or write `x ?? 0`." (TYP7) |
| two different fixed-width types, or a fixed-width type with `int` or `float` | the error `fixed-width-mismatch` |
| any other pair | the error `operator-types` |

Unary `-` takes a number type and keeps it; `-2 ** 2` and `-x ** 2` are the row `ts-unary-power` of SYN14, which the parser reports (SYN8; `grammar.md`, section 5.8, rule 24). The bit operators `&`, `|`, `^`, `~`, `<<`, `>>` take one whole-number type `i8` to `u64` on both sides and keep it; the count of a shift is `int` or any whole-number type (NUM3). Any other operand is the error `bit-operator-types`. There is no `>>>` and no `>>>=` (NUM3). The parser keeps them in the tree, and the checker reports each as the error `unsigned-shift`, whose message names an unsigned type (`grammar.md`, section 3.10; `numbers-and-text.md`, section 5.2). Unary `+` has no meaning: as the first token of an expression statement the checker types its operand and reports `dropped-value` (section 11.6; `grammar.md`, section 3.11, case 11); anywhere else the parser reports the row `ts-unary-plus` of SYN14.

**Comparison** (`<`, `<=`, `>`, `>=`). The operands have one type after rule 1 of section 5.1, and that type is `Comparable` (TYP7). An optional operand is the error `optional-compare`: "`age` can be `null`. Test for `null` first." (TYP7). A `char` with a `string` is `char-string`. After these two checks and the rule of a foreign operand (section 4.10, point 6), two operands that have no one type after rule 1 of section 5.1 are the error `operator-types`, or `fixed-width-mismatch` where section 5.1 gives it. So `age < 18` with `age: int?` stays `optional-compare`. A literal is not read as a variant here: `prio < 2` is `operator-types`, because an enum is ordered by its variants (TYP7) and TypeScript orders the raw values (R5-009). Another type is `not-comparable`, which names the part that has no order (section 10.2). The result is `bool`. A comparison whose operand is a comparison written without parentheses, `a < b < c`, is the error `chained-comparison` (SYN8).

**Equality** (`==`, `!=`). The operands have one type after the rules of section 5.1, and that type is `Equatable` (TYP7). A type that is not is the error `not-equatable`, which names the part: "`Button` has no `==`: its field `onClick` is a function." (TYP7). The result is `bool`. When one operand is a string literal, or an `int` literal with or without a unary `-`, and the other operand has a raw-value enum type or its optional, the literal is checked against that enum type. So it is the error `literal-for-enum` (section 3.8; SYN5): `filter == "all"` becomes `filter == .All`. After this check come the test of `null` below and the rule of a foreign operand (section 4.10, point 6). After them, two operands that have no one type after the rules of section 5.1 are the error `operator-types`, or `fixed-width-mismatch` or `char-string` where section 5.1 gives them. So `name == 5` with `name: string` is `operator-types`, and so is `filter == "all"` when the enum `Filter` has no raw values (R5-009).

**The test of `null`.** When one operand of `==` or `!=` is the literal `null`, the form is a test of `null` of type `bool`, and the other operand `x` is typed with no expected type. `x` must be an optional, a foreign value or `{error}`; another type is the error `never-null`, "`x` is an `int` and is never `null`." (CD-types-38) When the type of `x` is a type parameter that can be bound to an optional type (section 10.4), the error is `optional-of-type-parameter` in place of `never-null` (section 4.6, point 7). `null == null` is `null-no-type`. A foreign `x` takes `== null` and `!= null` and no other equality (section 4.10). The test narrows `x` when `x` is a path (section 8.3).

**Logic** (`!`, `&&`, `||`) and **conditions**. An operand of `!`, `&&` and `||`, and the condition of `if`, `while`, `? :` and a guard, is a `bool` (SYN17) or a foreign value (FFI5a). Another type is the error `not-bool` with the fix for the type found (SYN17): an optional, "write `x != null`"; an `int`, "write `x != 0`"; a `string`, "write `!s.isEmpty`"; an array, "write `xs.length > 0`". `a || b` with operands that are not `bool` names `??`; `a && a.b` names `?.`. Where the expected type takes `null` and is not `bool?`, `a && b` with a `b` that is not a `bool`, not foreign and not a `never` is one error. When `b` fits the place, it shows the choice: "`&&` gives a `bool`. Write `on ? name : null`."

**`c ? a : b`.** `c` is a condition. With an expected type, both branches are checked against it. Without one, the type is the `join` of `a` and `b` (section 5.3). A foreign branch follows the same rules (section 4.10, points 2 and 4). The narrowing facts of `c` hold in `a` when `c` is true and in `b` when it is false (section 8).

**`a ?? b`.** When the expected type `E` is a type parameter that can be bound to an optional type (section 10.4), steps 1 to 3 run as if there were no expected type, and the type of `a ?? b` is then checked against `E`, because `opt(E)` would be an optional of that type parameter (section 4.6, point 6).

1. Type `a` with the expected type `opt(E)` (section 4.6, point 4) when there is an expected type `E` other than `{error}`, else with none. A foreign `a` is the error `foreign-needs-type` (`interop.md`, section 6.3). A foreign `b` follows the steps below (section 4.10, point 2).
2. When the type of `a` is a type parameter that can be bound to an optional type (section 10.4), it is the error `optional-of-type-parameter` (section 4.6, point 7): `b` is checked against `{error}`, the type of `a ?? b` is `{error}`, and steps 3 and 4 do not run. Else, when the type of `a` is not optional, it is the warning `redundant-null-check`, and `T` below is that type. Else `T` is the type of `a` without `?`.
3. With an expected type `E`, check `b` against `E`; the type is `E`. Without one, when `b` is `return`, `break` or `continue`, the type is `T`; else the type is the `join` of `T` and `b`, where `T` counts as the type of a standalone form.
4. When `a` is a path, its narrowing fact "not `null`" holds where `b` is not evaluated (TYP9; section 8.3).

**`x!`.** An optional `T?` gives `T`; a foreign value gives a foreign value. A type parameter that can be bound to an optional type (section 10.4) is the error `optional-of-type-parameter`, and `x!` has the type `{error}` (section 4.6, point 7). Another type that is not optional gives itself and the warning `redundant-null-check`. At run time `null` traps (`null value`, ERR2).

**Optional chains.** `q?.name`, `q?.[i]` and `q?.(args)` start an optional chain. The member accesses, indexes, calls and postfix `!` that follow without another `?.` belong to the same chain, and apply to the type of `q` without `?`. When `q` is `null`, the whole chain is `null`. A `!` inside a chain tests only its own part, as in TypeScript: in `a?.b!.c`, a `null` `a` gives `null`, and a `null` `a.b` traps (`null value`, ERR2). Parentheses end a chain: in `(a?.b).c` the member `.c` reads an optional, which is `optional-member`. The type of the chain is `opt(X)` (section 4.6), where `X` is the type of its last part. When `X` is a type parameter of the enclosing declaration that can be bound to an optional type, the chain is the error `optional-of-type-parameter`, and its type is `{error}`, unless its value is dropped (section 4.6, point 6). On a `q` that is not optional, `?.` is the warning `redundant-null-check`, and the chain is typed as with `.`. On a `q` whose type is a type parameter, `?.` gives no warning. A type parameter has no member, no index and no call (sections 3.7 and 6.4, and `q[i]` below). So the part after `?.` gives the one diagnostic (section 4.6, point 7). On a foreign value the result is a foreign value, and a `!` inside the chain also tests only its own part; FFI5a, point 1 gives its printed form. (CD-types-39) An assignment to a chain is the error `assign-through-optional-chain`, with the fix `if (a != null) { a.b = 1 }` (SYN15).

**Index `q[i]`.** On a `T[]` and on `Bytes`, `i` is checked against `int` (ERR4). An index of a fixed-width type is the error `fixed-width-mismatch`, and the fix writes `int(i)`. (CD-types-40) An index of the type `Range` (`xs[a..<b]`) is the error `type-mismatch`, and its message names `xs.slice(a, b)` (section 17.1; ERR4). The type is `T` on a `T[]`, and `u8` on `Bytes` (`prelude-and-std.md`, section 7). On a tuple, an `int` literal index in range reads the element (TYP5); any other index is `tuple-index` (section 4.7). On a foreign value the index is any type, and the result is a foreign value. On a `Map` it is the error `map-index` (TYP5); on a `string`, `string-index`, which names `s.at(i)` and `for (const c of s)` (STR2); on an optional, `optional-member`; on any other type, `not-indexable`.

**`v is .V`.** `v` is an enum or the optional of an enum that has the variant `V`; the type is `bool`, and the test narrows `v` (section 8). `is` takes a variant and no payload pattern; `v is .Circle(r)` is the error `is-payload-pattern`, whose message shows `v is .Circle` and the read of `v.radius` after it (SYN6). (CD-types-41 for the optional.)

**Range.** In `a..<b` and `a..=b` both bounds are checked against `int`, and the type is `Range` (`prelude-and-std.md`, section 11.2).

### 6.7 Record, array and tuple literals

**A record literal** `{ entries }` has entries `name: e`, `name` (short for `name: name`, SYN1) and `...s`. Let `D` be the expected type without its outer `?`.

0. **`D` is an array of an enum**: section 5.5. A quoted name in every other record literal is the error `quoted-field`.
1. **`D` is a record type** (named or inline):
   1. Each written field is a field of `D` (else `unknown-field`), written one time (else `duplicate-field`).
   2. Each spread `...s` has a record type `S` (else `spread-not-record`). It gives each field of `D` that `S` has, by name; the field type of `S` must fit the field type of `D`. The fields of `S` that `D` lacks are not copied: this is the explicit conversion between two records. (TYP2)
   3. A later entry replaces an earlier one, as in TypeScript. A written field that a later spread gives again is the error `field-overwritten`. (TYP2)
   4. Each field of `D` is given, unless it is optional or has a default; a missing field is the error `missing-field`.
   5. Each field value is checked against its field type. The literal has the type `D`, with the field order of `D` (TYP2); the values are evaluated in the written order (VAL12).
2. **A foreign argument position**: a foreign literal (section 4.10).
3. **No expected record type**:
   1. With spreads: when every spread has one record type `S` and each written field is a field of `S`, point 1 applies with `D` = `S`, and the literal has the type `S` (`const next = { ...todo, done: true }` is a `Todo`). Otherwise it is the error `record-no-type`: "Write the type of this record: `const next: Todo = { ...todo, done: true }`." (TYP2)
   2. Without spreads: an inline record type with the written fields in the written order; each field has the type of its value with no expected type (TYP2, "Inline record types").
   3. When `D` exists and is not a record type, the usual check reports `type-mismatch`.

**An array literal** `[elements]` has elements `e` and `...s`. Let `D` be the expected type without its outer `?`.

1. `D` is `T[]`: each element is checked against `T`; each spread has the type `T[]`. (CD-types-33)
2. `D` is a tuple type: no spread; the number of elements is the number of the tuple, and each element is checked against the type at its position.
3. `D` is a `Set` or a `Map`: the error `array-for-collection`, whose fix writes `Set([...])` or `Map([...])` (CD-types-33).
4. A foreign argument position: a foreign literal.
5. No expected type: the type is `J[]`, where `J` is the `join` of the elements and of the element types of the spreads (section 5.3; TYP5). When the join gives `{error}`, the literal has the type `{error}`. When the join fails and the literal has a spread, it is the error `mixed-array`. When the join fails and the literal has no spread, it is a **tuple** of the types of its elements, each typed with no expected type (TYP5). More than six elements is the error `tuple-size`. Where an array is expected and such a tuple is found, the error is `array-is-tuple`: "This literal is the tuple `[int, string]`, because its elements have different types." (TYP5)

### 6.8 The rule for each statement form

| Statement | Rule |
| --- | --- |
| `const x = e`, `let x = e` | `x` gets `type(e, none)`. A `void` value is `void-value`; `null` and `[]` are their errors of section 5.2. A foreign value makes a foreign binding (section 4.10). |
| `const x: T = e`, `let x: T = e` | `e` is checked against `T`; `x` has the type `T`. |
| `let x: T` without a value | the error `binding-without-value` (SYN3) |
| `const { a, b: n } = e`, `const [a, b] = e` (also `let`) | `e` is typed with the written type or none. The pattern is irrefutable (section 9.2). Each name gets the type of its part. A name bound by a `let` pattern is a `let` binding: it holds its own value and can change. (CD-types-43) |
| `p = e`; `_ = e` | Section 7.2. `_ = e` types `e` with no expected type and drops any value (SYN16); an `async` call still needs `await` or `spawn`. |
| `p op= e`, `p++`, `p--` | Section 7.4. |
| an expression statement | Section 11.6. |
| `if (c) { } else { }` | `c` is a condition (section 6.6). |
| `while (c) { }` | `c` is a condition. |
| `for (const x of e)` | `e` is a `T[]` or a `Set<T>`: `x` is a `T`. `e` is a `Map<K, V>`: the element is the tuple `[K, V]`, read with `[k, v]` (SYN7). `e` is a `Range`: `int`. `e` is a `string`: `char` (STR2). Another type is the error `not-iterable`; a foreign value is `foreign-needs-type`. The loop variable is read-only. |
| `for (&x of e)` | `e` is an array place (section 7.3); `x` is an `&` view of each element (VAL6). |
| `for (let x of e)`, `for (var x of e)` | the error `for-let`; the fix writes `const`, or `&` to change the elements when the pattern is a name. The checker reads the head by the row of a head with an error below. (CD-types-44) |
| `for (x of e)`, with no word | the row `ts-for-assign`, which the parser reports (`grammar.md`, section 5.7, rule 2) (R5-007) |
| a head with `for-let`, `ts-for-assign` or the parser error `for-binding` | each name of the pattern is a `let` binding of a copy of the element; `e` is checked as in `for (const x of e)`. So the body gives no second error, and `let-never-changes` does not report these names (R5-007). |
| `match (v) { ... }` | Section 9. |
| `return e`, `return` | Sections 11.3 and 11.4. |
| `break`, `continue` | Section 3.10. |
| `await e`, `spawn e`, `try e` | Section 6.3; the value is dropped. Section 11.6 gives the error for a dropped `Result`. |
| `#if (c) { } #else { }` | Section 2.4. |
| a local `fn` | the error `local-fn`, with the fix of SYN19; a local `fn` is **[next]**. |

### 6.9 When inference fails

Inference fails exactly in these cases. Each is an error whose message shows where to write the missing type; the column "Fix" of section 17.1 gives a text edit where the checker knows the type (`missing-result-type`, `variant-no-type`):

| Error | Case |
| --- | --- |
| `null-no-type` | `null` with no expected type (section 5.2) |
| `empty-array-no-type` | `[]` with no expected type (TYP5) |
| `variant-no-type` | `.V` with no expected enum (SYN5) |
| `record-no-type` | a record literal with spreads of two types, or with a new field (section 6.7) |
| `branch-types` | a failed join of branches, arms, operands of `??` or `return` values (section 5.3) |
| `conflicting-type-arguments`, `cannot-infer`, `cannot-infer-lambda-parameter` | a generic call (section 6.4) |
| `lambda-parameter-type` | a lambda with no expected function type and a parameter without a type (section 6.5) |
| `generic-value-no-type` | a generic function used as a value with no expected function type (section 10.6) |
| `missing-result-type` | a `fn` that returns a value and writes no result type (TYP8; section 11.4) |
| `inference-cycle` | private top-level bindings whose types depend on each other (TYP8; section 12.6) |

**Time.** The type of an expression comes from its parts and its expected type. Each part is typed one time for each time its node is processed by section 8.7, and section 8.7 bounds that number. A long chain of operators is typed bottom-up, one time for each operand; nested calls type each argument one time (section 6.4). So the work of inference is linear for the four hard inputs of TEST4.

## 7. Places and assignment

### 7.1 Places

A **place** is an expression that names storage (VAL4). The words view, store and overlap are defined in `values-and-ownership.md`. The places are:

1. a binding name, and `self`;
2. `p.f`, where `p` is a place and `f` a field of its record, or a payload field of its enum when `p` is narrowed to one variant;
3. `p[i]`, where `p` is a place of an array type (an element);
4. `p!`, where `p` is a place of an optional type, or of a type that is not optional with a warning (below);
5. `m.get(k)!`, where `m` is a place of a `Map` type (an entry, TYP5);
6. the results of `find`, `first`, `last`, `at` and of `m.get(k)` without `!`: views that never change (VAL4, X6);
7. `p[k]`, where `p` is a place of a tuple type and `k` an `int` literal index in range: an element of the tuple (TYP5). It never changes, because a tuple is replaced as a whole (TYP3, X6).

A `p!` on a place of a type that is not optional is a place of kind 4 with the warning `redundant-null-check` (section 6.6), not `not-a-place`. So `b.value! = v` on a `Box<int>` gives one warning, as TypeScript accepts the line (G3; lead decision L10). On a place whose type is a type parameter that can be bound to an optional type, `p!` is the error `optional-of-type-parameter` (section 4.6, point 7).

A call result, a literal and every other expression is a temporary, not a place. A `@property` member is not a field, so `e.name = "x"` on an `Error` is `not-a-place` (`prelude-and-std.md`, section 12.2). `b[i]` on `Bytes` is not a place either: `Bytes` has no index assignment (`prelude-and-std.md`, section 7). The **root** of a place is the binding at its start.

A place **can change** when its root can change (a `let`, an `&` parameter, `&self`, the variable of `for (&x of ...)`; section 1.1) and each step is of kind 2 to 5. A step `p!` of kind 4 follows the rule of `m.get(k)!`: `user!.name = "Ann"` changes the value inside the `let` `user`, and it traps with `null value` when `user` is `null` (VAL4; ERR2). A field of a `const`, of a read-only parameter, of a pattern binding or of a loop variable without `&` cannot change: `const` is deep (VAL2).

### 7.2 Assignment

`p = e` is a statement (SYN3). The checker checks:

1. `p` is a place; another expression is the error `not-a-place`. A foreign member or index (`el.textContent = text`) is legal, and `e` is a store (FFI5a, point 6).
2. `p` can change. Otherwise, unless rule 3 applies, it is the error `assign-to-read-only`, with the message for its root:
   - a `const`: "`todo` is a `const`. Declare it with `let` to change it." (VAL2)
   - a parameter: "`todo` is a parameter, and parameters are read-only. Write `&todo` to change the caller's value, or copy it: `let t = todo`." (VAL2, VAL6)
   - a loop variable: "`t` is a copy of the element. Write `for (&t of todos)` to change the elements." (VAL6)
   - `self` in a `self` method: "Write `&self` to change `self`." (SYN12)
   - a pattern binding: "A pattern binding is read-only." (TYP3)
3. An assignment through `find`, `first`, `last` or `at` is the error X6, decided in step 3 (section 14.3). An assignment to a part of a tuple (`pair[0] = x`) is the error `tuple-part-assignment`: a tuple is replaced as a whole (TYP3). An assignment through `?.` is `assign-through-optional-chain` (SYN15).
4. A payload field of a place that is narrowed to one variant can be assigned (TYP3). The variant changes only when the whole value is assigned. The fact must hold where the access starts, not only at the name of the place (CD-types-86). By VAL12 the access starts after all code of the statement that runs first:
   - `p.f = e` and `p.f ??= e`: after the indexes and keys in the place and after `e`. `p.f op= e`: the read after the indexes, and the store after `e`. `p.f++`: after the indexes;
   - `&p.f` as an argument, and `p.f` as the receiver of a `&self` method: after all arguments;
   - `for (&x of p.f)`: after the indexes and keys in the place.

   A call, an `await` or a lambda in that code can end the fact (section 8.4), and then the access is `payload-needs-narrowing`, as it is when the same call stands in a statement before it. It makes no difference whether the test names the variant or all the others. The rule holds for each payload step of a longer place: `p.f.g`, `p.f[i]`, `p.f.get(k)!`. The note of section 8.8 says to put the value in a `const` before the test. An optional is different: `r.x!`, and a store through `r.x` that a test narrowed from `null`, have a check at the access. All targets stop there with `null value` (ERR2), so such an access needs no fact and stays legal. So does a payload field of an enum with one variant. A payload field has no such check, and ERR2 has no trap for it.
5. `e` is checked against the declared type of `p`, not its narrowed type.

```canoa
export type Todo = { title: string, done: bool }

export fn finish(todos: Todo[]) {
  const first = todos[0]
  first.done = true          // error: assign-to-read-only
}

enum Shape { Dot(n: int), Empty }
let shape: Shape = .Dot(1)

fn renew(): int {
  shape = .Empty
  return 2
}

export fn change() {
  if (shape is .Dot) {
    shape.n = renew()        // error: payload-needs-narrowing; `renew` runs before the store
  }
  const n = renew()
  if (shape is .Dot) {
    shape.n = n
  }
}
```

### 7.3 `&` arguments and `&self`

An `&` argument is written `&p`, where `p` is a place (VAL6). The receiver of a `&self` method is a place too, and so is the collection of `for (&x of xs)`. Whether that place can change is the error X6, decided in step 3 (section 14.3), with the message for the kind of the place (VAL13; `values-and-ownership.md`, section 8.7); for a `&self` method on a `const` the message is "declare it with `let`" (SYN12). `&` before a temporary is X6 too.

### 7.4 Compound assignment, `++` and `--`

`p op= e` is checked as `p = p op e`, with `p` evaluated one time (VAL12). The result of `p op e` must fit the declared type of `p` with no conversion of its own: `let total = 0` then `total += 0.5` is the error `start-as-float` (NUM2).

| Operator | Types of `p` |
| --- | --- |
| `+=`, `-=`, `*=`, `%=` | a number type; `+=` also `string` |
| `/=` | `float` and `f32`; on an `int` it is `division-gives-float` (NUM2), on a whole-number type `whole-division` (SYN3) |
| `&=`, `\|=`, `^=`, `<<=`, `>>=` | the whole-number types `i8` to `u64` (SYN3) |
| `??=` | an optional `T?`; `e` is checked against `T?`. On a place whose declared type is not optional, it is the error `never-null`, and `e` is checked against that type (lead decision L10). On a place whose declared type is a type parameter that can be bound to an optional type, it is the error `optional-of-type-parameter` in place of `never-null`, and `e` is checked against `{error}` (section 4.6, point 7) |
| `p++`, `p--` | a number type |

On a foreign member or index only `=` assigns; `op=`, `++` and `--` there are `foreign-needs-type` (`interop.md`, section 6.2, rule 9).

### 7.5 Optional access

The forms that read an optional are `?.` (section 6.6), `??` (section 6.6), `x!` (section 6.6), a test (section 8) and `match` (section 9). An optional is never read as its value without one of them: `optional-member`, `optional-operand` and `optional-compare` report such a use, and each message names these forms. They have no text edit, because the right form depends on what the code means (section 17).

## 8. Narrowing

### 8.1 Paths and possible sets

A **path** is a root followed by zero or more field steps: `a`, `a.b.c` (TYP9). The root is a local binding, a parameter (also `self`), a top-level `let` or a top-level `const`. A top-level `const` never changes, so its facts end only with their scope (TYP9). A step is a record field or a payload field. An index, a call, `!` and `?.` are never part of a path (TYP9), so `pair[0] != null` on a tuple narrows nothing (TYP5).

A path is **tracked** in a body when it stands as the operand of a test of section 8.3, as the left operand of `??`, as the subject of `match` or `is`, or as the target of an assignment of section 8.3, rule 4. Only tracked paths have narrowing facts.

The **cases** of a path come from its declared type:

| Declared type | Cases |
| --- | --- |
| an enum `E` | the variants of `E` |
| `E?` for an enum `E` | the variants of `E` and `null` |
| `T?` for another `T` | `value` and `null` |
| any other type | none: the path has no narrowing fact |

The **possible set** of a tracked path at a point of the body is the set of the cases that the path can hold there. A narrowing fact is a possible set that is smaller than the set of all cases: `p != null` is "`null` is not in the set", `p is .V` is "the set is at most `{V}`" (TYP9).

The **narrowed type** of a path at a point follows from its possible set `S`:

- when the declared type is `T?` and `null` is not in `S`, the narrowed type is `T`; else it is the declared type;
- when the only variant in `S` is `V` and `null` is not in `S`, the path is **narrowed to `V`**: its payload fields can be read (section 3.7) and changed in place (TYP3).

### 8.2 The nodes that narrowing uses

Narrowing runs on the control-flow graph of the body (section 14). It uses these nodes:

- **test nodes**: a node that evaluates a condition and has a true edge and a false edge. `!`, `&&`, `||` and the condition of `? :` make test nodes, so `a && b` is two test nodes in sequence (section 14.2);
- **`??` nodes**, with an edge where the left operand is not `null` and an edge to the right operand;
- **`match` nodes**, with an edge to each arm and no edge for the failure of the last arm (section 14.2);
- **write nodes**: an assignment (also `op=`, `??=`, `++`, `--`), an `&` argument, a `&self` receiver, the start of `for (&x of q)`;
- **call nodes**: each call that the text writes with parentheses, each `new` and each `await`. Every other operation on a foreign value that can run TypeScript code is a call node too: a member access (also `?.`), indexing, an assignment to a member or an index, and a conversion to a Canoa value (section 4.10, point 4). Such an operation can run a getter, a setter or a `Proxy` trap, and that code can call a Canoa lambda (FFI5a, point 11; TYP9, point 4). Two hidden calls of VAL8 run code that the text does not show, so they are call nodes too; the third, an argument with a default that a call leaves out, stands inside a call node already (TYP9, point 4):
  - a use of a top-level binding, unless its initializer **runs no code**: it is built only from the literals of section 12.6, point 1, and `null`, with operators, array and tuple literals, and variants written with a leading dot (SYN5). Step 1 sees this form without name resolution: a name, a call and a record literal are not part of it. The first use of the binding runs its initializer (VAL8; `execution.md`, section 4.3). So a use of a binding declared `let todos: Todo[] = []` or `let filter: Filter = .All` ends no fact, and a use of a binding declared `let cache = Map<string, int>()`, or of a binding whose initializer holds a record literal, is a call node. The summary and the HIR show whether an initializer runs no code (section 13.1);
  - a record literal that leaves out a field with a default: the literal runs the hidden function of the default (SYN11, VAL12);

  The `m.get(k)` of a step `m.get(k)!` in the place of a write node is a lookup and not a call node: it runs no code of the program. (CD-types-86)
- **lambda nodes**: the point where a lambda is written;
- the entry node and the joins.

### 8.3 Where a fact starts

For each tracked path `p` with the set `S` before the node, these rules give the set after the node or on each edge (TYP9, point 1):

1. **Tests.**
   - `p != null` and `null != p`: true edge `S \ {null}`; false edge `S ∩ {null}`.
   - `p == null` and `null == p`: the reverse.
   - `p is .V`: true edge `S ∩ {V}`; false edge `S \ {V}`.
   - `p?.f != null`: on the true edge both `p` and `p.f` lose `null`; `p?.f == null` is the reverse for that edge. (CD-types-47)
   - Parentheses change nothing. `!` swaps the two edges. `&&` and `||` are test nodes in sequence, so `a && b` has the true facts of both on its true edge, and `a || b` has the false facts of both on its false edge.
   - Any other condition gives no fact.
2. **`??`.** For `p ?? b`: the edge where `b` is not evaluated has `S \ {null}`; the edge to `b` has `S ∩ {null}`. When `b` is `return`, `break`, `continue` or a call that cuts the graph (`p ?? trap("no user")`; section 14.2), only the first edge goes on: this is the early exit `p ?? return`.
3. **`match`.** For a subject path `p`, the edge to arm `i` has `(S \ C) ∩ cases(i)`. `cases(i)` is `{V}` for `.V` and `.V(...)`; `{null}` for `null`; every case except `null` for a literal, a record pattern and a tuple pattern; every case for `_` and a binding; and the union of the alternatives for `p | q`. `C` is the union of `cases(j)` over the earlier arms `j` that have no guard and whose pattern is total for its cases: `.V` or `.V(...)` with irrefutable parts (section 9.2), `null`, `_`, a binding, a record or tuple pattern with irrefutable parts, and `p | q` when each alternative is total. (CD-types-48)
4. **Assignment.** After `p = e`, the set of `p` is every case, except that it is every case but `null` when the type of `e` is not optional, not `{error}` and not `{foreign}`. This holds for every path `p` whose root can change (section 1.1: a `let`, an `&` parameter, `&self`, the variable of `for (&x of ...)`), and for a declaration `let x: T? = e` or `const x: T? = e` (TYP9, point 1). After `p ??= e`, the set is `S \ {null}` when the type of `e` is not optional and not `{foreign}`, else every case. A foreign value starts no fact, because at a `T?` position it can be `null` (TYP9, point 1; FFI5a, point 3).
5. **Start of a body.** A parameter and a top-level root start with every case. A local starts with every case at its declaration, and then rule 4 applies.

### 8.4 Where a fact ends

1. **A write.** Drop each `!` step of the written place: a write through `p!` changes the value inside `p` and never makes `p` `null`. (CD-types-74) Then cut the place at its first step that is not a field (an index, `get`, a call). When the result `q` is `p` or a prefix of `p`, the set of `p` becomes every case after the write node, except where rule 4 of section 8.3 gives a smaller set. A write to a place below `p` keeps the set of `p` (TYP3). The writes are those of TYP9, point 3: an assignment (also `op=`, `??=`, `++`, `--`), an `&` argument, a `&self` receiver, and the collection of `for (&x of ...)`.
2. **A lambda.** At a lambda node, the set of `p` becomes every case when the body of the lambda, or of a lambda inside it, holds a write of point 1 that reaches `p` (TYP9, point 3). This holds for a direct lambda and for a lambda value.
3. **A shared root.** When the root of `p` is a shared variable (VAL1), the set of `p` becomes every case after each call node of section 8.2 (TYP9, point 4; ASY2). A use of the root of `p` itself is not a call node for `p`: every fact of `p` starts at a use of that root (a test or an assignment), which has already run its initializer. The read of a `@property` member of a Canoa value (`xs.length`) is not a call. (CD-types-51) A member access on a foreign value (`el.width`) is a call node, because it can run a TypeScript getter (section 8.2; FFI5a, point 11). No fact of another function is read.
4. **The end of a scope.** A path whose root goes out of scope has no set.

### 8.5 Narrowing facts inside a lambda

A lambda body has its own nodes, entered at its lambda node (TYP9, point 5).

1. A path whose root is a read-only binding (section 1.1) of an enclosing body or of the module has, at the entry of the lambda, the set that it has at the lambda node. The read-only bindings are a `const` (local or top-level), a parameter without `&`, `self`, a name bound by a pattern outside a `let`, and a loop variable without `&`. Such a root never changes, so its set inside the lambda never grows beyond its set at the entry (TYP9, point 5).
2. A path whose root is a binding that can change (a `let`, local or top-level, an `&` parameter, `&self`, the variable of `for (&x of ...)`) of an enclosing body or of the module has every case at the entry of the lambda (TYP9, point 5).
3. Inside the lambda every path follows sections 8.3 and 8.4 from its set at the entry of the lambda (section 8.7, step 2). So a test inside the lambda also narrows a path whose root is a binding of an enclosing body that can change (TYP9, point 5).
4. No rule reads the body of another function (TYP9, point 6).

```canoa
export type Node = { name: string }

export fn show(first: Node?, xs: int[]) {
  let cur: Node? = first
  if (cur != null) {
    xs.forEach((v) => {
      cur = null
    })
    print(cur.name)          // error: optional-member; the lambda writes `cur`
  }
}
```

### 8.6 Joins and loops

The set of a path before a node is the union of its sets on the edges that reach the node: a fact holds when it holds on every path that reaches the point (TYP9, point 2). A branch that ends with `return`, `break`, `continue` or a call of a `never` function (`trap`, `process.exit`; section 14.2) has no edge to the end of its `if`, so it does not count. The end of a `match` joins the ends of its arms only. An arm that ends in one of these ways does not count (TYP9, point 2). The head of a loop has an edge from the entry of the loop and an edge from the end of the body and from each `continue` (TYP9, point 2). The two branches of an `#if` are two edges.

### 8.7 The algorithm and its time

The possible sets are the least solution of the rules of sections 8.3 to 8.6. A rule that reads the type of an expression (section 8.3, rule 4) reads it with the sets at its node. The **inferred types** are part of the solution: the type of each local binding without a written type, and the type of each lambda whose result type comes from its body (section 6.5). The checker computes the least solution with this algorithm, NARROW. It runs one time for each body that is not a lambda; the graphs of the lambdas of the body take part in the same run (section 14.1).

1. Build the control-flow graph of the body and of its lambdas (section 14), and find the tracked paths. Mark each node that is reachable in no configuration (section 11.4, point 1), and each node of the graph of a lambda whose lambda node is marked. This is a fact of the graph alone (section 14.1).
2. Give every edge the empty set for every path. Give the entry node the sets of section 8.3, rule 5. The edge from a lambda node to the entry of its lambda carries the sets of section 8.5, computed from the sets before the lambda node.
3. Put every node into a work list, in reverse post-order.
4. Take the first node `n` of the list. Its set before is the union over its incoming edges. Type the expressions of `n` with the narrowed types of these sets (sections 6 and 7). Compute the sets on its outgoing edges. An edge keeps the union of every set computed for it, so its set never shrinks. Put the target of each edge whose set grew into the list. A marked node is typed as if the set of each path held every case: each path has its declared type (section 8.1), and a `match` there has the full `cons` of its type (section 9.4). The sets on the edges out of a marked node stay empty, so a marked node changes no set at another node. A marked node reads no set, so the rules keep their form and the least solution stays the same. (TYP9, point 2)
5. When step 4 changes an inferred type, put every node that reads it into the list: each use of the binding, or the node that holds the lambda.
6. Repeat steps 4 and 5 until the list is empty.
7. Report the diagnostics of the last typing of each node.

So a statement that no path reaches gets `unreachable-code` and no other diagnostic of step 3 (section 11.4, point 4). A node that no path reaches inside a reachable statement is typed with the declared types and keeps its diagnostics: in `foo(trap("x"), p.name)` with `p: User?`, `p.name` gives `optional-member`.

Every rule has the form `S ↦ (S ∩ A) ∪ B`, and a larger set before a node gives larger types (more optional) and larger sets after it. So an inferred type changes only by becoming optional at some position, the list empties, and the result is the least solution, in any order of work. The diagnostics come only from that result.

Step 5 is needed. In this body the first typing of `y + 1` sees `y: int`. The back edge then makes `x` optional at `const y = x`, and `y` becomes an `int?`. The sets on the edges into `print(y + 1)` do not grow, because `x = 5` comes between, so only step 5 types `y + 1` again and reports `optional-operand`:

```canoa
fn show(v: int?) {
  print(v ?? 0)
}

export fn count(c: bool) {
  let x: int? = 1
  while (c) {
    const y = x
    x = 5
    show(x)
    print(y + 1)             // error: optional-operand
    x = null
  }
}
```

**Time.** A possible set has at most `k + 1` cases, where `k` is the number of variants (one for an optional that is not an enum), and it only grows. An implementation keeps the sets sparse: it processes a node again only when the set of a path that the node tests, writes or reads with a narrowed type has grown, or when an inferred type that it reads has changed. So each node is processed at most `1 + (k + 1) * r + c` times, where `r` is the number of tracked paths that the node uses and `c` is the number of positions that can become optional in the inferred types that it reads. A loop whose body writes no tracked path is processed one time, and the nodes of a lambda are processed in the same run as the nodes of its body, not again for each use. For the four hard inputs of TEST4, `k`, `r` and `c` are bounded, so NARROW is linear in the size of the body. The POC was quadratic in loops (`canoa-specs/survey/poc-impl-checker.md`, section 18.3).

### 8.8 Messages

A use that needs a narrowed type and does not have it gives `optional-member`, `optional-operand`, `optional-compare`, `payload-needs-narrowing` or `type-mismatch`. The diagnostic adds a note when a fact held at a test and ended before the use:

- a call node on a shared root (TYP9, point 4; section 8.2): "`current` can change in the call to `log`. Take a `const` first: `const user = current ?? return`". For a use of a top-level binding the note says "when `table` is first used, its initializer runs and can change `current`"; for a record literal, "the default of the field `<name>` runs here"; for an operation on a foreign value, "`current` can change in the read of `el.width`", "in the assignment to `el.textContent`" or "in the conversion of `raw`". The gate of step M5 has a `check` case for this kind: a fact of a top-level `let` that ends at the read of a foreign member (ROAD, step M5; TYP9, point 4);
- a payload field whose fact ends in the code that runs before the access (section 7.2, rule 4): "`shape` can change in the call to `renew`, which runs before this access. Put its value in a `const` first, and then test `shape` again." (a call that takes the place with `&`, or as the receiver of a `&self` method, is named the same way: `shape.clear`);
- a write: "The test on line 4 ends at the assignment on line 6.";
- a lambda: "A test of `cur` outside the lambda does not hold inside it, because `cur` can change. Test it inside the lambda, or take a `const` first."

```canoa
type User = { name: string }

let current: User? = null

export fn login(name: string) {
  current = { name }
}

fn log(text: string) {
  print(text)
}

export fn greet() {
  if (current != null) {
    log("hello")
    print(current.name)      // error: optional-member, with the note of TYP9
  }
}

export fn greetSafe() {
  const user = current ?? return
  log("hello")
  print(user.name)
}
```

## 9. `match` and patterns

### 9.1 Patterns and the types of their bindings

A pattern is checked against the **matched type** `T`: the type of the subject, of the value of a binding, of a parameter or of a loop element. For an optional `T` = `U?`, every pattern except `_`, a name and `null` matches the values that are not `null`, and its parts are checked against `U`.

| Pattern | Rule | Bindings |
| --- | --- | --- |
| `_` | any `T` | none |
| a name `x` | any `T` | `x` of type `T` |
| a literal | the literal is checked against `T` without its `?` | none |
| `null` | `T` is optional. On a type parameter that can be bound to an optional type, the error is `optional-of-type-parameter` in place of `pattern-type` (section 4.6, point 7) | none |
| `.V` | `T` is an enum or its optional with the variant `V` (section 3.8); any payload | none |
| `.V(p1, ..., pk)` | as `.V`, and `V` has exactly `k` payload fields (else `variant-args`); `pi` is checked against field `i` | those of `p1` to `pk` |
| `[p1, ..., pn]` | `T` is a tuple of `n` elements; `pi` is checked against element `i`; on an array it is the error `array-pattern` (SYN1: an array has no pattern) | those of `p1` to `pn` |
| `{ f, g: p }` | `T` is a record type with the fields `f` and `g` (else `unknown-field`); `{ f }` binds `f`; `{ g: p }` checks `p` against the field `g` | `f` with its field type, and those of `p` |
| `p \| q` | both are checked against `T`; both bind the same names with the same types, else `alternative-bindings` (SYN6) | those of `p` |
| `p if (c)` | `p` is checked against `T`; `c` is a condition that sees the bindings of `p` (SYN6) | those of `p` |

A pattern that cannot match `T` is the error `pattern-type`. A name that a pattern binds is a read-only view (TYP3, VAL4), except in a `let` (section 6.8). A payload field of type `void` is matched by `_` or by `.V` alone; a name there is `void-value` (section 4.11).

### 9.2 Irrefutable patterns

A pattern in `const` and `let`, in a parameter and in a `for` head is irrefutable: `_`, a name, or a tuple or record pattern whose parts are irrefutable, against a type that is not optional (SYN1). Another pattern there is the error `refutable-pattern`, whose message names `match`. (CD-types-53)

### 9.3 The form of `match`

`match (v) { p => e, p => { block } }` (SYN6). An expression arm ends with a comma, and a block arm takes none; a missing comma is an error of `grammar.md` ("The arm above needs a comma"). The subject is typed with no expected type; an array literal written as the subject is a tuple (SYN6); a foreign subject is `foreign-needs-type`. Each pattern is checked against the declared type of the subject (section 9.1). When the subject is a tracked path, each arm narrows it (section 8.3, rule 3).

### 9.4 Exhaustiveness

A `match` is **exhaustive** when every value that the subject can hold matches the pattern of an arm that has no guard (SYN6). The checker decides it with the usefulness algorithm on pattern matrices (Maranget, "Warnings for pattern matching", 2007). This replaces the column-by-column check of the POC, which accepted `.Both(true, true)` and `.Both(false, false)` as complete (`canoa-specs/survey/poc-impl-checker.md`).

**Constructors.** Each type gives the constructors of its values:

| Type | Constructors | Arity and part types |
| --- | --- | --- |
| `bool` | `true`, `false`, in this order | 0 |
| an enum `E` | its variants, in declaration order | the payload fields, in order |
| `E?` for an enum `E` | the variants of `E`, then `null` | as for `E`; `null`: 0 |
| `U?` for another `U` | `some`, then `null` | `some`: 1, of type `U`; `null`: 0 |
| a tuple, a record | one constructor | the elements, or the fields in declaration order; a record pattern gives `_` for each field that it does not name |
| any other type | its literals: an infinite set | 0 |

Only `bool`, enums, optionals, tuples and records have a finite set of constructors; a column of another type is complete only with `_` or a name. (CD-types-54) A pattern is a constructor pattern in this way: a literal is a constructor of arity 0; `.V` is `.V(_, ..., _)`; on `E?`, `.V(...)` is the constructor `V` itself; on another `U?`, a pattern that is not `_`, a name or `null` is `some` of that pattern.

`cons(k)` is the set of constructors of column `k`: the constructors of its type. When the subject is a tracked path, `cons` of the column of the subject holds only the cases of its possible set at the `match` (section 8.1): for an enum or `E?`, the variants and `null` that are in the set; for another `U?`, `some` when `value` is in the set and `null` when `null` is in the set. A case that a test has excluded needs no arm. (CD-types-55) At a node that no path reaches (section 8.7, step 1), `cons` of the column of the subject holds every constructor of its type.

**Patterns with an error.** A pattern with an error is a constructor that is in no `cons`, so it matches no value. `unreachable-arm` never names an arm or an alternative that holds one (section 9.5; lead decision L10). A `match` that holds a pattern with an error, in any arm and at any depth, gives no `non-exhaustive` (lead decision L12). So one mistake gives one diagnostic (section 2.2): `match (b) { 5 => 0, true => 1, false => 2 }` on a `bool` gives only `pattern-type`. On the `Shape` of section 3.8, the arm `.Circle(r, x)` gives only `variant-args`, and the typo `.Circel(r)` gives only `unknown-variant`. In both cases the `match` does not also report `.Circle` as not handled. The pattern `null` of section 4.6, point 7 is a pattern with an error.

**Usefulness.** A row is a list of patterns; a matrix `P` is a list of rows with `n` columns. `U(P, q)` is true when a value matches the row `q` and no row of `P`:

1. If `n` is 0: `U(P, q)` is true when `P` has no row.
2. If `q1` is `r | s`: `U(P, q)` is `U(P, (r, q2, ..., qn))` or `U(P, (s, q2, ..., qn))`.
3. If `q1` is a constructor pattern `c(r1, ..., ra)`: when `c` is not in `cons(1)`, `U(P, q)` is false; otherwise it is `U(S(c, P), (r1, ..., ra, q2, ..., qn))`.
4. If `q1` is `_` or a name: let `Σ` be the constructors at the head of column 1 of `P`, with the alternatives expanded. When `cons(1)` is finite and `Σ` holds all of `cons(1)`, `U(P, q)` is true when `U(S(c, P), (_ × arity(c), q2, ..., qn))` is true for some `c` in `cons(1)`. Otherwise `U(P, q)` is `U(D(P), (q2, ..., qn))`.

`S(c, P)` keeps the rows of `P` that can start with `c`: a row `(c(r1, ..., ra), p2, ..., pn)` gives `(r1, ..., ra, p2, ..., pn)`; a row that starts with another constructor gives nothing; a row that starts with `_` or a name gives `(_ × arity(c), p2, ..., pn)`; a row that starts with `r | s` gives the rows of `(r, p2, ...)` and `(s, p2, ...)`. `D(P)` keeps the rows that start with `_` or a name, without their first pattern, with the alternatives expanded. The columns of `S(c, P)` and `D(P)` have the part types of the table; only the column of the subject has a restricted `cons`.

**The check.** Let `P` be the patterns of the arms that have no guard, as rows of one column. The `match` is exhaustive when `U(P, (_))` is false. Otherwise it is the error `non-exhaustive`, which names the values that no arm covers, unless the `match` holds a pattern with an error (above). The **witnesses** are the list `W(P, 1)`, where `W(P, n)` gives rows of patterns that match no row of `P`:

1. If `n` is 0: `[()]` when `P` has no row, else the empty list.
2. Let `Σ` be as in rule 4 of usefulness. When `cons(1)` is finite and `Σ` holds all of `cons(1)`: for each `c` in `cons(1)`, in the order of the table, take each row of `W(S(c, P), arity(c) + n - 1)` and rebuild its first `arity(c)` patterns as `c(...)`. The result is all these rows, in order.
3. Otherwise let `ws` be `W(D(P), n - 1)`. When `ws` is empty, the result is empty. When `Σ` is empty or `cons(1)` is infinite, the result is `(_, w)` for each `w` in `ws`. Otherwise it is `(c(_, ..., _), w)` for each `c` of `cons(1)` that is not in `Σ`, in the order of the table, and for each `w` in `ws`.

A witness is written as a pattern: `.V` when all its parts are `_`, else `.V(p1, ..., pa)`; `[p1, ..., pn]` for a tuple; `{ f: p }` for a record, with the fields whose pattern is not `_`, or `_` when all are `_`; `some(p)` as `p`, and `some(_)` as "a value that is not `null`"; `null`, `true`, `false` and `_` as themselves. The message names the first three witnesses and adds "and more" when there are more; an implementation stops `W` at the fourth witness. When there are at most three witnesses, the fix adds one arm for each witness with the body `trap("not handled")`, after the last arm, with `_` for `some(_)`. When there are more, the fix adds one arm `_ => trap("not handled")`. The fix is not marked safe. (CD-types-56)

The algorithm is exponential only for patterns that are rare in practice; it does not depend on the hard inputs of TEST4.

```canoa
export enum Pair { Both(a: bool, b: bool) }

export fn describe(p: Pair): string {
  return match (p) {            // error: non-exhaustive: `.Both(true, false)` and `.Both(false, true)`
    .Both(true, true) => "both",
    .Both(false, false) => "none",
  }
}
```

### 9.5 Unreachable arms

Arm `i` is reachable when `U(P, (pi))` is true, where `P` holds the patterns of the arms before `i` that have no guard. An unreachable arm is the error `unreachable-arm`, "This arm is never reached: the arms above cover `.Circle`.", with a safe fix that removes the arm. The alternative `r_j` of a reachable arm `r_1 | ... | r_m` is useful when `U(P', (r_j))` is true, where `P'` is `P` with the rows `(r_1)` to `(r_(j-1))` added. An alternative that is not useful is the same error on that alternative, and the fix removes the alternative. An arm with a guard never makes a later arm unreachable. With the possible set of section 9.4, an arm for an excluded case is unreachable. (TEST2) `unreachable-arm` never names an arm or an alternative that holds a pattern with an error, such as the `null` pattern of section 4.6, point 7 (section 9.4).

### 9.6 `match` as a value and as a statement

A `match` that is not an expression statement is a value (SYN6). Each expression arm is checked against the expected type; without one, the type is the `join` of the expression arms (section 5.3). A block arm must leave: its end is not reachable (it ends with `return`, `break`, `continue`, or a call of a `never` function such as `trap`; section 14.2); otherwise it is the error `arm-must-leave` (SYN6).

A `match` that is an expression statement drops the values of its arms. Each expression arm must then be legal as a statement (section 11.6): `.B => total + 1` is the error `dropped-value`, and `.B => log("b")`, `.B => await save()` and `.B => { count++ }` are legal. `count++` is a statement, so `.B => count++` is the row `ts-pre-increment` of SYN14, which the parser reports (`grammar.md`, section 9.4). (CD-types-58)

## 10. Generics and capabilities

### 10.1 Generic declarations

`fn first<T>(xs: T[]): T?`, `type Box<T> = { value: T }`, `enum Tree<T> { ... }` and `impl Box<T> { ... }` declare type parameters (TYP7). An `impl` writes the type parameters of its type as plain names, in the order of the declaration, and takes no constraint; the constrained `impl` of the prelude dialect is not user syntax (`prelude-and-std.md`, section 2.2, point 6). Inside the `impl`, each type parameter has the constraints that the declaration of the type gives it: with `type Ranked<T extends Comparable> = { items: T[] }`, the functions of `impl Ranked<T>` may write `a < b` on values of `T`. A different name or order than the declaration is the error `impl-type-parameters`. (CD-types-59)

A constraint is one capability or several joined with `&`: `<T extends Comparable>`, `<T extends Comparable & Display>`. A type meets a joined constraint when it has each capability (TYP7). The constraints of user code are the five capabilities; `AnyNumber`, `AnyWhole` and `Joinable` exist only in declaration files (`prelude-and-std.md`, CD-prelude-3). A user `interface` with `impl Interface for Type` is **[next]** (TYP7).

A generic function may call itself, directly or through other functions, with its own type parameters or with types that name none of them. A call that comes back to its function with larger type arguments each time (`fn deep<T>(x: T, n: int)` that calls `deep([x], n - 1)`) needs a list of types with no end, and is the error `growing-type-arguments`, at the call. (CD-types-80)

### 10.2 Capabilities

There are five capabilities: `Equatable`, `Hashable`, `Comparable`, `Display`, `Json`. `Hashable` implies `Equatable`, and `Comparable` implies `Equatable`. The table of TYP7 derives them, and nothing else does (TYP7):

| Type | `Equatable` | `Hashable` | `Comparable` | `Display` | `Json` |
| --- | --- | --- | --- | --- | --- |
| `bool` | yes | yes | yes (`false` first) | yes | yes |
| `int`, the whole-number types | yes | yes | yes | yes | yes |
| `float`, `f32` | yes (VAL10) | no | yes (VAL10) | yes | yes |
| `char` | yes | yes | yes (scalar value) | yes | yes |
| `string` | yes (STR5) | yes | yes (STR5) | yes | yes |
| `Bytes` | yes | no | no | no | yes (Base64) |
| an enum without payload | yes | yes | yes (declaration order) | yes | yes |
| an enum with payload | if all payloads | no | if all payloads (variant order, then the payload fields in order) | if all payloads | if all payloads |
| a record, a tuple | if all parts | no | if all parts (in order) | if all parts | if all parts |
| `T?` | if `T` | no | no | if `T` | if `T` |
| `T[]` | if `T` | no | if `T` (element by element, then the shorter first) | if `T` | if `T` |
| `Set<T>`, `Map<K, V>` | yes, if `V` (the same entries, order ignored) | no | no | if the parts | if the parts |
| `Error` | yes | no | no | yes | yes |
| `Headers` | yes | no | no | yes | yes (an object) |
| `TextWriter`, `Range` | no | no | no | no | no |
| a function, `Task`, a foreign type | no | no | no | no | no |

The checker reads the table with these rules:

1. A type parameter has the capabilities of its constraints and the capabilities that they imply. A type parameter of a `fn` or an `impl` whose head (the text before its body) holds an `ErrorNode` of the parser, for example a `where` clause (`grammar.md`, CD-grammar-52) or `impl-for` (`grammar.md`, section 5.4, rule 7), has every capability, as `{error}` has. So one mistake gives one diagnostic (section 2.2), and the body reports no missing capability for it (lead decision L9).
2. `{error}` has every capability; `{foreign}` has none.
3. A part of type `void` (in `Result<void, E>`) counts as a part with every capability except `Json` (STD3). So `json.encode` and `json.decode` of a `Result<void, E>` are the error `constraint-not-met`, which names the part (rule 5). A wire form of `void` is **[next]** (STD3).
4. A type that holds itself (`type Node = { value: int, next: Node? }`) has a capability when the table gives it under the assumption that the type has it: the greatest solution. So `Node` is `Equatable`. (CD-types-61)
5. When a type lacks a capability, the checker names the first part that lacks it, in the order of the fields, the variants and their payload fields, the elements (TYP7, STD3, STR7): "`Button` has no `==`: its field `onClick` is a function." When the first part that lacks the capability is a type parameter, the message says so: "`T` has no `==`: it is a type parameter without `Equatable`.", "`T[]` has no order: its element `T` is a type parameter without `Comparable`.", "`Box<T>` has no text: its field `value` has the type `T`, a type parameter without `Display`." (R5-010)
6. A record or an enum that has no finite value is not `Json`, also when rule 4 would give it `Json` (TYP7, STD3; lead decision L12). A type has a **finite value** by the least solution of these rules: a record or a tuple has one when each of its parts has one; an enum with payload has one when one of its variants has one in each payload field; every other type has one (an optional holds `null`, and a collection can be empty). This is the definition of STD3 made exact: a record that needs the type again, or an enum whose every variant needs it again, with no optional, array or `Map` in between, has no finite value. So `type Loop = { next: Loop }` is not `Json`, and `enum List { Cons(head: int, tail: List), Nil }` is `Json`, because `.Nil` is a finite value. The table gives `Json` to a type only when its parts have it, so a type that holds such a record or enum at any depth is not `Json` either: `Loop[]` and `Loop?` are not `Json`. No JSON text holds a value of a type with no finite value, and its reader could build no plain value after an error (`../toolchain/ir.md`, section 8.3.4). So `json.decode`, `request.json<T>()`, `response.json<T>()` and a type argument for `T extends Json` give the error of a missing capability, `constraint-not-met` (section 10.3, point 1), and no target emits a codec for the type (STD3). When the type argument is or holds a record or an enum with no finite value, the message names the first one, the type argument itself first and then its parts in the order of rule 5: "`Loop` has no finite value, so it is not `Json`."
7. `never` has every capability except `Json`, because no value of it exists (section 4.11). So `never[]` has `==`, an order and text: two such arrays are empty and equal. `Set<never>` and `Map<never, V>` are legal types that never hold an entry. A `never` operand of `<` has no order of its own and stays the error `operator-types`. (CD-types-83)

### 10.3 Constraints at a use

1. **At a call or a type expression.** Each type argument has every capability of the constraints of its type parameter, else it is the error `constraint-not-met`, which names the capability and the part (rules 5 and 6 above). A prelude declaration may give its own message for a constraint (`prelude-and-std.md`; for example `int(x)` of a `float`, NUM6). In a build unit that has the Rust target, a type argument that meets a constraint that holds `Json` is still the error `json-type-argument` when it is `i64` or `Bytes`, or when it is built from one of them with arrays, `Set`, `Map`, tuples, optionals, inline record types and the type arguments of named types, at any depth (`i64[]`, `Map<string, Bytes>`, `i64?`, `{ id: i64 }`, `Box<i64>`). In a build unit that has the Swift target, the same holds for `Bytes`. Both rules come from TYP7: `int` and `i64` are one Rust type, and `u8[]` and `Bytes` are one Rust type and one Swift type, so a generic codec cannot tell them apart (`../targets/rust.md`, section 6.4). The message is "`<type>` cannot be a `Json` type argument on target `<target>`; use a record field.", where `<type>` is the type argument and `<target>` is `rust` when the build unit has the Rust target, else `swift`. A field of a named record and a payload field are not type arguments. So their declared types may hold `i64` or `Bytes` at any depth: `ids: i64[]` and `b: Box<i64>` are legal fields (TYP7; `../toolchain/ir.md`, section 8.4, rule 5). A type argument that a declared type writes is checked as in any type expression. With `type Envelope<T extends Json> = { data: T }`, the field `e: Envelope<i64>` is the error `json-type-argument`, because the functions of `impl Envelope<T>` reach `T` through the bound. A named type that holds them only in its own fields, such as `type Batch = { ids: i64[] }`, is a legal type argument. Its own codec writes each field with the codec of the field type (R5-011).
2. **In a generic body.** An operation on a value of a type parameter `T` needs the capability: `==` and `!=` need `Equatable`, `<` and the other order operators `Comparable`, a template hole and `string(x)` `Display`, `json.encode` and `json.decode` `Json`, a key of a `Map` or an element of a `Set` `Hashable`. A call that binds a type parameter of the callee to `T` needs that the constraints of `T` imply those of the callee. A missing capability of an operator or a template hole is the error of that operation (`not-equatable`, `not-comparable`, `not-display`; sections 5.2 and 6.6). A missing capability of a call or a type argument (`string(x)`, `json.encode`, `json.decode`, a key of a `Map`, an element of a `Set`) is `constraint-not-met` (point 1). In both cases a fix exists when the first part that lacks the capability (section 10.2, rule 5) is a type parameter `T` of the enclosing declaration, also inside another type (`xs == ys` with `xs: T[]`). The fix adds the capability to the declaration of `T`: `<T extends Comparable>`, or `& Comparable` after its constraint. For a type parameter of an `impl`, that declaration is the declaration of the type, because an `impl` writes its type parameters as plain names and takes no constraint (section 10.1). In `impl Ranked<T>`, the fix writes `type Ranked<T extends Comparable>`. The fix is not safe, because a call or a type argument that passes a type without the capability then becomes an error (R5-010).

```canoa
export fn sortedText<T extends Comparable & Display>(xs: T[]): string {
  return xs.toSorted().map((x) => string(x)).join(", ")
}
```

### 10.4 Type parameters written `T?`

For each generic declaration `d`, step 2 computes the set `Q(d)` of its type parameters that count as written `T?` (TYP4):

1. A type parameter `T` is in `Q(d)` when the signature of `d`, after the replacement of aliases, holds `T?` at any depth: in a parameter type or the result type of a function (`T?`, `T?[]`, `Map<string, T?>`, `(x: T?) => void`), in a field type of a record, in a payload field type of an enum. With `type Maybe<X> = X?`, the type `Maybe<T>` holds `T?`.
2. `T` is in `Q(d)` also when the signature of `d` passes `T` as the type argument of a generic type whose type parameter at that position is in its own `Q`. Step 2 repeats rule 2 until nothing changes. (TYP4)
3. The members of `Array`, `Map` and `Set` that section 4.6, point 4 names are covered by neither rule for a type parameter written `T?`, at a use or in a generic body (TYP4): they return one `null`. In a generic body, section 4.6, point 6 covers them.

A type parameter of `d` **can be bound to an optional type** when it is outside `Q(d)` and has neither the capability `Hashable` nor the capability `Comparable` (section 10.2, rule 1; TYP4). No optional type has these capabilities (TYP7). So a type parameter with `T extends Comparable & Display` cannot be bound to an optional type.

At a use, a type argument for a type parameter of `Q(d)` that is an optional type is the error `optional-type-argument`, which names the `T?` (TYP4). In a generic body, a type argument, written or inferred, for a type parameter of `Q(d)` that is a type parameter `U` of the enclosing declaration that can be bound to an optional type is the same error. The fix writes `U?` in the signature of the enclosing declaration (TYP4). In the body of `d`, `T?` written for a type parameter that can be bound to an optional type is the error `optional-of-type-parameter` (TYP4). Generated code treats every type parameter as an optional type (TYP4, ERR4).

### 10.5 What TYP13 needs from the checker

Generic code is compiled with hidden parameters in TypeScript and Kotlin and with bounds in Rust (TYP13). Step 3 gives lowering exactly this:

1. For each call of a generic function, the type arguments after inference (section 6.4). Lowering passes the derived functions that the declared constraints name, and the copy function when the facts ask for it.
2. For each generic function, its declared constraints, and whether it is `public` or an `extern fn`. Such a function always takes the copy function of every type parameter (TYP13).
3. For each use of a generic function as a value, the use and its type arguments (section 10.6). Lowering writes the adapter there (TYP13).
4. The local facts of section 16 that decide which type parameters need the copy function (MOD7).

**Functions over a type parameter on Rust.** On Rust a function that takes a `T` has another type inside the generic declaration than outside it. The output converts it, except in two uses that `../targets/rust.md`, section 4.1 defines: a place that `&` lends, and a named generic type with such a function in its type arguments. Each is the error `rust-generic-function`, at the smallest value that needs the conversion, when the configuration set of the code holds a Rust configuration (`interop.md`, section 7.3). (CD-rust-28)

The checker gives no type at run time, and no type parameter has a test of its type (TYP13). The Kotlin list factory needs only point 1 (TYP13).

By section 4.6, point 6, no expression of a generic body whose value is used has the type `U?` of a type parameter that can be bound to an optional type. So no target prints a flatten in generic code in 0.1 (TYP4).

By section 4.6, point 7, no generic body tests a value of a type parameter that can be bound to an optional type for `null`. On a type parameter that cannot be bound to an optional type, a test with `==` or `!=` and `??=` are `never-null` (sections 6.6 and 7.4), the pattern `null` is `pattern-type`, and lowering writes a redundant `??` or `!` as its operand (section 15). TypeScript passes the default of a parameter whose type is a type parameter at the call (TGT2, `null` rule 4). So in 0.1 no target prints a test of `null` on a value of a type parameter, except the writer of a derived JSON codec: it writes a field whose type is a type parameter only when its value is not `null` (STD3). No type parameter gets a bound, a hidden parameter or a type test for it (TYP4, TYP13, STD3).

### 10.6 A named function used as a value

A named function, a static function or a function of the prelude written without a call is a function value of its function type (section 3.7). A generic one takes its type arguments from the expected function type: the checker collects tight candidates from the function type and the expected type (section 6.4, step 4) and binds every type parameter; then it checks the constraints. With no expected function type, or with a type parameter left unbound, it is the error `generic-value-no-type`: "Write the type: `const f: (x: int) => int = identity`." A type argument list cannot be written without a call (SYN1). A prelude name with two declarations (`prelude-and-std.md`, section 2.2, point 7) used as a value takes the declaration whose number of parameters equals the number of parameters of the expected function type; with no expected function type, or with no such declaration, it is the error `generic-value-no-type`. (CD-types-63)

A method without a call is `method-without-call` (section 3.7), and a function with an `&` parameter is `amp-function-value` (section 4.8).

## 11. Functions

### 11.1 Parameters

The forms of a parameter are (SYN1, SYN11, VAL6):

| Form | Meaning |
| --- | --- |
| `name: T` | a read-only parameter (VAL5) |
| `&name: T` | the call changes the caller's place (VAL6) |
| `name?: T` | `name: T? = null` (SYN11) |
| `name: T = value` | a parameter with a default |
| `...name: T[]` | a rest parameter; not in an `extern fn` (rule 6) |
| `{ a, b }: T`, `[a, b]: T`, `_: T` | an irrefutable pattern (section 9.2); `_` binds nothing; not in a `public` function or an `extern fn` (rule 6) |
| `self`, `&self` | the receiver of a method (section 12.3) |

1. Every parameter of a `fn` writes its type (TYP8); a parameter without one is the error `missing-parameter-type`.
2. A parameter without a default cannot follow a parameter with one, except the rest parameter (SYN11): the error `default-order`.
3. A rest parameter is the last parameter, has an array type, and has no default and no `&`; else it is the error `rest-parameter`. (CD-types-64)
4. A default value is checked against the type of its parameter. It has no `await` (`default-await`) and names no parameter (`default-names-parameter`) (SYN11). Its names resolve in the module of the function, with the type parameters of the function in scope, because it is a hidden function of that module (SYN11). (CD-types-65) It runs at each call that leaves the argument out (VAL12, point 5).
5. `self` and `&self` stand only as the first parameter of a function of an `impl` (SYN12). Anywhere else they are the error `self-position`. (CD-types-79)
6. A parameter of a `public` function, a function of the `impl` of a `public` type included, and a parameter of an `extern fn` are names (SYN1). A pattern there, `_` included, is the error `public-pattern-parameter` or `extern-pattern-parameter` of step 2 (`interop.md`, sections 10.1 and 3.8). An `extern fn` has no rest parameter either: `extern-rest-parameter` (`interop.md`, section 3.8, point 7). When both pattern rules apply to one parameter, the step reports only `extern-pattern-parameter` (`diagnostics.md`, section 3, rule 9) (R5-012).

```canoa
export type Options = { indent: int = 2, sorted?: bool }

export fn render(text: string, options: Options = {}, ...tags: string[]): string {
  return `${text} ${options.indent} ${tags.join(",")}`
}
```

### 11.2 The result type

1. A `fn` writes its result type; no result type means `void` (TYP8). A `fn` with no written result type whose body holds `return e` with a value (outside a lambda) is the error `missing-result-type`, and the fix inserts the type of `e` (TYP8). The check reads only syntax.
2. `async fn load(id: int): User` writes the awaited type (ASY1).
3. `fn f(): R => expr` is the parser error `fn-expression-body`, not a row of SYN14 (SYN15; `grammar.md`, section 5.4, rule 5). An `export` or `public` top-level `const` whose initializer is a lambda is the error `exported-lambda`, with a written type or without one, because an exported function is written with `fn` (SYN4). The message shows the `fn` form. Step 1 finds it from the tree (`../toolchain/architecture.md`, section 7.1).
4. Two functions with one name in one scope are `duplicate-name`: there are no overloads (SYN15).

### 11.3 `return`

1. In a function with the result type `R` that is not `void` or `never`, `return e` checks `e` against `R`, and `return` without a value is the error `missing-return-value`.
2. In a function whose result type is written `void`, or in a lambda whose result type is `void`, `return e` with a value is the error `return-value-in-void`. In a `fn` that writes no result type it is `missing-result-type` (section 11.2).
3. In a function with the result type `never`, `return` is the error `return-in-never`.
4. In a `test` block, `return` without a value ends the test (`execution.md`, section 8.1).

### 11.4 Every path returns, and reachable code

The checker uses the control-flow graph of the body (section 14).

1. **Reachable.** A node is reachable when a path from the entry node reaches it. No path leaves a `return`, a `break`, a `continue`, or a call of a named function whose declared result type is `never` (`trap`, `process.exit`) by its normal edge (section 14.2). No path takes the false edge of `while (true)`: the literal `true` is the one constant condition. (CD-types-66) No path goes past a `match` when its last arm fails (section 14.2). With `#if`, each edge into a branch holds the configuration set of the branch; a node is reachable in a configuration when a path whose edges all hold that configuration reaches it, and a node is reachable when it is reachable in one configuration of the body.
2. **Every path returns.** When the result type of a `fn`, of a function of an `impl` or of a lambda with a block body is not `void`, the end of its body must not be reachable. Otherwise it is the error `missing-return`: "`find` must return a `User` on every path, and the end of the body is reached." The graph knows `?? return`, `?? break` and `?? continue`, so a body that leaves by them is correct (the POC missed `?? break`). For an `async` function the awaited type counts. A body that ends with a `match` whose arms all leave has no reachable end. So `export fn main(): int` in `tour.md`, sections 12 and 19.3, and in `prelude-and-std.md`, section 19.5, is legal.
3. **`never`.** A function with the result type `never` has no reachable end and no `return` (`never-returns`).
4. **Unreachable code.** A statement that is reachable in no configuration is the error `unreachable-code`, one error for each run of such statements, with a safe fix that removes them. The fix is not safe when a name outside the run is the name of a `const` or `let` inside it: `return n; let n = 0` needs the declaration at another place. It is also not safe when the run holds a form that has its own error and no meaning, such as a `fn` inside a function (`local-fn`): TypeScript lifts it, so the code before it can call it. (TEST2) No diagnostic of step 3 other than `unreachable-code` has its primary span inside a statement that is reachable in no configuration. The file has an error, so such a statement is never printed. Its nodes are typed with the declared types (section 8.7, steps 1 and 4). So a statement after a `return`, or after a `match` whose arms all leave, gives only `unreachable-code`, also when it reads a value that a test narrowed before. A node that no path reaches inside a reachable statement keeps its diagnostics: in `foo(trap("x"), p.name)` with `p: User?`, the read `p.name` gives `optional-member`. The TypeScript and Kotlin printers keep that read (`../toolchain/ir.md`, section 11.4, row 21), and `tsc` and `kotlinc` reject it.
5. **A broken `match`.** A `match` is broken when it has the error `non-exhaustive`, or when it holds a pattern with an error (section 9.4). Like every `match`, it has no edge past its last arm (section 14.2). So the flow and the facts after it assume that its arms cover every value. The body whose graph holds it (section 14.1) gets none of these diagnostics:
   - `missing-return`, `unreachable-code` and `never-returns`, as a body that holds an `ErrorNode` or a `TsForm` (`grammar.md`, section 9.1, rule 4; CD-grammar-36);
   - `dead-change` (`values-and-ownership.md`, section 8.8), because the read of a change can stand after the `match`;
   - `never-null`, `redundant-null-check` and `unreachable-arm` at a node that a path from the end of one of its arms reaches, because the facts there leave out the values that no arm covers (sections 6.6, 9.5 and 15).

   So `return 0` after a `match` that misses a variant gives only `non-exhaustive`, and `canoa fix` deletes no code through the safe fix of `unreachable-code` or of `unreachable-arm`. A statement after a broken `match` whose arms all leave gets no diagnostic of step 3 (point 4). A lambda is a body of its own: a broken `match` inside a lambda changes nothing for the body around the lambda. (SYN6)

```canoa
export type User = { id: int, name: string }

export fn findName(users: User[], id: int): string {
  for (const u of users) {
    if (u.id == id) {
      return u.name
    }
  }
}                                // error: missing-return
```

**Tests.** `tests/check/` (TEST2) has these cases:

- a `fn` with a result type that ends with an exhaustive `match` whose arms all return gives no diagnostic;
- after that `match`, `print(p.name)` and `if (p == null) { }`, where `p: User?` was narrowed to `User` before the `match`, give one `unreachable-code` for the run and nothing else;
- the same `match` with one arm removed and `return 0` after it gives only `non-exhaustive`; so does `return p.name.length` after it;
- with `let total = 0` and `total = 5` before that broken `match`, and `return total` after it, the body gives only `non-exhaustive`;
- `match (s) { .Circle(r) => { print(r) } }` followed by a `match (s)` with an arm for each variant of `Shape` gives only `non-exhaustive`;
- a broken `match` inside a lambda, in a `fn` with a result type and no `return`, gives `non-exhaustive` and `missing-return`;
- a statement after a `return` that holds a lambda whose body reads `p.name`, for a `p: User?` narrowed before the `return`, gives only `unreachable-code`;
- `foo(trap("x"), p.name)` with `fn foo(a: int, b: string)` and `p: User?` gives only `optional-member`;
- `let p: User? = find(1)`, then `if (p == null) { return 0; p = find(2) }`, then `return p.name.length` gives only `unreachable-code`, at `p = find(2)`;
- a fact that holds at the end of every arm that completes holds after the `match`.

### 11.5 `async`, `await` and `spawn`

1. A call of an `async` function, method or function value, `Task.all` included, stands only as the operand of `await` or of `spawn` (ASY1). Parentheses change nothing: around the call for this rule, and around the operand of `await` and `spawn` for the checks of `execution.md`, sections 7.1 and 7.3. A call in any other place, for example a statement, an argument, a default value, the operand of `try` or a receiver, is the own row `ts-floating-call` (CN2701) of `typescript-forms.md`, section 10: "An async call needs `await`, or `spawn` to run it with no wait." When the call is the receiver of `.then`, `.catch` or `.finally`, the row `ts-then` (CN2703) stands in its place, so the form gives one diagnostic. Both rows give the call the error type (`typescript-forms.md`, section 2.4, point 7).
2. An `await` belongs to its nearest enclosing function, lambda or `test` block (section 6.5, point 7). It stands only where that is an `async fn`, an `async` lambda or a `test` block (MOD4, ASY1). So an `await` in a lambda that is not `async` stands outside these places, also when the lambda is inside an `async fn`. Any other `await` is the own row `ts-await-sync` (CN2702). An `await` in the default value of a parameter (section 11.1, point 4) or of a field (section 4.4, point 3) is `default-await` (CN2604), and not `ts-await-sync`.
3. The types of `await` and `spawn` are in section 6.3. `spawn` of anything but an `async` call is an error of `execution.md`, section 7.3; `spawn` in a top-level initializer is an error of `execution.md`, section 4.5.
4. `Task.all(tasks)` is an `async` static function of the prelude of type `async (tasks: Task<T>[]) => T[]` (ASY1; `prelude-and-std.md`, section 13). So `await Task.all(tasks)` gives a `T[]`.
5. For narrowing, an `await` is a call that may change every shared variable (ASY2; section 8.4).

### 11.6 Statements that drop a value

An expression statement is legal when its expression is a call (of a function, a method, a function value, a `construct`, a foreign value; also `new` on a foreign value), `await e`, `spawn e` or `try e` (SYN16). An assignment, `++` and `--` are statements of their own (section 7).

1. Any other expression statement is the error `dropped-value`: "This line computes a value and drops it." When the line starts with `+`, `-`, `(` or `[`, the message adds "To continue the line above, end that line with the operator" (SYN2).
2. A call, `await` or `try` statement whose value is a `Result`, and a `spawn` statement whose task gives a `Result`, is the error `dropped-result` (SYN16, ERR1; `execution.md`, section 6.4). For a call, `await` or `try` statement the message is "`json.decode` can fail and its result is dropped. Write `try json.decode(...)`, handle it with `match`, or drop it on purpose: `_ = json.decode(...)`.", and its three fixes write `try`, a `match` and `_ =`. For `spawn` the message is "The task of `<call>` can fail, and nobody awaits it. Await the task, or drop it on purpose: `_ = spawn <call>`.", and the one fix writes `_ =`. In an arm of a `match` statement, the message and the fix write a block: `{ _ = <call> }`.
3. Any other value of a call statement is dropped with no diagnostic. `_ = e` drops any value on purpose (SYN16).

```canoa
import * as json from "std:json"

export type Config = { port: int }

export fn load(text: string): Result<Config, json.JsonError> {
  json.decode<Config>(text)        // error: dropped-result
  const config = try json.decode<Config>(text)
  return .Ok(config)
}
```

### 11.7 Conditions

The condition of `if`, `while`, `? :` and a guard, and each operand of `!`, `&&` and `||`, is a `bool` or a foreign value; nothing converts to `bool` (SYN17, FFI5a). Section 6.6 gives the error `not-bool` and its fixes.

### 11.8 `try` and `Result`

`try e` unwraps `.Ok` or returns the `.Err` from the nearest enclosing function or lambda, which returns a `Result` (ERR1). `try` binds like `await`: `try await f()`. Section 6.3 gives its type; `execution.md`, section 6.1, gives its steps and errors: `try-outside-result` (a function that does not return `Result`), `try-error-type` (two error types that do not fit; the fix inserts `.mapErr((e) => e)`), and `try-on-optional` (the message names `?? return`). The conversion of a `Display` error to `Error` is rule 6 of section 5.1. `opt ?? return x`, `?? break` and `?? continue` are the forms for an optional (ERR1).

## 12. Declarations

### 12.1 Functions

`fn name<T>(params): R { ... }`, `async fn`, with `export` or `public` in front (MOD2). The parameters follow section 11.1 and the result section 11.2. A function body is a block. A program's `export fn main` has the forms of `execution.md`, section 3.2. A statement at the top level is the error `top-level-statement`: "A module holds declarations. Put this code in `export fn main()`." The fix moves the statements into `main` when the module has none (MOD3; `execution.md`, section 3.1).

### 12.2 Records, enums and aliases

Sections 4.4, 4.5 and 4.9.

### 12.3 `impl`

1. `impl T { ... }` and `impl Box<T> { ... }` stand in the module that declares the record or enum `T` (SYN12). An `impl` of a type of another module, of a built-in or prelude type, of a prelude name space (`Math`, `Array`), or of an `extern type` is the error `impl-foreign-type`, and the fix writes a plain function. An `impl` that names an alias is the error `impl-on-alias`, which names the declared type. (CD-types-68)
2. A module may hold several `impl` blocks for one type. All their functions are members of the type, and all member names are unique, except two functions whose configuration sets are disjoint (section 3.7). (CD-types-68)
3. A function whose first parameter is `self` or `&self` is a **method**; `self` has the type of the `impl` (`Box<T>`). `self` cannot change, as no parameter can (VAL2); its mode follows VAL5. `&self` can change (VAL6). Any other function is a **static function**, called as `T.name()` (SYN12).
4. `this` is the error `this-keyword` (SYN12), and the fix writes `self`. `self` in a static function is the error `self-in-static` (SYN12).
5. A change of `self` in a `self` method is `assign-to-read-only` with "Write `&self`" (section 7.2). A `&self` method on a place that cannot change is X6, with the message for the kind of the place (`values-and-ownership.md`, section 8.7); on a `const` it says "declare it with `let`" (section 7.3).
6. A function of an `impl` takes no visibility word (section 3.6).

```canoa
type Counter = { count: int }

impl Counter {
  fn zero(): Counter {
    return { count: 0 }
  }

  fn value(self): int {
    return self.count
  }

  fn add(&self, n: int) {
    self.count += n
  }
}

export fn main() {
  let c = Counter.zero()
  c.add(2)
  print(c.value())
}
```

### 12.4 `extern fn` and `extern type`

1. The host form `extern fn name(params): R` has no body; the inline form has one native expression for each target that has one (FFI2). `extern async fn` is legal (FFI2).
2. Every parameter type and the result type are written. A parameter is read-only or `&` (FFI2). A parameter may have a default; a rest parameter and a pattern parameter are errors of `interop.md`, section 3.8 (CD-interop-8). The types are those of the boundary table of FFI9 (`interop.md`, section 9.2); another type is the error `boundary-type`, which names it. A generic `extern fn` takes the copy function of every type parameter (TYP13). An `&` parameter of function type and a `Json` constraint are errors (`interop.md`, section 10.1, rules 12 and 13).
3. A result type that is exactly `Result<T, Error>` makes the emitter catch foreign failures (ERR5).
4. The configuration set of an `extern fn` is the set of its `#if` branches; the one of an `extern type` holds the targets that have an entry (section 2.4).
5. The name of a host-form `extern fn` is unique in a build unit (FFI2); step 2 checks it over the summaries of the build unit (`extern-name-collision`).
6. The checker does not check raw text: it only finds the names of section 15 in it; the compiler of the target checks it (FFI3, FFI11).

### 12.5 Tests

`test "name" { ... }` is a top-level declaration (MOD4). Its body is checked as the body of a function with no parameter and no result. It may hold `await` (MOD4, ASY1): then it runs as the body of an `async` function, and the test program awaits it. It may hold `spawn` too (`execution.md`, section 8.1). The rule for its name (a plain string literal, unique in the package) is in `execution.md`, section 8.1; step 2 checks it with the test names of the summaries (section 13.1). `assertEqual(a, b)` needs `Equatable` and `Display` (MOD4); the prelude declares the constraint.

### 12.6 Top-level `const` and `let`

1. An `export` or `public` top-level `const` or `let` writes its type, or has as its initializer a number literal (with a `-` in front or not), a string literal, a template with no hole, `true`, `false` or a `char` literal. Its type is then the type of the literal with no expected type (section 5.2). An exported `const` whose initializer is a lambda is `exported-lambda`, also with a written type (SYN4; section 11.2). Any other initializer without a written type is the error `export-needs-type`, and the fix writes the type found (TYP8). No type expression names a foreign value (`interop.md`, section 6.1, rule 4), so a binding that holds one gets this error with its own message and no fix. A `public` binding that has the error `exported-lambda` or `public-binding` gets no `export-needs-type` (section 3.6). (CD-types-69)
2. A private top-level `const` or `let` without a written type gets the type of its initializer, typed with no expected type (TYP8). Step 3 types these bindings in the order of their dependencies inside the file: when the initializer of `a` names `b`, also inside a lambda, and `b` has no written type, `b` is typed first. A cycle among them is the error `inference-cycle`, which names the cycle; the fix writes the type of one binding. A binding with a written type ends a chain. A cycle of initializers that all write their types is legal and is found at run time (MOD8, VAL8).
3. A top-level binding is a module-state cell (VAL8). The rules of initializers (no `spawn`, the warning for an effect) are in `execution.md`, section 4.5. A top-level `let` is a shared variable (VAL1).

```canoa
export const VERSION = "1.2.0"
export const LIMIT: int = 10 * 1000
const table = buildTable()            // private: inferred in the file

fn buildTable(): int[] {
  return Array.filled(LIMIT, 0)
}

export fn tableSize(): int {
  return table.length
}
```

## 13. The summary of a module and the signatures

### 13.1 The summary

Step 1 makes the summary of a file from its tree (TOOL2). The summary holds exactly this, and nothing else (MOD6, TYP8): (CD-types-70)

1. **The imports**: each specifier with its kind (relative, dependency, `std:`, foreign with its prefix), each imported name with its alias, each module alias, and the `#if` conditions around each import.
2. **The re-exports**: each specifier and its names.
3. **The declarations**, in source order. For each: its name, its kind, its visibility, the `#if` conditions around it as written, in a declaration file the key of `@intrinsic` and the marks of the prelude dialect (`prelude-and-std.md`, section 2.2), and:
   - a `fn` or an `extern fn`: the type parameters with their constraints; for each parameter its name or the shape of its pattern, its written type, its mode (plain or `&`), whether it has a default, whether it is a rest parameter; the written result type, or none (`void`); `async`; for an `extern fn`, its form (host or inline) and the targets that have inline text;
   - a record: the type parameters with their constraints; for each field its name, its written type, its optional mark, whether it has a default;
   - an enum: the type parameters with their constraints; for each variant its name and its payload fields (names and written types); the raw type and the raw values;
   - an alias: the type parameters and the written target;
   - an `extern type`: the entry of each target (FFI3);
   - an `impl`: the type that it names, and for each function its name, the `#if` conditions around it as written (those of an `#if` inside the `impl` included), `self`, `&self` or static, and the parts of a `fn` above;
   - a top-level `const` or `let`: the written type, or none. A binding with a pattern (`const [low, high] = bounds()`) gives one entry for each name that it binds, with the place of the name in the pattern; step 2 gives the name the part of the written type at that place (`../toolchain/architecture.md`, section 7.3, CD-architecture-58). For an `export` or `public` binding, also whether its initializer runs no code (section 8.2; TYP9, point 4), and, for a literal of section 12.6, point 1, without a written type, the type of the literal (section 5.2, point 4). For a private binding without a written type, the mark "inferred";
   - a `test`: its name.

The summary does not name its module. The project model gives step 2 the package and the path of each file, with its file name and extension (ID2, MOD5), and the module that each import specifier names (section 13.2; `../toolchain/architecture.md`, section 3.1, CD-architecture-2).

The summary holds no span, no id of the HIR, no body, no default value of a parameter or a field, no initializer, no raw text of an inline `extern fn`, and no comment. A part of a declaration is named by the declaration and its position in it (the second parameter, the field `title`); its span comes from the HIR of its own file when that file is reported (section 2.1).

**Why a body edit never changes the summary.** Every part of the list comes from text outside the bodies and the defaults. A `fn` writes its parameter and result types (TYP8). An exported binding writes its type or has a literal, so its type is read from one token (TYP8, section 12.6). A function that is exported is a `fn` (SYN4). The summary holds no span, so a new line in a body, which shifts the text below it, keeps the summary. Of an initializer, the summary keeps only the two facts of an exported binding above, so an edit of an initializer changes the summary only when it changes one of them. So the summary is syntax only, the same for every target, and an edit of the body of a function or of a default never changes it (MOD6, TYP8).

### 13.2 The signatures

Step 2 takes all summaries of the project, of its dependency packages, and of the prelude and `std` declaration files, and makes the signatures. It reads no body. From the project model it also takes the module of each file, the module that each import specifier names, and the configurations of the build unit (`../toolchain/architecture.md`, section 3.1, CD-architecture-2).

1. **The module graph.** Each import leads to the module that the project model finds for its specifier (section 3.5).
2. **Names.** Resolve every name of every summary at one time, so import cycles are legal (MOD8): imports, re-exports (followed to their declarations), and the names in type expressions (section 3.2).
3. **Aliases.** Replace each alias by its target. A cycle is `alias-cycle` (TYP11).
4. **Types.** Turn each written type into a type of section 4.1 and check the rules of section 4.2. Give each exported binding with a literal the type of section 12.6. Compute the sets `Q` of section 10.4.
5. **Capabilities.** Compute the capabilities of each declared type with the table of section 10.2.
6. **Indirect fields** (VAL10, MOD8):
   1. Make a graph with one node for each record and enum declaration.
   2. For each field `f` of a declaration `A` (a record field or a payload field), find the declarations that the type of `f` holds **by value**: a record or an enum written as the type, inside `?`, inside a tuple, or inside an inline record type (`../toolchain/architecture.md`, section 8, point 5). An array, a `Map`, a `Set`, a function type, a `Task` and a foreign type hold their parts by reference, not by value. A type argument of a generic record or enum is held by value when that declaration holds its type parameter by value. Add an edge from `A` to each such declaration, labeled `f`. (CD-types-71)
   3. Compute the strongly connected components of the graph.
   4. A field is **indirect** when one of its edges ends in the component of `A`, also at `A` itself. The emitters box it (VAL10).
   5. The result depends only on the declarations, never on the order of files (MOD8).
7. **Project rules.** Check the rules that need all summaries: the names of MOD5 (section 3.9), the unique names of host-form `extern fn`s (section 12.4), and the names of tests (section 12.5).
8. **Errors.** Record the errors found with the signatures (section 2.1).

The signatures hold, for each declaration: its identity, kind, visibility, configuration set, type parameters with their constraints and the set `Q`, its types (for a function: the parameters with their modes and default marks, the result, `async`; for a record and an enum: the fields with their optional, default and indirect marks; the raw values), and the capabilities of a type.

Step 2 reads only summaries, so a body edit never changes the signatures either.

### 13.3 The errors of step 2

The column "Step" of section 17 says which errors step 2 finds. They are the errors of declarations: names and imports, visibility, type expressions in signatures, aliases, the forms of records, enums, `impl` and `extern`, the types of exported bindings, and the project rules of section 13.2, point 7.

## 14. The control-flow graph of step 3

### 14.1 One graph for each body

Step 3 builds one control-flow graph for each body: each `fn`, each function of an `impl`, each `test`, each top-level initializer, each default value of a parameter or a field, and each lambda. The graph of a lambda is entered from its lambda node in the graph that holds it. Step 3 builds the graphs after it resolves the names (section 2.3) and before it types the expressions: no edge depends on a type. Step 5 reuses the graphs; it builds none (TOOL2).

### 14.2 Nodes and edges

The nodes follow the order of evaluation of VAL12: the operands of an expression come before the expression, from left to right.

| Node | Edges |
| --- | --- |
| entry; exit (the end of the body) | the entry has one edge to the first node |
| an expression that reads, writes, calls or makes a value | one edge to the next node |
| a declaration of a local | one edge; the binding starts here |
| a test: the condition of `if`, `while`, `? :` and a guard, and each operand of `&&` and `\|\|` | a true edge and a false edge; `a && b` is a test of `a` whose true edge goes to the test of `b`; `!` swaps the edges |
| `match` | one edge to each arm, in order, through the tests of its patterns and guards; no edge when the last arm fails, by its pattern or by its guard, also when the `match` is not exhaustive or holds a pattern with an error (SYN6) |
| `??` | an edge where the left operand is not `null`, and an edge to the right operand |
| a call, `new`, `await` | one edge; the access of an `&` argument starts here and ends at the return (VAL12, point 4) |
| a write: an assignment, `op=`, `++`, `--`, an `&` argument, a `&self` receiver, the start of `for (&x of q)` | one edge |
| a lambda | one edge; the graph of the lambda hangs from this node |
| a loop head | edges into the body and out of the loop; incoming edges from the entry of the loop, from the end of the body and from each `continue` |
| `return`, `break`, `continue` | one edge to the exit, to the node after the loop, or to the loop head |
| `try e` | an edge for `.Ok`, and an edge to the exit for `.Err` |
| a call whose callee is a name that resolves to a function declaration with the declared result type `never`: `f(...)`, `T.f(...)`, `m.f(...)`, a prelude function such as `trap`; `await f(...)` of an async one | no normal edge (CD-types-76) |
| `spawn f(...)` of such a function | the normal edge: only the task never returns |
| `#if` | one edge into each branch, labeled with its configuration set |

A method call and a call of a function value do not cut the graph, also when their result type is `never`, because their callee is known only after typing. Such a call still has the type `never`, and `return q.fail()` ends the path. (CD-types-76)

The end of a `match` is reached only from the ends of its arms. The rule needs no type, so it keeps section 14.1. In a program with no error it removes no path. When the last arm of an exhaustive `match` has a guard, the arms above it that have no guard cover every value, and the last arm is `unreachable-arm` (section 9.5). So the last arm has no guard, and its pattern holds for every value that reaches it.

The collection of a `for` and the bounds of a range are evaluated one time, before the loop head (VAL12, point 1). The graph has a bounded number of nodes and edges for each expression and statement, so its size is linear in the size of the body.

### 14.3 What step 3 decides on the graph

1. Narrowing (section 8).
2. Reachability, every path returns, unreachable code (section 11.4), and the arms that must leave (section 9.6).
3. Which local `let`s are shared variables (VAL1): a local `let` is a shared variable when a lambda value captures it and it is changed inside a lambda, or at a node that the lambda node can reach. A change is a write of section 8.4, point 1, to the `let` or to a place under it. The graph gives "can reach"; a loop makes an earlier line reachable.
4. The errors of ownership of VAL13, from the text of one function and the declared signatures, never from a fact (G11, TOOL2). `values-and-ownership.md` defines them, with their messages and fixes. This chapter lists only what each one reads:
   - X1: the places of the `&` arguments and of the `&self` receiver of one call, and their overlap (VAL4);
   - X2: the places that the lambda arguments of a call name, and the `&` arguments of the call;
   - X3: the places that the body of `for (&x of xs)` uses other than through `x`;
   - X4: `spawn` with an `&` argument; a shared variable passed with `&` to an `async` call; `for (&x of shared)` with an `await` in its body;
   - X5: a lambda value that captures an `&` parameter (the class of VAL7);
   - X6: `&`, a `&self` receiver or `for (&x of ...)` on a place that cannot change (section 7.1), and an assignment through `find`, `first`, `last` or `at`;
   - the no-cycle rule of VAL7: the type of a `let` that becomes a shared variable through a capture (point 3);
   - the dead-change error of VAL9: the liveness of each local `let` on the graph, and whether a lambda captures it.
5. The local facts (section 16).

W1, W2 and W3 come from step 5, which reuses the graph (TOOL2, VAL13).

## 15. Warnings and lints of the checker

Step 3 gives these warnings. A warning never stops a build, and no warning comes from a fact. No warning names a binding or an expression of type `{error}` (section 2.2). The mark "unnecessary" (TOOL5) lets an editor fade the code.

| Name | Rule | Fix |
| --- | --- | --- |
| `let-never-changes` | a local `let`, or a private top-level `let`, that is never assigned, never changed in place, never passed with `&`, never the receiver of a `&self` method and never the collection of `for (&x of ...)`, and not a name of a `for` head with an error (section 6.8): "write `const`" (VAL2) | replace `let` with `const`; safe |
| `redundant-null-check` | `?.`, `??` or `!` on a value that is not optional (section 6.6), except on a value of a type parameter where section 6.6 gives an error or no warning (section 4.6, point 7); unnecessary | remove the operator; safe |
| `unused-binding` | a local `const` or `let`, or a name bound by a pattern, that is never read; unnecessary | rename it to `_` |
| `unused-import` | an imported name or a module alias that is never used; an import of a Canoa file or of a `std:` module with no names (`import "./setup"`, `import {} from "./setup"`), because a file runs no code when another file imports it (MOD3); unnecessary. A name of a foreign import is also used when a raw text or an `extern type` entry of its target names it as a maximal run of the characters `[A-Za-z0-9_$]` (FFI4; `interop.md`, section 5.3, rule 4). | remove it; safe |
| `unused-declaration` | a private top-level declaration that its module never uses; unnecessary. A private declaration is also used when a raw text of its module names it as a maximal run of the characters `[A-Za-z0-9_$]` (`../toolchain/ir.md`, section 11.3, row 22). | remove it |

A parameter that is never read gives no warning: callbacks often leave a parameter unused. (CD-types-72 for the last four rows, for the bindings that the first row covers, and for the rule on `{error}`.)

The checker scans raw text only for these names; it does not check raw text (section 12.4, rule 6). So the fix of `unused-import` never removes an import that a raw text or an `extern type` entry needs, and an `extern type` that only raw text names gives no `unused-declaration` warning.

**Warnings and the targets.** A program with a warning of this section is built, and the generated code must still compile with no warning on every target under the settings of TEST3. TEST2 gives the rule: a form that a target warns about is an error with a safe fix (sections 9.5 and 11.4), or lowering or `legalize` writes it in a form with no warning, or the generated file turns that one warning off. Swift warns about each of these patterns: `??` on a value that is not optional, a `var` that is never changed, a value that is never used (measured for this chapter with `swiftc -typecheck`). Kotlin 2.2.21 and 2.4.10, with the flags of TEST3, warn about none of these three when the value is a binding or the result of a call. kotlinc 2.4.10 warns "expression is unused" for a statement that is a name or a literal, also as a branch of an `if` or a `when`, and "lambda expression is never invoked" for a statement that is a lambda; kotlinc 2.2.21 does not (R5-075). SYN16 allows such a statement only as `_ = e`, and TGT5 prints it through `discard(...)`, which gives no warning. A call statement that prints its operand alone, such as `int(x)` with `x: int` (`numbers-and-text.md`, section 6.5), is `Drop(x)` too (`../toolchain/ir.md`, section 10.2.2). Kotlin also warns about `x == null` and `x != null` on a value that is not optional ("condition is always 'false'"), which the checker rejects (`never-null`, CD-types-38) (measured for this chapter). So lowering or `legalize` (TOOL2, steps 5 and 6) writes each of them in a form that no target warns about, in the step that `../toolchain/ir.md`, section 10.3, gives it. Lowering writes a redundant `a?.b`, `a ?? b` or `a!` as `a.b`, `a` or `a`, which has the same meaning because `a` is never `null`. A value of a type parameter is such an `a` only when the type parameter cannot be bound to an optional type (section 4.6, point 7). Lowering writes a `let` that never changes as an immutable binding, and `legalize` computes that spelling again at its end, because its rewrites add and remove assignments. Lowering finds these forms from the types and the graphs of step 3. `legalize` writes an unused binding or import, at its end, in a form that the target accepts with no warning.

The same holds for code that no run reaches and that the checker accepts. The graph does not cut after a method call or a call of a function value of type `never` (section 14.2, CD-types-76), and an operand of type `never` leaves the rest of its expression unreached (`log(q.fail())`). Rust and Swift report such code (measured for this chapter: rustc 1.100 gives "unreachable statement" after `q.fail();`, "unreachable expression" for `return q.fail();` and "unreachable call" for `p(q.fail())`; Swift 6.4.2 gives "will never be executed" after `q.fail()`, and the error "cannot convert return expression of type 'Never'" for `return q.fail()` in a function with the result type `Int`). The root `allow` of TGT3 holds `unreachable_code`, so rustc no longer reports this code. `legalize` still rewrites it for Rust, so Rust and Swift print the same statements (R5-057). Kotlin 2.2.21 and 2.4.10 give no warning after `q.fail()`, and `tsc` 7.0.2 with the flags of TEST3 reports no unreachable code (measured). On TypeScript the code stays as written: `tsc` needs the `return` after `q.fail()` when `q` is a local without a written type, else it reports TS2355 (measured). Step 5 runs one time for all targets, so lowering keeps this code. On Rust and Swift `legalize` writes `return e`, where `e` has the type `never`, as `e`, leaves out the statements of a block after a statement that does not complete (`../toolchain/ir.md`, section 4.7, rule 3), and writes an expression with an operand of type `never` so that the operands before it still run in their order and no code follows it (`../toolchain/ir.md`, section 10.3, and row 21 of section 11.4). The exact forms belong to `../toolchain/ir.md`.

These warnings and lints come from other steps and other chapters: W1, W2, W3 and the lints of VAL9 (step 5; `values-and-ownership.md`); the comparison with the recorded API (MOD2); the warning for an initializer with an effect (`execution.md`, section 4.5); the lint `text-index-loop` for `s.at(i)` in a loop (STR2; `numbers-and-text.md`, section 9.3).

## 16. Local facts

Step 3 records local facts for each `fn`, each function of an `impl`, each `test` body, each top-level initializer and each default value of a parameter or a field; the facts of a lambda belong to the function that holds it (MOD7). The solver of step 4 is in `values-and-ownership.md`. The list follows the closed list of facts of MOD7:

1. **Calls.** Each call with its callee (a declaration, a function value, an `extern fn`, a foreign value), and for each argument whether it is data, a lambda written at the call, or another function value. The local facts of such a lambda are added to the call (MOD7). Three hidden calls are recorded as calls too:
   - each use of a top-level binding, of this file or of another: an edge to its initializer, because the first use runs it (VAL8; `values-and-ownership.md`, section 6.3). Step 3 records the edge for every top-level binding, because it cannot see the initializer of another file; a constant initializer has an entry with empty local facts and the mark `constant` (point 4; `../toolchain/architecture.md`, section 9), so its edge adds nothing;
   - each call that leaves out an argument with a default: an edge to the hidden function of the default (SYN11);
   - each record literal that leaves out a field with a default: an edge to the hidden function of the default (SYN11, VAL12).
2. **Parameter stores** (VAL5). For each parameter, whether the body stores the whole parameter on every path, on some path or on no path, as a condition: a store into a parameter of a callee counts when that parameter of the callee is owned.
3. **Parameters of function type** (VAL7). For each one, whether the body only calls it, and the parameters of callees to which the body passes it.
4. **Effects** (VAL8). The top-level `let`s that the body reads and writes by name, and the top-level `const`s that it reads. A write is an assignment, a change in place, an `&` argument, a `&self` receiver and the collection of `for (&x of ...)`. Each top-level initializer also records whether it is a constant initializer (`execution.md`, section 4.1, with the evaluation of CD-execution-15). So the solver keeps for Swift only the `const`s that are not native constants (ASY3).
5. **Unknown** (MOD7). The calls of a function value that is not a parameter of the function, the calls of an `extern fn`, the operations on a foreign value that can run TypeScript code (FFI5a, point 11), and the calls that pass a function value that is neither a lambda written at the call nor a parameter of the function. A call of a parameter of the function, and a call that passes one, count only when that parameter is kept (`values-and-ownership.md`, section 7.2).
6. **Spawns.** Whether the body holds `spawn` (ASY3).
7. **The copy function** (TYP13). For each type parameter, the stores of a value whose type holds it, and the calls that bind a type parameter of the callee to a type that holds it.

No other local fact exists. A local fact never changes a type, an error or a meaning (G11).

## 17. Diagnostics of this chapter

The codes of these diagnostics are in `diagnostics.md`. The column "Step" names the step of section 2.1 that finds the diagnostic; every diagnostic is reported with the diagnostics of the file that holds it (section 2.1). In a message, `<name>` marks a part that the checker fills in. A fix is "safe" only where the table says so, or where the row of SYN14 that refines the diagnostic marks it safe (TOOL5; SYN14, rule 6). A fix "—" means that the diagnostic has no text edit, because the right change is not one edit (TOOL5 allows a diagnostic with no fix); the message then says what to change. One mistake gives one diagnostic (section 2.2).

**Rows of SYN14.** Every diagnostic of this section is the finder of the checker rows of SYN14 that name it (`typescript-forms.md`, section 2.4), also where its row below does not say so. When it finds an error, it tests the shapes of those rows in the order of the tables of `typescript-forms.md`. The first shape that holds gives the message, the fixes and the marks "safe" of the one diagnostic, and the row can widen the span (CD-tsforms-4). The diagnostic keeps the name, the code and the step of this table. When no shape holds, the diagnostic has the message and the fix of this table. (SYN14, rule 6; CD-tsforms-3)

### 17.1 Errors

| Name | Step | Message template | Fix | Section |
| --- | --- | --- | --- | --- |
| `missing-in-configuration` | 2, 3 | "`<name>` does not exist on target `<target>`, and on target `<target>` when the system is not `<system>`. Put the use inside `#if (<condition>)`.", or the message of `interop.md`, section 3.10 or 5.3 | wrap the use in `#if` | 2.4 |
| `duplicate-name` | 2, 3 | "`<name>` is declared two times in this scope; the first is on line `<line>`." For two `#if` branches: "`<name>` is declared twice on target `<target>` with platform `<platform>`." | — | 2.4, 3.1, 3.3, 3.5, 3.10, 11.2 |
| `type-as-value` | 3 | "`<name>` is a type, not a value." | — | 3.2 |
| `unknown-name` | 3 | "Cannot find `<name>`.", with the first hint of section 3.2, lookup point 4. For `nameof(<x>)` the hint is "Canoa has no `nameof`. Write the name as a string: `"<x>"`." | the hint: the variant, the `std` import, the row of SYN14, or the method call | 3.2 |
| `unknown-type` | 2, 3 | "Cannot find the type `<name>`.", or for a TypeScript type name (`Partial`, `Record`, `number`) the message of its row of SYN14 | for a TypeScript type name, the fix of that row | 3.2 |
| `foreign-name-as-type` | 2, 3 | "`<name>` is a TypeScript type; declare an `extern type` for it.", and for a type argument of a foreign call: "`<name>` is a TypeScript type; use `as` on the result, or declare an `extern type`." | declare an `extern type` | 3.2 |
| `use-before-declaration` | 3 | "`<name>` is used before its declaration on line `<line>`." | for a local lambda that calls itself, the fix of SYN19 | 3.4 |
| `name-not-exported` | 2 | "`<module>` does not export `<name>`." | add `export` to the private declaration | 3.5 |
| `std-named-import` | 2 | "A `std` module is imported as a name space: `import * as <m> from \"std:<m>\"`." | write the name-space form and qualify the uses; none for a re-export | 3.5 |
| `foreign-name-use` | 2, 3 | "`<name>` is a `<language>` name; use it in raw text or through `extern`." | — | 3.5 |
| `global-rename` | 2 | "A global cannot be renamed. Import it under its own name, or read it as a member of `globalThis`." | — | 3.5; `interop.md`, 5.2 (FFI4) |
| `module-not-found` | 2 | "Cannot find the module `<specifier>`." | — | 3.5 |
| `import-leaves-source` | 2 | "`<specifier>` leaves the source folder of the package." | — | 3.5 |
| `same-module-name` | 2 | "`<file>` and `<file>` name one module." Its code is CN2200 (ID2). | — | 3.5 |
| `private-type-in-export` | 2 | "`<name>` is exported, and its signature names the private type `<type>`." | add `export` to the type | 3.6 |
| `non-public-type-in-public` | 2 | "`<name>` is `public`, and its signature names `<type>`, which is not `public`." | — | 3.6 |
| `inline-record-in-public` | 2 | "An inline record type cannot stand in a `public` signature. Declare a `public type`." | declare a `public type` | 3.6 |
| `visibility-in-impl` | 2 | "A function of an `impl` has the visibility of its type. Remove `<word>`." | remove the word; safe | 3.6 |
| `duplicate-member` | 2 | "`<type>` has two members named `<name>`." For two `#if` branches: "`<type>.<name>` is declared twice on target `<target>` with platform `<platform>`." | — | 3.7, 4.4, 4.5, 12.3 |
| `unknown-member` | 3 | "`<type>` has no member `<name>`.", or the message of the row of SYN14 | the fix of that row | 3.7 |
| `optional-member` | 3 | "`<q>` can be `null`. Write `<q>?.<name>`, or test `<q> != null` first.", with the note of section 8.8 | — | 3.7, 6.6, 8.8 |
| `payload-needs-narrowing` | 3 | "`<name>` is a field of `.<V>`, and `<q>` can be another variant. Test it first: `if (<q> is .<V>) { ... }`, or use `match`." | — | 3.7, 7.2 |
| `method-without-call` | 3 | "`<name>` is a method. Call it, or write a lambda: `(x) => x.<name>()`." | write the lambda | 3.7 |
| `static-called-as-method` | 3 | "`<name>` is a static function. Call it as `<T>.<name>(...)`." | write `<T>.<name>(<q>, ...)` when the first parameter has the type of `<q>`, else `<T>.<name>(...)` | 3.7 |
| `function-called-as-method` | 3 | "`<name>` is a function, not a method. Call it as `<name>(<q>)`." | write `<name>(<q>, ...)` | 3.7 |
| `unknown-variant` | 3 | "`<enum>` has no variant `<V>`." | — | 3.8 |
| `variant-no-type` | 3 | "Cannot tell which enum `.<V>` belongs to. Write `<enum>.<V>`." | write the enum, when one enum in scope has the variant | 3.8, 5.3 |
| `literal-for-enum` | 3 | "`<enum>` takes a variant, not its raw value. Write `.<V>`." When no variant has the literal as its raw value: "`<enum>` has no variant with the raw value `<literal>`." | replace the literal with the variant that has it as its raw value; none when no variant has it | 3.8 |
| `reserved-prefix` | 2, 3 | "`<name>` starts with a reserved prefix: `cn_`, or `Cn` or `cn` and an upper-case letter." | — | 3.9 |
| `this-keyword` | 3 | "Canoa has no `this`. Write `self`." | write `self`; safe in the body of a function of an `impl` whose first parameter is `self` or `&self` | 3.9, 12.3 |
| `public-name-collision` | 2 | "`<name>` and `<name>` are both `<native>` in \<language>." | — | 3.9 |
| `allcases-variant` | 2 | "A raw-value enum cannot have the variant `AllCases` when the build unit has the Swift target." | — | 3.9 |
| `rust-reserved-public` | 2 | "`<name>` cannot be a `public` name: Rust reserves it." | — | 3.9 |
| `bad-module-name` | 2 | "`<path>` is not a legal module name.", or "`<path>` and `<path>` are one module after `-` becomes `_`.", or "`<path>` starts with a reserved prefix: `cn_`, or `Cn` or `cn` and an upper-case letter." | — | 3.9 |
| `label-not-on-loop` | 3 | "A label stands only on `for` or `while`." | remove the label | 3.10 |
| `unknown-label` | 3 | "No enclosing loop has the label `<label>`." | — | 3.10 |
| `break-outside-loop` | 3 | "`<word>` stands only inside a loop of the same function or lambda." | — | 3.10 |
| `missing-type-arguments` | 2, 3 | "`<type>` takes type arguments: `<type><...>`." | — | 4.2 |
| `type-argument-count` | 2, 3 | "`<name>` takes `<n>` type arguments, and `<m>` are written." | — | 4.2, 6.4 |
| `nested-optional` | 2, 3 | "`<type>` is already optional, and an optional holds one `null`." | remove one `?`; safe, and none when the type does not end with `?`, as an alias or `(int?)` | 4.2, 4.4, 4.6 |
| `growing-type-arguments` | 2, 3 | For a type: "`<name>` contains itself with larger type arguments each time, so the list of its types has no end. Use its type parameters as they are." For a function: "This call comes back to its function with larger type arguments each time, so the list of its types has no end. Pass the type parameters as they are." | — | 4.4, 10.1 |
| `inline-record-default` | 1 | "An inline record type has no default values. Declare a named record: `type Name = { ... }`." | — | 4.4 |
| `from-variant` | 2 | "`<A>` and `<B>` both take `<kind>`. Remove one `from`; its variant is then written.", "`from <A>` takes one value, so it has one payload field, or a name of type `string` and a value.", "`from <A>` takes no value that a program can write.", "`<A>` and `<B>` both take the entries with a quoted name." or "An enum with raw values has no `from` variant." | — | 5.4, 5.5 |
| `variant-ambiguous` | 3 | "`.<A>` and `.<B>` of `<enum>` both take this value. Write the variant." | — | 5.4 |
| `tuple-size` | 2, 3 | "A tuple has two to six elements; this one has `<n>`." | for more than six, a record; for one, an array | 4.2, 6.7 |
| `function-type-names` | 2, 3 | "A function type names its parameters: `(x: int) => int`." | add the names | 4.2 |
| `field-order` | 3 | "The fields are in another order. Write `<type>`." | reorder the fields | 4.3 |
| `inline-to-named` | 3 | "Write the type where it is made: `const todo: Todo = { ... }`." | add the type at the literal | 4.3 |
| `raw-value-enum` | 2 | "A raw-value enum gives every variant a different literal raw value, and has no payload and no type parameter: `<rule>`." | — | 4.5 |
| `payload-field-kind` | 2 | "A payload field cannot be named `kind`: the JSON form and the TypeScript form of an enum use `kind` for the variant." | — | 4.5 |
| `variant-args` | 3 | "`.<V>` takes `<n>` values.", or "`.<V>` has no payload. Write it without `()`." | — | 4.5, 9.1 |
| `optional-type-argument` | 2, 3 | "`<T>` is written `<T>?` in `<name>`, so it cannot be the optional type `<type>`." In a generic body, for a type parameter `<U>` of the enclosing declaration: "`<U>` can be an optional type, and `<name>` writes `<T>?`. Write `<U>?` in the signature of `<enclosing>`." | in a generic body, write `<U>?` in the signature of the enclosing declaration | 4.6, 10.4 |
| `optional-of-type-parameter` | 3 | "`<T>` can be an optional type, so `<T>?` could hold two `null`s. Write `<T>?` in the signature of `<name>`." For a form of section 4.6, point 6: "`<U>` can be an optional type, so `<form>` could hold two `null`s. Write `<U>?` in the signature of `<name>`." For an optional chain, the message adds "or test for `null` first": "Write `<U>?` in the signature of `<name>`, or test for `null` first." For a test of section 4.6, point 7: "`<expr>` is a `<U>`, and `<U>` can be an optional type. To test it for `null`, write `<U>?` in the signature of `<name>`." When `<expr>` is a parameter `<p>` whose written type is `<U>`, the second sentence is "To test it for `null`, write `<p>: <U>?` in the signature of `<name>`." For the pattern `null`, the first sentence is "The pattern `null` tests a `<U>`, and `<U>` can be an optional type.", and `<expr>` is the value that the pattern matches. For `<expr>!` outside an optional chain, the message adds a third sentence: "Or remove the `!`." | — | 4.6, 5.3, 6.6, 7.4, 9.1, 10.4 |
| `map-index` | 3 | "A `Map` has no `[]`. Write `m.get(k)` or `m.set(k, v)`." | — | 4.7, 6.6 |
| `tuple-index` | 3 | "A tuple is read with a pattern or with a literal index: `const [a, b] = <name>`." | write the pattern | 4.7, 6.6 |
| `empty-array-no-type` | 3 | "Cannot tell the type of `[]`. Write the type: `const xs: int[] = []`." | — | 4.7, 5.2 |
| `amp-function-value` | 3 | "`<name>` has an `&` parameter and cannot be used as a value." | — | 4.8 |
| `async-mismatch` | 3 | "`<type>` is an `async` function type, and this function is not `async`.", or the reverse | add or remove `async` | 4.8, 6.5 |
| `alias-cycle` | 2 | "The alias `<name>` names itself: `<cycle>`." | — | 4.9 |
| `union-type` | 2, 3 | "Canoa has no union type. Write an enum: `enum <Name> { ... }`." | write the enum; for string literals, a raw-value enum | 4.9 |
| `foreign-needs-type` | 3 | "`<expr>` is a TypeScript value with no Canoa type. Give it one first: `const <name>: <T> = <expr>`." | — | 4.10, 6.6, 6.8, 7.4, 9.3 |
| `as-on-canoa-value` | 3 | the message of the row of SYN14 for `as` | the fix of that row | 4.10 |
| `new-on-canoa-value` | 3 | the message of the row of SYN14 for `new` | the fix of that row | 4.10 |
| `void-value` | 2, 3 | "`void` is not a value. It stands only as a result type, in `Task<void>` and in `Result<void, E>`." For a `map` whose lambda gives `void`: "This lambda gives no value. Write `forEach`." | for that `map`, write `forEach` | 4.11, 6.8, 9.1 |
| `type-mismatch` | 3 | "Expected `<E>`, found `<A>`." For an index `<q>[<range>]` of the type `Range` on an array or on `Bytes`: "An index is an `int`. For a part, write `<q>.slice(<a>, <b>)`." `<a>` is the start of the range; `<b>` is its end for `..<`, and its end plus 1 for `..=`. | — | 1.2, 5.1, 6.6 |
| `division-gives-float` | 3 | "`/` gives a `float`. Write `n.div(2)` (toward zero) or `Math.floor(n / 2)` (down)." | the two forms | 5.1, 7.4 |
| `start-as-float` | 3 | "`<name>` is an `int` because it starts as `<literal>`. Start it as `0.0`." | write the literal with `.0` | 5.1, 7.4 |
| `fixed-width-mismatch` | 3 | "`<A>` and `<B>` are different number types. Convert one: `<T>(x)`." | for an index, `int(i)` (CD-types-40); for a value with an expected type `<E>`, `<E>(x)`; for two operands, none; never safe | 5.1, 6.6 |
| `char-string` | 3 | "`<expr>` is a `<A>`, and a `<B>` is expected." | write the other literal form | 5.1, 6.6 |
| `literal-out-of-range` | 3 | "`<literal>` does not fit `<type>`, whose range is `<range>`." | — | 5.2 |
| `not-display` | 3 | "`<type>` has no text: `<part>`." | when the first part that lacks `Display` is a type parameter of the enclosing declaration: add `Display` to its declaration (section 10.3, point 2); else none | 5.2, 10.3 |
| `null-no-type` | 3 | "Cannot tell the type of `null`. Write the type: `let name: string? = null`." | — | 5.2, 5.3 |
| `array-for-collection` | 3 | "An array literal is not a `<type>`. Write `<Set or Map>([...])`." | write `Set([...])`, `Map([...])`, `Set()` or `Map()` | 5.2, 6.7 |
| `branch-types` | 3 | "The branches give `<A>` and `<B>`.", and for a foreign branch: "The branches give a TypeScript value and `<type>`. Give the TypeScript value a Canoa type first." | — | 4.10, 5.3 |
| `not-callable` | 3 | "`<expr>` is a `<A>` and cannot be called." | — | 6.4 |
| `spread-argument` | 3 | "This parameter takes one value, without a spread.", for the core library "A rest spread must be the last argument.", and for a foreign call "A spread argument stands last, for a rest parameter." | — | 6.4 |
| `argument-count` | 3 | "`<name>` needs the argument `<parameter>`.", or "`<name>` takes `<n>` arguments, and `<m>` are given." | — | 6.4 |
| `amp-missing` | 3 | "`<parameter>` is an `&` parameter. Write `&<expr>`." | add `&` | 6.4 |
| `amp-not-expected` | 3 | "`<parameter>` is not an `&` parameter." | remove `&` | 6.4 |
| `conflicting-type-arguments` | 3 | "`<T>` is `<A>` from `<place>` and `<B>` from `<place>`." | — | 6.4 |
| `cannot-infer-lambda-parameter` | 3 | "Cannot tell the type of `<name>`. Write it: `(<name>: int) => ...`." | — | 6.4 |
| `cannot-infer` | 3 | "Cannot infer `<T>`. Write it: `<name><int>(...)`." | for a variant, write the type of the binding | 6.4 |
| `lambda-parameter-count` | 3 | "This lambda has `<n>` parameters, and `<type>` gives `<m>`." | — | 6.5 |
| `lambda-parameter-type` | 3 | "Write the type of `<name>`: `(<name>: int) => ...`." | — | 5.3, 6.5 |
| `whole-division` | 3 | "`/` is not defined on `<type>`. Write `a.div(b)`." | write `a.div(b)` | 6.6, 7.4 |
| `fixed-width-power` | 3 | "`**` is not defined on `<type>`. Convert first: `float(a) ** b`." | — | 6.6 |
| `string-plus` | 3 | "`+` never converts a number to text. Write a template `` `${n}` `` or `string(n)`." | write the template | 6.6 |
| `optional-operand` | 3 | "`<expr>` can be `null`. Test it first, or write `<expr> ?? 0`." | — | 6.6 |
| `operator-types` | 3 | "`<op>` does not take `<A>` and `<B>`." When one operand has a raw-value enum type and the other operand has its raw type (`string` or `int`), a note: "The raw value of `<x>` is `<x>.raw`.", where `<x>` is the enum operand. | — | 6.6 |
| `bit-operator-types` | 3 | "`<op>` takes one whole-number type, `i8` to `u64`, and found `<A>`." | — | 6.6, 7.4 |
| `unsigned-shift` | 3 | "Canoa has no `<op>`. On an unsigned type, `u8` to `u64`, `>>` shifts in zeros: `u32(x) >> n`." | — | 6.6 |
| `optional-compare` | 3 | "`<expr>` can be `null`. Test for `null` first." | — | 6.6 |
| `not-comparable` | 3 | "`<type>` has no order: `<part>`." | when the first part that lacks `Comparable` is a type parameter of the enclosing declaration: add `Comparable` to its declaration (section 10.3, point 2); else none | 6.6, 10.3 |
| `chained-comparison` | 3 | "`a < b < c` compares a `bool`. Write `a < b && b < c`." | write that form | 6.6 |
| `not-equatable` | 3 | "`<type>` has no `==`: `<part>`." | when the first part that lacks `Equatable` is a type parameter of the enclosing declaration: add `Equatable` to its declaration (section 10.3, point 2); else none | 6.6, 10.3 |
| `never-null` | 3 | "`<expr>` is a `<type>` and is never `null`." | — | 6.6, 7.4 |
| `not-bool` | 3 | "`<expr>` is a `<type>`, not a `bool`.", with the fix for the type; for `<a> && <b>` where `<b>` or `null` is expected: "`&&` gives a `bool`. Write `<a> ? <b> : null`." | write `x != null`, `x != 0`, `!s.isEmpty`, `xs.length > 0` or `<a> ? <b> : null` | 6.6, 11.7 |
| `assign-through-optional-chain` | 3 | "An assignment cannot go through `?.`." | write `if (a != null) { a.b = 1 }` | 6.6, 7.2 |
| `string-index` | 3 | "A `string` has no `[]`. Write `s.at(i)`, or `for (const c of s)`." | — | 6.6 |
| `not-indexable` | 3 | "A `<type>` has no `[]`." | — | 6.6 |
| `is-payload-pattern` | 3 | "`is` takes a variant with no pattern. Write `v is .Circle`, then read `v.radius`." | write that form | 6.6 |
| `unknown-field` | 3 | "`<type>` has no field `<name>`." | — | 6.7, 9.1 |
| `duplicate-field` | 3 | "The field `<name>` is written two times." | — | 6.7 |
| `spread-not-record` | 3 | "`...<expr>` spreads a `<type>`. Only a record is spread here." | — | 6.7 |
| `field-overwritten` | 3 | "The spread `...<expr>` gives `<name>` again and replaces the value above." | move the field after the spread | 6.7 |
| `missing-field` | 3 | "`<type>` needs the field `<name>`." | — | 6.7 |
| `record-no-type` | 3 | "Write the type of this record: `const next: Todo = { ...todo, done: true }`." | — | 6.7 |
| `mixed-array` | 3 | "The elements of this array give `<A>` and `<B>`." | — | 6.7 |
| `array-is-tuple` | 3 | "This literal is the tuple `[int, string]`, because its elements have different types." | — | 6.7 |
| `binding-without-value` | 3 | "`<name>` needs a value: `let <name>: <T> = ...`." | — | 6.8 |
| `for-let` | 3 | "A loop variable is a copy of the element and cannot be `<word>`.", where `<word>` is `let` or `var` | write `const`, or `&` to change the elements when the pattern is a name | 6.8 |
| `not-iterable` | 3 | "`for` cannot go over a `<type>`." | — | 6.8 |
| `local-fn` | 3 | the message of SYN19 | the fix of SYN19 | 6.8 |
| `generic-value-no-type` | 3 | "Write the type: `const f: (x: int) => int = identity`." | — | 6.9, 10.6 |
| `inference-cycle` | 3 | "The types of `<name>` and `<name>` depend on each other. Write the type of one." | write the type of one binding | 6.9, 12.6 |
| `not-a-place` | 3 | "The left side of `=` is not a place." | — | 7.2 |
| `assign-to-read-only` | 3 | the message for the root of the place (section 7.2) | the form that the message names | 7.2, 12.3 |
| `tuple-part-assignment` | 3 | "A tuple is replaced as a whole: `<name> = [a, b]`." | — | 7.2 |
| `array-pattern` | 3 | "An array has no pattern; `[...]` matches a tuple." | — | 9.1 |
| `alternative-bindings` | 3 | "The alternatives of `\|` bind `<name>` with different types, or only one binds it." | — | 9.1 |
| `pattern-type` | 3 | "This pattern cannot match a `<type>`." | — | 9.1 |
| `refutable-pattern` | 1, 3 | "This pattern can fail here. Use `match`." | — | 9.2 |
| `non-exhaustive` | 3 | "This `match` does not handle `<values>`.", with at most three witnesses and "and more" | add one arm for each witness with `trap("not handled")`, or one `_` arm when there are more than three; not safe | 9.4 |
| `unreachable-arm` | 3 | "This arm is never reached: the arms above cover `<values>`." | remove the arm or the alternative; safe | 9.5 |
| `arm-must-leave` | 3 | "This arm gives no value. Write an expression, or end the block with `return`, `break`, `continue` or a trap." | — | 9.6 |
| `constraint-not-met` | 2, 3 | "`<type>` is not `<capability>`: `<part>`.", or the message of the prelude declaration. For a type argument that is or holds a record or an enum with no finite value: "`<name>` has no finite value, so it is not `Json`." | when the first part of the type argument that lacks the capability is a type parameter of the enclosing declaration and the missing constraint is one of the five capabilities: add it to the declaration of that type parameter (section 10.3, point 2); for `join` on an element type outside `Joinable`: write `<xs>.map((x) => string(x)).join(<separator>)` (`prelude-and-std.md`, section 8.2, rule 12); else none | 4.2, 10.2, 10.3 |
| `json-type-argument` | 2, 3 | "`<type>` cannot be a `Json` type argument on target `<target>`; use a record field." | — | 10.3 |
| `rust-generic-function` | 3 | For a place with `&`: "Target `rust` cannot change this value in place here: a function in it takes a value of a type parameter, and has another Rust type in the generic declaration than outside it. Return the new value, or give `&` to the whole generic record." For a named type: "Target `rust` cannot use a `<type>` here: a function in it takes a value of a type parameter, and has another Rust type in the generic declaration than outside it. Put the function in a list, a map, a tuple or a record with no name." | — | 10.5 |
| `impl-type-parameters` | 2 | "This `impl` writes the type parameters of `<type>` as its declaration names them: `<form>`." | write the type parameters of the declaration | 10.1 |
| `missing-parameter-type` | 2 | "A parameter of a `fn` writes its type: `<name>: T`." | — | 11.1 |
| `default-order` | 2 | "`<name>` has no default and follows a parameter with one." | — | 11.1 |
| `rest-parameter` | 2 | "A rest parameter is the last parameter, has an array type, and has no default and no `&`." | — | 11.1 |
| `default-await` | 3 | "A default value has no `await`." | — | 11.1 |
| `default-names-parameter` | 3 | "A default value cannot name the parameter `<name>`." | — | 11.1 |
| `self-position` | 2 | "`self` stands only as the first parameter of a function of an `impl`." | — | 11.1 |
| `missing-result-type` | 3 | "`<name>` returns a value. Write its result type: `fn <name>(...): <T>`." | insert the type of the value | 6.9, 11.2, 11.3 |
| `exported-lambda` | 1 | "An exported function is written with `fn`: `export fn <name>(...) { ... }`." | write the `fn` form | 11.2, 12.6 |
| `missing-return-value` | 3 | "`<name>` returns a `<type>`, so `return` needs a value." | — | 11.3 |
| `return-value-in-void` | 3 | "`<name>` returns no value." | — | 11.3 |
| `return-in-never` | 3 | "`<name>` has the result type `never` and never returns." | — | 11.3 |
| `missing-return` | 3 | "`<name>` must return a `<type>` on every path, and the end of the body is reached." | — | 11.4 |
| `never-returns` | 3 | "`<name>` has the result type `never`, and the end of its body is reached." | — | 11.4 |
| `unreachable-code` | 3 | "This code is never reached." | remove it; safe, except as point 4 says | 11.4 |
| `dropped-value` | 3 | "This line computes a value and drops it.", and for a line that starts with `+`, `-`, `(` or `[`: "To continue the line above, end that line with the operator." | — | 6.5, 9.6, 11.6 |
| `dropped-result` | 3 | "`<call>` can fail and its result is dropped. Write `try <call>`, handle it with `match`, or drop it on purpose: `_ = <call>`.", and for a `spawn` statement: "The task of `<call>` can fail, and nobody awaits it. Await the task, or drop it on purpose: `_ = spawn <call>`." | write `try`, a `match` or `_ =`; for `spawn`, write `_ =` | 11.6 |
| `top-level-statement` | 1 | "A module holds declarations. Put this code in `export fn main()`." | move the statements into `main` when the module has none | 12.1 |
| `impl-foreign-type` | 2 | "`impl` stands in the module that declares `<type>`. Write a plain function." | write a plain function | 12.3 |
| `impl-on-alias` | 2 | "`<name>` is an alias. Write `impl <type>`." | name the declared type | 12.3 |
| `self-in-static` | 3 | "`<name>` has no `self` parameter. Write `self` first to make it a method." | — | 12.3 |
| `boundary-type` | 2 | "A `<type>` cannot cross the boundary: `<name>` is `public`.", or "...: `<name>` is an `extern fn`." | for a type of a `std` module, declare a `public type` with the fields that native code needs | 3.6, 12.4 |
| `extern-name-collision` | 2 | "The host-form `extern fn` `<name>` is declared in `<file>` and in `<file>`; a host function name is unique in a build unit." | — | 12.4 |
| `export-needs-type` | 2 | "`<name>` is exported. Write its type: `export const <name>: <T> = ...`."; for a foreign value "`<name>` is exported and holds a TypeScript value, which no type names. Keep it private, or give the value a Canoa type." | write the type found; none for a foreign value | 12.6 |

### 17.2 Warnings

| Name | Step | Message template | Fix | Section |
| --- | --- | --- | --- | --- |
| `let-never-changes` | 3 | "`<name>` never changes. Write `const`." | write `const`; safe | 15 |
| `redundant-null-check` | 3 | "`<expr>` is a `<type>` and is never `null`, so `<op>` does nothing." | remove the operator; safe | 6.6, 7.1, 15 |
| `unused-binding` | 3 | "`<name>` is never read." | rename it to `_` | 15 |
| `unused-import` | 3 | "`<name>` is never used." For an import with no names: "This import names nothing, and a file runs no code when another file imports it." | remove it; safe | 15 |
| `unused-declaration` | 3 | "`<name>` is never used in this module." | remove it | 15 |

### 17.3 Diagnostics that other chapters define

Steps 1 to 3 also find these, and they are reported with the diagnostics of their file (section 2.1). Their messages and fixes are in the chapter named.

- `values-and-ownership.md`: X1 to X6, the no-cycle rule of VAL7 and the dead-change error of VAL9 (section 14.3).
- `execution.md`: the errors of `try` (section 6.1: `try-outside-result`, `try-on-optional`, `try-error-type` and `try-generic-error`, CN2619 to CN2621 and CN2625), the operands of `await` and `spawn` (sections 7.1 and 7.3), `spawn` in a top-level initializer (section 4.5), the forms of `main` and the entry module (sections 3.1 and 3.2), and the names of tests (section 8.1).
- `interop.md`, section 13: the entries of `extern fn` and `extern type`, the rest and pattern parameters of an `extern fn`, raw text, the names of `#if` conditions, two declarations in `#if` branches with different signatures, the forms of foreign imports, a Canoa value assigned to a foreign `let`, the operand of `as`, a `Task` from a foreign value, attributes, the pattern parameters of a `public` function, and an `&` parameter of function type and a `Json` constraint at the boundary.
- `typescript-forms.md`: each row of SYN14. The checker finds some of them, for example the own rows `ts-floating-call`, `ts-await-sync` and `ts-then` (CN2701 to CN2703; section 11.5; ASY1), and the types `any`, `unknown`, `object`, `number` and `undefined`. The parser finds the others, for example `-2 ** 2` (`ts-unary-power`) and `count++` inside an expression (`ts-pre-increment`) (`grammar.md`, section 9.4).
- `numbers-and-text.md`: the conversions that are errors (`int(x)` of a `float` names the four rounding functions), the members of `Math`, and the escapes of string literals.
- `prelude-and-std.md`: a form of the prelude dialect in a user file (section 2.2), which gives the error of the user rule that covers it, else the message of CD-prelude-2; a call with parentheses of a `@property` member (section 2.2, point 2), and a receiver whose type argument does not meet the constraint of a constrained `impl` (section 2.2, point 6).
- `grammar.md`: every error of the syntax, for example a missing comma after an expression arm, a reserved word of SYN4 used as a name, and `fn f(): R => expr` (`fn-expression-body`, section 5.4, rule 5).
- `../targets/rust.md`, `../targets/swift.md` and `../targets/kotlin.md`: the target names of MOD5 (section 3.9, point 3).

## 18. Chapter decisions

These rules are chapter decisions: the decisions do not fix them, and this chapter fixes them with the simplest rule that fits the goals and the decisions around them. The design lead ratifies or changes each one. Other chapters cite these IDs, so an ID is never given to another rule: a rule that another chapter now fixes stays in the table as "withdrawn". A rule that a decision now fixes stays in the table as "ratified", with the name of that decision, and a rule that a decision changed stays as "replaced". The text of the chapter then cites the decision.

| ID | Rule | Section |
| --- | --- | --- |
| CD-types-1 | Step 2 records its errors with the signatures, each with its declaration and the part of it, and each one is reported with the diagnostics of the file that holds the declaration, at the span of the part. | 2.1 |
| CD-types-2 | Withdrawn: the configurations are those of `interop.md`, section 7.2 (CD-interop-28). | 2.4 |
| CD-types-3 | Two declarations of one name in `#if` branches with disjoint sets (CD-interop-31) have equal signatures for every kind of declaration: the same kind, visibility, type parameters and constraints, parameter types, modes and default marks, result type and `async`, fields with their marks, or variants with their payload fields. | 2.4 |
| CD-types-4 | A name has at most one declaration in one scope, across the type space and the value space. | 3.1 |
| CD-types-5 | Ratified: now SYN3. | 3.2 |
| CD-types-6 | An expression searches the value spaces first, then the type spaces; a type name stands in an expression only as a `construct` callee or as the qualifier of `T.name`. | 3.2 |
| CD-types-7 | A `ts:` name in a type expression is the error `foreign-name-as-type`; the fix declares an `extern type`. | 3.2 |
| CD-types-8 | Ratified: now SYN3. | 3.3 |
| CD-types-9 | The scope of a local binding is its whole block; a use above the end of its declaration is an error, also in a lambda and in its own initializer. | 3.4 |
| CD-types-10 | An importer of the re-exporting module can import a re-exported name as if that module declared it with `export`; the name still denotes the original declaration, a re-export adds nothing to the native API (the TypeScript output still writes it, FFI8), and the name does not enter the scope of the re-exporting module. | 3.5 |
| CD-types-11 | A `public` declaration is also exported. | 3.6 |
| CD-types-12 | The signature of an `export` declaration names only types that an importer can name, and the type parameters of the declaration. | 3.6 |
| CD-types-13 | A function of an `impl` takes no visibility word. | 3.6 |
| CD-types-14 | All member names of a type are unique, except two functions in `#if` branches with disjoint configuration sets (CD-types-3); payload fields of two different variants may share a name. | 3.7 |
| CD-types-15 | A static function without a call is a function value. | 3.7 |
| CD-types-16 | A read of a payload field needs exactly one variant; a `match` arm with alternatives binds a field of several variants. | 3.7 |
| CD-types-17 | A label stands only on `for` and `while`. | 3.10 |
| CD-types-18 | A type expression never infers a type argument. | 4.2 |
| CD-types-19 | The names of parameters do not count for the identity of function types. | 4.3 |
| CD-types-20 | `type X = { ... }` declares a named record, and every other right side an alias; an alias may have type parameters. | 4.4, 4.9 |
| CD-types-21 | Ratified: now SYN11. | 4.4 |
| CD-types-22 | An inline record type may have optional fields and has no defaults (`inline-record-default`). | 4.4 |
| CD-types-23 | An enum has at least one variant; payload fields have no `?` and no default; a raw-value enum has different literal raw values, no payload and no type parameter. | 4.5 |
| CD-types-24 | Replaced: now TYP5. A tuple is read with a pattern or with an `int` literal index in range. | 4.7 |
| CD-types-25 | Ratified: now TYP6 for the function type (no `&`, default or rest parameter). A function with an `&` parameter is not a value (`amp-function-value`), and a function with a default or a rest parameter, used as a value, has the function type of all its parameters, the rest parameter as an array. | 4.8 |
| CD-types-26 | An `async` function type is met only by an `async` function, and the reverse. | 4.8 |
| CD-types-27 | Withdrawn: an `extern type` has no type parameters by CD-interop-10. | 4.10 |
| CD-types-28 | `{foreign}` is never a part of another type; a literal outside a foreign argument position that would hold a foreign value with no expected type is `foreign-needs-type`. | 4.10 |
| CD-types-29 | `void` stands only as a result type, in `Task<void>` and in `Result<void, E>`; a `void` payload takes no argument. | 4.11 |
| CD-types-30 | `never` fits every type; code after `return`, `break`, `continue` and a call of a named `never` function is not reachable, except after a `spawn` of it (CD-types-76). | 4.11 |
| CD-types-31 | Ratified: now TYP8. | 5.1 |
| CD-types-32 | `null` with no expected type is the error `null-no-type`. | 5.2 |
| CD-types-33 | An array literal builds only an array or a tuple, and a spread in it is an array; an expected `Set` or `Map` is the error `array-for-collection`. | 5.2, 6.7 |
| CD-types-34 | One join rule types the elements of an array literal, the branches of `? :`, the arms of a `match`, the operands of `??` and the `return` values of a lambda, in any order. A trial with no diagnostic decides whether the context forms join; a literal with `.` or an exponent turns an `int` join into `float`; context forms with no type give one error and `{error}`. | 5.3 |
| CD-types-35 | A spread argument stands only for a rest parameter, at any place among its arguments. For the rest parameters of the core library (`push`, `unshift`, `splice`, `concat`) it stands last. **Why:** a list of parts often stands between two others (`ul(head, ...rows, foot)`), and an array literal has allowed it at every place. | 6.4 |
| CD-types-36 | Generic inference is the algorithm of section 6.4: tight and loose candidates; a tight candidate from the expected type counts with those of the arguments, a loose one only when nothing else binds; number literals after the other arguments, and a literal with `.` turns a loose `int` into `float`; lambdas in rounds. | 6.4 |
| CD-types-37 | A lambda whose expected result type is `void` has a body that is legal as a statement. | 6.5 |
| CD-types-38 | An operand `null` of `==` or `!=` makes a test of `null`; the other operand must be optional, foreign or `{error}`, else it is the error `never-null`, or `optional-of-type-parameter` on a type parameter that can be bound to an optional type (TYP4). | 6.6 |
| CD-types-39 | An optional chain ends at the first `null` and has the type `opt(X)`; a postfix `!` inside the chain belongs to it; `?.` on a value that is not optional is a warning, except on a value of a type parameter, which has no member, no index and no call. | 6.6 |
| CD-types-40 | An index of a fixed-width type is the error `fixed-width-mismatch`, with the fix `int(i)`. | 6.6 |
| CD-types-41 | `v is .V` also takes an optional enum; it is `false` for `null`. | 6.6 |
| CD-types-42 | Ratified: now TYP2. | 6.7 |
| CD-types-43 | A name bound by a `let` pattern is a `let` binding. | 6.8 |
| CD-types-44 | `for (let x of e)` and `for (var x of e)` are the error `for-let`. | 6.8 |
| CD-types-45 | Ratified: now VAL4. | 7.1 |
| CD-types-46 | Ratified: now TYP9. | 8.1 |
| CD-types-47 | `p?.f != null` narrows both `p` and `p.f` on its true edge. | 8.3 |
| CD-types-48 | A `match` arm narrows its subject to its cases minus the cases of the earlier total arms without a guard; a record or tuple pattern excludes `null`, and total record, tuple and alternative patterns count as total arms. | 8.3 |
| CD-types-49 | Ratified: now TYP9. | 8.3 |
| CD-types-50 | Ratified: now TYP9. | 8.4 |
| CD-types-51 | The read of a `@property` member is not a call. | 8.4 |
| CD-types-52 | Ratified: now SYN6. | 9.1 |
| CD-types-53 | A refutable pattern in a binding, a parameter or a `for` head is an error. | 9.2 |
| CD-types-54 | Only `bool`, enums, optionals, tuples and records have a finite set of constructors. | 9.4 |
| CD-types-55 | The exhaustiveness of a `match` on a tracked path uses its possible set: `cons` of the subject column holds only the cases in the set, and `E?` lists the variants of `E` and `null` as its constructors. | 9.4 |
| CD-types-56 | The witnesses of `non-exhaustive` come from the algorithm `W`; the message names at most three; the fix adds one arm with `trap("not handled")` for each, or one `_` arm when there are more, and is not safe. | 9.4 |
| CD-types-57 | Ratified: now TEST2. | 9.5 |
| CD-types-58 | In a `match` that is a statement, each expression arm is legal as a statement. | 9.6 |
| CD-types-59 | An `impl` writes the type parameters of its type with the names and the order of the declaration and with no constraint; inside it they have the constraints of the declaration. | 10.1 |
| CD-types-60 | Ratified: now TYP7. | 10.1 |
| CD-types-61 | A type that holds itself has the greatest solution. Replaced in part: now STD3 for a `void` part, which has every capability except `Json`, and TYP7 and STD3 for a record or an enum with no finite value, which is not `Json` (lead decision L12). | 10.2 |
| CD-types-62 | Ratified: now TYP4. | 10.4 |
| CD-types-63 | A generic function used as a value takes its type arguments from the expected function type; a prelude name with two declarations takes the one whose number of parameters fits; otherwise `generic-value-no-type`. | 10.6 |
| CD-types-64 | A rest parameter is the last, has an array type, and has no default and no `&`. | 11.1 |
| CD-types-65 | A default value sees the type parameters of its function. | 11.1 |
| CD-types-66 | `while (true)` is the one constant condition of reachability. | 11.4 |
| CD-types-67 | Ratified: now TEST2. | 11.4 |
| CD-types-68 | An `impl` stands in the module of its record or enum and never names an alias; a module may hold several `impl` blocks for one type. | 12.3 |
| CD-types-69 | An exported binding without a written type has a number literal (also with `-`), a string literal, a template with no hole, `true`, `false` or a `char` literal; an exported `const` whose initializer is a lambda is `exported-lambda`, also with a written type (SYN4). | 12.6 |
| CD-types-70 | The content of the summary is the list of section 13.1, and nothing else; it holds no span. | 13.1 |
| CD-types-71 | A field is indirect when its type holds, by value, a declaration of the same strongly connected component. | 13.2 |
| CD-types-72 | The warnings `redundant-null-check`, `unused-binding`, `unused-import` and `unused-declaration`; `let-never-changes` covers a local `let` and a private top-level `let`; no warning names a binding or an expression of type `{error}`. | 15 |
| CD-types-73 | In a binary operator, a number literal with `.` or an exponent whose other operand is an `int` takes `float`, and the `int` converts. | 6.6 |
| CD-types-74 | A write through `p!` does not end the narrowing facts of `p`. | 8.4 |
| CD-types-75 | Ratified: now TYP9, point 4, with the hidden calls of VAL8. | 8.2, 8.4, 13.1 |
| CD-types-76 | The control-flow graph reads no type: it cuts the normal edge after `return`, `break`, `continue` and a call whose callee is a name of a function declaration with the declared result type `never`, and never after a method call, a call of a function value or the call of a `spawn`. | 4.11, 11.4, 14.2 |
| CD-types-77 | Ratified: now MOD1. | 3.5 |
| CD-types-78 | Ratified: now TYP9. | 8.5 |
| CD-types-79 | `self` and `&self` stand only as the first parameter of a function of an `impl`; elsewhere they are the error `self-position`. | 11.1 |
| CD-types-80 | A generic type or function that comes back to itself with larger type arguments each time is the error `growing-type-arguments`; every other form of generic recursion is legal (the proposal of O15). | 4.4, 10.1 |
| CD-types-81 | A foreign argument whose parameter type holds a type parameter takes the type that the expected type of the call gives to the parameter; a type that only another argument gives does not count, because no Canoa type is written then. | 4.10, 6.4 |
| CD-types-82 | `Map()` and `Set()` without type arguments are context forms, as `[]` is: they take their type from an optional `Map` or `Set`, from the payload of a variant and from a join. So `groups.get(k) ?? Map()` and `r.tags = Set()` with `tags?: Set<string>` need no type arguments. | 1.1, 5.2, 5.3 |
| CD-types-83 | `never` has the capabilities `Equatable`, `Hashable`, `Comparable` and `Display`, and not `Json`: a `never[]` compares, sorts and prints as an empty array, and `never` can be a key type. | 10.2 |
| CD-types-84 | The conversion to a function type with more parameters reads the types, not the form of the expression. A value of the type `F?` is not a function value: `F?` does not fit `G?` where `G` has more parameters, because no conversion exists inside a type. | 5.1 |
| CD-types-85 | The function type of a prelude callback flows into a generic call that stands there, also while its result is open: a lambda argument for the type parameter takes it and gives the result (TYP8). A type parameter that nothing gives is `cannot-infer`. The parameter of a function of the program keeps the plain rule: its own open type parameters give no expected type to a call. | 6.4 |
| CD-types-86 | A payload field is assigned, passed with `&` or changed by a `&self` method only when the fact of its variant holds where the access starts (VAL12): after the value, the indexes and the other arguments. A call, a lambda or an `await` there ends the fact as it does in a statement before. A lookup `m.get(k)!` that is a step of the place ends none. An optional needs no such rule, because its access has a check that traps. | 7.2, 8.2, 8.8 |
| CD-types-87 | A variant can have the mark `from`: `enum Child { from Words(text: string?), from Number(n: float), from Live(text: () => Text), Comment(text: string) }`. Where the enum is expected, a value without a variant takes the marked variant of its kind, and the checker writes the variant (`"a"` is `.Words("a")`). The kinds are `null`, `bool`, number, `char`, `string`, `Bytes`, function, record, list, `Map`, `Set`, and each enum and foreign type by itself. No two marked variants of an enum take one kind (`from-variant`, at the declaration), so a new mark never changes in silence the variant that a value takes. The enum stays the expected type of a call, so a program that compiles also compiles after a mark. One step only, and never inside a type; a spread converts each element. **Why:** the POC did this for every enum and by the one payload type that fitted (NS 42), so the reader could not see it in the declaration, a new variant changed or broke calls elsewhere, and the order with the other conversions was not given. The mark, the kinds and the place in the list of section 5.1 answer the three points. A function whose arguments are of several kinds, as a builder of a page, of a query or of a log line, needs one constructor for each argument without it. | 4.5, 5.1, 5.4 |
| CD-types-88 | A record literal where `E[]` is expected, and `E` is an enum, is the list of the variants that its entries name, in the written order: `{ id: "a" }` is `[.id("a")]`. An entry with a quoted name is the marked variant with the payload fields `(name: string, value: V)`; without one it stays the error `quoted-field`. **Why:** a type with many optional names (the attributes of an element, a style, the options of a client) as a record holds every absent field in memory, loses the order, and cannot be listed without reflection; as a list of variants it needs the name of the variant two times (`.id`, brackets) and has no form for `"data-id"`. | 5.5, 6.7 |

