# The Rust target

Status: draft 1 of the target chapter for Canoa 0.1. This chapter gives the exact Rust text that the printer of the Rust target writes, the runtime that the text uses, and the checks that the text passes. It follows the decisions in `../decisions/` (mainly TGT, MOD, VAL, ASY, ERR, FFI, NUM, STR and STD) and the chapters in `../language/` and `../toolchain/`. When this chapter and a decision differ, the decision holds, and section 18 lists the difference. A gap that no decision covers is filled by a chapter decision `(CD-rust-<n>)`; section 17 lists them all.

Words in **bold** are defined where they stand. `[0.1]` is the scope of this chapter. `[next]` and `[later]` mark forms of later versions; this chapter only names them.

## Contents

1. [Terms and scope](#1-terms-and-scope)
2. [Toolchain and settings](#2-toolchain-and-settings)
3. [Files, modules and names](#3-files-modules-and-names)
4. [Type mapping](#4-type-mapping)
5. [Declarations](#5-declarations)
6. [Derived functions](#6-derived-functions)
7. [Statements and expressions](#7-statements-and-expressions)
8. [Numbers](#8-numbers)
9. [Ownership marks](#9-ownership-marks)
10. [Async](#10-async)
11. [Start, traps and libraries](#11-start-traps-and-libraries)
12. [The runtime](#12-the-runtime)
13. [The intrinsic table](#13-the-intrinsic-table)
14. [Costs](#14-costs)
15. [The shared sample](#15-the-shared-sample)
16. [Other checks](#16-other-checks)
17. [Chapter decisions](#17-chapter-decisions)
18. [Problems found in decisions and chapters](#18-problems-found-in-decisions-and-chapters)

## 1. Terms and scope

- **Printer**: the function of the Rust emitter that turns the legalized IR of one module into the text of one Rust file (`../toolchain/ir.md`, section 12). It decides no name and no number (TGT7).
- **Module file**: the Rust file of one Canoa module, `<out>/<path>.cn.rs`.
- **Root file**: `<out>/cn_root.rs`, the module tree of the build unit (PRJ7).
- **Runtime**: the file `<out>/cn_rt.rs`, the Rust module `crate::canoa::cn_rt` (TGT6). A **runtime part** is a named group of runtime items (section 12.1).
- **Host crate**: the Cargo crate of the user that includes the root file. Canoa never edits its manifest (G7).
- **Plain type**: a type of the class plain of `../language/values-and-ownership.md`, section 3.1: a number, `bool`, `char`, an enum without payload, and a tuple, optional or enum whose parts are all plain and that has no indirect field. A record and a type parameter are never plain. A plain type is `Copy` in Rust (CD-rust-1). A `Copy` type need not be plain: `cn_rt::CnRange` is `Copy`, and a range is shared heap.
- **Read-only parameter**, **`&` parameter**, **owned parameter**: the three parameter kinds of VAL4.
- **View**: a Rust reference that the printer writes where the IR marks a view (`@view`, VAL5).
- **Cell**: a `std::cell::Cell` or `std::cell::RefCell` that holds a shared value: a top-level `let`, a lazy cell, or a captured variable that a closure writes (TGT3).
- **Native entry**: the Rust function that native code calls for a `public` function (`../language/interop.md`, section 10.1).
- **TEST3 check**: `rustc --edition 2024 -D warnings` on one file with `#![forbid(unsafe_code)]` (TEST3).
- **Target table**: the table of the target forms in `../toolchain/ir.md`, section 11.1. "Row n" means a row of that table.

The Rust target covers native programs and libraries on 64-bit platforms (TGT3).

## 2. Toolchain and settings

### 2.1 Language, floor and word size

| Item | Value | Source |
| --- | --- | --- |
| Edition | 2024 | TGT3 |
| Floor (`rust-version`) | 1.98 | TGT3 |
| Features | stable only | TGT3 |
| Toolchain of the checks in this chapter | rustc 1.100.1 (section 16) | |
| Word size | 64 bits only | TGT3 |
| Unsafe code | none: `#[forbid(unsafe_code)]` on `mod canoa` | TGT3, TEST3 |
| Settings of the host crate | never relied on: the text compiles under the lint levels and the flags of any host | TGT1 |

The runtime holds `const _: () = assert!(usize::BITS == 64);`. A 32-bit target fails at compile time with that line.

### 2.2 The flags and the two attribute lists

The TEST3 check runs `rustc --edition 2024 -D warnings` on one file. In a Cargo build the host crate chooses its own flags; the printed text has no warning under `-D warnings` with or without `-O`.

The root file puts two attributes on `mod canoa` (R2-048):

```rust
#[allow(dead_code, unused_variables, unused_assignments, unreachable_code, bindings_with_variant_name, non_snake_case, non_camel_case_types, non_upper_case_globals)]
#[forbid(unsafe_code)]
```

The reason for each lint in the first list:

| Lint | Why the printed text can raise it |
| --- | --- |
| `dead_code` | The printer writes the derived items and the codec impls of every type, used or not (L11), and a private function may be unused in one configuration of `#if`. |
| `unused_variables` | Canoa allows a parameter or a binding that the body never reads, and the printer keeps every name (TGT7). |
| `unused_assignments` | Canoa accepts a first value that no path reads (`let x = 0`, then `x = f()`): the dead-change error of VAL9 covers only changes (R2-048). |
| `unreachable_code` | `match e {}` around a call whose result type is `Infallible` (section 4.3): below 1.100 it is an enum with no variant, and rustc reports the match as unreachable (R5-057). |
| `bindings_with_variant_name` | A variant and a local keep their Canoa spelling, so a local can have the name of a variant of its own type (`const up: Dir = Dir.up`). rustc makes this an error (E0170), because a pattern `up` with no path would bind a name; each printed pattern of a variant has its path. |
| `non_snake_case` | Names that are not `public` keep their Canoa spelling (`firstValid`, `bestSize`), and derived names hold a type name (`cn_show_Item`). |
| `non_camel_case_types` | A Canoa type name keeps its spelling and may start with a small letter, and PRJ7 names inline record types `CnRec_x_y`. |
| `non_upper_case_globals` | The storage of a lazy cell is a `static` with a made name (`cn_cell_table`, section 5.7). |

The second list stands on the `mod` of a module that holds `#if` with a native condition (`native_if`, SYN13):

```rust
#[allow(unused_mut, unused_imports)]
```

A branch that the native build drops can hold the only write of a `let mut` binding (`unused_mut`) or the only use of an import (`unused_imports`). No other module gets this list. Every other lint stays on, so `-D warnings` still checks the decisions about local variables (TEST7, point 2).

`#[forbid(unsafe_code)]` stands on `mod canoa`, so no generated item and no raw block can use `unsafe`. The host crate root can add `#![forbid(unsafe_code)]`; the TEST3 file has it.

### 2.3 What generated code never uses

Generated code and the runtime never use:

1. `unsafe`, `static mut`, raw pointers, `std::mem::transmute`, `#[no_mangle]` and `extern "C"`.
2. Unstable features (`#![feature]`), build scripts and procedural macros.
3. Threads, `Mutex` and atomics in module code, and `Arc` anywhere: the output, its runtime included, holds no `Arc` (TGT3, "Reference counts"), except the one waker of the main task (section 10.4; CD-rust-42). The isolate is one thread (FFI10). The runtime uses one `OnceLock` for the thread of the isolate, one for the start of `time.monotonic`, and one for the function of a host (section 7.4; CD-rust-46).
4. `std::collections::HashMap` and `HashSet` for Canoa maps and sets; their order is not the insertion order (TYP7). The runtime uses them nowhere.
5. `format!`, `println!` and the other formatting macros. Text is built in a `String` with the writers of the runtime (STR4). Two exceptions: the runtime function `write_float` writes `{}`, `{:e}` and `{:.*e}` of `abs(x)` with `write!` to get the shortest digits of a `float` that is no short decimal (section 15.4; `../language/numbers-and-text.md`, section 7.2), and `unreachable!()` with no argument: the IR node `Unreachable` prints `unreachable!();` (section 7.1), and the second destructuring of a consumed `match` ends with `else { unreachable!() };` (section 9). No path reaches these lines, so they never format a message.
6. `.unwrap()` and `.expect()` on a value that the IR does not prove present. An unproved unwrap prints `cn_rt::unwrap` (section 7.3).
7. `as` casts that can lose a value, except after the range test of the same printed form (section 8).
8. `catch_unwind` outside the runtime.
9. `std::process::exit` outside the runtime and `src/main.rs`.
10. Crates other than the ones of section 2.4.

### 2.4 Cargo: dependencies, profile and panic strategy

A build unit whose runtime has no part `task` has no dependency (TGT6). A build unit whose runtime has `task` (section 12.1) needs the line of the first block. One that calls `http.serve` needs the four lines of the second block; tokio also turns on `net`. `canoa new` writes them into `Cargo.toml` of the template `api` (`../toolchain/cli-and-projects.md`, section 10.3). `canoa check` and `canoa build` warn for a missing line and for each required feature that a listed line does not turn on; `native-dependency-missing` prints the required line byte for byte (section 14.1 of that chapter). The compiler never edits a manifest (G7).

```toml
[dependencies]
tokio = { version = "1.54", features = ["rt", "sync", "time"] }
```

```toml
[dependencies]
tokio = { version = "1.54", features = ["rt", "sync", "time", "net"] }
hyper = { version = "1.13", features = ["server", "http1"] }
hyper-util = { version = "0.1.21", features = ["tokio"] }
http-body-util = "0.1.5"
```

`sync` is needed for `tokio::sync::Notify` (section 10.2). The feature `full` of tokio 1.54.1, hyper 1.13.0 and hyper-util 0.1.21 holds every feature this section names for its crate, so a line with `"full"` needs no other feature (R5-117). The floors of these crates are below 1.98: tokio 1.85, hyper 1.63, hyper-util 1.85, http-body-util 1.61. `LocalRuntime` is stable from tokio 1.51.0.

The release profile of the template:

```toml
[profile.release]
opt-level = 3
lto = "fat"
codegen-units = 1
```

The panic strategy stays `unwind`, the Cargo default (execution.md, section 5.10). With `panic = "abort"` the panic hook of the start function ends the process with status 70 at every trap (section 11.2).

## 3. Files, modules and names

### 3.1 Output layout and the module tree

`<out>` is the output folder of the Rust target: `$OUT_DIR/canoa` for a build script, or the folder that `"out"` names in `canoa.json` (for example `src/canoa`).

| File | Rust module | Content |
| --- | --- | --- |
| `<out>/cn_root.rs` | `crate::canoa` | the root file: the module tree and `cn_isolate` |
| `<out>/cn_rt.rs` | `crate::canoa::cn_rt` | the runtime (TGT6) |
| `<out>/cn_rec.rs` | `crate::canoa::cn_rec` | the inline record types and their codecs (PRJ7, L12) |
| `<out>/cn_test.rs` (with `options.tests`) | `crate::canoa::cn_test` | the test program and `cn_test_main` (section 5.10) |
| `<out>/<path>.cn.rs` | `crate::canoa::<path as modules>` | one Canoa module |

MOD5 maps the module `<path>` to `canoa::<path>`. Each `/` of the path is one level of `mod`, and each `-` of a file name becomes `_` (MOD5). A folder level is a `pub mod <name> { ... }` with the modules of the folder inside it. A path part that is a Rust keyword is written `r#<part>` (MOD5), for example `r#gen` for `gen.cn` (`gen` is reserved in edition 2024). A module file `ui.cn` and a folder `ui/` give one `pub mod ui { ... }` that holds the `include!` of `ui.cn.rs` and then the child modules. A child module of `ui` is a module file or a folder in the folder `ui/`, by its Rust name (after `-` becomes `_`). A name of the Rust type name space of `ui.cn` (a record, an enum, an alias or an `extern type`), declared or imported, that is the Rust name of a child module is the error `rust-child-module-name` in a build unit with the Rust target, because types and modules share one Rust name space (E0428, E0255): "`<name>` has the Rust name of the child module `<module>`; rename one of them." A function, a `const`, a `let` and an imported function may have that name, because Rust keeps values apart from modules. A child module whose Rust name is a type or trait name of the prelude list of section 3.5 (`Option`, `Result`, `String`, `Vec`, `Box`, `Clone`, `Copy`, `PartialEq`, `Eq`, `Fn`, `FnMut`, `FnOnce`, `Drop`, `Default`, `Iterator`, `IntoIterator`, `ToString`, `Send`, `Sync`, `Sized`), or `std`, is the same error when `ui.cn` exists, because the code of `ui.cn` stands in the same Rust module and its output does not depend on the folder (MOD6): "The module `<module>` has the Rust name `<name>`, which the generated code of `<parent>` uses; rename one of them." This mistake names two files (`../language/diagnostics.md`, section 2.3, rule 6): it stands at offset 0 of the child module file, or of the first module file of a child folder in the byte order of the workspace paths, with a label at offset 0 of `ui.cn`. A child module `Some`, `None`, `Ok`, `Err`, `drop` or `core`, or one with the name of a primitive type, is no error: rustc keeps modules apart from values and primitive types, and the printer writes no path from `core`. (CD-rust-14)

### 3.2 The root file and `include!`

The root file of a build unit with the modules `shapes` and `ui/list`:

```rust
// Generated by canoa from canoa.json. Do not edit.
#[allow(dead_code, unused_variables, unused_assignments, unreachable_code, bindings_with_variant_name, non_snake_case, non_camel_case_types, non_upper_case_globals)]
#[forbid(unsafe_code)]
pub mod canoa {
    pub mod cn_rt {
        include!("cn_rt.rs");
    }
    pub mod cn_rec {
        include!("cn_rec.rs");
    }
    pub mod shapes {
        include!("shapes.cn.rs");
    }
    pub mod ui {
        pub mod list {
            include!("ui/list.cn.rs");
        }
    }

    // canoa.json
    pub fn cn_isolate() {
        cn_rt::isolate()
    }
}
```

`include!` reads a path relative to the file that holds it, so the root file and the module files stay in `<out>`. A module with `native_if` gets `#[allow(unused_mut, unused_imports)]` on the line before its `pub mod`. Every module is `pub mod`: item visibility (section 3.4) controls what native code sees. In a test build the root file also holds `pub mod cn_test { include!("cn_test.rs"); }` right after `cn_rec` (section 5.10).

Each hand-written file that a module imports with `rust:./` (`../language/interop.md`, section 5.1, rule 7) adds three lines after the module `canoa`. It stands outside `canoa`, because that module forbids `unsafe`:

```rust
#[allow(dead_code)]
#[path = "cn_native_file.rs"]
pub mod cn_native_file;
```

The host crate includes the root file once, at its crate root:

| Output | `src/lib.rs` |
| --- | --- |
| `$OUT_DIR/canoa` (build script) | `include!(concat!(env!("OUT_DIR"), "/canoa/cn_root.rs"));` |
| `"out": "src/canoa"` | `include!("canoa/cn_root.rs");` |

A program adds `src/main.rs` (section 11.1):

```rust
fn main() {
    std::process::exit(app::canoa::shapes::cn_main(std::env::args_os()))
}
```

`app` is the name of the library crate in `Cargo.toml`, and `shapes` is the module with `main`.

### 3.3 The head of a module file

A module file starts with the header of PRJ6 and one `use` line:

```rust
// Generated by canoa from src/shapes.cn. Do not edit.
use crate::canoa::cn_rt;
```

The path in the header is the path of the source file relative to the package root. The runtime and the files of PRJ7 have the header `// Generated by canoa from canoa.json. Do not edit.`

An `import` of names of another module prints one `use` line after it, with the names in the order of the source:

```rust
use crate::canoa::geometry::{Point, area, cn_show_Point};
```

The line holds the types, the functions and the derived items that the module uses. It holds no `const` and no `static`: a use of a top-level binding of another module prints its full path (section 3.6). A module of a dependency package has the package name as its first path part (MOD1).

Each top-level item starts with a position comment `// <path>:<line>`, the line of the Canoa declaration. A method inside `impl` has the comment on the line before its `fn`. Consecutive methods of one type are printed in one `impl <Type> { ... }` block. A made item has the line of the span of its `Origin::Made` (`../toolchain/ir.md`, section 4.1, rule 6): a derived item of a named type has the line of the type, and a numbered item has the line of the node that first needs it: an item of a structural type, and the JSON item of a named type with its type arguments put in, also of a type of this file (`../toolchain/ir.md`, sections 4.1, rule 6, and 8.4, rule 5). In the sample, `cn_show_4` has line 7 (the text of `Item` needs the text of `string[]`), and `cn_show_8` has line 79 (`print(byTag)`).

### 3.4 Visibility

| Canoa | Rust |
| --- | --- |
| no word (private to the module) | no visibility word |
| `export` | `pub(crate)` |
| `public` | `pub` |
| a field | the visibility of its type |
| a method or static function in `impl` | the visibility of the type (MOD2) |
| a derived item and a codec impl of an `export` or `public` type | `pub(crate)` |
| a derived item of a structural type (numbered, `cn_show_4`) and the JSON items of a module | no visibility word |
| a native entry and `cn_main` | `pub` |
| the body `cn_b_<name>` of a `public` function | `pub(crate)` |

### 3.5 Names and reserved words

The printer writes each user name in one of these forms (MOD5):

1. A name that is not `public` keeps its Canoa spelling, except in rules 3 to 5.
2. A `public` name is converted: functions, fields, parameters and variables to `snake_case`, constants to `UPPER_SNAKE`; types and enum variants keep their names (MOD5).
3. The parameters of an `extern fn`, and its name, are `snake_case` in both forms (`../language/interop.md`, sections 3.2 and 3.3) (CD-rust-2).
4. A top-level `const` or `let` is `UPPER_SNAKE` (section 3.6) (CD-rust-3).
5. A type parameter whose name is in the prelude list below, is a primitive type of Rust or is `std` is `cn_<name>`, in every visibility (MOD5): a type parameter `Option` made the printed `Option<...>` E0109, `std` made `std::rc::Rc` E0220, and `usize` made `xs[i as usize]` E0277.

**The word split.** `snake_case` and `UPPER_SNAKE` split a name into words. A new word starts at an upper-case letter after a small letter or a digit, at an upper-case letter that a small letter follows after a run of upper-case letters, and after each `_`. Each word is written in small letters (`snake_case`) or capital letters (`UPPER_SNAKE`), and the words are joined with `_`. `addTodo` gives `add_todo`; `parseHTTPHeader` gives `parse_http_header`; `maxSize` gives `MAX_SIZE`. Two names of one scope that are equal after the conversion are an error in a build unit with the Rust target: "`<a>` and `<b>` have the same Rust name `<n>`." (CD-rust-2)

**Reserved words (issue 33).** A user name that is a Rust keyword of edition 2024 is written `r#<name>` at the declaration and at each use: a field access `x.r#type`, a record literal `T { r#type: v }`, a pattern, a call and a path (R1-033). The keywords: `as`, `async`, `await`, `break`, `const`, `continue`, `dyn`, `else`, `enum`, `extern`, `false`, `fn`, `for`, `gen`, `if`, `impl`, `in`, `let`, `loop`, `match`, `mod`, `move`, `mut`, `pub`, `ref`, `return`, `static`, `struct`, `trait`, `true`, `type`, `unsafe`, `use`, `where`, `while`, `abstract`, `become`, `box`, `do`, `final`, `macro`, `override`, `priv`, `try`, `typeof`, `unsized`, `virtual`, `yield`. `self`, `super`, `crate` and `Self` cannot take `r#`:

- as a module path part or a `public` name they are errors (MOD5);
- as a field or method name that is not `public`, the printer writes `cn_<name>` (`cn_self`, `cn_super`, `cn_crate`, `cn_Self`) at the declaration and at each use (MOD5);
- as a local, a parameter or a pattern name, the printer writes `cn_<name>` in the same way (CD-rust-4).

The names `None`, `Some`, `Ok` and `Err` are tuple or unit variants of the Rust prelude. A `let` binding with such a name is E0530, and a parameter with such a name is a pattern of the wrong type (E0308; checked in section 16). So a local, a parameter or a pattern name `None`, `Some`, `Ok` or `Err` is also written `cn_<name>` at the declaration and at each use (CD-rust-4).

**Prelude names.** These names of the Rust prelude can meet a user name: `Option`, `Some`, `None`, `Result`, `Ok`, `Err`, `String`, `Vec`, `Box`, `Clone`, `Copy`, `PartialEq`, `Eq`, `Fn`, `FnMut`, `FnOnce`, `Drop`, `Default`, `Iterator`, `IntoIterator`, `ToString`, `Send`, `Sync`, `Sized`, `drop`; and so can the primitive types `bool`, `char`, `str`, `f32`, `f64`, `i8`, `i16`, `i32`, `i64`, `i128`, `isize`, `u8`, `u16`, `u32`, `u64`, `u128`, `usize`. In a module that declares a type or a function with such a Rust name, or whose `use` lines bring one in, the printer writes each use of the Rust item with its full path: `std::option::Option`, `std::option::Option::Some`, `std::vec::Vec`, `std::iter::IntoIterator`, `std::primitive::i64`, and so on. The `use` lines hold every name of another module that the printed text writes, also a type that the source uses without an import (section 3.3; `../toolchain/ir.md`, section 11.3). When the module declares or brings in `std` or `core`, every path that the printer writes from `std` starts with `::` (`::std::rc::Rc`). A literal suffix (`42i64`) is no path and stays. (CD-rust-5)

**Methods named `clone`.** An inherent method comes before a trait method in a method call and in a path `T::clone`. So when the copied value has a named type whose `TypeDecl::clone_method` is set (`../toolchain/ir.md`, section 4.4), every copy that this chapter prints as `<e>.clone()` is printed `Clone::clone(r)`, with `r` the read-only form of `e` (section 4.1): `&e'` for a place and `e'` for a `&T`. Under the prelude rule it is `std::clone::Clone::clone(r)`. A copy of a value of a type parameter keeps `x.clone()`: a type parameter has no inherent method. (CD-rust-24)

**Methods named as a method of a prelude trait.** A call `x.f(a)` looks for a method that takes `x` by value, then `&x`, then `&mut x`, and at each step a trait method also fits. So `x.into(1)` took `Into::into` before a user method `into(&self, ..)`, and `x.clone(1)` took `Clone::clone` before a user method `clone(&mut self, ..)` (E0061). A call of a method with the Rust name `clamp`, `clone`, `clone_from`, `cmp`, `eq`, `ge`, `gt`, `into`, `le`, `lt`, `max`, `min`, `ne`, `partial_cmp`, `to_owned`, `to_string` or `try_into` is written with its path, `T::into(&x, 1i64)`, with the receiver in the form of an argument. (CD-rust-24)

### 3.6 Names of module state

A Rust `let` binding, a parameter or a pattern cannot have the name of a `const` or `static` item that is in scope: Rust reads the name as a constant pattern (E0005 for a `const`, E0308 for a `thread_local!` static; checked in section 16). Canoa allows a local to hide a top-level binding (SYN3). So:

1. A top-level `const` or `let` `x` has the Rust name `UPPER_SNAKE(x)`, in every visibility (CD-rust-3). `limit` gives `LIMIT`.
2. A module never imports a `const` or a `static` of another module with `use`. A use prints the full path: `crate::canoa::config::LIMIT`, `cn_rt::state(&crate::canoa::config::COUNT)`.
3. A local, a parameter or a pattern name that is equal to the Rust name of a top-level binding of its own module is an error in a build unit with the Rust target: "`<name>` has the Rust name of the top-level binding `<x>`; rename one of them." (CD-rust-3) The names of a top-level pattern are bindings and no locals, so `const [AA, BB] = pair` is legal.

The made names of a lazy cell (`cn_cell_<x>`, `cn_get_<x>`, section 5.7) hold the Canoa spelling of `x`.

### 3.7 Made names

The printer writes the made names of the IR (`../toolchain/ir.md`, section 12.5) with these spellings. It keeps every number.

| IR name | Rust spelling |
| --- | --- |
| `Temp { prefix, n }` | `cn_t<n>`, `cn_b<n>`, `cn_s<n>` (the text buffer of a template), `cn_i<n>`, `cn_w<n>` |
| `Label(n)` | `'cn_l<n>` (a Rust loop label) |
| `Derived { kind, of }` | `cn_<kind>_<T>`, `cn_<kind>_<n>` |
| `DefaultParam`, `DefaultField` | `cn_default_<func>_<i>`, `cn_default_<Owner>_<func>_<i>`, `cn_default_<Ty>_<field>` |
| `AppendForm` | `cn_<func>_into`, `cn_show_<T>_into`; a method `cn_<func>_into` of the type |
| `Holder`, `HolderField` | `cn_holder_<func>`, `result`, `p<i>` |
| `Out` | `cn_out` |
| `PatternParam { index }` | `cn_arg<index>` |
| `StatePattern { first }` | `cn_state_<first>` |
| `From(n)` | `cn_from<n>` |
| `Test { index }` | `cn_test_<index>` (CD-rust-9) |
| hidden parameter | `cn_p<i>_<k>` |
| lazy cell | `cn_cell_<x>`, `cn_get_<x>` |
| guard of an alias of module state | `cn_g<n>`, with the number of the local of the alias (section 7.5, rule 6) |
| body of a `public` function | `cn_b_<name>` |
| check line, host wrapper | `cn_check_<name>`, `cn_x_<name>` |
| the one-pass reader next to the JSON reader `cn_jsonr<n>` | `cn_jsonq<n>` (section 6.4, rule 2) |
| start function | `cn_main` |
| names that a printed form adds in its own scope | `cn_v`, `cn_o`, `cn_e`, `cn_k`, `cn_a`, `cn_a<i>`, `cn_f<i>`, `cn_size` (section 6.4), `cn_fn` (section 7.2); `cn_p`, `cn_all`, `cn_key`, `cn_next`, `cn_kind` and the constant parameter `CnQ` in `cn_jsonq<n>` |

`cn_a<i>` also names the arguments that the cell rule of section 7.5 evaluates first, inside the block of that form (CD-rust-6).

### 3.8 Where the printer writes a declaration name

The printer writes the Rust name of a declaration `T`, `f` or `x` in these places and in no other:

1. Every type position: a field, a parameter, a result, the type of every `let` (the printer always writes it), a generic argument (`Vec::<T>::new()`, `cn_rt::CnMap::<K, V>::new()`), and the type of a trait call (`<T as cn_rt::CnJson>::cn_jsonr(r)`).
2. A record literal `T { f: v }` and a record pattern `T { f: p }`.
3. A variant literal and a variant pattern: `T::V { f: v }` and `T::V`.
4. A static call `T::f(...)`. A method call `x.m(...)` writes no type name.
5. A call of a function `f(...)` and a function used as a value (`f`).
6. A use of a top-level binding (section 3.6) and of `cn_get_<x>()`.
7. A call of a derived item: `cn_cmp_T(a, b)`, `cn_show_T_into(cn_out, x)`.
8. The `use` line of an import (section 3.3), and the heads of `.canoa/api/rust.txt` (section 3.9).

### 3.9 The project files of PRJ7 and the recorded API

| File | Content |
| --- | --- |
| `<out>/cn_root.rs` | section 3.2 |
| `<out>/cn_rt.rs` | the runtime parts that the build unit uses (section 12.1) |
| `<out>/cn_rec.rs` | each inline record type of the build unit as a `pub struct` with `pub` fields and the name of PRJ7 (so a `public` signature can name it), its derived items, its `CnShow` and `CnCompare` impls when it has them, and its `CnJson` impl (L12). A build unit with no inline record type gets a file with the header only. |
| `<out>/cn_test.rs` (with `options.tests`) | section 5.10 |
| `.canoa/api/rust.txt` | the recorded API (MOD2) |

`src/main.rs` is not a project file. It is the entry file of the template `api`, which `canoa new` writes once, and then it is the user's file (MOD3, PRJ3; `../toolchain/cli-and-projects.md`, sections 10.3 and 12.3). `canoa init` never writes it (section 12.8 of that chapter).

A module that uses an inline record type writes `use crate::canoa::cn_rec::{<names>};`.

**The recorded API heads.** Each entry of `.canoa/api/rust.txt` is `<kind> <name>: <native text>` (`../language/interop.md`, section 10.2). The native text of each kind:

| Kind | Native text |
| --- | --- |
| `fn` | `pub fn add_todo(list: &mut Vec<Todo>, title: &str) -> Todo` |
| `fn` (a method) | `pub fn area(&self) -> f64`, with the name `Shape.area` |
| `fn` (generic) | `pub fn largest<T: Clone + cn_rt::CnCompare>(items: &[T]) -> Option<T>` |
| `fn` (async) | `pub async fn load(id: i64) -> String` |
| `type` (record) | `pub struct Todo { pub id: i64, pub title: String }` |
| `type` (alias) | `pub type Ids = Vec<i64>;` |
| `type` (`extern type`) | `pub type Clock = crate::host::Clock;` |
| `enum` | `pub enum Shape { Circle { radius: f64 }, Empty }` |
| `const` | `pub const LIMIT: i64` |

The runtime names that the heads use are fixed: `crate::canoa::cn_isolate`, `cn_rt::CnTrap`, `cn_rt::int_in`, `cn_rt::error_in`, `cn_rt::CnError`, `cn_rt::CnMap`, `cn_rt::CnSet`, `cn_rt::CnTask`, and the traits `cn_rt::CnCompare`, `cn_rt::CnShow` and `cn_rt::CnJson`. The Rust runtime has no `CnTuple2` to `CnTuple6`: those are runtime structs of Swift and Kotlin (TGT4, TGT5). A tuple in a Rust signature is a Rust tuple: `&(A, B)` as a read-only parameter, `(A, B)` as a result (FFI table of `../decisions/FFI-interop.md`).

The native entry of a `public` method takes the receiver in the read-only form of FFI9: `&self`, also on a plain enum (VAL5). The body keeps `self` (section 5.4).

An `extern` declaration that is not `public` has no line in the recorded API. The hover prints its entry with `ApiDecls::One`, using `../language/interop.md`, section 10.2, rule 6: the generated function head for an inline `extern fn`, the host function head for a host-form `extern fn`, and the alias for an `extern type`. The host forms `extern fn deviceName(): string` and `extern fn readSetting(key: string): Result<string, Error>` give `pub fn device_name() -> String` and `pub fn read_setting(key: &str) -> Result<String, impl std::fmt::Display>`.

### 3.10 The name space of a conformance case

With `EmitOptions::namespace` set (TEST1; `../toolchain/testing.md`, section 6.3), a case is the module `crate::canoa::<id>`. Its files and its own `cn_root.rs`, including its inline `cn_rec`, `cn_test` and module tree, stand under `<out>/<id>/`. Runtime paths stay `crate::canoa::cn_rt` and `crate::canoa::cn_isolate`. A case with host files is never built with a name space: FFI2 reaches a host function by a fixed name.

## 4. Type mapping

### 4.1 The table

The **owned form** is the type of a field, a `let`, a result and an owned parameter. The **read-only form** is the type of a read-only parameter and of a view. The **`&` form** is the type of a `&` parameter (section 9). A plain type is passed by value in every position except `&`.

| Canoa type | Owned form | Read-only form | `&` form |
| --- | --- | --- | --- |
| `int` | `i64` (NUM1: -2^53+1 to 2^53-1) | `i64` | `&mut i64` |
| `float` | `f64` | `f64` | `&mut f64` |
| `bool` | `bool` | `bool` | `&mut bool` |
| `char` | `char` | `char` | `&mut char` |
| `i8` `i16` `i32` `i64` | `i8` `i16` `i32` `i64` | same | `&mut` same |
| `u8` `u16` `u32` `u64` | `u8` `u16` `u32` `u64` | same | `&mut` same |
| `f32` | `f32` | `f32` | `&mut f32` |
| `string` | `String` | `&str` | `&mut String` |
| `void` | `()`; a `void` result prints no `->` | | |
| `never` | `std::convert::Infallible` (section 4.3) | | |
| `T?` | `Option<T>`; section 4.2 | `Option<&T>`; `Option<&str>` for `string?`; `Option<T>` for a plain `T` | `&mut Option<T>` |
| `T[]` | `Vec<T>` | `&[T]` | `&mut Vec<T>` |
| `[A, B]` (2 to 6 elements, TGT3) | `(A, B)` | `&(A, B)`; by value when every element is plain | `&mut (A, B)` |
| `Map<K, V>` | `cn_rt::CnMap<K, V>` | `&cn_rt::CnMap<K, V>` | `&mut cn_rt::CnMap<K, V>` |
| `Set<T>` | `cn_rt::CnSet<T>` | `&cn_rt::CnSet<T>` | `&mut cn_rt::CnSet<T>` |
| `Result<T, E>` | `Result<T, E>` | `&Result<T, E>` | `&mut Result<T, E>` |
| `Error` | `cn_rt::CnError` | `&cn_rt::CnError` | `&mut cn_rt::CnError` |
| `Task<T>` | `cn_rt::CnTask<T>` | `&cn_rt::CnTask<T>` | `&mut cn_rt::CnTask<T>` |
| `TextWriter` | `String` (`../language/numbers-and-text.md`, section 11.4) | `&String` (CD-rust-18) | `&mut String` |
| `Bytes` | `Vec<u8>` | `&[u8]` | `&mut Vec<u8>` |
| `Range` | `cn_rt::CnRange` (`Copy`) | `cn_rt::CnRange` | `&mut cn_rt::CnRange` |
| `json.Value` | `cn_rt::json::Value` (TGT6: the runtime holds the `std` types that a target lacks) | `&cn_rt::json::Value` | `&mut cn_rt::json::Value` |
| `json.JsonError` | `cn_rt::json::JsonError` | `&cn_rt::json::JsonError` | `&mut` |
| `http.Headers`, `http.Request`, `http.Response`, `http.FetchOptions`, `http.ServeOptions`, `http.HttpError`, `http.HttpErrorKind` | `cn_rt::http::Headers` and so on, with the same names | `&` of the owned form | `&mut` of the owned form |
| a record or an enum `T` | `T` | `&T`; `T` for a plain enum | `&mut T` |
| an inline record type | its PRJ7 name, from `crate::canoa::cn_rec` | as a record | as a record |
| an alias `A = U` | `A` (a Rust `type` alias) | the form of `U` | the form of `U` |
| a type parameter `T` | `T` | `&T` | `&mut T` |
| `extern type` (FFI9) | its native type | `&T` | `&mut T` |
| `(A) => R`, a parameter that the function only calls | `impl FnMut(A') -> R'`; `&mut dyn FnMut(A') -> R'` in a function with the fact `recursive` (TGT3) | | |
| `(A) => R`, every other place | `std::rc::Rc<dyn Fn(A') -> R'>` | `&std::rc::Rc<dyn Fn(A') -> R'>` | |
| `async (A) => R` | `std::rc::Rc<dyn for<'a> Fn(A'a) -> cn_rt::CnFuture<'a, R'>>`; `std::rc::Rc<dyn Fn(A') -> cn_rt::CnFuture<'static, R'>>` when no parameter form holds a reference (CD-rust-17) | | |
| a TypeScript foreign value (FFI5a) | none: `legalize` for Rust removes every `ts:` import and every use of it, which stand in `#if ts` branches; a foreign value in the Rust IR is an internal error | | |

`A'` is the read-only form of `A`; `R'` is the owned form of `R`. The parameter of a function value is read-only, so `(item: Item) => float` is `impl FnMut(&Item) -> f64` (VAL4). `impl FnMut` needs `mut` on the parameter name (`mut size: impl FnMut(&T) -> f64`). A parameter that the facts show is only called takes the `impl FnMut` form; in a function with the fact `recursive` it takes `f: &mut dyn FnMut(A') -> R'`, with no `mut`; every other function value takes the `Rc<dyn Fn>` form (TGT3, VAL7). A `public` signature always takes the `Rc<dyn Fn>` form, because it takes every function parameter as kept (MOD2, VAL5). The function types of this table, the cell of a local with `LocalRepr::Cell` (section 7.5), the handle `CnTask` (section 10.2) and a capture of an `async` lambda (section 9, CD-rust-33) are the only `Rc` forms of the Rust output; the output holds no `Arc` but the one of CD-rust-42 (TGT3, "Reference counts"). Module state (section 5.7) and a local with `LocalRepr::StackCell` (section 7.5) hold no `Rc`. The M2 gate checks this (`../toolchain/testing.md`, section 15).

**A function type inside a function type.** The parameters and the result of a function type can hold function types, also optional ones, and each of them can name a type parameter of its declaration. A declared `T` takes a `&T`, and the actual `int` takes an `i64`, so a function that goes through such a type gets a closure at each level that turns the views of one form into the other: `(f: (x: T) => U) => U` called with `T = int` gives `|cn_a0| f(&|cn_a1: &i64| cn_a0(*cn_a1))`.

A value that holds such functions is built again, with each function in this other form, where it enters or leaves the generic declaration: a list, the values of a map, a tuple, an optional and a record with no name, in any depth. That is an argument, the result of a call, and a read or a write of a field or a payload of a generic type: for `type Bus<T> = { hs: ((e: T) => void)[] }` the field `hs` of a `Bus<int>` has the Rust type `Vec<Rc<dyn Fn(&i64)>>`, and `bus.hs.push(f)` converts `f` only. `length`, `size`, `has` and `get` convert no list.

Two uses have no such form, because the value stays where it is, or because its Rust type can hold itself. They are the error `rust-generic-function` in code that exists for Rust (`../language/types-and-checking.md`, section 10.5), and each needs a function that takes a value of a type parameter, with a concrete type in place of that parameter:

1. an `&` argument or the array of a `for (&x of xs)`, when the generic declaration and the place have different forms: `add(&hs, f)` with `fn add<T>(&hs: ((e: T) => T)[], h: (e: T) => T)`, and `&bus.hs` of a `Bus<int>`. An in and out copy would put one more closure around each function at each call;
2. a record or an enum with a name whose type argument holds the function: `Box<(e: T) => T>`, `Result<(e: T) => T, string>`.

In a generic body, where the type argument is a type parameter, both forms are one type and both uses are legal. `&bus` of the whole `Bus<int>` is legal too. (CD-rust-28)

**The lifetime of an `async` function type** (CD-rust-17). The future of an `async` function value can hold the references that its arguments hold, so its type names their lifetime. `A'a` is the read-only form `A'` with the lifetime `'a` written on each reference: `&'a T`, `&'a str`, `&'a [T]`, `Option<&'a T>`. So `async (id: int, name: string) => string` is `std::rc::Rc<dyn for<'a> Fn(i64, &'a str) -> cn_rt::CnFuture<'a, String>>`, and `async (id: int) => string` is `std::rc::Rc<dyn Fn(i64) -> cn_rt::CnFuture<'static, String>>`. Rust rejects `'_` in the result of a `Fn` type with no reference parameter (E0106) and with two (it cannot choose); `for<'a>` serves every count (checked in section 16).

A plain enum has `Copy` in its derive list (section 5.1), and every plain type is passed by value (CD-rust-1). A read-only parameter whose declared type is a type parameter, or holds one, is not plain: it is `&T` (or `Option<&T>`), also when the call binds a plain type.

### 4.2 An optional of an optional (R3-001)

Canoa has no `T??`: an optional type argument does not nest (TYP4). Two places still produce two levels in Rust:

1. **An optional element or value.** The members of the list of TYP4 on a collection whose element or value type is optional: `xs.at(i)`, `xs.first()`, `xs.last()`, `xs.find(f)`, `xs.findLast(f)` on `(T?)[]`, and `m.get(k)` on `Map<K, V?>` give a view; `xs.pop()` and `xs.shift()` give an owned value. The Canoa result is `T?`. The printer flattens: `.and_then(|cn_v| cn_v.as_ref())` after the form of a view (`xs.get(i).and_then(|cn_v| cn_v.as_ref())`), and `.flatten()` after the form of an owned value (`xs.pop().flatten()`). `min` and `max` need `Comparable`, which no optional type has (TYP7), so they never flatten.
2. **A dropped value.** `xs.pop()` and `xs.shift()` in statement position: the result is dropped and no flattening is printed.

Generic code never flattens. A type parameter that the signature writes as `T?` cannot be bound to an optional type, so `Option<T>` in a generic body never holds a second level (TYP4). A test of `null` on a value of a type parameter that can be bound to an optional type is an error of the checker (TYP4; R4-001), so no printed form needs one (section 6.4).

### 4.3 `never`

`never` prints `std::convert::Infallible` in every position: a result, a parameter, a field, a type argument, an element, the result of a function type and of an `async` function, and the target of a `type` alias (TGT3). Rust 1.98 accepts `!` only as the result of a function or of a function type; from 1.100 on `Infallible` is `!`. An expression of type `never` whose Rust type is `Infallible` prints `match e {}`: `match fail(m) {}`, `match r.bad() {}`, `match f(1) {}`, `match load().await {}`, `match x {}`. `return`, `break`, `continue`, a call of `cn_rt::trap` or another runtime function whose result is `!`, and a conditional or a `match` whose results all have type `!` keep their text. Below 1.100 rustc reports `match e {}` around a call as unreachable, so the root list allows `unreachable_code` (section 2.2). Runtime functions keep `!` (section 12.2). Section 16 checks these forms on 1.100.1; the `1.98` variant of TEST3 builds them on the floor.

### 4.4 Read-only and owned strings

A read-only string is `&str` and an owned string is `String` (note 15). The printer converts at the boundary of the two forms:

| From | To | Text |
| --- | --- | --- |
| a string literal | read-only | `"text"` |
| a string literal | owned | `"text".to_string()`; `String::new()` for `""` |
| a `&str` result of `str_slice`, `str_slice_from`, `trim`, `trimStart` or `trimEnd`; the `Option<&str>` result of `before`, `after`, `beforeLast`, `afterLast`, `stripPrefix` or `stripSuffix`; the result of `splitOnce`; a part of the view form of `split` (row 131, CD-rust-26): an element of its list and the variable of a `for` over it | a store marked move or copy, a `return`, a capture or an owned argument; a store marked alias (a `const` of a `trim` view, VAL4) keeps the `&str` (section 9) | `<expr>.to_string()` for a `&str`; `<expr>.map(str::to_owned)` for an `Option<&str>`; the store form of row 148 for `splitOnce` |
| the same `&str` result | an append (template, `TextWriter.write`, `print`) | pushed as it is: `cn_o.push_str(<expr>)` |
| an owned `String` | read-only | `&s` |
| an `Option<String>` | read-only | `s.as_deref()` |

The conversion of a result that is not `@view` builds the new value. It is not a copy of VAL9 and has no entry in the list of copies (STD2; R5-017). It costs one allocation of the size of the part, as a runtime function that returned a `String` would. An append, a read-only argument and a receiver cost none. A store of a `trim` view that the ownership pass marks copy prints the same text, and that store is a copy of VAL9 with its reason (section 9).

## 5. Declarations

The samples of this section are parts of one module `src/todo.cn`. Each block of Rust text is the exact output for the Canoa block before it. Derived items are left out here; section 6 gives them.

### 5.1 Records

```canoa
export type Todo = {
  id: int,
  title: string,
  done: bool = false,
  note?: string,
  tags: string[] = [],
}
```

```rust
// src/todo.cn:1
#[derive(Clone, PartialEq)]
pub(crate) struct Todo {
    pub(crate) id: i64,
    pub(crate) title: String,
    pub(crate) done: bool,
    pub(crate) note: Option<String>,
    pub(crate) tags: Vec<String>,
}

// src/todo.cn:4
pub(crate) fn cn_default_Todo_done() -> bool {
    return false;
}

// src/todo.cn:6
pub(crate) fn cn_default_Todo_tags() -> Vec<String> {
    return Vec::<String>::new();
}
```

1. The fields keep their source order. An optional field `f?: T` is `Option<T>`.
2. A field default is the function `cn_default_<Ty>_<field>` that lowering makes (`../toolchain/ir.md`, section 12.5). A literal that leaves out the field calls it at the literal (VAL12, point 5): `{ id: 1, title: "a" }` prints `Todo { id: 1i64, title: "a".to_string(), done: cn_default_Todo_done(), note: None, tags: cn_default_Todo_tags() }`. A left-out optional field with no default is `None`.
3. The derive list is `Clone`, then `Copy` for a plain enum, also a generic one by section 5.2 (CD-rust-1; a record is never plain), then `PartialEq` when the type is `Equatable`, then `Eq, Hash` for an enum without payload (`../toolchain/ir.md`, section 11, row 12). A record never derives `Eq` or `Hash`; a map key of a record type is hashed through its `Hashable` impl (section 6.1).
4. A field whose type holds the record itself, not inside an array, a map or a set, is `Box<T>` (`Option<Box<T>>` when optional). A literal prints `Box::new(v)`, and a read prints `*x.f` or `&*x.f` (TGT3).
5. A type parameter of a record or an enum is *phantom* when no field type names it, or names it only as the type argument of a phantom type parameter of a named type, this type too. rustc rejects a type parameter that no field names and one that only the type itself names (E0392; section 16). So a type with phantom type parameters has one more field after the others, `cn_marker: ::std::marker::PhantomData<fn() -> T>`, with the visibility of the other fields; with two or more phantom type parameters its type is `::std::marker::PhantomData<fn() -> (A, B)>`, in the order of the type parameters. The field holds no data, and `fn() -> T` is `Copy`, `Send` and `Sync` for every `T`. The IR has no such field and Canoa code never names it: the text, the order, the equality and the codec of section 6 read the other fields, and they take no function of a phantom type argument (`../toolchain/ir.md`, section 8.5, rule 1). Every literal writes it last, `cn_marker: ::std::marker::PhantomData`, and a pattern leaves it out with `..`. The field is part of the native type: the recorded API and the hover show it (section 3.9), and native code that builds such a value writes it (CD-rust-27).
6. A type with a phantom type parameter derives nothing. A derive bounds every type parameter: `#[derive(Clone, Copy)]` makes `Id<String>` not `Copy` though `Id<string>` is plain (section 5.2), and `#[derive(PartialEq)]` makes `==` on `Tag<T>` ask `T: PartialEq`, while `Tag<T>` is `Equatable` for every `T` (`../language/types-and-checking.md`, section 10.2; section 16). So the printer writes the impls of the derive list of point 3 right after the type. A type parameter keeps the bound of the type head, and only one that is not phantom also gets the trait of the impl. `clone` builds the value again from `::std::clone::Clone::clone` of each field (CD-rust-24) and a new marker; `eq` joins `==` of the fields with `&&`, and is `true` for a type with no other field; `Copy` and `Eq` are empty impls; `hash` hashes `::std::mem::discriminant(self)`, because only an enum without payload has it. Section 5.2 gives the enum forms.

```canoa
// src/tags.cn
export type Tag<T> = { name: string }
```

```rust
// src/tags.cn:1
pub(crate) struct Tag<T> {
    pub(crate) name: String,
    pub(crate) cn_marker: ::std::marker::PhantomData<fn() -> T>,
}
impl<T> ::std::clone::Clone for Tag<T> {
    fn clone(&self) -> Self {
        Self { name: ::std::clone::Clone::clone(&self.name), cn_marker: ::std::marker::PhantomData }
    }
}
impl<T> ::std::cmp::PartialEq for Tag<T> {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}
```

The literal `{ name: "a" }` of type `Tag<User>` prints `Tag::<User> { name: "a".to_string(), cn_marker: ::std::marker::PhantomData }`.

7. A record with `rust_shared` (`../toolchain/ir.md`, section 11.3, step 20) is an `Rc` of the struct `cn_fields_<Name>`, which holds the fields:

```rust
#[derive(Clone, PartialEq)]
struct Item(::std::rc::Rc<cn_fields_Item>);
impl ::std::ops::Deref for Item {
    type Target = cn_fields_Item;
    fn deref(&self) -> &cn_fields_Item { &self.0 }
}
#[derive(Clone, PartialEq)]
struct cn_fields_Item {
    name: String,
    tags: ::std::rc::Rc<::std::vec::Vec<String>>,
}
```

   A read of a field goes through `Deref` and prints as on each other record, and a copy prints the same `clone()`. A literal prints `Item(::std::rc::Rc::new(cn_fields_Item { ... }))`. No part can move out of an `Rc`. When the code names only parts of a local, and one of them moves, the local gives up its `Rc` where it gets its value: `let it = ::std::rc::Rc::unwrap_or_clone(it.0);`. With one owner that copies nothing. In each other place the part that moves is a clone.
8. A list field of a record with `rust_lists` is `Rc<Vec<T>>`, as `tags` above. A read prints `(*x.tags)`, a new list `Rc::new(v)`, the list field of another such record `Rc::clone(&x.tags)`, or `x.tags` when it moves, and a list that moves to any other place `Rc::unwrap_or_clone(x.tags)`.
9. A `string` field with its bit in `rust_texts` is `Rc<String>`, with the forms of rule 8.
10. A function of `counted_results` gives `Rc<Vec<T>>` or `Option<Rc<Vec<T>>>`. Its `return` prints `Rc::clone(&x.tags)` for the copy of a list field, and `Rc::new(v)` for each other list. A caller that only reads the list holds the count and has a view for the name; each other caller takes the list out:

    ```rust
    let cn_h_lines = lookup(&mut cache, &key);
    let lines: ::std::option::Option<&[String]> = cn_h_lines.as_deref().map(::std::vec::Vec::as_slice);
    let mine = lookup(&mut cache, &key).map(::std::rc::Rc::unwrap_or_clone);
    ```

### 5.2 Enums

**Without payload.**

```canoa
export enum Align { Left, Center, Right }
```

```rust
// src/todo.cn:9
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Align {
    Left,
    Center,
    Right,
}
```

**With payload.** The variant fields are Rust struct-variant fields with the Canoa names. A payload enum whose fields are all plain, with no indirect field, derives `Copy` (the sample `Shape`, section 15). A generic enum derives `Copy` when it is plain with `int` put for each type parameter; the derive asks `T: Copy`, so every plain instance is `Copy`.

```canoa
enum Event {
  Click(x: int, y: int),
  Key(name: string),
  Quit,
}
```

```rust
// src/todo.cn:11
#[derive(Clone, PartialEq)]
enum Event {
    Click { x: i64, y: i64 },
    Key { name: String },
    Quit,
}
```

A variant literal `Event.Key("q")` prints `Event::Key { name: "q".to_string() }`, `.Quit` prints `Event::Quit`, and the pattern `.Click(x, y)` prints `Event::Click { x: x, y: y }`. A pattern that ignores a field prints `field: _`.

**Phantom type parameters.** An enum with a phantom type parameter (section 5.1, point 5) holds the marker field in its first variant, after the fields of that variant; a first variant without fields becomes a struct variant with the marker alone. The other variants keep their form, so a `match` stays exhaustive and no variant is added. A literal of the first variant writes the marker last, and a test or a pattern of it reads the rest with `..`: `Id.Known(7)` of type `Id<User>` prints `Id::<User>::Known { value: 7i64, cn_marker: ::std::marker::PhantomData }`, `.Left` prints `Side::<User>::Left { cn_marker: ::std::marker::PhantomData }`, and `s is .Left` prints `matches!(s, Side::<User>::Left { .. })`. The impls of section 5.1, point 6 match the variants: `clone` and `eq` bind the fields of a variant as `cn_a<i>` and `cn_b<i>`, and `eq` ends with `_ => false` when the enum has two or more variants. The `Copy` impl stands by the rule of the previous paragraph: when the enum is plain with `int` put for each type parameter.

```canoa
// src/tags.cn
enum Id<T> { Known(value: int), Unknown }
enum Side<T> { Left, Right }
```

```rust
// src/tags.cn:2
enum Id<T> {
    Known { value: i64, cn_marker: ::std::marker::PhantomData<fn() -> T> },
    Unknown,
}
impl<T> ::std::clone::Clone for Id<T> {
    fn clone(&self) -> Self {
        match self {
            Self::Known { value: cn_a0, .. } => Self::Known { value: ::std::clone::Clone::clone(cn_a0), cn_marker: ::std::marker::PhantomData },
            Self::Unknown => Self::Unknown,
        }
    }
}
impl<T> ::std::marker::Copy for Id<T> {}
impl<T> ::std::cmp::PartialEq for Id<T> {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Known { value: cn_a0, .. }, Self::Known { value: cn_b0, .. }) => cn_a0 == cn_b0,
            (Self::Unknown, Self::Unknown) => true,
            _ => false,
        }
    }
}

// src/tags.cn:3
enum Side<T> {
    Left { cn_marker: ::std::marker::PhantomData<fn() -> T> },
    Right,
}
```

`Side<T>` has the same three impls, then `Eq` and `Hash`:

```rust
impl<T> ::std::cmp::Eq for Side<T> {}
impl<T> ::std::hash::Hash for Side<T> {
    fn hash<H: ::std::hash::Hasher>(&self, state: &mut H) {
        ::std::hash::Hash::hash(&::std::mem::discriminant(self), state);
    }
}
```

**Raw value.** A raw-value enum is an enum without payload with three generated members (SYN5): `raw`, `from` and `all`.

```canoa
export enum Color: string {
  Red = "red",
  Green = "green",
}

enum Level: int {
  Low = 1,
  High = 10,
}
```

```rust
// src/todo.cn:17
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Color {
    Red,
    Green,
}

impl Color {
    // src/todo.cn:17
    pub(crate) fn raw(self) -> &'static str {
        match self {
            Color::Red => "red",
            Color::Green => "green",
        }
    }
    // src/todo.cn:17
    pub(crate) fn from(raw: &str) -> Option<Color> {
        match raw {
            "red" => Some(Color::Red),
            "green" => Some(Color::Green),
            _ => None,
        }
    }
    // src/todo.cn:17
    pub(crate) fn all() -> Vec<Color> {
        vec![Color::Red, Color::Green]
    }
}

// src/todo.cn:22
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Level {
    Low,
    High,
}

impl Level {
    // src/todo.cn:22
    fn raw(self) -> i64 {
        match self {
            Level::Low => 1i64,
            Level::High => 10i64,
        }
    }
    // src/todo.cn:22
    fn from(raw: i64) -> Option<Level> {
        match raw {
            1i64 => Some(Level::Low),
            10i64 => Some(Level::High),
            _ => None,
        }
    }
    // src/todo.cn:22
    fn all() -> Vec<Level> {
        vec![Level::Low, Level::High]
    }
}
```

`c.raw` prints `c.raw()`, `Color.from(s)` prints `Color::from(s)`, and `Color.all` prints `Color::all()`. A `&'static str` raw value in an owned position gets `.to_string()` (section 4.4).

### 5.3 Aliases and generic types

```canoa
export type Ids = int[]

export type Pair<A, B> = { first: A, second: B }

enum Outcome<T> {
  Done(value: T),
  Pending,
}
```

```rust
// src/todo.cn:27
pub(crate) type Ids = Vec<i64>;

// src/todo.cn:29
#[derive(Clone, PartialEq)]
pub(crate) struct Pair<A, B> {
    pub(crate) first: A,
    pub(crate) second: B,
}

// src/todo.cn:31
#[derive(Clone, Copy, PartialEq)]
enum Outcome<T> {
    Done { value: T },
    Pending,
}
```

A generic record never derives `Copy`. A generic enum derives `Copy` when it is plain with `int` put for each type parameter (section 5.2): `Outcome<int>` is plain, so `Outcome<T>` derives it. The derive macros add a bound on each type parameter to their impls (`A: Clone`, `T: Copy`, `T: PartialEq`), so the type needs no bound of its own, and `Outcome<String>` is `Clone` but not `Copy`.

### 5.4 `impl`: methods, `&self` methods and static functions

```canoa
export type Counter = { name: string, count: int }

impl Counter {
  const START = 0

  fn make(name: string): Counter {
    return { name, count: Counter.START }
  }

  fn label(self): string {
    return `${self.name}=${self.count}`
  }

  fn add(&self, n: int) {
    self.count += n
  }
}
```

```rust
// src/todo.cn:36
#[derive(Clone, PartialEq)]
pub(crate) struct Counter {
    pub(crate) name: String,
    pub(crate) count: i64,
}

impl Counter {
    // src/todo.cn:39
    pub(crate) const START: i64 = 0i64;
    // src/todo.cn:41
    pub(crate) fn make(name: String) -> Counter {
        return Counter { name: name, count: Counter::START };
    }
    // src/todo.cn:45
    pub(crate) fn label(&self) -> String {
        return {
            let mut cn_s1 = String::with_capacity(33);
            cn_s1.push_str(&self.name);
            cn_s1.push_str("=");
            cn_rt::write_int(&mut cn_s1, self.count);
            cn_s1
        };
    }
    // src/todo.cn:49
    pub(crate) fn add(&mut self, n: i64) {
        self.count = cn_rt::int_add(self.count, n);
    }
}
```

| Canoa receiver | Rust receiver |
| --- | --- |
| `self` on a plain type | `self` (the sample `Shape.area`) |
| `self` on another type, read-only | `&self` |
| `self` with `ParamMode::Owned` (the body stores `self` on every path) on a type that is not plain | `self` (`../toolchain/ir.md`, section 4.5, rule 1) |
| `&self` | `&mut self` |
| none (a static function) | none; called as `Counter::make(...)` |

An `impl` `const` with a constant initializer of a constant form (section 5.7) is an associated `const` named `UPPER_SNAKE(name)`. Any other `impl` `const` is an associated function with the same name that holds its own lazy cell, and each use prints a call (CD-rust-8). It gives a plain value itself and every other one as a `&'static T`, and each use reads it as section 5.7 says for a lazy top-level `const` (CD-rust-30). If the `impl` above also held the line `const DEFAULT = Counter.make("main")` at line 40, the printer would write this function in the `impl` block, and `Counter.DEFAULT` would print `Counter::DEFAULT()`:

```rust
    // src/todo.cn:40
    pub(crate) fn DEFAULT() -> &'static Counter {
        thread_local! { static cn_cell_DEFAULT: &'static cn_rt::CnLazy<Counter> = cn_rt::CnLazy::leak(); }
        cn_rt::lazy(&cn_cell_DEFAULT, "DEFAULT", || Counter::make("main".to_string()))
    }
```

### 5.5 Functions and parameters

| Canoa parameter | Rust parameter |
| --- | --- |
| read-only, plain type | `x: T` |
| read-only, other type | the read-only form of section 4.1 (`&T`, `&str`, `&[T]`, `Option<&T>`) |
| `&x: T` | `x: &mut T'` with the owned form `T'` |
| owned (the fact of VAL5: the body stores the whole parameter on every path) | `x: T'`. A parameter that only some paths store stays read-only and is copied at the store: the sample `check(item)` returns `item` on one path, so it prints `item: &Item` and `Ok(item.clone())` |
| `x?: T` | `x: Option<T'>` in the form of the kind |
| `x: T = d` | as without `= d`; a call that leaves it out passes `cn_default_<func>_<i>()` |
| `...xs: T[]` | `xs: Vec<T>` (owned) or `xs: &[T]` (read-only); a call passes `vec![a, b]` or `&[a, b]` |
| a function, only called | `mut f: impl FnMut(A') -> R'`; `f: &mut dyn FnMut(A') -> R'` in a function with the fact `recursive` |
| a function, kept | `f: std::rc::Rc<dyn Fn(A') -> R'>` |
| a pattern parameter | `cn_arg<i>: T`, and the first statement of the body is the `let` of the pattern |

A function without a result type, or with `void`, prints no `->`. A `return` with no value prints `return;`. Every function body ends with the printed statements; the printer adds no tail expression.

**Temporaries for one argument** (CD-rust-43). A function with a read-only argument sees a slice or a `&str`, not who holds it. A temporary that the body names once, as a read-only argument of a function that is not generic, stands on the stack in two cases:

- a written list of 1 to 32 elements without a spread is an array: `let cn_t5: [String; 2] = [cn_t3, cn_t4];`, then `total(&cn_t5)`;
- a template that is one `int` and nothing else is its digits in a buffer: `let mut cn_n9 = ::core::fmt::NumBuffer::new();`, `let cn_t10 = (n as i64).format_into(&mut cn_n9);`, then `shout(&cn_t10)`.

For a generic function the temporary stays a `Vec` or a `String`, because the type arguments follow the type of the argument.

**Functions that only forward** (CD-rust-43). `#[inline(always)]` stands before a function that is one call and nothing else, so its caller sees that call and what is constant in it: an inline `extern fn` with a text of one line, at most 80 bytes and without `{`, and a function whose whole body in the IR is the `return` of a call with parameters and literals as arguments. An `async` function, a generic function and one with attributes of the source do not get it.

### 5.6 Generic functions and bounds (TYP13)

A type parameter gets `Clone` when the facts say that the function copies its values (MOD7; TGT3). At the boundary it always gets `Clone`: in a `public` function, an `extern fn` and a generic function used as a value (TYP13; `../language/interop.md`, section 9.2). Each constraint adds its Rust bound after `Clone` (note 11):

| Canoa constraint | Rust bound |
| --- | --- |
| `Equatable` | `PartialEq` |
| `Hashable` | `Eq + std::hash::Hash` |
| `Comparable` | `cn_rt::CnCompare` |
| `Display` | `cn_rt::CnShow` |
| `Json` | `cn_rt::CnJson` |
| `Joinable` | `cn_rt::CnText` |
| `A & B` | the bounds of `A`, then those of `B`, without repeats |

A type parameter whose `needs` holds `Show`, `Inner` or both gets the one bound `cn_rt::CnShow`.

The bounds stand in the angle brackets: `<T: Clone + cn_rt::CnCompare + cn_rt::CnShow>`. Rust uses the bound, so the hidden parameters `cn_p<i>_<k>` of TYP13 are not printed on Rust. A call of a derived function on a value of a type parameter prints the trait call:

| IR derived call on `T` | Rust text |
| --- | --- |
| `copy` | `x.clone()` |
| `eq` | `a == b` |
| `cmp` | `cn_rt::CnCompare::cn_cmp(a, b)` |
| `show`, the text at the top level (`print`, `string(x)`, a template hole) | `cn_rt::CnShow::cn_show(x, cn_o)` |
| `inner`, the text inside another value (a field, an element; STR7) | `cn_rt::CnShow::cn_inner(x, cn_o)` |
| `jsonw` | `cn_rt::CnJson::cn_jsonw(x, w)` |
| `jsonr` | `<T as cn_rt::CnJson>::cn_jsonr(r)` |
| `list` (an empty `T[]`) | `Vec::<T>::new()` |

The printer reads the kind from the IR (`Callee::Hidden { kind: Inner }`). `cn_inner` writes a `string`, a `char` and a raw-value enum with `string` raw values in quotes, an `Option` as `null` or the inner text of its value (STR7), and every other type as `cn_show` does (section 6.1).

```canoa
export fn maxOf<T extends Comparable & Display>(xs: T[]): T? {
  let best: T? = null
  for (const x of xs) {
    if (best == null || compare(x, best!) > 0) {
      best = x
    }
  }
  return best
}
```

```rust
// src/todo.cn:54
pub(crate) fn maxOf<T: Clone + cn_rt::CnCompare + cn_rt::CnShow>(xs: &[T]) -> Option<T> {
    let mut best: Option<T> = None;
    for x in xs.iter() {
        if best.is_none() || cn_rt::CnCompare::cn_cmp(x, best.as_ref().unwrap()) > 0i64 {
            best = Some(x.clone());
        }
    }
    return best;
}
```

The `!` after `best` is proved by the `||` (TYP9), so it prints `.as_ref().unwrap()` (section 7.3). At the boundary of a `public` generic function, the native entry has the same bounds, and the bound list of the head in `.canoa/api/rust.txt` is the list of this section (section 3.9).

### 5.7 Top-level `const` and `let` (VAL8)

Section 3.6 gives the names. Execution.md, section 4.7 gives the forms; this is their exact text. In this section "plain" after `const` or `let` names the **plain binding** of execution.md, section 4.1 (its initializer is a constant initializer), and "lazy" names a lazy cell. "Plain type" keeps the meaning of section 1.

| Binding | Text |
| --- | --- |
| `const`, plain, with a constant form (`i64`, `f64`, `bool`, `char`, a fixed-width number, a plain enum without payload, `&'static str`) | `<vis> const X: T = v;` (a string is `&'static str`) |
| `const`, plain, other type | `thread_local! { <vis> static X: &'static T = Box::leak(Box::new(v)); }` |
| `let`, plain, of type `int`, `float`, a fixed width, `bool` or `char` | `thread_local! { static cn_cell_x: std::cell::Cell<T> = const { std::cell::Cell::new(v) }; }` with the access functions below |
| `let`, plain, another plain type | `thread_local! { <vis> static X: &'static std::cell::Cell<T> = Box::leak(Box::new(std::cell::Cell::new(v))); }` |
| `let`, plain, a list of plain elements whose every use is one access | `thread_local! { static cn_cell_x: std::mem::ManuallyDrop<cn_rt::CnList<Vec<E>>> = ..; }` with the access functions below |
| `let`, plain, other type | `thread_local! { <vis> static X: &'static std::cell::RefCell<T> = Box::leak(Box::new(std::cell::RefCell::new(v))); }` |
| `const`, lazy | `thread_local! { static cn_cell_x: &'static cn_rt::CnLazy<T> = cn_rt::CnLazy::leak(); }` and `<vis> fn cn_get_x() -> &'static T { cn_rt::lazy(&cn_cell_x, "x", \|\| init) }` |
| `let`, lazy | as `const`, with `std::cell::Cell<T>` or `std::cell::RefCell<T>` around `T`, and `\|\| std::cell::RefCell::new(init)` |

A lazy `const` holds `T` with no `Cell` or `RefCell`, because nothing writes it (CD-rust-15). A plain `const` without a constant form is a leaked `&'static T`, so each read is a view with no borrow and no copy (CD-rust-16).

The uses:

| Use | Text |
| --- | --- |
| read of a `const` with a constant form | `X` |
| read of another plain `const` | `cn_rt::constant(&X)` (a `&'static T`; no thread test, execution.md, section 4.8) |
| read of a plain `let`, plain type | `cn_rt::state(&X).get()` |
| write of a plain `let`, plain type | `cn_rt::state(&X).set(v);` |
| read of a plain `let`, other type | `cn_rt::read(cn_rt::state(&X))` for a copy; `cn_rt::state(&X).borrow()` for a view (section 7.5) |
| write of a plain `let`, other type | `*cn_rt::state(&X).borrow_mut() = v;`; a change in place, for example `x.push(v)`: `cn_rt::push(&mut cn_rt::state(&X).borrow_mut(), v);` (section 7.5, rule 4) |
| a lazy cell | `cn_get_x()` in place of `cn_rt::state(&X)`; a lazy `const` is read as `*cn_get_x()` (plain) or as a view: `cn_get_x()`, with `.as_str()`, `.as_slice()`, `.as_ref()` or `.as_deref()` where the view of its type is no `&T`; a parameter of a type parameter `T` takes `cn_get_x()` as it is, and a parameter `T?` takes `cn_get_x().as_ref()` (CD-rust-30). `cn_get_x()` of a `let` returns a copy, which a store takes with no second copy |
| a binding of another module | the same text with the path `crate::canoa::<path>::X` or `crate::canoa::<path>::cn_get_x()` |

**A scalar `let`.** A number, a `bool` or a `char` has no part that a borrow could outlive, so its cell stands in the thread-local itself, with no leaked box, and `const { .. }` leaves out the test of a thread-local that starts at its first use. The module reaches it through access functions, which test the thread as `cn_rt::state` does: `<vis> fn cn_get_x() -> T { cn_rt::check_thread(); cn_cell_x.get() }`, `<vis> fn cn_set_x(cn_v: T)`, and for a change in place (`x` passed with `&`) `<vis> fn cn_change_x() -> cn_rt::CnChange<T>`. A `CnChange` holds the value, gives `&mut T` through `DerefMut`, and writes the value back when it ends.

**A list of plain elements.** A `let` with a list literal whose elements have a plain type stands in the thread-local too, when each use of it is one access: a read or a write of one element, `length`, one `push`, a copy or a write of the whole list. Its cell is `std::mem::ManuallyDrop<cn_rt::CnList<Vec<E>>>`, in `const { .. }` when the literal is empty. The access functions are `cn_get_x`, `cn_set_x`, `cn_read_x(|cn_c| ..)` and `cn_write_x(|cn_c| ..)`. A `CnList` gives the list out for one access and takes it back at the end, also when the access traps. So an access has no borrow count to keep. An access inside another one finds no list and panics, as a `RefCell` does; the printer never writes one, because an index or a value that is not a literal or a local is bound first. A list that something borrows for longer (an `&` argument, a loop, a view) keeps the leaked `RefCell`. (CD-rust-29)

`cn_rt::state` tests the thread of the isolate in a debug build (execution.md, section 4.8) and returns the leaked `&'static` cell. The cell lives as long as the thread; one leak per binding per thread (TGT3).

**A binding with a pattern** (`StateInit::Part`, note 18). The cell `cn_state_<first>` holds a tuple with one element for each name, in pattern order. Over a lazy cell, the closure runs the `let` of the pattern and builds the tuple; for a `let`, each element is a `Cell` or a `RefCell`. The access function of the cell takes the name of the use, for the trap text of execution.md, section 4.2. Each name that is not private gets its own `cn_get_<x>`. A use of a name `low` prints `cn_get_cn_state_low("low").0` in the declaring module; another module calls `cn_get_<x>()`. Over a plain cell, each name is a plain binding whose initializer is its part of the value of the cell.

```canoa
export const limit = 10
export const names = ["a", "b"]
export let count = 0
export let label = "start"
export const table = load()
export let log: string[] = []
const [low, high] = bounds()
export let [lo, hi] = pair()
```

```rust
// cfg.cn:1
pub(crate) const LIMIT: i64 = 10i64;

// cfg.cn:2
thread_local! { pub(crate) static NAMES: &'static Vec<String> = Box::leak(Box::new(vec!["a".to_string(), "b".to_string()])); }

// cfg.cn:3
thread_local! { pub(crate) static COUNT: &'static std::cell::Cell<i64> = Box::leak(Box::new(std::cell::Cell::new(0i64))); }

// cfg.cn:4
thread_local! { pub(crate) static LABEL: &'static std::cell::RefCell<String> = Box::leak(Box::new(std::cell::RefCell::new("start".to_string()))); }

// cfg.cn:5
thread_local! { static cn_cell_table: &'static cn_rt::CnLazy<Vec<i64>> = cn_rt::CnLazy::leak(); }
pub(crate) fn cn_get_table() -> &'static Vec<i64> {
    cn_rt::lazy(&cn_cell_table, "table", || load())
}

// cfg.cn:6
thread_local! { pub(crate) static LOG: &'static std::cell::RefCell<Vec<String>> = Box::leak(Box::new(std::cell::RefCell::new(Vec::<String>::new()))); }

// cfg.cn:7
thread_local! { static cn_cell_cn_state_low: &'static cn_rt::CnLazy<(i64, i64)> = cn_rt::CnLazy::leak(); }
fn cn_get_cn_state_low(cn_k: &str) -> &'static (i64, i64) {
    cn_rt::lazy(&cn_cell_cn_state_low, cn_k, || {
        let (low, high): (i64, i64) = bounds();
        (low, high)
    })
}

// cfg.cn:8
thread_local! { static cn_cell_cn_state_lo: &'static cn_rt::CnLazy<(std::cell::Cell<i64>, std::cell::RefCell<String>)> = cn_rt::CnLazy::leak(); }
fn cn_get_cn_state_lo(cn_k: &str) -> &'static (std::cell::Cell<i64>, std::cell::RefCell<String>) {
    cn_rt::lazy(&cn_cell_cn_state_lo, cn_k, || {
        let (lo, hi): (i64, String) = pair();
        (std::cell::Cell::new(lo), std::cell::RefCell::new(hi))
    })
}
pub(crate) fn cn_get_lo() -> &'static std::cell::Cell<i64> {
    &cn_get_cn_state_lo("lo").0
}
pub(crate) fn cn_get_hi() -> &'static std::cell::RefCell<String> {
    &cn_get_cn_state_lo("hi").1
}
```

A function of the module that writes and reads them (`count += by`, `log.push(label)`, ``label = `n${count}` ``):

```rust
// cfg.cn:24
pub(crate) fn bump(by: i64) {
    cn_rt::state(&COUNT).set(cn_rt::int_add(cn_rt::state(&COUNT).get(), by));
    cn_rt::push(&mut cn_rt::state(&LOG).borrow_mut(), cn_rt::read(cn_rt::state(&LABEL)));
    *cn_rt::state(&LABEL).borrow_mut() = {
        let mut cn_s1 = String::with_capacity(17);
        cn_s1.push_str("n");
        cn_rt::write_int(&mut cn_s1, cn_rt::state(&COUNT).get());
        cn_s1
    };
}
```

Another module reads them with full paths: `cn_rt::state(&crate::canoa::cfg::COUNT).get()`, `crate::canoa::cfg::LIMIT`, `crate::canoa::cfg::cn_get_table()[2]`. Section 16 runs this text.

The forms of a `let`, of a lazy `const`, and of a `const` of another type in this section serve only private and `export` bindings (MOD2; R5-042).

### 5.8 `extern fn`: the host form, the inline form and the check line

```canoa
extern fn deviceName(): string
extern fn share(title: string, tags: string[]): bool
extern fn readSetting(key: string): Result<string, Error>
extern fn nowMs(): int { rust`std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)` }
```

```rust
// src/device.cn:1
const _: fn() -> String = crate::host::device_name;

// src/device.cn:2
const _: fn(&str, &[String]) -> bool = crate::host::share;

// src/device.cn:3
fn cn_check_read_setting(key: &str) -> Result<String, String> {
    crate::host::read_setting(key).map_err(|cn_e| cn_e.to_string())
}

// src/device.cn:3
fn cn_x_read_setting(key: &str) -> Result<String, cn_rt::CnError> {
    crate::host::read_setting(key).map_err(cn_rt::error_in)
}

// src/device.cn:4
fn now_ms() -> i64 {
    cn_rt::int_in({ std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0) })
}
```

1. **The host form** (no body) calls `crate::host::<snake_name>` with its full path at each call (`../language/interop.md`, section 3.2). The check line stands at the position of the declaration. Its function pointer type is the native signature of FFI9 (section 4.1, read-only forms; owned results). When the result type needs the entry conversion, the call stands inside it, as the text of the inline form does (rule 4): `cn_rt::int_in(crate::host::count())` for an `int` result.
2. An `extern async fn`, an `extern fn` that returns `Result<T, Error>` and a generic `extern fn` get a check function `cn_check_<name>` in place of the line (`../language/interop.md`, section 3.4, rule 3).
3. A `Result<T, Error>` host function gets the wrapper `cn_x_<name>` with the visibility of the declaration; every call calls the wrapper (`../language/interop.md`, section 3.7). When `T` needs the entry conversion, the wrapper converts the `Ok` value before `map_err`: `crate::host::read_count(key).map(cn_rt::int_in).map_err(cn_rt::error_in)` for `Result<int, Error>`. A failed check panics, so it stays a trap (`../language/interop.md`, section 3.7, rule 7).
4. **The inline form** is a real function with the native name and the parameters of MOD5 in `snake_case`; the text is the block `{ text }`, inside the entry conversion of its result (`cn_rt::int_in` for `int`; nothing for `string` or `bool`). With the result `Result<T, Error>`, the text gives the native result of the host form, and the body is `{ text }.map_err(cn_rt::error_in)`, the catch of `../language/interop.md`, section 3.7, rule 1. For `Result<int, Error>`, `.map(cn_rt::int_in)` stands before `.map_err`.
5. **Flush.** Lowering puts the statement `$Flush()` (`RtOp::Flush`) right before the statement that holds each call of an `extern fn`, after it hoists the parts that run first (`../toolchain/ir.md`, section 10.2.6, CD-ir-43). The printer writes it where the IR holds it, as the statement `cn_rt::cn_flush();`, and adds no other flush (TGT7). The wrapper `cn_x_<name>` holds no flush, because each call of the wrapper has its own. A call of the host form `share(...)` in a statement prints `cn_rt::cn_flush();` and then the statement.
6. `cn_rt::int_in(x)` traps with `conversion out of range` when `x` is outside -2^53+1 to 2^53-1 (FFI9). `cn_rt::error_in(e)` makes the `Error` (section 12.2).

7. **The result of an `extern fn`** whose type needs work is checked where `../language/interop.md`, section 9.4 says, with the forms of section 11.4, rule 2. For the host form, the check stands at the call site: `cn_rt::int_in(crate::host::count())` for `int`. For the inline form, it stands inside the generated function (rule 4). In the wrapper `cn_x_<name>`, it applies to the `Ok` value: `crate::host::read_count(key).map(cn_rt::int_in).map_err(cn_rt::error_in)` for `Result<int, Error>`. A result with parts below the top uses the block `{ let cn_v = <call>; <checks of cn_v> cn_v }`, and in the wrapper `.map(|cn_v| { <checks of cn_v> cn_v })`.

### 5.9 Raw blocks

````canoa
rust```
fn clamp01(x: f64) -> f64 {
    x.max(0.0).min(1.0)
}
```

extern fn opacity(level: float): float { rust`clamp01(level)` }
````

```rust
// Generated by canoa from src/style.cn. Do not edit.
use crate::canoa::cn_rt;

// src/style.cn:1
fn clamp01(x: f64) -> f64 {
    x.max(0.0).min(1.0)
}

// src/style.cn:7
fn opacity(level: f64) -> f64 {
    { clamp01(level) }
}
```

The text of a raw block is printed byte for byte after the `use` lines and before the generated items, in source order (`../language/interop.md`, section 4.2). It is inside the `mod` of its module and inside `mod canoa`, so `#[forbid(unsafe_code)]` holds for it. A `rust` raw block in a branch whose condition leaves a native condition for Rust is the error "A Rust raw block cannot stand under a system or `debug` condition; write `#[cfg(...)]` on its items inside the text." (`../language/interop.md`, section 4.2, rule 4; CD-interop-43).

### 5.10 Tests

```canoa
test "label shows the count" {
  const c = Counter.make("a")
  assertEqual(c.label(), "a=0")
}
```

```rust
// src/todo.cn:60
pub(crate) fn cn_test_0() {
    let c: Counter = Counter::make("a".to_string());
    let cn_t1: String = c.label();
    let cn_t2: String = "a=0".to_string();
    if !(cn_t1 == cn_t2) {
        cn_rt::fail_test(&{
            let mut cn_s3 = String::with_capacity(47);
            cn_s3.push_str("expected ");
            cn_rt::write_quoted(&mut cn_s3, &cn_t2);
            cn_s3.push_str(", got ");
            cn_rt::write_quoted(&mut cn_s3, &cn_t1);
            cn_s3
        }, 62);
        return;
    }
}
```

A test is a private-to-the-crate function `cn_test_<index>`: the made name `Test { index }` of `../toolchain/ir.md`, section 12.5, with `Test::index` of the IR (from 0, in source order) (CD-rust-9). An `assertEqual` directly in a test block is the lowered form of `../toolchain/ir.md`, section 10.2.11: the temporaries `cn_t1` and `cn_t2`, the `==` of section 7.2, and `FailTest` (section 7.1) with the line of the call (62) and the message in the template form of section 7.4. The test program of MOD4 is one more file of PRJ7, `<out>/cn_test.rs`, the module `crate::canoa::cn_test`, with `pub fn cn_test_main(args: impl IntoIterator<Item = std::ffi::OsString>) -> i32 { cn_rt::cn_test_run(args, &[cn_rt::CnTest { name: "label shows the count", file: "todo.cn", line: 60, run: crate::canoa::todo::cn_test_0 }, ...]) }` (`cn_test_run_async` when the test program uses async by ASY6, section 12.2). Step 7 reads that fact from the module records: `ModuleMeta::spawns` and `TestMeta::is_async`. In the list of `cn_test_run_async`, each entry is a `cn_rt::CnTestAsync` with the same fields. Its `run` is `|| -> cn_rt::CnFuture<'static, ()> { Box::pin(crate::canoa::todo::cn_test_0()) }` when `TestMeta::is_async` holds (an `async` test, CD-execution-43), and `|| -> cn_rt::CnFuture<'static, ()> { Box::pin(async { crate::canoa::todo::cn_test_0() }) }` for any other test. In a test build the root file holds `pub mod cn_test { include!("cn_test.rs"); }`. The runner runs each test inside the boundary of a test (execution.md, sections 8.4 and 8.5) and writes the protocol lines. A test module is in the tree only in a test build (`canoa test`).

## 6. Derived functions

### 6.1 The items and their order

`DerivedKind` has seven kinds (`../toolchain/ir.md`, section 8). On Rust, `legalize` marks `Copy` and `Eq` as native (row 12 of the target table): the printer writes `.clone()` and the derive `PartialEq` for them and prints no function. For each named type `T`, the printer writes these items right after the type, in this order:

1. `cn_cmp_T(a, b) -> i64` when `T` is `Comparable`.
2. `cn_show_T(x) -> String` and its append form `cn_show_T_into(cn_out, x)` when `T` is `Display`.
3. `cn_inner_T(x) -> String` and its append form `cn_inner_T_into(cn_out, x)` when `T` has an `Inner` item (a raw-value enum with `string` raw values).
4. `impl cn_rt::CnCompare for T`, which calls `cn_cmp_T`.
5. `impl cn_rt::CnShow for T`, which calls `cn_show_T_into`. Its `cn_inner` is the default of the trait, except for a type with an `Inner` item, whose `cn_inner` calls `cn_inner_T_into`. The runtime overrides `cn_inner` for `String`, `char` and `Option`.
6. `impl cn_rt::CnJson for T` with `cn_jsonw` and `cn_jsonr`, the codec of STD3, when `T` is `Json`. The impl stands next to the type whether the build unit uses it or not (L11).

A structural type (an array, a map, a tuple) has numbered derived functions, `cn_show_4` and `cn_show_4_into`, printed after the last item of the module, with no visibility word. The runtime implements the three traits for the prelude types with generic impls (`impl<T: CnShow> CnShow for Vec<T>`, and so on; L11), so a generic body needs no numbered item.

A structural `Inner` item (`cn_inner_5`, `cn_inner_5_into`) stands with the structural text items. Only a hidden argument names it, and Rust prints no hidden argument, so the root attribute `dead_code` of TGT3 allows it.

The parameter of a derived function takes the read-only form of section 4.1: `x: Shape` (plain), `x: &Item`. A function that writes text has the append form; the value form makes one `String` with a capacity and calls the same steps (STR4).

### 6.2 A record: `Item`

The Canoa type is in section 15.1. This is the exact text of the printed file (section 15.2):

```rust
// src/shapes.cn:7
#[derive(Clone, PartialEq)]
pub(crate) struct Item {
    pub(crate) id: i64,
    pub(crate) name: String,
    pub(crate) shape: Shape,
    pub(crate) tags: Vec<String>,
    pub(crate) note: Option<String>,
}

// src/shapes.cn:7
pub(crate) fn cn_show_Item(x: &Item) -> String {
    return {
        let mut cn_s1 = String::with_capacity(121);
        cn_s1.push_str("{ id: ");
        cn_rt::write_int(&mut cn_s1, x.id);
        cn_s1.push_str(", name: ");
        cn_rt::write_quoted(&mut cn_s1, &x.name);
        cn_s1.push_str(", shape: ");
        cn_show_Shape_into(&mut cn_s1, x.shape);
        cn_s1.push_str(", tags: ");
        cn_show_4_into(&mut cn_s1, &x.tags);
        cn_s1.push_str(", note: ");
        if x.note.is_none() {
            cn_s1.push_str("null");
        } else {
            cn_rt::write_quoted(&mut cn_s1, x.note.as_deref().unwrap());
        }
        cn_s1.push_str(" }");
        cn_s1
    };
}

// src/shapes.cn:7
pub(crate) fn cn_show_Item_into(cn_out: &mut String, x: &Item) {
    cn_out.push_str("{ id: ");
    cn_rt::write_int(cn_out, x.id);
    cn_out.push_str(", name: ");
    cn_rt::write_quoted(cn_out, &x.name);
    cn_out.push_str(", shape: ");
    cn_show_Shape_into(cn_out, x.shape);
    cn_out.push_str(", tags: ");
    cn_show_4_into(cn_out, &x.tags);
    cn_out.push_str(", note: ");
    if x.note.is_none() {
        cn_out.push_str("null");
    } else {
        cn_rt::write_quoted(cn_out, x.note.as_deref().unwrap());
    }
    cn_out.push_str(" }");
    return;
}

// src/shapes.cn:7
impl cn_rt::CnShow for Item {
    fn cn_show(&self, out: &mut String) {
        cn_show_Item_into(out, self)
    }
}

// src/shapes.cn:7
impl cn_rt::CnJson for Item {
    fn cn_jsonw(&self, w: &mut cn_rt::CnJsonWriter) {
        w.begin_object();
        w.key("id");
        w.write_whole(self.id);
        w.key("name");
        w.write_string(&self.name);
        w.key("shape");
        cn_rt::CnJson::cn_jsonw(&self.shape, w);
        w.key("tags");
        cn_rt::CnJson::cn_jsonw(&self.tags, w);
        if self.note.is_some() {
            w.key("note");
            w.write_string(self.note.as_deref().unwrap());
        }
        w.end_object();
    }

    fn cn_jsonr(r: &mut cn_rt::CnJsonReader<'_>) -> Self {
        let mut v1: Option<i64> = None;
        let mut e1: Option<cn_rt::json::JsonError> = None;
        let mut v2: Option<String> = None;
        let mut e2: Option<cn_rt::json::JsonError> = None;
        let mut v3: Option<Shape> = None;
        let mut e3: Option<cn_rt::json::JsonError> = None;
        let mut v4: Option<Vec<String>> = None;
        let mut e4: Option<cn_rt::json::JsonError> = None;
        let mut v5: Option<String> = None;
        let mut e5: Option<cn_rt::json::JsonError> = None;
        if !r.read_object() {
            return Item { id: 0i64, name: String::new(), shape: Shape::Circle { radius: 0f64 }, tags: Vec::<String>::new(), note: None };
        }
        loop {
            let k: Option<String> = r.next_key();
            if k.is_none() {
                break;
            }
            match k.as_deref().unwrap() {
                "id" => {
                    v1 = Some(r.read_whole(-9007199254740991i64, 9007199254740991i64));
                    e1 = r.take_error();
                }
                "name" => {
                    v2 = Some(r.read_string());
                    e2 = r.take_error();
                }
                "shape" => {
                    v3 = Some(<Shape as cn_rt::CnJson>::cn_jsonr(r));
                    e3 = r.take_error();
                }
                "tags" => {
                    v4 = Some(<Vec<String> as cn_rt::CnJson>::cn_jsonr(r));
                    e4 = r.take_error();
                }
                "note" => {
                    v5 = <Option<String> as cn_rt::CnJson>::cn_jsonr(r);
                    e5 = r.take_error();
                }
                _ => {
                    r.skip();
                }
            }
        }
        if e1.is_some() {
            r.put_error(e1.unwrap());
            return Item { id: 0i64, name: String::new(), shape: Shape::Circle { radius: 0f64 }, tags: Vec::<String>::new(), note: None };
        }
        if v1.is_none() {
            r.fail_member("id", "missing field");
            return Item { id: 0i64, name: String::new(), shape: Shape::Circle { radius: 0f64 }, tags: Vec::<String>::new(), note: None };
        }
        if e2.is_some() {
            r.put_error(e2.unwrap());
            return Item { id: 0i64, name: String::new(), shape: Shape::Circle { radius: 0f64 }, tags: Vec::<String>::new(), note: None };
        }
        if v2.is_none() {
            r.fail_member("name", "missing field");
            return Item { id: 0i64, name: String::new(), shape: Shape::Circle { radius: 0f64 }, tags: Vec::<String>::new(), note: None };
        }
        if e3.is_some() {
            r.put_error(e3.unwrap());
            return Item { id: 0i64, name: String::new(), shape: Shape::Circle { radius: 0f64 }, tags: Vec::<String>::new(), note: None };
        }
        if v3.is_none() {
            r.fail_member("shape", "missing field");
            return Item { id: 0i64, name: String::new(), shape: Shape::Circle { radius: 0f64 }, tags: Vec::<String>::new(), note: None };
        }
        if e4.is_some() {
            r.put_error(e4.unwrap());
            return Item { id: 0i64, name: String::new(), shape: Shape::Circle { radius: 0f64 }, tags: Vec::<String>::new(), note: None };
        }
        if v4.is_none() {
            r.fail_member("tags", "missing field");
            return Item { id: 0i64, name: String::new(), shape: Shape::Circle { radius: 0f64 }, tags: Vec::<String>::new(), note: None };
        }
        if e5.is_some() {
            r.put_error(e5.unwrap());
            return Item { id: 0i64, name: String::new(), shape: Shape::Circle { radius: 0f64 }, tags: Vec::<String>::new(), note: None };
        }
        return Item { id: v1.unwrap(), name: v2.unwrap(), shape: v3.unwrap(), tags: v4.unwrap(), note: v5 };
    }
}

```

`cn_show_Item` gives `{ id: 1, name: "wheel", shape: Circle(2.0), tags: ["round"], note: null }` (TYP12): the field names, a string in quotes, `null` for an absent optional. The capacity 121 is the sum of the fixed text and 16 bytes for each part that is not fixed (STR4; `../language/numbers-and-text.md`, section 11.1).

### 6.3 An enum with payload: `Shape`

```rust
// src/shapes.cn:1
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Shape {
    Circle { radius: f64 },
    Rect { width: f64, height: f64 },
    Empty,
}

// src/shapes.cn:1
pub(crate) fn cn_cmp_Shape(a: Shape, b: Shape) -> i64 {
    let i: i64 = match a {
        Shape::Circle { .. } => 0i64,
        Shape::Rect { .. } => 1i64,
        Shape::Empty => 2i64,
    };
    let j: i64 = match b {
        Shape::Circle { .. } => 0i64,
        Shape::Rect { .. } => 1i64,
        Shape::Empty => 2i64,
    };
    if i != j {
        return if i < j { -1i64 } else { 1i64 };
    }
    match a {
        Shape::Circle { radius: x1 } => {
            match b {
                Shape::Circle { radius: y1 } => {
                    let c1: i64 = cn_rt::float_compare(x1, y1);
                    if c1 != 0i64 {
                        return c1;
                    }
                    return 0i64;
                }
                _ => {
                    unreachable!();
                }
            }
        }
        Shape::Rect { width: x1, height: x2 } => {
            match b {
                Shape::Rect { width: y1, height: y2 } => {
                    let c1: i64 = cn_rt::float_compare(x1, y1);
                    if c1 != 0i64 {
                        return c1;
                    }
                    let c2: i64 = cn_rt::float_compare(x2, y2);
                    if c2 != 0i64 {
                        return c2;
                    }
                    return 0i64;
                }
                _ => {
                    unreachable!();
                }
            }
        }
        Shape::Empty => {
            match b {
                Shape::Empty => {
                    return 0i64;
                }
                _ => {
                    unreachable!();
                }
            }
        }
    }
}

// src/shapes.cn:1
pub(crate) fn cn_show_Shape(x: Shape) -> String {
    match x {
        Shape::Circle { radius: a1 } => {
            return {
                let mut cn_s1 = String::with_capacity(24);
                cn_s1.push_str("Circle(");
                cn_rt::write_float(&mut cn_s1, a1);
                cn_s1.push_str(")");
                cn_s1
            };
        }
        Shape::Rect { width: a1, height: a2 } => {
            return {
                let mut cn_s2 = String::with_capacity(40);
                cn_s2.push_str("Rect(");
                cn_rt::write_float(&mut cn_s2, a1);
                cn_s2.push_str(", ");
                cn_rt::write_float(&mut cn_s2, a2);
                cn_s2.push_str(")");
                cn_s2
            };
        }
        Shape::Empty => {
            return "Empty".to_string();
        }
    }
}

// src/shapes.cn:1
pub(crate) fn cn_show_Shape_into(cn_out: &mut String, x: Shape) {
    match x {
        Shape::Circle { radius: a1 } => {
            cn_out.push_str("Circle(");
            cn_rt::write_float(cn_out, a1);
            cn_out.push_str(")");
            return;
        }
        Shape::Rect { width: a1, height: a2 } => {
            cn_out.push_str("Rect(");
            cn_rt::write_float(cn_out, a1);
            cn_out.push_str(", ");
            cn_rt::write_float(cn_out, a2);
            cn_out.push_str(")");
            return;
        }
        Shape::Empty => {
            cn_out.push_str("Empty");
            return;
        }
    }
}

// src/shapes.cn:1
impl cn_rt::CnCompare for Shape {
    fn cn_cmp(&self, other: &Self) -> i64 {
        cn_cmp_Shape(*self, *other)
    }
}

// src/shapes.cn:1
impl cn_rt::CnShow for Shape {
    fn cn_show(&self, out: &mut String) {
        cn_show_Shape_into(out, *self)
    }
}

// src/shapes.cn:1
impl cn_rt::CnJson for Shape {
    fn cn_jsonw(&self, w: &mut cn_rt::CnJsonWriter) {
        match *self {
            Shape::Circle { radius: a1 } => {
                w.begin_object();
                w.key("kind");
                w.write_string("Circle");
                w.key("radius");
                w.write_float(a1);
                w.end_object();
            }
            Shape::Rect { width: a1, height: a2 } => {
                w.begin_object();
                w.key("kind");
                w.write_string("Rect");
                w.key("width");
                w.write_float(a1);
                w.key("height");
                w.write_float(a2);
                w.end_object();
            }
            Shape::Empty => {
                w.begin_object();
                w.key("kind");
                w.write_string("Empty");
                w.end_object();
            }
        }
    }

    fn cn_jsonr(r: &mut cn_rt::CnJsonReader<'_>) -> Self {
        let k: Option<String> = r.find_kind();
        if k.is_none() {
            return Shape::Circle { radius: 0f64 };
        }
        match k.as_deref().unwrap() {
            "Circle" => {
                let mut v1: Option<f64> = None;
                let mut e1: Option<cn_rt::json::JsonError> = None;
                if !r.read_object() {
                    return Shape::Circle { radius: 0f64 };
                }
                loop {
                    let k: Option<String> = r.next_key();
                    if k.is_none() {
                        break;
                    }
                    match k.as_deref().unwrap() {
                        "radius" => {
                            v1 = Some(r.read_float());
                            e1 = r.take_error();
                        }
                        _ => {
                            r.skip();
                        }
                    }
                }
                if e1.is_some() {
                    r.put_error(e1.unwrap());
                    return Shape::Circle { radius: 0f64 };
                }
                if v1.is_none() {
                    r.fail_member("radius", "missing field");
                    return Shape::Circle { radius: 0f64 };
                }
                return Shape::Circle { radius: v1.unwrap() };
            }
            "Rect" => {
                let mut v1: Option<f64> = None;
                let mut e1: Option<cn_rt::json::JsonError> = None;
                let mut v2: Option<f64> = None;
                let mut e2: Option<cn_rt::json::JsonError> = None;
                if !r.read_object() {
                    return Shape::Circle { radius: 0f64 };
                }
                loop {
                    let k: Option<String> = r.next_key();
                    if k.is_none() {
                        break;
                    }
                    match k.as_deref().unwrap() {
                        "width" => {
                            v1 = Some(r.read_float());
                            e1 = r.take_error();
                        }
                        "height" => {
                            v2 = Some(r.read_float());
                            e2 = r.take_error();
                        }
                        _ => {
                            r.skip();
                        }
                    }
                }
                if e1.is_some() {
                    r.put_error(e1.unwrap());
                    return Shape::Circle { radius: 0f64 };
                }
                if v1.is_none() {
                    r.fail_member("width", "missing field");
                    return Shape::Circle { radius: 0f64 };
                }
                if e2.is_some() {
                    r.put_error(e2.unwrap());
                    return Shape::Circle { radius: 0f64 };
                }
                if v2.is_none() {
                    r.fail_member("height", "missing field");
                    return Shape::Circle { radius: 0f64 };
                }
                return Shape::Rect { width: v1.unwrap(), height: v2.unwrap() };
            }
            "Empty" => {
                if !r.read_object() {
                    return Shape::Circle { radius: 0f64 };
                }
                loop {
                    let k: Option<String> = r.next_key();
                    if k.is_none() {
                        break;
                    }
                    match k.as_deref().unwrap() {
                        _ => {
                            r.skip();
                        }
                    }
                }
                return Shape::Empty;
            }
            _ => {
                r.fail_member("kind", &cn_rt::json_unknown(k.as_deref().unwrap()));
                r.skip();
                return Shape::Circle { radius: 0f64 };
            }
        }
    }
}

```

The order of the variants decides `cn_cmp_Shape` first; equal variants compare their fields in order, with `cn_rt::float_compare` for `float` (TYP7). The JSON form of a variant is an object with the member `kind` and the payload fields (STD3).

### 6.4 JSON codecs and null tests

1. **The writer.** `cn_jsonw(&self, w: &mut cn_rt::CnJsonWriter)` writes the value. A field of a type parameter or of a prelude type calls the trait in path form: `cn_rt::CnJson::cn_jsonw(&x.f, w)`. The function that makes the text of a type keeps the size of its last text for its thread, and `cn_rt::json_buffer(&cn_size)` asks for a buffer of that size and an eighth more: one allocation in place of one for each doubling (CD-rust-37). `cn_rt::json_sized(&cn_size, text)` gives back the part of a buffer that a much shorter text leaves empty. A map and a set are written from the collection itself, with no list of their entries.
2. **The reader.** `cn_jsonr(r: &mut cn_rt::CnJsonReader<'_>) -> Self` reads one value. `CnJsonReader` borrows the text and keeps 8 bytes for each value of it: the first byte of the value, and the value after its parts or the byte after its end. A string with no escape and a number are read from the text itself. On an error it records the first error in `r` and returns a filler value; `cn_rt::json_decode` returns `Err` when `r` holds an error. A field read calls `<T as cn_rt::CnJson>::cn_jsonr(r)`. Before that reader, a second one runs for the whole text: `cn_jsonq<n><const CnQ: bool>(p: &mut cn_rt::CnJsonDirect<CnQ>) -> Option<T>` stands next to the reader of each type that holds no type parameter, `Error` or `Headers`. It reads the text in one pass with no list of its values (CD-rust-31): it tries the members in the order of the type first, then takes them in any order and passes unknown ones. An enum value needs its `kind` first: when `kind` stands after other members, the reader passes them to find it, and then goes back to read them. The names in the text are those of the source, also for a `public` type, whose Rust fields have other names (section 3.5). It gives `None` for an invalid text, a wrong type, a repeated member, an escape in a name, half of a surrogate pair, a whole number of more than 15 digits, with a point or with an exponent, and a missing member that is an error. A default that calls a function may run code of the program, so it runs after all other members have their value, and only when its object is the whole text (`cn_p.whole()`): nothing can give up after it then. For another object, and for an instance of a generic type, the reader gives `None` (CD-rust-39). It also gives `None` inside of 32 arrays and objects, for a value of a type that holds itself, or that holds such a type, and for an array or an object in an unknown member: a level takes up to 1.7 times the stack of a level of `cn_jsonr` (2.3 times without optimization), and `cn_jsonr` reads 512 of them. So the deepest text takes the stack of `cn_jsonr` alone. `json.Value` has no such limit, because its one reader takes less than `cn_jsonr`. To find a `kind` that does not stand first it passes the members before it, and it gives `None` when a value in those members needs the same: so it passes no part of the text ahead two times, and its time stays linear in the length of the text. `cn_jsonr` then reads the text from the start, so the result, each error and its path come from one place, and no default runs two times. `cn_rt::json_direct(text, cn_jsonq<n>)` starts it in `json.decode`, and `cn_rt::json_codec(cn_jsonq<n>, cn_jsonq<n>, cn_jsonr<n>)` is the reader that a generic function takes. For a type with the limit of 32 these are `json_deep` and `json_deep_codec`: the value comes in a `Box`, so no place for it stays on the stack below the levels of `cn_jsonr`. The errors of `cn_jsonr` come from the runtime as the `Result` that it returns (`return cn_rt::json_error(r);`), because a build without optimization keeps one place on the stack for each other value that a function makes. The list of the values is made at its first use. `CnQ` is `true` for the query of a URL, which that generic function reads inside `cn_rt::json_query(decode)`, a function for the Rust text of a package (CD-rust-38). The query is the first text that a generic function decodes there (`cn_rt::json_parse_generic`); a `json.decode` of a type of the program reads its JSON text as always. `a=1&b=x` is an object with the fields `a` and `b`. The type decides whether a field is a text, a number, a `bool` or a list, and a list takes the fields of its name that stand next to each other. A text may have escapes (`%`, `+`). The reader gives `None` there also for a name without `=`, a wrong escape, an escape in a name or in another value, a name that comes back later, a value that is no number of a JSON text, a number that this reader leaves to `cn_jsonr` (one with an exponent, a `float` or an `int` of more than 15 digits, a `float` of `-0`, a whole number with a point), and a type that needs more than fields and lists of them. It passes a field that the type does not have without a look at its value, also when that field comes back. `cn_jsonr` finds no value in a query, so `json_query` gives `None` too, and the package reads the query in its own way. The parameter is a constant, so a JSON text pays nothing for it.
3. **Missing members.** A record reader reads the members in any order into `Option` locals. For a member that is missing, it reads the field type from `r.absent("<f>")`: `<T as cn_rt::CnJson>::cn_jsonr(&mut r.absent("<f>"))`. `absent(name)` is a reader of no value with the path of the member. `read_null()` gives `true` on it, so an optional type (`Option<X>`, also through a type parameter) gives `None`; every other read on it records `missing field` at the path of the member (R4-002). The error moves back into `r` with `r.put_error(e)`.
4. **An unknown variant.** The enum reader calls `r.find_kind()`. For a `kind` that no variant has, it prints `r.fail_member("kind", &cn_rt::json_unknown(k)); r.skip();` and returns the plain value of the enum as filler (L11).
5. **The two operations of `JsonOp` (R4-002).** `IsNull(x)` prints `x.cn_is_null()`. The trait `cn_rt::CnJson` has `fn cn_is_null(&self) -> bool { false }`, and its impl for `Option<X>` gives `self.is_none()`. The writer of a record leaves out a member whose value gives `cn_is_null()`. `Absent(name)` prints `r.absent("<name>")`. The IR uses `IsNull` only inside codecs, never on a user value of a type parameter (R4-001). Section 16 runs the lines of the conformance case `run/json/generic-optional/` with `type Box<T> = { value: T }`; the Rust output is equal to `expected.txt` for every line: encode `{ value: null }` as `Box<int?>` gives `{}` (also through a generic `enc<T extends Json>`), `Ok(null)` as `Result<int?, string>` gives `{"kind":"Ok"}`, `[{ value: null }]` gives `[{}]`; decode `Box<int?>` from `{"value":null}` and `{}` gives `Ok({ value: null })`, from `{"value":"x"}` gives `expected a number, found a string` at `$.value`, from `1` gives `expected an object, found a number` at `$`; decode `Box<int>` from `{}` gives `missing field` at `$.value` and from `{"value":null}` gives `expected a number, found null` at `$.value`; decode `Box<Box<int>>` from `{"value":{}}` gives `missing field` at `$.value.value`.
6. **Inline record types.** Their codecs are impls in `cn_rec.rs`, next to their structs (L12).
7. **Two Canoa types, one Rust type.** `int` and `i64` are both `i64`, and `u8[]` and `Bytes` are both `Vec<u8>`. The trait impl on `i64` is the codec of `int`, and the impl on `Vec<u8>` is the codec of `u8[]`. A field or a value of the Canoa type `i64` or `Bytes` calls the codec of its Canoa type directly: `w.write_whole_text(x as i128)`, `r.read_whole_text(i64::MIN as i128, i64::MAX as i128) as i64`, `w.write_bytes(&b)`, `r.read_bytes()` (section 12.2). `legalize` for Rust does not mark native a JSON item whose type, with its type arguments put in, holds `i64` or `Bytes` at a generic place. The generic places are an element of an array or a `Set`, a key or a value of a `Map`, a part of a tuple, the type inside an optional, a field of an inline record type or a type argument of a named type, at any depth (`../toolchain/ir.md`, section 8.4, rule 5). The printer writes that item as the numbered functions `cn_jsonw_<n>` and `cn_jsonr_<n>` of the file that needs it, as section 6.1 writes `cn_show_4`, and a call of the item calls that function. A named generic type has one generic impl of `cn_rt::CnJson` (`../toolchain/ir.md`, sections 8.1 and 8.5), and that impl gives `i64` the codec of `int`. For an instance such as `Box<i64>`, step 11 of `../toolchain/ir.md`, section 11.3 therefore writes these functions with the type arguments put in. A record field `ids: i64[]` with the value `[1]` writes `["1"]`. A field `b: Box<i64>` with the value `{ value: 1 }` writes `{"value":"1"}`. Both are the same as on the other targets (CD-rust-10). In a build unit with the Rust target, a type argument for a type parameter whose constraint holds `Json` is the error `json-type-argument` when it is `i64` or `Bytes`, or when it is built from one of them with arrays, `Set`, `Map`, tuples, optionals, inline record types and the type arguments of named types (TYP7; `../language/types-and-checking.md`, section 10.3): "`<type>` cannot be a `Json` type argument on target `rust`; use a record field." So `json.encode(n)` with `n: i64`, `json.encode(ids)` with `ids: i64[]`, `json.encode(p)` with `p: { id: i64 }` and `json.encode(b)` with `b: Box<i64>` are errors. A record field `n: i64`, `ids: i64[]` or `b: Box<i64>`, with `type Box<T> = { value: T }`, is not. The type of a field can write a type argument for a type parameter whose constraint holds `Json`. Such a type argument is still the error: `e: Envelope<i64>` with `type Envelope<T extends Json> = { data: T }` (TYP7).

A named generic type has one generic impl of `cn_rt::CnJson`, which gives `i64` the codec of `int`. Thus `Box<i64>` and `Result<i64, string>` get private writer and reader functions in the file that uses them (`../toolchain/ir.md`, section 11.3, step 11). A field `b: Box<i64>` or `r: Result<i64, string>` is legal unless it writes a forbidden `Json` constraint type argument. `Ok(1)` in the field `r` writes `{"kind":"Ok","value":"1"}`, as on the other targets (CD-rust-10; R5-046).

## 7. Statements and expressions

The tables give the printed form of each IR node (`../toolchain/ir.md`, section 5). `e'` is the printed form of `e`.

### 7.1 Statements

| IR statement | Rust text |
| --- | --- |
| `Let { local, init }` | `let x: T = e';` or `let mut x: T = e';` (`mut` when the IR writes the local later). Every `let` writes its type. With no `init`: `let x: T;`. An empty list right before a loop that only reads a list in a local gets its room at once when the last statement of the loop adds one element and the loop has no jump: `::std::vec::Vec::<T>::with_capacity((xs).len())` (CD-rust-43) |
| `Assign`, no `op` | `p' = e';` (Rust evaluates `e'` before the place and checks the place after it: rows 4 and 14 of the target table; row 4 has hoisted each index and key expression that conflicts with `e`) |
| `Assign`, with `op` | `p' = <the form of p op e>;` (section 8). `+=`, `-=` on `int` with `In53`: `v = v.wrapping_add(e');`, `v = v.wrapping_sub(e');`. `+=` on `string`: the append form `s.push_str(e');` or `s.push(c);` |
| `Expr(e)` | `e';` |
| `Drop(e)` | `let _ = e';` |
| `If` | `if c' { ... } else { ... }`; an empty `else` is left out; an `else` block that holds one `If` prints `else if` |
| `While` | `while c' { ... }`; `while (true)` prints `loop { ... }`; with a label `'cn_l<n>: while ...` |
| `ForRange` | `for i in a'..b' { ... }`; closed `a'..=b'`; `.reversed()` prints `(a'..b').rev()`; `.step(n)` prints `(a'..b').step_by(cn_rt::step(n'))`; the ops in the order written |
| `ForEach`, `View`, over an array or a set | `for x in xs'.iter() { ... }`; with ownership on, a loop over an array whose body is only `total += e` with a `Checked` sum prints `cn_rt::int_sum(&mut total', xs'.iter(), \|x\| e');` when `e` is `x` or a field of it, and `total` and `xs` are locals or fields of locals (CD-rust-47) |
| `ForEach`, `Consume`, over an array | `for x in xs' { ... }` |
| `ForEach`, `Mut` | `for x in xs'.iter_mut() { ... }` |
| `ForEach`, `View`, over a listing of a map or a set | `for cn_t<n> in m'.iter() { ... }`, where `cn_t<n>` is a `&(K, V)`; `m'.iter_keys()`, `m'.iter_values()` and `s'.iter()` give one part. Any other loop over a listing walks the `Vec` of `m'.entries()`, `m'.keys()`, `m'.values()` or `s'.values()` |
| `ForEach`, `IndexElem` | `for (i, x) in (0_i64..).zip(xs'.iter()) { ... }` |
| `ForEach` over a `string` | `for c in s'.chars() { ... }` (the scalars in order; `c` is a `char`) |
| `ForEach` over a value of type `Range` | `for x in r'.iter() { ... }` (`CnRange::iter`, section 12.2) |
| `ForEach` over a `Chain` with the end `Iterate` | `for x in <iterator of section 7.2> { ... }` |
| `Match` | `match s' { p => { ... } ... }`; the subject is a place and the arms bind views (`match &x` for a value that is not plain). With `consumed` (the subject is an owner local), the form is the same, and each store that moves a part of the subject first destructures it a second time, by value (section 9, consuming forms) |
| `Labeled` | `'cn_l<n>: { ... }` |
| `Scope` | `{ ... }`. A block with 100 or more `let` statements prints its statements in such scopes (`../toolchain/ir.md`, section 11.3, step 13; CD-ir-49) |
| `Return` | `return e';` or `return;` |
| `Break`, `Continue` | `break;`, `continue;`, `break 'cn_l<n>;`, `continue 'cn_l<n>;` |
| `FailTest { message, line }` | `cn_rt::fail_test(&message', line); return;` (the statement does not complete; execution.md, section 8.2, CD-execution-46) |
| `NativeIf` | `#[cfg(<cond>)] { ... }` and `#[cfg(not(<cond>))] { ... }`, with the conditions of SYN13 (`target_os = "linux"`, `debug_assertions`) |
| `Unreachable` | `unreachable!();` |

The pass gives a loop over a map or a set the kind `View` when nothing can change the map before the loop ends (`../language/values-and-ownership.md`, section 9.8). `CnMap` and `CnSet` have no consuming iterator, so a loop that keeps the kind `Consume` owns the parts of its listing, and a store of a name in a `View` loop copies (CD-rust-19). The head of a `View` loop over a shared map holds the borrow of its cell to the end of the loop: `for cn_t1 in (&(*cn_view_state())).iter() { ... }` (section 7.5, rule 2). A loop variable of a plain type that is a view is read as `*x` (`*v` in `cn_show_8`, section 15.2).

### 7.2 Expressions

| IR expression | Rust text |
| --- | --- |
| `Lit::Null` | `None` |
| `Lit::Bool`, `Lit::Int` | `true`, `5i64`; a literal of a fixed type `5u8` (the literals paragraph below) |
| `Lit::Float` | the text `D` of the value and `f64`: `1f64`, `0.1f64`, `1e+300f64` (the literals paragraph below); a value of -0 prints `-0f64`, and `-0f32` for an `f32` (`../language/numbers-and-text.md`, section 2.4) |
| `Lit::Char` | `'a'`; escapes `'\n'`, `'\t'`, `'\''`, `'\\'`, `'\u{7f}'` |
| `Lit::Str` | `"text"` with the escapes `\"`, `\\`, `\n`, `\r`, `\t`, `\u{..}` for other control characters; section 4.4 adds `.to_string()` |
| `Lit::Big` | the digits with the suffix of the type: `18446744073709551615u64` |
| `Use` | section 9 |
| `Call`, `Fn` | `f(a', b')`; a generic call writes its type arguments only when Rust cannot infer them: `f::<T>(...)` |
| `Call`, a method | `x'.m(a')`; a static function `T::m(a')` |
| `Call`, `Intrinsic` | section 13 |
| `Call`, `Rt` | the runtime function of section 12 (`RtOp::Flush` is `cn_rt::cn_flush()`) |
| `Call`, `Hidden` | the trait call of section 5.6 |
| `Call`, `Value` | `f'(a')`; a function in a field `(x.f)(a')` |
| `Unary` | `-a'`, `!a'` (also the bit not of a whole number) |
| `Binary` | section 8; `==` and `!=` on every `Equatable` type; `<` and the other orders on numbers, `char` and `string` (byte order of UTF-8 is the scalar order, STR5) |
| `And`, `Or` | `a' && b'`, `a' \|\| b'` |
| `Coalesce` | section 7.3 |
| `Cond` | `if c' { a' } else { b' }` |
| `Is { variant }` | `matches!(x', T::V { .. })`; a variant without payload `matches!(x', T::V)` |
| `Unwrap` | section 7.3 |
| `Record` | `T { f: v', ... }` in the order written (row 5 of the target table) |
| `Variant` | `T::V { f: v' }` or `T::V` |
| `Array` | `vec![a', b']`; empty `Vec::<T>::new()`; with a spread: `{ let mut cn_v: Vec<T> = Vec::new(); cn_rt::push(&mut cn_v, a'); cn_rt::spread(&mut cn_v, &xs'); cn_v }`, with `cn_rt::spread_move(&mut cn_v, xs')` when the spread moves (the growth test of section 8) |
| `Tuple` | `(a', b')` |
| `Range` (a value) | `cn_rt::CnRange::new(a', b', closed)`, then `.reversed()` and `.step(n')` in the order written |
| `Lambda`, a called parameter (`Borrowing`) | `\|x: &T\| -> R { ... }` or `\|x: &T\| e'` |
| `Lambda`, kept (`Keeping`) | `std::rc::Rc::new(move \|x: &T\| -> R { ... })`; a capture that is a share, a copy or a cell is bound first in a block around the closure (section 9; cells: section 7.5) |
| `FnRef` | `f` in an `impl FnMut` place; `&mut f` in a `&mut dyn FnMut` place; `std::rc::Rc::new(f)` in an `Rc<dyn Fn>` place; `f::<T>` with type arguments. In an `Rc<dyn Fn>` place an `async` function, and one with fewer parameters than the type, stand in a closure. Captures put a block around it, `{ let cn_c0 = x.clone(); <closure> }`; with no capture there is no block, because rustc gives `unused_braces` for one around a single value. For a generic function the thread makes the value at the first call and keeps it: `{ thread_local! { static cn_fn: &'static Rc<dyn Fn(A') -> R'> = Box::leak(Box::new(<value>)); } cn_fn.with(\|cn_f\| *cn_f) }`, so a call allocates nothing (CD-rust-32). This holds for the functions of a capability (section 11) too |
| `Match` (a value) | `match s' { p => e', ... }` |
| `Template` | section 7.4 |
| `Chain` | `xs'.iter()` (`xs'` when `consuming`), then for each step `.filter(\|cn_v\| ...)`, `.map(\|cn_v\| ...)`, `.flat_map(\|cn_v\| ...)`, `Entries` `(0_i64..).zip(...)`; a step whose lambda takes the index works on the pairs. The end: `Collect` `.collect::<Vec<U>>()`; `Reduce` the iterator method of the key (section 13: `.any`, `.all`, `.count`, `.fold`, `.find`, `.position`); `Iterate` the `for` of section 7.1 |
| `Try(e)` | `e'?` |
| `Exit` (`?? return`, `?? break`, `?? continue`) | `match a' { Some(cn_v) => cn_v, None => return e' }` and the same with `break` and `continue` |
| `Await` | `e'.await` |
| `Spawn` | section 10 |
| `ListOf(e)` | `e'` |
| `Foreign`, `ToCanoa` | not in the Rust IR (TypeScript only) |

**Parentheses** (CD-rust-23). `../language/numbers-and-text.md`, section 6 and the rows of this chapter write some forms in parentheses: `(a as f64)`, `(a / b)`, `(-a)`, `(xs.len() as i64)`. The printer keeps the outer parentheses only where the form is an operand of an operator, the receiver of a method call or of a field access, or the operand of a cast: `(xs.len() as i64) < n`, `(a as f64).sqrt()`. A negative literal takes them in the same places, because a method call binds before the minus: `(-7i64).abs()`. Rust reads `xs.len() as i64 < n` as the start of a generic argument list, so a cast there needs them. In every other place the printer drops them: an argument, a `let` initializer, an assigned value, a `return` value, a closure body, a condition, a `match` subject, an index (`xs[i as usize]`), and an element or a field of a literal. rustc 1.100.1 rejects all but the last under `-D warnings` (`unused_parens`; checked in section 16). The last follows the same rule, so that each place has one form.

**Literals** (`../language/numbers-and-text.md`, section 2.4, CD-numtext-4). A number literal is printed from its value and its type, with the type as a suffix: `int` and `i64` as digits and `i64` (`42i64`, `-7i64`), the fixed types as digits and the type (`-128i8`, `255u8`, `18446744073709551615u64`), `float` as the text `D` of its value (`../language/numbers-and-text.md`, section 7.2) and `f64` (`0.5f64`, `2f64`, `1e+21f64`), `f32` as the `D` of its binary32 value, read as a binary64 value, and `f32` (`0.1` as an `f32` prints `0.10000000149011612f32`). A value of -0 prints `-0f64`, and `-0f32` for an `f32` (`../language/numbers-and-text.md`, section 2.4). So a method on a literal always has a known type: `Math.sqrt(2.0)` prints `2f64.sqrt()`, while `2.0.sqrt()` is E0689 in rustc 1.100.1 (section 16). Two places print a whole number with no suffix, because Rust needs a `usize` there: a literal index (`xs[0]`, section 8) and the literal position of `array.at` (`xs.get(0)`, section 13). A number that the printer makes and that is not a literal of the IR keeps the text of its form: a capacity (`String::with_capacity(34)`), the status of the start function (`cn_rt::cn_end(0)`) and the start of the counter of an `IndexElem` loop (`(0_i64..)`, section 7.1).

**`Lambda::repr`.** A `Borrowing` lambda prints the closure at an `impl FnMut` parameter, and `&mut` before the closure at a `&mut dyn FnMut` parameter, which is an only-called parameter of a function with the fact `recursive` (TGT3; `../toolchain/ir.md`, section 12.4; CD-rust-20).

### 7.3 Optionals

| Canoa | Rust text |
| --- | --- |
| `x == null`, `x != null` | `x.is_none()`, `x.is_some()` |
| `x!`, proved (TYP9), plain `T` | `x.unwrap()` |
| `x!`, proved, a view of another `T` | `x.as_ref().unwrap()` |
| `x!`, proved, `string?` read as `&str` | `x.as_deref().unwrap()` |
| `x!`, not proved | `cn_rt::unwrap(x)`, `cn_rt::unwrap(x.as_ref())`; it traps with `null value` |
| `a ?? b`, where the printed `b'` holds no call: a number, `bool` or `char` literal, a string literal in the read-only form (`"no note"`), or a local of a plain type | `a'.unwrap_or(b')`; `a'.copied().unwrap_or(b')` for `Option<&T>` of a plain `T`; `a'.as_deref().unwrap_or("text")` for `string?` (the sample `describe`) |
| `a ?? b`, every other `b` (also `"text".to_string()`) | `match a' { Some(cn_v) => cn_v, None => b' }`, so `b` runs only when `a` is `null` |
| `x?.f` | `x'.as_ref().map(\|cn_v\| cn_v.f)` for a plain field; `.map(\|cn_v\| cn_v.f.clone())` with a copy mark (CD-rust-24); `.and_then` when `f` is optional |
| a narrowed use of `x` (TYP9) | the proved unwrap of the use |
| an optional element (R3-001) | section 4.2 |

**Two parts of one value** (CD-ownership-49). `cn_rt::unwrap(x.as_mut())` and `match &mut x { ... }` borrow all of `x`. So where one part below a `!` or in a payload stays borrowed while the program uses another, a pattern borrows each part. The test is on the text of the IR: a root with `LocalRepr::Parts`, or a call or a `for (&x of P)` with an `&` place.

- A read or a write of a part of a root with `LocalRepr::Parts` prints the pattern in place of the unwrap and the steps after it: `(*match r.q { Some(Q { sum: ref mut cn_part, .. }) => cn_part, _ => cn_rt::trap("null value") }) = v`. With `ref` a read borrows the part only. A pattern holds fields, unwraps and payloads; it ends at an index, at an entry of a map and at a `Box`, and the rest of the place follows it.
- An `&` argument, or the list of a `for (&x of P)`, that has the way through an unwrap or a payload in common with another place of the call, or of the loop, prints one pattern for all of them before the call: `{ let Some(Q { sum: ref mut cn_t1, xs: ref cn_t2, .. }) = r.q else { cn_rt::trap("null value") }; add(&mut (*cn_t1), cn_t2) }`. The names are locals of the printer. A pattern with proved unwraps only has `unreachable!()` in its `else`.
- A name or a loop variable with `LocalRepr::Copied` takes a `.clone()` of its part. When a call gives the part, as for an entry of a map, a temporary holds the reference first.
- A part of a cell whose way goes through a `!` or a payload to a field or an element is cloned under a short borrow (section 7.5, rule 2), because no reference into a cell stands in a name.

A value stored into an optional place gets `Some(v')`; the printer writes it where the IR converts `T` to `T?` (TYP6).

### 7.4 Templates, `print` and `TextWriter`

A template as a value prints a block with the buffer `cn_s<n>` of the IR (`Scratch::s`):

```rust
{
    let mut cn_s1 = String::with_capacity(34);
    cn_s1.push_str("#");
    cn_rt::write_int(&mut cn_s1, item.id);
    cn_s1.push_str(" ");
    cn_s1.push_str(&item.name);
    cn_s1
}
```

1. The capacity is the length in bytes of the literal parts plus 16 for each hole (`../language/numbers-and-text.md`, section 11.1). Here `#` and ` ` give 2 bytes and the two holes 32, so 34. A `Cond` hole (below) counts as one hole, and the literals inside it are not counted.
2. A literal part prints `push_str("text")`, also when it has one character (`../language/numbers-and-text.md`, section 11.1). `out` below is the buffer: `&mut cn_s1` for a local buffer, and `cn_out` or `cn_o` for a buffer parameter, which is already a `&mut String`. A method of the buffer takes it as the receiver: `cn_s1.push_str("text")`, `cn_out.push_str("text")`.
3. A hole prints the part of its type (`../language/numbers-and-text.md`, section 11.1):
   - `string`: `push_str(&e)`, or `push_str(e)` when `e'` is already a `&str`; `html.escape(s)` and the quoted text of `json.encode`, with a place as `s`, write into `out` themselves: `cn_rt::html_escape_to(out, s)`, `cn_rt::json_quote_to(out, s)`; between other parts the quotes of a JSON text join the constant text next to them, and `cn_rt::json_escape_to(out, s)` writes the rest; `char`: `push(e)`; `bool`: `push_str(if e { "true" } else { "false" })`.
   - `int` and `i64`: `cn_rt::write_int(out, e)`; `i8` to `u32`: `cn_rt::write_int(out, e as i64)`; `u64`: `cn_rt::write_uint(out, e)`; `float`: `cn_rt::write_float(out, e)`; `f32`: `cn_rt::write_float(out, e as f64)`. A cast stands only where the type is not already `i64`, `u64` or `f64`.
   - `T?` where `T` is a number, `bool`, `char` or `string`: `match e { Some(cn_v) => <the hole of cn_v>, None => out.push_str("null") }`.
   - A call of a Canoa `fn` that returns `string`: its append form `cn_f_into(out, args)` (rule 6). `x.toFixed(d)`: `cn_rt::to_fixed(out, x, d)`.
   - Any other `Display` value: `cn_show_<T>_into(out, x)` for a named or numbered type, with `x` in the read-only form of section 4.1, and `cn_rt::CnShow::cn_show(x, out)` for a type parameter (section 5.6).
   - A chain of `replaceAll` calls runs in one pass when the arguments of each call are two literals, the first is one ASCII character and the second holds no `$`: `cn_rt::replace_signs_to(out, s, [b'<', b'>'], ["&lt;", "&gt;"])` for a place `s`, and `cn_rt::replace_signs(s, ...)` as a value, for two different characters or more. Each character has the text that the whole chain makes of it, so `s.replaceAll("<", "&lt;").replaceAll("&", "&amp;")` has `[b'<', b'&'], ["&amp;lt;", "&amp;"]`. A chain may stand in two statements that follow each other, `const a = s.replaceAll(...)` and one with `a.replaceAll(...)`, when nothing else names `a` and the joined chain has at most 32 calls. The text of one character has a limit of 256 bytes, because replacements that hold signs of later calls can double it at each step: the call that passes the limit and the calls after it stay as they are (CD-rust-45). Both ask `cn_rt::CN_REPLACE_SIGNS` first, a `OnceLock<fn(&mut String, &str, &[u8], &[&str])>`: a host that has a faster form puts it there before the program starts, and that function gets the arguments of `replace_signs_to` and appends the same text (CD-rust-46).
   - The text of an enum without payload that has no raw values: `out.push_str(cn_show_<T>(x))`, with `x` in the read-only form of section 4.1. Its text and its inner text are functions that return a `&'static str`, and a temporary of the compiler for such a text is a `&str`. A `const` of the program, as in ``const name = `${tag}` ``, is a `String` like every other text (CD-rust-44).
   - A `string` or `char` inside another value is quoted: `cn_rt::write_quoted(out, s)`, `cn_rt::write_quoted_char(out, c)` (`RtOp::Quote`).
   - A `Cond` part `c ? a : b` (the inner text of an optional, `../toolchain/ir.md`, section 8.3.3) whose results are both string literals prints `out.push_str(if c' { "a" } else { "b" })` (`cn_show_8`). Any other `Cond` part prints the statement `if c' { <the parts of a> } else { <the parts of b> }` (the `note` field of `cn_show_Item`).
   - `xs.join(sep)` and `xs.map(f).join(sep)` in append position print the loop of `../language/numbers-and-text.md`, section 11.3, with the counter `cn_i<n>` of the IR: `for (cn_i1, cn_v) in (0_i64..).zip(xs'.iter()) { if cn_i1 > 0i64 { <the parts of sep> } <the hole of cn_v> }`.
4. A template in an append place (a hole of another template, `print`, `w.write`, the result of an append form) writes into that buffer and makes no `cn_s<n>`.
5. `print(x)` prints `cn_rt::print(|cn_o| <append x to cn_o>);`. The runtime adds the line end and applies the buffer rules of section 11.3.
6. A function `f` with an append form `cn_f_into(cn_out: &mut String, ...)` returns its text by appending; `f(...)` in a value place calls the value form.
7. `TextWriter` is a `String` (`../language/numbers-and-text.md`, section 11.4). `TextWriter()` prints `String::new()`. `w.write(e)` prints the parts of `e` into `w` by rules 2 and 3, with `&mut w` as `out` for a local and `w` for an `&` parameter: `w.push_str("text");`, `cn_rt::write_int(&mut w, n);`. `w.toString()` prints `w` at the last use of an owned local `w` (a move, note 12) and `w.clone()` everywhere else, also for an `&` parameter and a read-only parameter (CD-rust-18). A copy `const w2 = w` prints `w.clone()`.

### 7.5 Cells and the no-borrow-across-call rule

A **cell** holds a value that more than one place can write (TGT3):

| Shared value | Rust form |
| --- | --- |
| a top-level `let` | section 5.7 |
| a local with `LocalRepr::Cell`: a kept lambda captures it and some code writes it | `std::rc::Rc<std::cell::Cell<T>>` for a plain type, `std::rc::Rc<std::cell::RefCell<T>>` for another type; the lambda captures an `Rc::clone` |
| a local with `LocalRepr::StackCell`: a cell for one call (VAL7; `../toolchain/ir.md`, section 6.3, rule 7) | `std::cell::Cell<T>` for a plain type, `std::cell::RefCell<T>` for another type, on the stack with no `Rc`: `let n: std::cell::Cell<i64> = std::cell::Cell::new(0i64);`; each closure borrows it, and reads and writes follow the rules below |
| any other local that a called lambda (an `impl FnMut` argument) writes | a plain `let mut`; the closure borrows it |

Reads and writes of a `Cell` are `c.get()` and `c.set(v')`. A `RefCell` follows these rules, so no borrow meets a write of its cell: rules 1 to 5 hold no borrow across a call, and rules 6 and 7 hold one only across code that does not write the cell (execution.md, section 5.10, point 4; TGT3):

1. A copy of the value prints `cn_rt::read(c)`, which ends the borrow before it returns. A copy of a part that only fields and indices reach copies the part, not the whole value: `{ let cn_value = (*cn_view_items())[i].clone(); cn_value }`, where the block ends the borrow (CD-rust-34). An index there is a literal or a local, so no code runs during the borrow.
2. A view prints `c.borrow()` only when the statement that holds it has no call of user code, no call of a function value and no `await` after the borrow. Else the IR has a copy mark there (VAL8), and the printer writes rule 1. The rule holds for every part (`grid[1].length`, a payload, an element of a tuple) and for the whole value: `cache.has(k)`, `names.length`, `user != null` and the read that starts a lazy cell before a store all borrow. A copy of the whole value there makes each round of a loop as long as the list. The head of a `for` that walks a map or a set in place is such a statement, and its borrow lives to the end of the loop: no node of the loop may change the cell, so every other borrow in it is a read. In `doc.text = doc.text + "b"` the block of the new value ends the borrow before the store.
3. A write prints `*c.borrow_mut() = v';`. Rust evaluates `v'` before the borrow.
4. A change in place prints the form of the member (section 13) with `c.borrow_mut()` in place of the receiver: `c.borrow_mut().clear();` for a native method, and `cn_rt::push(&mut c.borrow_mut(), a');` for a runtime function that takes `&mut xs`. When an argument holds a call of user code, a function value, an `await` or a use of the same cell, the printer first binds it: `{ let cn_a1: T = a'; cn_rt::push(&mut c.borrow_mut(), cn_a1); }` (CD-rust-6).
5. `legalize` splits a read of a cell out of a statement that writes the same cell (row 16 of the target table), so rules 1 to 4 never meet a read and a write of one cell in one statement.
6. A `const` alias of a part of a top-level `let` (`Store(Alias)` from a place whose root is the binding, section 9) holds its borrow in a guard, so it lives across calls. Before the alias the printer writes `let cn_g<n> = <the view of the cell>;` (section 5.7), where `<n>` is the number of the local of the alias in the IR, and the alias takes its reference from the guard. After the statement of the alias's block that holds the last use of the alias, or of an alias that takes its reference from it, the printer writes `::std::mem::drop(cn_g<n>);`, which ends the borrow. A `return`, `break` or `continue` that leaves the block ends it with the block. The pass makes the alias only when no node from the alias to the end of that statement may change the binding (`../language/values-and-ownership.md`, section 9.8), so every other borrow of the cell while the guard lives is a read, which a `RefCell` allows next to the guard. A part of a local cell is never an alias. Program 8 of `../language/values-and-ownership.md`, section 12.8 (CD-rust-25):

```rust
let cn_g7 = cn_rt::state(&QUEUE).borrow();
let head: &Job = &cn_g7[0];
note(...);                 // `note` writes only `log`
cn_rt::print(|cn_o| ...);  // the last use of `head`
::std::mem::drop(cn_g7);
// `sizeThen(queue, grow())` follows: `grow` writes `queue` after the borrow has ended
```

7. An argument of a declared function that is not `async` borrows the cell for the call: `{ let cn_value = count(&(*cn_view_store()).items); cn_value }`, where the block ends the borrow before other code of the statement runs. The printer does so for each argument whose parameter is read-only and that has the plain mark `Use::Read` in the IR, whatever the other arguments are; the receiver of a method is such an argument too. The mark is the proof: the pass gives it only where no node from the argument to the end of the call may change the cell, whatever part of it (`../language/values-and-ownership.md`, sections 6.2 and 9.7). Such a node is the function itself, a function value that the call passes, an `&` argument, a later argument or an initializer that one of them starts. So the borrow can stand next to the change of another cell: `tick(&mut *cn_change_count(), &(*cn_view_items()))`. A local cell is lent in the same way: `size(&(*own.borrow()))`, and `last.borrow().as_ref()` for a `T?`. With `--ownership=off` there is no proof, and rule 1 holds (CD-rust-35).

## 8. Numbers

`../language/numbers-and-text.md` gives the Rust form of every operator for each proof mark (sections 3.3 and 6; its section 14.1 lists the runtime functions). The printer writes those forms and the literals of its section 2.4. The table writes a form in parentheses where numbers-and-text.md does; the printer keeps them only where the parentheses rule of section 7.2 asks for them (CD-rust-23). The main cases:

| Canoa (`a`, `b`, `i`: `int`) | Mark | Rust text |
| --- | --- | --- |
| `a + b` | `Checked` | `cn_rt::int_add(a, b)` |
| `a + b` | `In53` or `In32` | `a.wrapping_add(b)` |
| `a + b` in index position | `Checked` | `cn_rt::idx_checked_add(a, b)` |
| `xs[i]` | (index) | `xs[i as usize]`; `xs[0]` for a literal |
| `xs[i] = v` | (index) | `xs[i as usize] = v';` |
| `m.get(k)!` as a place that changes (TYP5) | (entry) | `cn_rt::unwrap(m.get_mut(&k))`, and as a whole `&` argument or receiver `(*cn_rt::unwrap(m.get_mut(&k)))` |
| `a.div(b)` | `zero_test` | `cn_rt::int_div(a, b)` |
| `a.div(2)` | no `zero_test` (a literal other than 0) | `(a / 2i64)` |
| `a % b` | `zero_test` | `cn_rt::int_rem(a, b)` |
| `a / b` | | `(a as f64 / b as f64)` |
| `Math.floor(x)`, `x: float` | | `cn_rt::int_from_float(x.floor())` (an `int`, `../language/prelude-and-std.md`, A.2) |
| `float(a)` | | `(a as f64)` (exact: `int` has 53 bits) |
| `int(x)`, `x: i32` | | `i64::from(x)` |
| `i32(a)` | `fit_test` | `cn_rt::fit::<i32, _>(a)` |
| `i32(a)` | no `fit_test` | `(a as i32)` |
| `i32.wrap(a)` | | `(a as i32)` |
| `int(x)`, `x: i64` | | `cn_rt::int_from_i64(x)` |
| `x + y`, `x: i32` | (fixed width) | `x.wrapping_add(y)` |

`fit_test` is the bit of `../language/numbers-and-text.md`, section 3.4: the IR sets it when a value of the source can fall outside the result type. `int(x)` takes only a whole number (`int.construct<N extends AnyWhole>`), so a `float` becomes an `int` only through `Math.floor`, `Math.ceil`, `Math.trunc` and `Math.round`.

**Index.** An index is an `int`, so it is at most 2^53 - 1 in size. `i as usize` turns a negative `i` into a number above 2^63, and every Rust slice is shorter than that (the runtime holds `assert!(usize::BITS == 64)`). So the native bounds check of `xs[i as usize]` traps every index outside the array, and the panic hook maps its message `index out of bounds: ...` to `canoa: trap: index out of range` (section 11.2). `xs.at(i)` with a negative `i` counts from the end (`cn_rt::arr_at`).

**The growth limit.** An array, a map or a set holds at most 2^31 - 1 elements (TYP3; NUM1). Every runtime function that adds elements tests the new length first: `CnMap::insert` and `CnEntry::set` for a new key, `CnSet::add`, and the runtime forms of `push`, `unshift`, `splice`, `concat`, `Array.filled` and the spread (`cn_rt::grow(xs.len() + n)`, `cn_rt::spread`). A map tests its count of live entries (`grow(self.live + 1)`), not the length of its entry vector, so the holes of removed entries do not count, and a write to a key that is present never stops the process. At 2^31 elements the runtime calls `std::process::abort()`, not a panic, because a boundary must not stop it: the index proofs of NUM1 are false after it (TYP3). Printed code never calls `Vec::push` itself: `xs.push(v)` prints `cn_rt::push(&mut xs, v)`, which tests the length only on the growth path (`xs.len() == xs.capacity()`), then calls `Vec::push`.

**Float.** `float` is `f64` and every operator is native: `a + b`, `a / b` (no trap on 0), `(a % b)`. `Math.round(x)` returns an `int` and prints `cn_rt::int_from_float(cn_rt::round_half_up(x))`; `a ** b` prints `cn_rt::float_pow(a, b)`; `compare(a, b)` prints `cn_rt::float_compare(a, b)` (NaN after every number, TYP7), and on `f32` `cn_rt::float_compare(a as f64, b as f64)`.

## 9. Ownership marks

The ownership pass marks each use and each store (`Use`, `StoreMark`; VAL4 to VAL7). The Rust text of each mark:

| Mark | Rust text |
| --- | --- |
| `Use::Read` of a plain value | `x` |
| `Use::Read`, a view (read-only argument, receiver, operand) | `&x` for a `String`, a `Vec`, a record; `x` when `x` is already a reference; `x.as_deref()` for `Option<String>` to `Option<&str>`; `x.as_ref()` for `Option<T>` to `Option<&T>` |
| `Store(Plain)` | `x` (a `Copy` value) |
| `Store(Move)` | `x`: Rust moves the local. A field of a local that is dead after the move prints `x.f` |
| `Store(Alias)` | a shared reference to the place: `&x`; `x.as_deref()` from an `Option<String>`, `x.as_ref()` from an `Option<T>`; the reference itself when the source is already one (`let first: &Item = match items.get(0) { ... }`, `let note: &str = item.note.as_deref().unwrap_or("no note");`, section 15.2); from a part of a top-level `let`, a reference into the guard of section 7.5, rule 6, which ends after the last use: `let head: &Job = &cn_g7[0];` (CD-rust-25). An `&` argument is not a store: it prints `&mut x` (next table) |
| `Store(Share)` | `std::rc::Rc::clone(&f)` for a function value; `t.clone()` for a `CnTask` and for an `extern type` (both are handles) |
| `Store(Copy(reason))` | `x.clone()` (CD-rust-24); `x.to_string()` from a `&str`; `x.to_vec()` from a `&[T]`; `x.cloned()` from an `Option<&T>` |
| `Store(Copy(reason))` in a read context (`copy-before`) | the view of the copy: `&x.clone()` (CD-rust-24); `&cn_rt::read(c)` for a cell (section 7.5, rule 1) |
| `BindMark::View` | the binding by reference of `match &x` (section 7.1) |
| `BindMark::Copied(reason)` | the binding by reference, then `let a: A = a.clone();` at the start of the arm (CD-rust-24) |
| `BindMark::Moved` | the second destructuring of the consuming forms below |
| a capture of a `Borrowing` lambda: `Ref`, `MutRef` | the name: the closure borrows it |
| a capture of a `Keeping` lambda: `Store(Plain)`, `Store(Move)` | the name: the `move` closure copies or moves it |
| a capture of a `Keeping` lambda: `Store(Share)`, `Store(Copy(reason))` for every reason, `FrozenCapture` included (`../language/values-and-ownership.md`, section 9.13) | the closure stands in a block that first binds the share or the copy under the name of the capture: `{ let x: T = x.clone(); <closure> }` (CD-rust-24), `{ let f: T = std::rc::Rc::clone(&f); <closure> }` (rustc 1.100.1 compiles both). A capture with the mark `Store(Move)` moves, and a plain one is copied. The future of each call of an `async` closure owns its captures, so a capture whose clone allocates (a text, a list, a map or a set, or a value with one in it) stands in an `Rc`, `let cn_c0 = std::rc::Rc::new(x.clone());`, and a call clones the count (CD-rust-33; TGT3 has this form) |
| a capture `Cell` | the same block with `std::rc::Rc::clone(&c)` (section 7.5) |

Each parameter kind with its argument (section 5.5):

| Parameter | Argument text |
| --- | --- |
| read-only, plain | `x` |
| read-only, other | the view of the table above |
| read-only, of a type parameter `T` | a `&T` of the whole value: `&x`; `x` when the name is that reference already, as the payload of a pattern that is a record, an enum, a tuple, a map, a set, a function value or a value of a type parameter; `&*x` for the variable of a loop over an array of texts, lists or optionals. A parameter `T?` takes an `Option<&T>` of the whole value: `x.as_ref()`, also for that variable and for the borrow of a cell (section 7.5, rule 7). A `&str` or a `&[E]` is copied first: `&x.to_string()`, `&x.to_vec()` (CD-ownership-46). A value of the type `V` for a `T` that is `V?` stands in a new optional: `&Some(x.clone())`, and `&Some(x)` for the mark `Store(Move)` |
| `&` | `&mut x`; a place of a field `&mut item.tags`; an element `&mut xs[i as usize]` |
| owned | the store mark: `x` (move) or `x.clone()` (copy; CD-rust-24) |
| `impl FnMut` from an `Rc<dyn Fn>` value `f` | `&*f` |
| `impl FnMut` from an `impl FnMut` parameter `f` | `&mut f` |
| `impl FnMut` from a lambda | the closure text |
| `impl FnMut` from a function `g` | `g` |
| `Rc<dyn Fn>` from a lambda or a function | `std::rc::Rc::new(...)` |
| `Rc<dyn Fn>` from an `Rc<dyn Fn>` value | the share mark: `std::rc::Rc::clone(&f)` |

**Consuming forms (note 12).** When the IR marks a source as consumed, the printer writes the Rust form that moves:

| IR | Rust text |
| --- | --- |
| a call with an owned argument that moves | `f(x)` |
| `ForEach` with `LoopKind::Consume` | `for x in xs { ... }` |
| `Chain` with `consuming` | `xs.into_iter()...` |
| `Match` with `consumed` | `match &x { ... }` with the bindings by reference of section 7.1. At each store that moves a part of `x` (a `moved` binding, or a store from a binding that moves), a second destructuring by value takes the part out first: `let T::V { f, .. } = x else { unreachable!() };`. An arm that uses the old value of `x` uses `x` itself (`../language/values-and-ownership.md`, section 9.9, CD-ownership-20; the lab `canoa/labs/ownership-model/counter/rust/ok_moves.rs`) |
| `w.toString()` on a `TextWriter` at the last use of an owned local `w` | `w`, which moves the `String` out; else `w.clone()` (a copy; section 7.4, rule 7) |
| `await t` | `cn_rt::cn_await(&t).await`: the runtime clones the result, which is the one copy mark of the `await` node (execution.md, section 7.4) |

A copy with the reason `CannotMove` (L13) is a `clone()` like every other copy.

The words plain and other in the parameter tables name the declared type of the parameter, not the argument type. A plain value passed to a read-only type-parameter parameter is `&x`: `id(&n)`; `id(n)` is E0308 (R5-056).

| Recursive callback argument | Rust |
| --- | --- |
| `&mut dyn FnMut` from an `Rc<dyn Fn>` value `f` | `&mut &*f`, also for a temporary |
| `&mut dyn FnMut` from an `impl FnMut` parameter `f` | `&mut f` |
| `&mut dyn FnMut` from a `&mut dyn FnMut` parameter `f` | `&mut *f` |
| `&mut dyn FnMut` from a lambda | `&mut` and the closure text |
| `&mut dyn FnMut` from a function `g` | `&mut g` |
| `impl FnMut` from a `&mut dyn FnMut` parameter `f` | `&mut *f` |

## 10. Async

### 10.1 When a build unit uses async

A program and a test program use async by ASY6. The printer of the entry module reads the fact from `EmitOptions::uses_async` (`../toolchain/architecture.md`, section 11.3). The test program of step 7 reads it from the module records (`ModuleMeta::spawns`, `TestMeta::is_async`). A library has no start function and no such fact. The part `task` (section 12.1) is written when a printed module or a project file names one of its items, and only then does the host crate need the `tokio` line of section 2.4. An `async fn` alone names no item of `task`. No compiler flag is needed: `LocalRuntime` and `spawn_local` are stable in tokio 1.54, so `--cfg tokio_unstable` is never set. (CD-rust-11)

### 10.2 The runtime pieces

The part `task` of the runtime is this text. Section 16 runs it with tokio 1.54.1.

```rust
// ---- part task ----

/// The future of an `async` function value.
pub type CnFuture<'a, T> = std::pin::Pin<Box<dyn std::future::Future<Output = T> + 'a>>;

enum CnOutcome<T> {
    Running,
    Value(T),
    Trap(String),
}

struct CnTaskData<T> {
    outcome: RefCell<CnOutcome<T>>,
    waiters: Cell<u32>,
    done: tokio::sync::Notify,
}

/// `Task<T>`: every copy of the handle is the same task.
pub struct CnTask<T>(std::rc::Rc<CnTaskData<T>>);

impl<T> Clone for CnTask<T> {
    fn clone(&self) -> Self {
        CnTask(self.0.clone())
    }
}

thread_local! {
    static LIVE: Cell<u32> = const { Cell::new(0) };
    static ALL: &'static tokio::sync::Notify = Box::leak(Box::new(tokio::sync::Notify::new()));
}

/// The boundary of a task: polls the body inside `catch_unwind`.
struct CnCatch<F>(std::pin::Pin<Box<F>>);

impl<F: std::future::Future> std::future::Future for CnCatch<F> {
    type Output = Result<F::Output, String>;
    fn poll(mut self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> std::task::Poll<Self::Output> {
        let body = self.0.as_mut();
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| body.poll(cx))) {
            Ok(std::task::Poll::Ready(v)) => std::task::Poll::Ready(Ok(v)),
            Ok(std::task::Poll::Pending) => std::task::Poll::Pending,
            Err(p) => std::task::Poll::Ready(Err(trap_line(&*p))),
        }
    }
}

/// `spawn` (execution.md, section 7.8).
pub fn cn_spawn<T: 'static>(body: impl std::future::Future<Output = T> + 'static) -> CnTask<T> {
    let task = CnTask(std::rc::Rc::new(CnTaskData {
        outcome: RefCell::new(CnOutcome::Running),
        waiters: Cell::new(0),
        done: tokio::sync::Notify::new(),
    }));
    LIVE.with(|l| l.set(l.get() + 1));
    let t = task.clone();
    tokio::task::spawn_local(async move {
        let r = CnCatch(Box::pin(body)).await;
        finish(&t, r);
    });
    task
}

fn finish<T>(task: &CnTask<T>, r: Result<T, String>) {
    *task.0.outcome.borrow_mut() = match r {
        Ok(v) => CnOutcome::Value(v),
        Err(line) => CnOutcome::Trap(line),
    };
    LIVE.with(|l| l.set(l.get() - 1));
    unobserved(task);
    task.0.done.notify_waiters();
    if LIVE.with(|l| l.get()) == 0 {
        ALL.with(|a| a.notify_waiters());
    }
}

/// Writes the trap of `task` when it has no waiter. The log then counts as one, so a trap is written one time.
fn unobserved<T>(task: &CnTask<T>) {
    let line = match &*task.0.outcome.borrow() {
        CnOutcome::Trap(line) if task.0.waiters.get() == 0 => line.clone(),
        _ => return,
    };
    task.0.waiters.set(1);
    cn_flush();
    let mut bytes = line.into_bytes();
    bytes.push(b'\n');
    write_stderr(&bytes);
    CN.with(|s| s.unobserved.set(true));
}

/// One waiter of each task. Native code can drop the future of a wait: the waiters then leave the count. A wait that
/// gets a trap forgets this value, so the trap stays observed.
struct CnWait<'a, T>(&'a [CnTask<T>]);

impl<'a, T> CnWait<'a, T> {
    fn new(tasks: &'a [CnTask<T>]) -> Self {
        for t in tasks {
            t.0.waiters.set(t.0.waiters.get() + 1);
        }
        CnWait(tasks)
    }
}

impl<T> Drop for CnWait<'_, T> {
    fn drop(&mut self) {
        for t in self.0 {
            t.0.waiters.set(t.0.waiters.get() - 1);
            unobserved(t);
        }
    }
}

/// `await t`: the clone is the one copy of the result (execution.md, section 7.4).
pub async fn cn_await<T: Clone>(task: &CnTask<T>) -> T {
    let waiter = CnWait::new(std::slice::from_ref(task));
    loop {
        let wait = task.0.done.notified();
        match &*task.0.outcome.borrow() {
            CnOutcome::Value(v) => return v.clone(),
            CnOutcome::Trap(line) => {
                std::mem::forget(waiter);
                std::panic::panic_any(CnTrap { line: line.clone() })
            }
            CnOutcome::Running => {}
        }
        wait.await;
    }
}

/// `await Task.all(ts)`.
pub async fn cn_all<T: Clone>(tasks: &[CnTask<T>]) -> Vec<T> {
    let waiter = CnWait::new(tasks);
    for t in tasks {
        loop {
            let wait = t.0.done.notified();
            if !matches!(&*t.0.outcome.borrow(), CnOutcome::Running) {
                break;
            }
            wait.await;
        }
    }
    std::mem::forget(waiter);
    let mut out = Vec::with_capacity(tasks.len());
    for t in tasks {
        match &*t.0.outcome.borrow() {
            CnOutcome::Value(v) => out.push(v.clone()),
            CnOutcome::Trap(line) => std::panic::panic_any(CnTrap { line: line.clone() }),
            CnOutcome::Running => {}
        }
    }
    out
}

/// Waits until no spawned task is live.
pub async fn cn_wait_all() {
    let all: &'static tokio::sync::Notify = ALL.with(|a| *a);
    loop {
        let wait = all.notified();
        if LIVE.with(|l| l.get()) == 0 {
            return;
        }
        wait.await;
    }
}

/// The waker of the main task, with a mark. tokio tells nobody that something on this thread woke the main task.
struct CnMain {
    waker: std::task::Waker,
    woken: std::sync::atomic::AtomicBool,
}

impl std::task::Wake for CnMain {
    fn wake(self: std::sync::Arc<Self>) {
        self.wake_by_ref();
    }
    fn wake_by_ref(self: &std::sync::Arc<Self>) {
        self.woken.swap(true, std::sync::atomic::Ordering::Release);
        self.waker.wake_by_ref();
    }
}

thread_local! {
    static MAIN: RefCell<Option<std::sync::Arc<CnMain>>> = const { RefCell::new(None) };
    /// A task gave its turn away with `sleep(0)`.
    static GAVE_WAY: Cell<bool> = const { Cell::new(false) };
}

/// Whether the main task waits for its turn: something woke it, it gave its turn away with `sleep(0)`, or it used up the
/// budget that tokio gives a task for one turn. A host that works while the runtime waits, for example a driver of
/// sockets, asks this to know when it has to give the thread back. Rust text gives the turn of the main task away with
/// `sleep(0)`: nobody sees a `tokio::task::yield_now()` of its own.
pub fn cn_main_is_woken() -> bool {
    MAIN.with_borrow(|main| main.as_ref().is_some_and(|main| main.woken.load(std::sync::atomic::Ordering::Acquire)))
}

/// Steps 5 to 12 of the start function of a program that uses async.
pub fn cn_main_async(main: impl std::future::Future<Output = i32> + 'static) -> i32 {
    let rt = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .on_thread_park(cn_flush)
        .build_local(tokio::runtime::LocalOptions::default())
    {
        Ok(rt) => rt,
        Err(_) => cn_trap_exit("canoa: trap: foreign exception"),
    };
    let mut main = std::pin::pin!(async {
        match CnCatch(Box::pin(main)).await {
            Ok(status) => {
                cn_wait_all().await;
                status
            }
            Err(line) => cn_trap_exit(&line),
        }
    });
    let mut own = None;
    let status = rt.block_on(std::future::poll_fn(|cx| {
        let own = own.get_or_insert_with(|| {
            let own = std::sync::Arc::new(CnMain { waker: cx.waker().clone(), woken: Default::default() });
            MAIN.set(Some(own.clone()));
            own
        });
        // As tokio does it: a wake from another thread is either in the mark or in what this poll reads.
        own.woken.swap(false, std::sync::atomic::Ordering::AcqRel);
        GAVE_WAY.set(false);
        let poll = main.as_mut().poll(&mut std::task::Context::from_waker(&own.clone().into()));
        // tokio wakes a task that gave way only after the others had their turn, and a host asks before that.
        if poll.is_pending() && (GAVE_WAY.get() || !tokio::task::coop::has_budget_remaining()) {
            std::task::Wake::wake_by_ref(own);
        }
        poll
    }));
    cn_end(status)
}
```

| Contract item (execution.md, section 7.8) | Rust |
| --- | --- |
| `live` | the thread-local `LIVE` |
| `unobserved`, `under_main`, `testing` | fields of the thread-local state `CN` of the part `core` |
| a task: `outcome`, `waiters` | `CnTaskData::outcome` (`RefCell<CnOutcome<T>>`), `CnTaskData::waiters` (`Cell<u32>`) |
| a dropped wait (CD-execution-64) | `CnWait`, a local of `cn_await` and `cn_all`: `new` adds the waiters, and `drop` takes them out and calls `unobserved` |
| wake the waiters | `Notify::notify_waiters()`. A waiter makes its `Notified` future before it reads the outcome, and tokio wakes a `Notified` that exists before the call, so no wake is lost |
| `cn_wait_all` | waits on the leaked `Notify` `ALL` until `LIVE` is 0 |
| the boundary of a task | `CnCatch`: `catch_unwind` around each `poll` of the body |
| `testing` in `finish` | in a test program (`canoa test`) the runtime also holds the part `test`, and in `unobserved` the lines after `waiters.set(1)` become the `else` branch of `if CN.with(\|s\| s.testing.get()) { cn_test_trap(line) } else { ... }` (execution.md, section 8.5); a program holds this line only in the conformance name space (section 12.1, rule 4; CD-rust-13) |

`CnTask<T>` is a handle: copies share one task (`Store(Share)` prints `t.clone()`). `await` clones the value, which is the one copy of execution.md, section 7.4 (note 12). `T: Clone` holds for every Rust type of section 4.

### 10.3 The printed forms (execution.md, section 7.9)

| Canoa | Rust text |
| --- | --- |
| `async fn load(id: int): string { ... }` | `async fn load(id: i64) -> String { ... }` |
| `const t = spawn load(id)` | `let cn_t1: i64 = id; let t: cn_rt::CnTask<String> = cn_rt::cn_spawn(async move { load(cn_t1).await });` (`cn_t1` is the temporary of `../toolchain/ir.md`, section 9.5, that holds the stored argument, ASY1; a read-only parameter of a non-plain type gets `&cn_t1`) |
| `spawn tick()` | `cn_rt::cn_spawn(tick());` |
| `await t` | `cn_rt::cn_await(&t).await` |
| `await Task.all(ts)` | `cn_rt::cn_all(&ts).await` |
| `await load(id)` | `load(id).await` |
| `await walk(n)`, where `walk` is an `async` function with the fact `recursive` | `Box::pin(walk(n)).await` (TGT3); a spawn of it keeps the spawn form, with no box |
| `await time.sleep(ms)` | `cn_rt::sleep(ms).await` |
| an `async` lambda, kept | `{ let cn_v: std::rc::Rc<dyn for<'a> Fn(&'a A) -> cn_rt::CnFuture<'a, R>> = std::rc::Rc::new(move \|cn_a0: &A\| { let cn_c0 = cn_c0.clone(); Box::pin(async move { f(cn_a0, &cn_c0).await }) }); cn_v }`: the written type (section 4.1; CD-rust-17) gives the closure its lifetimes, and each call owns its handles of the captures (section 9; CD-rust-33). Without captures the closure is `move \|cn_a0: A', cn_a1: B'\| Box::pin(f(cn_a0, cn_a1))` (CD-rust-41) |
| an `async` lambda without captures that only awaits a call of one of its parameters and returns the result, with others of its parameters as arguments: `async (_, next) => await next()` | `std::rc::Rc::new(move \|cn_a0: A', cn_a1: B'\| cn_a1())`: the future of the call is the one of the lambda, with no box around it (CD-rust-40) |
| a call of an async function value `f` | `f(a').await` |

An `async fn` is a native `async fn`; its future is not `Send`, and `spawn_local` runs it on the thread of the isolate (FFI table, `../language/interop.md`, section 12).

### 10.4 The start of a program that uses async

`cn_main` calls `cn_rt::cn_main_async` (section 11.1). It builds a current-thread `LocalRuntime` with `enable_all()` and the park hook `on_thread_park(cn_rt::cn_flush)` (execution.md, section 3.7, flush point 6). Inside `block_on` it runs `main` in `CnCatch`, then `cn_wait_all`, then returns the status to `cn_end`. A trap of the main task calls `cn_trap_exit` (status 70) at once; the other tasks are abandoned (execution.md, section 3.6, step 7). The main task has a waker of its own, `CnMain`, which wakes the one of tokio and sets a mark: a host that works while the runtime waits asks `cn_rt::cn_main_is_woken()` whether the main task waits for its turn, because tokio does not show it (CD-rust-42). The main task also waits for its turn after `await time.sleep(0)`, and when it used up the budget that tokio gives a task for one turn. tokio wakes such a task only after all others had their turn, so `cn_main_async` sets the mark itself: `cn_rt::sleep` tells it about the first, `tokio::task::coop::has_budget_remaining()` about the second. Rust text of a package that gives the turn of the main task away calls `cn_rt::sleep(0)`, because a `tokio::task::yield_now()` of its own sets no mark.

A library has no start function. The host runs Canoa `async` functions that spawn inside a `LocalRuntime` or a `LocalSet` on the thread of the isolate. Outside one, `spawn_local` panics, and that panic is a foreign exception (execution.md, section 7.8).

### 10.5 `http.serve`

`http.serve(options, handler)` prints `cn_rt::http::serve(options', handler').await`, with `handler` as `std::rc::Rc<dyn Fn(&cn_rt::http::Request) -> cn_rt::CnFuture<'_, cn_rt::http::Response>>`. The runtime part `http`:

1. traps with `conversion out of range` for a port outside 0 to 65535, then binds a `tokio::net::TcpListener` to the host (default `"0.0.0.0"`, every interface; CD-prelude-41) and the port of `ServeOptions`; a bind error returns `Err(HttpError { kind: HttpErrorKind::Network, message })` (STD4);
2. accepts connections in a loop, and runs each connection with `tokio::task::spawn_local` and `hyper::server::conn::http1::Builder`, with a `TokioTimer`, a `header_read_timeout` of 30 seconds and a stream that fails when a write waits longer than 30 seconds (CD-prelude-49);
3. reads the body of each request that has one with `http_body_util::BodyExt::frame`, up to `maxBodyBytes`, into a `Request` (method, path, query, `Headers`, body bytes). A body above the limit is answered with 413, and a wait of 30 seconds for a part with 408 (CD-prelude-49);
4. runs the handler in a task of its own (`tokio::task::spawn_local`), which catches a trap: it is the boundary of a request (execution.md, section 7.10). A trap flushes standard output, writes its line to standard error, and answers `500` with the body `internal error` and the header `content-type: text/plain; charset=utf-8` (CD-execution-41, CD-prelude-42); the server goes on;
5. converts the `Response` (status, `Headers`, body) into a `hyper::Response<http_body_util::Full<hyper::body::Bytes>>`. hyper re-exports `Bytes` as `hyper::body::Bytes`, so the crate `bytes` is not a dependency (section 2.3, point 10).

In 0.1 `serve` serves until the program ends and never returns `Ok`; bodies are buffered; there is no streaming, no WebSocket and no TLS (STD4). `http.fetch` is TypeScript only in 0.1 (STD4): the Rust target has no form for it, and a call of it in a build unit with the Rust target is the error `missing-in-configuration` (CN4402), because its declaration stands in `#if (ts)` (STD4); `fetch` on the native targets is [next].

`Headers` keeps the names as stored, in insertion order (STD4). `get` and `set` compare names without case; `Headers` implements `PartialEq` with names compared without case and the order ignored.

## 11. Start, traps and libraries

### 11.1 The start function and the native entry

The start function of a program that does not use async (ASY6), in the entry module:

```rust
// src/shapes.cn:61
pub fn cn_main(args: impl IntoIterator<Item = std::ffi::OsString>) -> i32 {
    cn_rt::cn_start();
    crate::canoa::cn_isolate();
    cn_rt::cn_set_args(args);
    cn_rt::cn_main_task(|| main());
    cn_rt::cn_end(0)
}
```

The forms of the last two lines, by the form of `main` (execution.md, section 3.2) and by whether the program uses async (`EmitOptions::uses_async`). `<call>` is `main()`; for a form with `args` it is `main(&cn_rt::args())` when the parameter is read-only and `main(cn_rt::args())` when it is owned (execution.md, section 3.3; intrinsic row 217):

| `main` | Last lines |
| --- | --- |
| `fn main()`, `fn main(args: string[])` | `cn_rt::cn_main_task(\|\| <call>);` then `cn_rt::cn_end(0)` |
| `fn main(): int`, `fn main(args: string[]): int` | `let cn_v: i64 = cn_rt::cn_main_task(\|\| <call>);` then `cn_rt::cn_end(cn_rt::cn_status(cn_v))` |
| `fn main()`, `fn main(args: string[])`, in a program that uses async | `cn_rt::cn_main_async(async { <call>; 0 })` |
| `fn main(): int`, `fn main(args: string[]): int`, in a program that uses async | `cn_rt::cn_main_async(async { cn_rt::cn_status(<call>) })` |
| `async fn main()`, `async fn main(args: string[])` | `cn_rt::cn_main_async(async { <call>.await; 0 })` |
| `async fn main(): int`, `async fn main(args: string[]): int` | `cn_rt::cn_main_async(async { cn_rt::cn_status(<call>.await) })` |

The steps of execution.md, section 3.6, in this text:

| Step | Rust |
| --- | --- |
| 1. Mark | `cn_start` sets `under_main` and tests `std::io::stdout().is_terminal()` one time (`std::io::IsTerminal`) |
| 2. Handlers | `cn_start` installs the panic hook. `SIGPIPE`: the Rust standard library sets it to ignore before `fn main` runs, so a write to a closed pipe is an error that the runtime ignores (STR7) |
| 3. Isolate | `crate::canoa::cn_isolate()` |
| 4. Arguments | `cn_set_args(args)` drops the program name and converts each argument with `to_string_lossy` |
| 5. Async runtime | `cn_main_async` (section 10.4) |
| 6, 7. Main task, trap | `cn_main_task` or `CnCatch`; a trap calls `cn_trap_exit` |
| 8. Result | `cn_status` traps with `conversion out of range` outside 0 to 255 |
| 9. Wait | `cn_wait_all` |
| 10 to 12. Status, flush, return | `cn_end` returns 70 when `unobserved` is set, flushes, and returns the status; `src/main.rs` passes it to `std::process::exit` |

**The native entry.** `src/main.rs` is the entry file of MOD3. The template `api` holds it: `canoa new` writes it once, and then it is the user's file (PRJ3; section 3.2). `canoa init` does not write it (`../toolchain/cli-and-projects.md`, section 12.8). Its text:

```rust
fn main() {
    std::process::exit(app::canoa::shapes::cn_main(std::env::args_os()))
}
```

### 11.2 Traps and the panic strategy

1. `cn_rt::trap(text)` panics with the payload `CnTrap { line }`, where `line` is `canoa: trap: <text>`. Every trap of printed code and of the runtime goes through it.
2. **Boundaries.** `cn_main_task` and `CnCatch` (tasks, requests) and `cn_entry` and `cn_entry_async` (the native entry of a `public` function, section 11.4) and the test runner catch the panic with `catch_unwind` and turn the payload into a trap line with `cn_rt::trap_line`:
   - a `CnTrap` payload gives its line;
   - a `String` or `&str` payload that starts with `index out of bounds: ` gives `canoa: trap: index out of range` (the native bounds check, section 8);
   - every other panic, also one of a host function, gives `canoa: trap: foreign exception` (ERR5).
3. **The panic hook.** On the thread of the isolate it prints nothing, so the trap line is the only text. With `panic = "abort"` (`cfg!(panic = "abort")`) it calls `cn_trap_exit` itself; in a test program, where the runtime holds the part `test`, the call is `let line = trap_line(info.payload()); if CN.with(|s| s.testing.get()) { cn_test_trap(line) } else { cn_trap_exit(&line) }`, so the `FAILED` line comes first (execution.md, sections 5.5 and 8.5); a program never holds this line, as for `finish` (CD-rust-13). In both forms the status is 70 (execution.md, sections 5.10 and 8.5). On another thread it calls the hook that was installed before.
4. `cn_trap_exit(line)` flushes standard output, writes the line and `\n` to standard error in one write, and calls `std::process::exit(70)`.
5. Printed code holds a `RefCell` borrow across a call only in a guard or a block of section 7.5, rules 6 and 7, and the unwinding drops both, so after a trap that a boundary stops, no cell stays borrowed.

### 11.3 Standard output and the flush (L2, L9)

`print` collects lines in the buffer `CN.out` of at most `OUT_MAX` = 65536 bytes (STR7). Each `print` builds its line in a new local `String` and only then passes the whole line on: into `CN.out`, or to the native write on a terminal, for a line longer than the buffer, in a library and on a thread that is not the isolate (items 1 and 2 below, and the last paragraph). So a trap in a part leaves no part of the line, and a `print` in a function that the argument calls writes its own line first (STR7). The flush points of execution.md, section 3.7, on Rust:

1. On a terminal (`terminal` set by `cn_start`), each `print` writes its line at once.
2. A line that does not fit flushes the buffer first; a line longer than the buffer is written at once.
3. Before each call of an `extern fn`: `RtOp::Flush` prints `cn_rt::cn_flush();` (section 5.8, point 5). With an empty buffer it is one test of a flag in thread-local memory, inline in the caller (CD-rust-43).
4. When the async runtime parks: `on_thread_park(cn_rt::cn_flush)`.
5. Before a trap line, in `cn_trap_exit` and in `finish`.
6. At the end, in `cn_end`.

Outside the start function (a library), and on a thread that is not the isolate, `print` writes each line at once (CD-execution-11).

### 11.4 Libraries

A library has no `cn_main`. Native code calls `crate::canoa::cn_isolate()` once on the thread that runs Canoa, then calls the `public` functions (FFI10). A `public` function `share` prints its native entry and its body `cn_b_share` (`../language/interop.md`, section 10.1):

```rust
// app.cn:3
pub fn share(text: &str, tags: &[String]) -> bool {
    cn_rt::cn_entry(|| cn_b_share(text, tags))
}
pub(crate) fn cn_b_share(text: &str, tags: &[String]) -> bool {
    return crate::host::share(text, tags);
}
```

1. `cn_entry` runs the body inside `catch_unwind`. A trap goes on to the caller as a panic with the payload `cn_rt::CnTrap`; any other panic becomes `CnTrap` with the line `canoa: trap: foreign exception`. The host can stop it with `catch_unwind` and `downcast_ref::<cn_rt::CnTrap>()` (execution.md, section 5.8).
2. The entry runs the visit of `../language/interop.md`, section 9.4 (rules 1 and 6), inside the closure of `cn_entry`, before the call of the body. An `int` parameter passes through `cn_rt::int_in(x)` as the argument: `cn_b_f(cn_rt::int_in(n))`. Every other part that needs work is checked by a statement, in parameter order. The forms, for a part `e`:
- an `int` part: `cn_rt::int_in(e);`, or `cn_rt::int_in(*e);` when `e` is a reference;
- `T?`: `if let Some(cn_v) = e { <check of cn_v> }`;
- `T[]` and `Set<T>`: `for cn_e in e.iter() { <check of cn_e> }`;
- `Map<K, V>`: `for (cn_k, cn_e) in e.iter() { <check of cn_k> <check of cn_e> }`;
- a tuple: the checks of `e.0`, `e.1`, ..., in order;
- a record: the checks of its fields `e.f`, in field order, with the type arguments put in (`cn_rt::int_in(b.value);` for `b: &Box<i64>`);
- an enum with payload: for each payload field that needs work, in declaration order, `if let T::A { f: cn_v, .. } = e { <check of cn_v> }`;
- a record or an enum that holds itself: `cn_in<n>(e, <one closure for each type parameter>);`, the call of its `EntryCheck` item (`../toolchain/ir.md`, section 4.3, rule 11). The item is the private function `fn cn_in1(cn_v: &Node)`, or with a type parameter `fn cn_in2<T>(cn_v: &Tree<T>, cn_f0: &dyn Fn(&T))`. Its body is the visit of `cn_v`, with `cn_f<i>(x);` for a part `x` of the type parameter `i` (`cn_f0(&cn_v.value);`). The closure for `int` is `&|cn_v: &i64| { cn_rt::int_in(*cn_v); }`. A type argument that needs no work, or that is a type parameter of the boundary function, gets `&|_| {}`. Inside a check function, its own `cn_f<i>` is passed on;
- a native function value `(A) => R` at the top whose result needs work: the wrapper `std::rc::Rc::new(move |cn_a0: A'| <checked result>)`. It is bound to `cn_a<i>` with the type `std::rc::Rc<dyn Fn(A') -> R'>` and passed to the body. The checked result is `cn_rt::int_in(f(cn_a0))` for `int`, and `{ let cn_v = f(cn_a0); <checks of cn_v> cn_v }` otherwise. Inside a `T?` at the top: `let cn_a<i>: Option<std::rc::Rc<dyn Fn(A') -> R'>> = match f { Some(cn_v) => Some(<the wrapper of cn_v>), None => None };`.

A function value below the top gets no wrapper (`../language/interop.md`, section 9.4, rule 1). An inner loop binds `cn_e` and `cn_v` again. The places add `&` and `*` as the read-only forms of section 4.1 need. A part whose type is a type parameter of the boundary function gets no work (`../language/interop.md`, section 9.5, may-not 12).

3. The entry has the signature of the FFI table; the body has the signature of section 5.5. Where they differ (a plain enum or a plain tuple, which FFI9 passes as `&T`, also as the receiver `&self`), the entry converts: `cn_b_f(*e)`, and `*self` for the receiver. A parameter that the body takes over (`Owned`, VAL5) is a view in the entry too, so the entry gives a copy: `.to_owned()`, `.to_vec()`, `.clone()` or, on an optional view, `.cloned()` or `.map(|cn_v| cn_v.to_vec())`.
4. With `panic = "abort"`, a trap in a library aborts the process after the host's panic hook (execution.md, section 5.10).
5. A Canoa function value given to native code (the result of a `public` function, an argument of an `extern fn`) whose parameter types need work gets the wrapper `std::rc::Rc::new(move |cn_a0: A'| f(<checked cn_a0>))`. The call is `f(cn_rt::int_in(cn_a0))` for an `int` parameter, and `{ <checks of cn_a0> f(cn_a0) }` otherwise. A `public` function that returns such a value binds it first, inside `cn_entry`: `let cn_v: std::rc::Rc<dyn Fn(i64) -> i64> = cn_b_make_adder(cn_rt::int_in(k));`, then `std::rc::Rc::new(move |cn_a0: i64| cn_v(cn_rt::int_in(cn_a0)))`.
6. A `public async fn` is native async (`../language/interop.md`, section 10.1, point 7). Its native entry is `pub async fn f(<parameters>) -> R { cn_rt::cn_entry_async(cn_b_f(<arguments>)).await }`, with the conversions of points 2 and 3. `cn_entry_async` pins the body and runs each of its polls inside `catch_unwind` (`std::future::poll_fn`); a panic goes on as in point 1. It needs only `std`, so the entry adds no part `task` and no tokio (TGT6). Measured with rustc 1.100.1: a trap in the second poll reached the caller as `CnTrap`, and a native panic as `canoa: trap: foreign exception`.

The boundary tests include a `&[Todo]` whose `id` is 2^60, `&Box<i64>` whose `value` is 2^60, `&Node` with a child whose `id` is 2^60, `&[Option<i64>]`, an enum payload, a returned `(x: int) => int` called with 2^60, and a host `count(): int` that returns 2^60. Each panics with `cn_rt::CnTrap` and `canoa: trap: conversion out of range` (R5-043).

## 12. The runtime

### 12.1 Parts, and what is written only when used

The runtime is one file, `<out>/cn_rt.rs`, the module `crate::canoa::cn_rt` (TGT6). Its text is fixed: the emitter holds each part as a text constant and writes it byte for byte. The file holds the header of PRJ6, then the parts in the order of the table below. A part starts with the line `// ---- part <name> ----`.

1. The part `core` is always written.
2. Every other part is written only when the build unit uses it: when a printed module or a project file names one of its items, or when a written part names one. The emitter takes the set of used parts from the module records of PRJ7 and closes it over the "needs" column.
3. In a test build (`canoa test`) the part `test` is written, and `task` gets the branch of section 10.2.
4. With `EmitOptions::namespace` set (TEST1), every part is written, including `task` and `http`, and rule 3 holds as in a test build. The panic hook has the test-program form (section 11.2, point 3). These branches read the flag `testing`, which only a test start function sets, so a program case runs as before. This is the one runtime that holds these lines outside a test build (an exception to CD-rust-13). The native project lists the four dependency lines of section 2.4, with `net` enabled for tokio. So the runtime has the same bytes for every case.

| Part | Needs | Used when |
| --- | --- | --- |
| `core` | | always |
| `num` | `core` | an operator, conversion or text of a number of section 8, `int.parse`, `float.parse`, `toFixed` |
| `text` | `num` | a template, `print` of a value that is not a string, a string function of section 13 |
| `error` | `core` | `Error`, `Result` with `Error`, `try` on `Error`, an `extern fn` with `Result<T, Error>` |
| `array` | `core` | an array function of section 13 that is not native |
| `map` | `core` | `Map` |
| `set` | `map` | `Set` |
| `show` | `text`, `error`, `map`, `set` | a `Display` type, `string(x)`, `print(x)` of a value that is not a string |
| `compare` | `num`, `text` | a `Comparable` type, `compare`, `sort`, `min`, `max` |
| `json` | `text`, `map`, `set`, `error`, `show`, `compare` | a `Json` type, `json.encode`, `json.decode`, `json.Value` |
| `state` | `core` | a top-level `let`, a lazy cell, a plain `const` that is not a Rust `const` |
| `entry` | `error` | a `public` function, an `extern fn` |
| `range` | `core` | a `Range` value, `.step` in a `for` |
| `task` | `core` | a printed module or project file names one of its items (rule 2): a `spawn`, a `Task` or `Task.all`, an async function value or type (`CnFuture`), `time.sleep`, `std:http`, `cn_main_async`, the async test program (section 5.10) |
| `sys` | `core` | `time`, `env`, `process` |
| `html` | `text` | `html.escape` |
| `http` | `task`, `json`, `map`, `show`, `compare` | `std:http` |
| `test` | `show` | a test build |

`TextWriter` is a `String` and needs no part (section 7.4, rule 7). The sample of section 15 uses `core`, `num`, `text`, `error`, `map`, `show`, `compare` and `json`, so the emitter writes these eight parts whole. Section 15.4 is shorter than that file: it holds only the items that the sample calls, with its `num` items in `text`.

### 12.2 The items and their signatures

Each name is `cn_rt::<name>`. Functions marked (i) carry `#[inline(always)]`.

**`core`**

| Item | Signature |
| --- | --- |
| `CnTrap` | `pub struct CnTrap { pub line: String }`, the payload of a trap |
| state | `thread_local! { static CN: CnState }` with `under_main`, `terminal`, `testing`, `isolate`, `unobserved` (`Cell<bool>`), `out` (`RefCell<Vec<u8>>`), `args` (`RefCell<Vec<String>>`), and `static WAITING: Cell<bool>`, true while `out` holds lines; `static ISOLATE: std::sync::OnceLock<std::thread::ThreadId>`; `const OUT_MAX: usize = 65536` |
| `trap` | `pub fn trap(text: &str) -> !` |
| `unwrap` | `pub fn unwrap<T>(x: Option<T>) -> T` (traps `null value`) |
| `isolate` | `pub fn isolate()` (called by `crate::canoa::cn_isolate`) |
| `check_thread` | `pub fn check_thread()` (i) |
| `cn_flush` | `pub fn cn_flush()` (i) |
| `print` | `pub fn print(f: impl FnOnce(&mut String))` |
| `trap_line` | `pub fn trap_line(p: &(dyn std::any::Any + Send)) -> String` |
| `cn_trap_exit` | `pub fn cn_trap_exit(line: &str) -> !` |
| `cn_start` | `pub fn cn_start()` |
| `cn_set_args` | `pub fn cn_set_args(args: impl IntoIterator<Item = std::ffi::OsString>)` |
| `cn_main_task` | `pub fn cn_main_task<R>(f: impl FnOnce() -> R) -> R` |
| `cn_status` | `pub fn cn_status(v: i64) -> i32` |
| `cn_end` | `pub fn cn_end(status: i32) -> i32` |
| `grow` | `pub fn grow(len: usize)` (i): `std::process::abort()` when `len` reaches 2^31 |
| `push`, `extend` | `pub fn push<T>(xs: &mut Vec<T>, v: T)` (i): when `xs.len() == xs.capacity()`, `grow(xs.len() + 1)`, then `xs.push(v)`; `pub fn extend<T, const N: usize>(xs: &mut Vec<T>, vs: [T; N])` with `grow(xs.len() + N)` |
| `spread`, `spread_move` | `pub fn spread<T: Clone>(xs: &mut Vec<T>, part: &[T])` (i): `grow(xs.len() + part.len())`, then `xs.extend_from_slice(part)`; `pub fn spread_move<T>(xs: &mut Vec<T>, part: Vec<T>)` (i) with the same test, then `xs.extend(part)` |

**`num`** (`../language/numbers-and-text.md`, section 14.1)

| Item | Signature |
| --- | --- |
| checked arithmetic | `int_add(a: i64, b: i64) -> i64`, `int_sub`, `int_mul`, `int_div`, `int_rem`, `int_pow` (i); `int_sum<T>(total: &mut i64, xs: slice::Iter<T>, f: impl Fn(&T) -> i64)` (i, CD-rust-47) |
| index arithmetic | `idx_add(a: i64, b: i64) -> i64`, `idx_mul`, `idx_checked_add`, `idx_checked_mul` (i) |
| conversions | `int_from_float(x: f64) -> i64`, `int_from_i64(x: i64) -> i64`, `int_from_u64(x: u64) -> i64`, `fit<T: TryFrom<S>, S>(x: S) -> T`, `char_from(n: i64) -> char`, `int_in(x: i64) -> i64` (i) |
| fixed-width division | `wrap_div<T: CnFixed>(a: T, b: T) -> T`, `wrap_rem`; `CnFixed` is a trait of the part with one impl for each type of `i8` to `u64`, so one name serves the eight types (CD-rust-7) (i) |
| float | `round_half_up(x: f64) -> f64`, `float_pow(a: f64, b: f64) -> f64`, `float_min`, `float_max`, `float_sign(x: f64) -> f64`, `float_compare(a: f64, b: f64) -> i64` (i) |
| text of numbers | `write_int(out: &mut String, x: i64)`, `write_uint(out: &mut String, x: u64)`, `write_float(out: &mut String, x: f64)`, `to_fixed(out: &mut String, x: f64, d: i64)` |
| parsing | `parse_int(text: &str) -> Option<i64>`, `parse_float(text: &str) -> Option<f64>` |
| `step` | `step(n: i64) -> usize` (traps `invalid argument` when `n <= 0`) |

**`text`** (`../language/numbers-and-text.md`, section 14.2)

| Item | Signature |
| --- | --- |
| quoting | `write_quoted(out: &mut String, s: &str)`, `write_quoted_char(out: &mut String, c: char)` |
| order | `str_compare(a: &str, b: &str) -> i64` |
| positions | `str_count(s: &str) -> i64`, `str_at(s: &str, i: i64) -> Option<char>`, `str_slice(s: &str, a: i64, b: i64) -> &str`, `str_slice_from(s: &str, a: i64) -> &str`, `str_index_of(s: &str, t: &str) -> Option<i64>`, `str_last_index_of` |
| functions | `str_split(s: &str, t: &str) -> Vec<String>`, `str_split_view<'a, 'b>(s: &'a str, t: &'b str) -> std::str::Split<'a, &'b str>` (both trap `invalid argument` when `t` is empty), `str_trim(s: &str) -> &str`, `str_trim_start`, `str_trim_end`, `str_replace_all(s: &str, t: &str, r: &str) -> String`, `str_pad_start(s: &str, n: i64, f: &str) -> String`, `str_pad_end`, `str_repeat(s: &str, n: i64) -> String`, `replace_signs<const N: usize>(s: &str, signs: [u8; N], new: [&str; N]) -> String`, `replace_signs_to(out: &mut String, s, signs, new)` |
| `join` | `pub trait CnText { fn write_text(&self, out: &mut String); }` for the `Joinable` types; `join<T: CnText>(xs: &[T], sep: &str) -> String` |
| `Bytes` | `bytes_slice(b: &[u8], a: i64, e: i64) -> Vec<u8>` |

**`error`**: `pub struct CnError { pub name: String, pub message: String }` with `#[derive(Clone, PartialEq)]`; `CnError::new(message: &str) -> CnError` (the name `Error`); `error_in<E: std::fmt::Display>(e: E) -> CnError`.

The rule of `error_in` (`../language/interop.md`, section 3.7, rule 5): take `std::any::type_name::<E>()`, cut it at the first `<`, and keep the part after the last `::`; that is the `name`. The `message` is `e.to_string()`. `std::num::ParseIntError` gives the name `ParseIntError`; `std::io::Error` gives `Error`.

**`array`**

| Item | Signature |
| --- | --- |
| `arr_at` | `arr_at<T>(xs: &[T], i: i64) -> Option<&T>` (a negative `i` counts from the end) |
| `arr_slice` | `arr_slice<T: Clone>(xs: &[T], a: i64, b: Option<i64>) -> Vec<T>` |
| `arr_splice` | `arr_splice<T>(xs: &mut Vec<T>, start: i64, count: i64, items: Vec<T>) -> Vec<T>` |
| `arr_insert_front` | `arr_insert_front<T>(xs: &mut Vec<T>, items: Vec<T>)` (`unshift`) |
| `arr_shift` | `arr_shift<T>(xs: &mut Vec<T>) -> Option<T>` |
| `arr_swap` | `arr_swap<T>(xs: &mut [T], i: i64, j: i64)` (traps `index out of range`) |
| `arr_filled` | `arr_filled<T: Clone>(n: i64, v: T) -> Vec<T>` (traps `invalid argument` for `n < 0`) |
| `arr_concat` | `arr_concat<T: Clone>(xs: &[T], others: &[&[T]]) -> Vec<T>` |
| `arr_sort_by` | `arr_sort_by<T>(xs: &mut Vec<T>, f: impl FnMut(&T, &T) -> i64)` |
| `arr_sort` | `arr_sort<T: CnCompare>(xs: &mut Vec<T>)` |
| `arr_sort_key` | `arr_sort_key<T, K: CnCompare>(xs: &mut Vec<T>, f: impl FnMut(&T) -> K)` |
| `arr_min`, `arr_max` | `arr_min<T: CnCompare>(xs: &[T]) -> Option<&T>` |
| `arr_index_of`, `arr_last_index_of` | `arr_index_of<T: PartialEq>(xs: &[T], v: &T) -> Option<i64>` |

The sort functions use `sort_by` of the standard library, which is stable. A comparator that traps unwinds out of `sort_by`; Rust then leaves the vector as a permutation of its elements (R1-064), and the trap goes on.

**`map`**: `pub struct CnMap<K, V>` with the fields `entries: Vec<Option<MapEntry<K, V>>>` (the key, the value and the hash), `table: Vec<u32>`, `first: usize` (only holes stand before it), `live: usize`, `hasher: std::hash::RandomState`; `#[derive(Clone)]`; `impl<K: Hash + Eq, V: PartialEq> PartialEq` (the order is ignored, TYP7). Methods for `K: std::hash::Hash + Eq`:

| Method | Signature |
| --- | --- |
| `new` | `fn new() -> CnMap<K, V>` |
| `from_entries` | `fn from_entries(entries: Vec<(K, V)>) -> CnMap<K, V>` |
| `len` | `fn len(&self) -> usize` |
| `get` | `fn get<Q: Hash + Eq + ?Sized>(&self, key: &Q) -> Option<&V> where K: Borrow<Q>` |
| `has` | `fn has<Q>(&self, key: &Q) -> bool` (same bounds) |
| `entry` | `fn entry<'a, 'q, Q>(&'a mut self, key: &'q Q) -> CnEntry<'a, 'q, K, V, Q> where Q: ToOwned<Owned = K>` |
| `insert` | `fn insert(&mut self, key: K, value: V)` |
| `remove` | `fn remove<Q>(&mut self, key: &Q) -> Option<V>` |
| `clear` | `fn clear(&mut self)` |
| `iter`, `iter_keys`, `iter_values` | `fn iter(&self) -> CnEntries<'_, K, V>`, whose items are `&(K, V)`; the other two give one side. The iterators have no `Drop`, so a round that leaves the loop can change the map |
| `entries`, `keys`, `values` | `fn entries(&self) -> Vec<(K, V)>`: a list of copies |

`CnEntry` has `fn get(&self) -> Option<&V>` and `fn set(&mut self, value: V)`; the key is cloned only when it is new. The map keeps the entries in insertion order in `entries`, with a hole for a removed entry, and an open-address table of positions. Growth packs the holes, and so does `delete` when half of more than 8 places are holes, so a loop walks no more holes than entries (TGT3). A map gets its table with its ninth entry: before that it has no hashes, and a lookup compares the keys. The key of a lookup is borrowed: a `&str` for a `String`, so no lookup makes a text (CD-rust-36). The hasher has random keys, because a client of a server can choose the keys of a map.

**`set`**: `pub struct CnSet<T> { map: CnMap<T, ()> }` with `new`, `from_values(values: Vec<T>)`, `len`, `has`, `add(&mut self, value: T)`, `remove`, `clear`, `iter`, and `PartialEq` with the order ignored.

**`show`**: `pub trait CnShow { fn cn_show(&self, out: &mut String); fn cn_inner(&self, out: &mut String) { self.cn_show(out) } }`, with impls for `i64`, `f64`, the fixed-width numbers, `bool`, `char` and `String` (their `cn_inner` writes quotes, STR7), `Option<T>`, `Vec<T>`, `CnMap<K, V>`, `CnSet<T>`, tuples of 2 to 6, `CnError` and `Result<T, E>` (text `Ok(<inner>)`, `Err(<inner>)`). The impls for a type of `json` or `http` stand in the part of that type (TGT6), never in a part that does not need it.

**`compare`**: `pub trait CnCompare { fn cn_cmp(&self, other: &Self) -> i64; }` with impls for the numbers, `bool`, `char`, `String`, `Option<T>` (null first), tuples, `Vec<T>` (element by element, then shorter first; TYP7) and `Result<T, E>` (variant order, then payload).

**`json`**: `pub mod json { pub struct JsonError { pub message: String, pub path: String } pub enum Value { Null, Bool(bool), Number(f64), String(String), Array(Vec<Value>), Object(CnMap<String, Value>) } }`; `pub trait CnJson: Sized { fn cn_jsonw(&self, w: &mut CnJsonWriter); fn cn_jsonr(r: &mut CnJsonReader<'_>) -> Self; fn cn_is_null(&self) -> bool { false } }`; the generic impls for `i64`, `f64`, the fixed-width numbers, `bool`, `char`, `String`, `Option<T>`, `Vec<T>`, `CnMap<String, V>`, `CnSet<T>`, tuples, `Result<T, E>`, `CnError` and `json::Value`. The writer and the reader spell the operations of `JsonOp` (`../toolchain/ir.md`, section 7.4):

| `JsonOp` | Rust |
| --- | --- |
| `WriteNull`, `WriteBool`, `WriteWhole`, `WriteWholeText`, `WriteFloat`, `WriteChar`, `WriteString` | `w.write_null()`, `w.write_bool(x)`, `w.write_whole(x: i64)`, `w.write_whole_text(x: i128)`, `w.write_float(x)`, `w.write_char(c)`, `w.write_string(s: &str)` |
| `BeginObject`, `Key`, `EndObject`, `BeginArray`, `EndArray` | `w.begin_object()`, `w.key(name)`, `w.end_object()`, `w.begin_array()`, `w.end_array()` |
| `IsNull` | `x.cn_is_null()` |
| `ReadNull`, `ReadBool`, `ReadWhole`, `ReadWholeText`, `ReadFloat`, `ReadChar`, `ReadString` | `r.read_null() -> bool`, `r.read_bool() -> bool`, `r.read_whole(lo: i64, hi: i64) -> i64`, `r.read_whole_text(lo: i128, hi: i128) -> i128`, `r.read_float() -> f64`, `r.read_char() -> char`, `r.read_string() -> String` |
| `ReadObject`, `NextKey`, `Skip`, `ReadArray`, `NextElem`, `FindKind` | `r.read_object() -> bool`, `r.next_key() -> Option<String>`, `r.skip()`, `r.read_array() -> bool`, `r.next_elem() -> bool`, `r.find_kind() -> Option<String>` |
| `Fail`, `TakeError`, `PutError`, `Absent` | `r.fail(message)`, `r.take_error() -> Option<json::JsonError>`, `r.put_error(e)`, `r.absent(name) -> CnJsonReader<'static>` |
| `FailMember` | `r.fail_member(name, message)` |
| `NextMapKey` | `r.next_map_key()` |
| `Unknown` | `cn_rt::json_unknown(&t)` for a string, `cn_rt::json_unknown_whole(t)` for an `int` |

`CnJsonWriter::write_bytes(b: &[u8])` writes the string of STD3: Base64 of RFC 4648, section 4, with padding. `CnJsonReader::read_bytes() -> Vec<u8>` reads it by the strict rules of `../language/prelude-and-std.md`, section 17 (CD-prelude-28), and records `invalid Base64` for any other string. The impl for `u64` writes and reads the string of decimal digits (`write_whole_text`, `read_whole_text(0, u64::MAX as i128)`). `RtOp::Builtin(JsonWrite)` and `RtOp::Builtin(JsonRead)` (`../toolchain/ir.md`, section 8.1, rule 4) print `w.write_bytes(&x)` and `r.read_bytes()` for `Bytes`. For every other type of `../toolchain/ir.md`, section 8.1, rule 4 they print `cn_rt::CnJson::cn_jsonw(&x, w)` and `<T as cn_rt::CnJson>::cn_jsonr(r)`, with the Rust type for `T`. `RtOp::Builtin` of the other kinds prints the trait call of the table of section 5.6, with the Rust type for `T`.

Also `json_quote(out: &mut String, s: &str)`, `json_unknown(t: &str) -> String`, `json_encode<T: CnJson>(x: &T) -> String`, `json_decode<T: CnJson>(text: &str) -> Result<T, json::JsonError>`, `CnJsonWriter::new()`, `CnJsonWriter::finish(self) -> String`, `CnJsonReader::new(text: &str)`, `CnJsonReader::finish<T>(self, v: T) -> Result<T, json::JsonError>`. `read_whole` gives `not a whole number` and `out of range for <type>`, and names the type from its range (`../language/prelude-and-std.md`, section 17.6). `json_unknown_whole(t: i64) -> String` writes `unknown variant ` and the digits.

The part `json` holds `CnShow` for `json::JsonError` and `json::Value`, `CnCompare` for `json::JsonError`, and `CnJson` for `json::JsonError` (R5-046).

**`state`** (section 5.7): `pub struct CnLazy<C> { state: Cell<u8>, value: std::cell::OnceCell<C> }` with `fn leak() -> &'static CnLazy<C>`; `state<T: ?Sized + 'static>(key: &'static std::thread::LocalKey<&'static T>) -> &'static T` (i); `constant<T: ?Sized + 'static>(key: &'static std::thread::LocalKey<&'static T>) -> &'static T` (i); `lazy<C>(key: &'static std::thread::LocalKey<&'static CnLazy<C>>, name: &str, init: impl FnOnce() -> C) -> &'static C`; `read<T: Clone>(c: &std::cell::RefCell<T>) -> T` (i). The states of `lazy`: 0 not initialized, 1 running, 2 done, 3 failed; a guard sets 3 when the initializer unwinds.

**`entry`**: `cn_entry<R>(body: impl FnOnce() -> R) -> R` (section 11.4); `pub async fn cn_entry_async<F: std::future::Future>(f: F) -> F::Output` (section 11.4, point 6).

**`range`**: `#[derive(Clone, Copy, PartialEq)] pub struct CnRange { pub from: i64, pub to: i64, pub closed: bool, pub reversed: bool, pub step: i64 }` with `new(from: i64, to: i64, closed: bool) -> CnRange`, `reversed(self) -> CnRange`, `step(self, n: i64) -> CnRange`, `iter(self) -> impl Iterator<Item = i64>`.

**`task`**: section 10.2, and `sleep(ms: i64) -> impl Future<Output = ()>` (`tokio::time::sleep` with `ms` clamped at 0).

**`sys`**: `now() -> i64` (milliseconds since the epoch, through `int_in`), `monotonic() -> f64` (milliseconds since the first call, from `std::time::Instant`), `env_get(name: &str) -> Option<String>` (`None` for a name that is empty or holds `=` or `\0`, and for a variable that is not set; else `std::env::var_os(name)` with `to_string_lossy()`, so each invalid sequence becomes U+FFFD, as for `args`; STD4), `args() -> Vec<String>`, `cn_exit(code: i64) -> !` (flush, then `std::process::exit`; traps `conversion out of range` outside 0 to 255).

**`html`**: `html_escape(out: &mut String, s: &str)` and `html_escape_text(s: &str) -> String`: `&`, `<`, `>`, `"` and `'` become `&amp;`, `&lt;`, `&gt;`, `&quot;` and `&#39;`.

**`http`**: `pub mod http` with `Headers`, `Request`, `Response`, `FetchOptions`, `ServeOptions`, `HttpError`, `HttpErrorKind` (the fields of STD4), and `serve(options: ServeOptions, handler: std::rc::Rc<dyn Fn(&Request) -> CnFuture<'_, Response>>) -> Result<(), HttpError>` (async), and the functions of the rows `http.*` of section 13.

The part `http` holds the impls of its types: `CnShow` for `Headers`, `HttpErrorKind`, `HttpError` and `ServeOptions`; `CnCompare` for `HttpErrorKind` and `HttpError`; `CnJson` for `Headers`, `Request`, `Response`, `HttpErrorKind`, `HttpError`, `FetchOptions` and `ServeOptions`. `CnJson for http::Headers` writes one key for each name, as stored, in insertion order, with string values; it reads each key with `next_map_key()`. So do the readers of `CnMap<String, V>` and `json::Value`. The declarations in `json` and `http` have the native derives of a user type of the same shape: `Clone` on each, `PartialEq` on each `Equatable` type (the `Headers` impl stays as in section 10.5), and `Eq` and `Hash` on `HttpErrorKind`, which is `Hashable` (TYP7). Copy and equality stay `.clone()` and `==`. A `Result` whose type arguments hold `i64` or `Bytes` at a generic place keeps private JSON items in the file that uses it (`../toolchain/ir.md`, sections 8.1, rule 4, and 8.4, rule 5).

**`test`**: `pub struct CnTest { pub name: &'static str, pub file: &'static str, pub line: u32, pub run: fn() }`, where `file` is the path relative to the source folder and `line` the line of the keyword `test` (execution.md, section 8.4); `cn_test_run(args: impl IntoIterator<Item = std::ffi::OsString>, tests: &[CnTest]) -> i32`; in a test program that uses async (ASY6; step 7 reads `ModuleMeta::spawns` and `TestMeta::is_async`), `pub struct CnTestAsync { pub name: &'static str, pub file: &'static str, pub line: u32, pub run: fn() -> CnFuture<'static, ()> }` and `cn_test_run_async(args: impl IntoIterator<Item = std::ffi::OsString>, tests: &[CnTestAsync]) -> i32`, which runs the tests inside the `LocalRuntime` of section 10.4 and calls `cn_wait_all` after each body. Both run steps 1 to 5 of the start function with `testing` set and take the name of the first test from `args` after the program path. For an unknown name they write `canoa: unknown test <name>` to standard error and return 2. Also `cn_test_trap(line: String) -> !`, `fail_test(message: &str, line: u32)`, `assert(c: bool, message: Option<&str>)`, `assert_equal<T: PartialEq + CnShow>(actual: &T, expected: &T)`.

## 13. The intrinsic table

Each row is one key of `@intrinsic` (`../language/prelude-and-std.md`). The text uses `xs` for an array, `s` for a string, `m` for a map, `b` for `Bytes`, `w` for a `TextWriter`, `r` for a `Result` or a `Range`, `f` for a function argument and `cn_v` for the parameter of a printed closure. An argument prints in the form of its parameter (section 9): `&xs` for a read-only array, `&mut xs` for a `&` array, `k` or `&k` for a key. A result marked "a view" or "a `&str`" follows section 4.4 at a store. A lambda that takes the index of the element works on the pairs of section 7.2.

**The function argument inside a printed closure** (CD-rust-22). In a row, `f(cn_v)` and `f(cn_a, cn_v)` stand for one call of the argument `f` with the names of the printed closure:

- a lambda argument (`Borrowing`) is printed in parentheses and called: `xs.iter().find(|cn_v| (|x: &Item| -> bool { x.id > 0i64 })(cn_v))`; rustc inlines the inner closure, and the `&&T` of `find` and `filter` coerces to the `&T` of the lambda parameter;
- a function name `g` prints `g(cn_v)`;
- an `impl FnMut` parameter or an `Rc<dyn Fn>` value `f` prints `f(cn_v)`.

The names of a printed closure are made names with the reserved prefix (`cn_v`, `cn_a`, `cn_k`, section 3.7), so they never hide a user name that the lambda captures.

**Literals and casts in a row.** A literal argument prints by section 7.2 (`9007199254740991i64`). A row that ends in a cast (`xs.len() as i64`) or in an operator takes parentheses where it is an operand or a receiver, by the parentheses rule of section 7.2: `(xs.len() as i64) > 0i64`.

| # | Key | Rust text |
| --- | --- | --- |
| 1 | `type.Map` | `cn_rt::CnMap<K, V>` |
| 2 | `map.has` | `m.has(&k)` |
| 3 | `error.construct` | `cn_rt::CnError::new(m)` |
| 4 | `json.Value` | `cn_rt::json::Value` |
| 5 | `core.print` | `cn_rt::print(\|cn_o\| <append x to cn_o>);` (section 7.4) |
| 6 | `core.assert` | `cn_rt::assert(c, None)`; with a message `cn_rt::assert(c, Some(m))`. Directly in a test block the IR holds an `If` with `FailTest` instead (section 5.10) |
| 7 | `core.assertEqual` | `cn_rt::assert_equal(&a, &b)`. Directly in a test block the IR holds an `If` with `FailTest` instead (section 5.10) |
| 8 | `core.trap` | `cn_rt::trap(m)` |
| 9 | `core.compare` | `cn_cmp_T(a, b)` for a named type; `cn_rt::float_compare(a, b)`; `cn_rt::str_compare(a, b)`; `cn_rt::CnCompare::cn_cmp(&a, &b)` otherwise |
| 10 | `type.Error` | `cn_rt::CnError` |
| 11 | `error.name` | `e.name` (a view `&e.name`; a copy `e.name.clone()`) |
| 12 | `error.message` | `e.message` (as `error.name`) |
| 13 | `result.map` | consumed: `r.map(\|cn_v\| f(&cn_v))`; a view: `r.as_ref().map(\|cn_v\| f(cn_v)).map_err(\|cn_e\| cn_e.clone())` |
| 14 | `result.mapErr` | consumed: `r.map_err(\|cn_e\| f(&cn_e))`; a view: `r.as_ref().map(\|cn_v\| cn_v.clone()).map_err(\|cn_e\| f(cn_e))` |
| 15 | `result.ok` | consumed: `r.ok()`; a view: `r.as_ref().ok()` |
| 16 | `result.err` | consumed: `r.err()`; a view: `r.as_ref().err()` |
| 17 | `type.Task` | `cn_rt::CnTask<T>` |
| 18 | `task.all` | `cn_rt::cn_all(&ts).await` |
| 19 | `type.TextWriter` | `String` (`../language/numbers-and-text.md`, section 11.4) |
| 20 | `textwriter.construct` | `String::new()` |
| 21 | `textwriter.write` | the parts of `t` into `w` (section 7.4, rules 2, 3 and 7): `w.push_str(t)` for a string; a template argument appends part by part |
| 22 | `textwriter.toString` | `w` at the last use of an owned local `w` (consuming); else `w.clone()` (section 7.4, rule 7) |
| 23 | `type.Bytes` | `Vec<u8>` (`&[u8]` read-only) |
| 24 | `bytes.from` | the argument with its store mark: `xs` (move) or `xs.to_vec()` (copy) |
| 25 | `bytes.toArray` | `b.to_vec()`; `b` when consumed |
| 26 | `bytes.length` | `b.len() as i64`; `s.len() as i64` for `s.bytes().length`, which makes no list |
| 27 | `bytes.slice` | `cn_rt::bytes_slice(&b, a, e)`; a left-out start is `0i64` and a left-out end is `9007199254740991i64`; an end `e` of type `int?` is `e.unwrap_or(9007199254740991i64)` (`../language/numbers-and-text.md`, section 12) |
| 28 | `type.Range` | `cn_rt::CnRange` |
| 29 | `range.reversed` | `r.reversed()`; in a `for` head `(a..b).rev()` |
| 30 | `range.step` | `r.step(n)`; in a `for` head `.step_by(cn_rt::step(n))` |
| 31 | `int.construct` | `x` from `int`; `i64::from(x)` from `i8`, `i16`, `i32`, `u8`, `u16`, `u32`; `cn_rt::int_from_i64(x)` from `i64`; `cn_rt::int_from_u64(x)` from `u64` |
| 32 | `int.parse` | `cn_rt::parse_int(s)` |
| 33 | `int.MIN` | `-9007199254740991i64` |
| 34 | `int.MAX` | `9007199254740991i64` |
| 35 | `int.div` | `cn_rt::int_div(a, b)` with `zero_test`; else `(a / b)` (a literal `b` other than 0) |
| 36 | `float.construct` | `(x as f64)` |
| 37 | `float.parse` | `cn_rt::parse_float(s)` |
| 38 | `float.NaN` | `f64::NAN` |
| 39 | `float.Infinity` | `f64::INFINITY` |
| 40 | `float.MAX` | `1.7976931348623157e+308f64` |
| 41 | `float.EPSILON` | `2.220446049250313e-16f64` |
| 42 | `float.isNaN` | `x.is_nan()` |
| 43 | `float.isFinite` | `x.is_finite()` |
| 44 | `float.toFixed` | `cn_rt::to_fixed(&mut cn_s1, x, d)` into the buffer of the template or of the value form |
| 45 | `i8.construct` | `cn_rt::fit::<i8, _>(x)` with `fit_test` (traps `conversion out of range`); else `(x as i8)` |
| 46 | `i8.wrap` | `(x as i8)` (two's complement bits; never traps) |
| 47 | `i8.MIN` | `-128i8` |
| 48 | `i8.MAX` | `127i8` |
| 49 | `i8.div` | `cn_rt::wrap_div(a, b)`; `a.wrapping_div(b)` for a literal `b` other than 0 |
| 50 | `i16.construct` | `cn_rt::fit::<i16, _>(x)` with `fit_test` (traps `conversion out of range`); else `(x as i16)` |
| 51 | `i16.wrap` | `(x as i16)` (two's complement bits; never traps) |
| 52 | `i16.MIN` | `-32768i16` |
| 53 | `i16.MAX` | `32767i16` |
| 54 | `i16.div` | `cn_rt::wrap_div(a, b)`; `a.wrapping_div(b)` for a literal `b` other than 0 |
| 55 | `i32.construct` | `cn_rt::fit::<i32, _>(x)` with `fit_test` (traps `conversion out of range`); else `(x as i32)` |
| 56 | `i32.wrap` | `(x as i32)` (two's complement bits; never traps) |
| 57 | `i32.MIN` | `-2147483648i32` |
| 58 | `i32.MAX` | `2147483647i32` |
| 59 | `i32.div` | `cn_rt::wrap_div(a, b)`; `a.wrapping_div(b)` for a literal `b` other than 0 |
| 60 | `i64.construct` | `cn_rt::fit::<i64, _>(x)` with `fit_test` (traps `conversion out of range`); else `(x as i64)`; from `int` or `i64`: `x` (`../language/numbers-and-text.md`, section 6, rule 8) |
| 61 | `i64.wrap` | `(x as i64)` (two's complement bits; never traps); from `int` or `i64`: `x` |
| 62 | `i64.MIN` | `-9223372036854775808i64` |
| 63 | `i64.MAX` | `9223372036854775807i64` |
| 64 | `i64.div` | `cn_rt::wrap_div(a, b)`; `a.wrapping_div(b)` for a literal `b` other than 0 |
| 65 | `u8.construct` | `cn_rt::fit::<u8, _>(x)` with `fit_test` (traps `conversion out of range`); else `(x as u8)` |
| 66 | `u8.wrap` | `(x as u8)` (two's complement bits; never traps) |
| 67 | `u8.MIN` | `0u8` |
| 68 | `u8.MAX` | `255u8` |
| 69 | `u8.div` | `cn_rt::wrap_div(a, b)`; `a.wrapping_div(b)` for a literal `b` other than 0 |
| 70 | `u16.construct` | `cn_rt::fit::<u16, _>(x)` with `fit_test` (traps `conversion out of range`); else `(x as u16)` |
| 71 | `u16.wrap` | `(x as u16)` (two's complement bits; never traps) |
| 72 | `u16.MIN` | `0u16` |
| 73 | `u16.MAX` | `65535u16` |
| 74 | `u16.div` | `cn_rt::wrap_div(a, b)`; `a.wrapping_div(b)` for a literal `b` other than 0 |
| 75 | `u32.construct` | `cn_rt::fit::<u32, _>(x)` with `fit_test` (traps `conversion out of range`); else `(x as u32)` |
| 76 | `u32.wrap` | `(x as u32)` (two's complement bits; never traps) |
| 77 | `u32.MIN` | `0u32` |
| 78 | `u32.MAX` | `4294967295u32` |
| 79 | `u32.div` | `cn_rt::wrap_div(a, b)`; `a.wrapping_div(b)` for a literal `b` other than 0 |
| 80 | `u64.construct` | `cn_rt::fit::<u64, _>(x)` with `fit_test` (traps `conversion out of range`); else `(x as u64)` |
| 81 | `u64.wrap` | `(x as u64)` (two's complement bits; never traps) |
| 82 | `u64.MIN` | `0u64` |
| 83 | `u64.MAX` | `18446744073709551615u64` |
| 84 | `u64.div` | `cn_rt::wrap_div(a, b)`; `a.wrapping_div(b)` for a literal `b` other than 0 |
| 85 | `f32.construct` | `(x as f32)` from `float`; `(x as f64 as f32)` from `int`, `i8` to `u64` |
| 86 | `math.E` | `2.718281828459045f64` |
| 87 | `math.LN10` | `2.302585092994046f64` |
| 88 | `math.LN2` | `0.6931471805599453f64` |
| 89 | `math.LOG10E` | `0.4342944819032518f64` |
| 90 | `math.LOG2E` | `1.4426950408889634f64` |
| 91 | `math.PI` | `3.141592653589793f64` |
| 92 | `math.SQRT1_2` | `0.7071067811865476f64` |
| 93 | `math.SQRT2` | `1.4142135623730951f64` |
| 94 | `math.abs` | `x.abs()` for `float`, `f32` and `int`; `x.wrapping_abs()` for a signed fixed type; `x` for an unsigned type |
| 95 | `math.sign` | `cn_rt::float_sign(x)` for `float`; `(cn_rt::float_sign(x as f64) as f32)` for `f32`; `x.signum()` for `int` and a signed fixed type; `x.min(1)` for an unsigned type |
| 96 | `math.min` | `cn_rt::float_min(a, b)` for `float`; `(cn_rt::float_min(a as f64, b as f64) as f32)` for `f32`; `a.min(b)` for a whole number. More than two arguments nest from the left: `Math.min(a, b, c)` prints the form of `Math.min(Math.min(a, b), c)` |
| 97 | `math.max` | `cn_rt::float_max(a, b)` for `float`; `(cn_rt::float_max(a as f64, b as f64) as f32)` for `f32`; `a.max(b)` for a whole number; more arguments nest as for `math.min` |
| 98 | `math.floor` | `cn_rt::int_from_float(x.floor())` (the result is an `int`) |
| 99 | `math.ceil` | `cn_rt::int_from_float(x.ceil())` |
| 100 | `math.trunc` | `cn_rt::int_from_float(x.trunc())` |
| 101 | `math.round` | `cn_rt::int_from_float(cn_rt::round_half_up(x))` |
| 102 | `math.sqrt` | `x.sqrt()` |
| 103 | `math.sin` | `x.sin()` |
| 104 | `math.cos` | `x.cos()` |
| 105 | `math.tan` | `x.tan()` |
| 106 | `math.asin` | `x.asin()` |
| 107 | `math.acos` | `x.acos()` |
| 108 | `math.atan` | `x.atan()` |
| 109 | `math.atan2` | `y.atan2(x)` for `Math.atan2(y, x)` |
| 110 | `math.exp` | `x.exp()` |
| 111 | `math.log` | `x.ln()` |
| 112 | `math.log2` | `x.log2()` |
| 113 | `math.log10` | `x.log10()` |
| 114 | `math.cbrt` | `x.cbrt()` |
| 115 | `math.hypot` | `a.hypot(b)` |
| 116 | `char.construct` | `cn_rt::char_from(n)` |
| 117 | `char.code` | `c as i64` |
| 118 | `string.construct` | `cn_show_T(&x)` for a named type; `x.to_string()` for a string; else the value form of a template with one hole (section 7.4) |
| 119 | `string.fromUtf8` | `std::str::from_utf8(&b).ok().map(str::to_owned)` (`../language/numbers-and-text.md`, section 12) |
| 120 | `string.isEmpty` | `s.is_empty()` |
| 121 | `string.count` | `cn_rt::str_count(s)` |
| 122 | `string.chars` | `s.chars().collect::<Vec<char>>()` |
| 123 | `string.bytes` | `s.as_bytes().to_vec()`; `s.into_bytes()` at the last use of an owned `s` (`../language/numbers-and-text.md`, section 8.6) |
| 124 | `string.at` | `cn_rt::str_at(s, i)` |
| 125 | `string.slice` | `cn_rt::str_slice(s, a, b)`; `cn_rt::str_slice_from(s, a)` without an end (a `&str`, section 4.4); an end `b` of type `int?` is `b.unwrap_or(9007199254740991i64)`; `s.slice()` is `s` (`../language/numbers-and-text.md`, section 9.2) |
| 126 | `string.indexOf` | `cn_rt::str_index_of(s, t)` |
| 127 | `string.lastIndexOf` | `cn_rt::str_last_index_of(s, t)` |
| 128 | `string.includes` | `s.contains(t)` |
| 129 | `string.startsWith` | `s.starts_with(t)` |
| 130 | `string.endsWith` | `s.ends_with(t)` |
| 131 | `string.split` | the view form (CD-rust-26) when a local that is never assigned holds the list, each use of that local is a `for` over it, an index of it or the receiver of `length`, and `s` and `t` are each a literal, a part of another view form, or a local that is never assigned, moved or an alias: `s.split(t)` when one `for` is the only use, else `cn_rt::Parts::new(s.split(t))`, a list of `&str` with room for eight parts in the value itself (CD-rust-48); `t` is a `char` literal when it is one scalar, and `cn_rt::str_split_view(s, t)` stands for `s.split(t)` when `t` is not a non-empty literal; a `for` that does not consume the list reads `.iter().copied()`. Each part is a `&str` of the text, converted to `String` by section 4.4 where it is stored, returned, captured or passed owned. Every other `split` has the materialized form: native `s.split(t).map(String::from).collect::<Vec<String>>()` when `t` is a non-empty literal; else `cn_rt::str_split(s, t)` |
| 132 | `string.lines` | `s.lines().map(String::from).collect::<Vec<String>>()` |
| 133 | `string.trim` | `cn_rt::str_trim(s)` (a `&str`) |
| 134 | `string.trimStart` | `cn_rt::str_trim_start(s)` (a `&str`) |
| 135 | `string.trimEnd` | `cn_rt::str_trim_end(s)` (a `&str`) |
| 136 | `string.replaceAll` | native `s.replace(t, r)` when `r` is a literal with no `$`; else `cn_rt::str_replace_all(s, t, r)` |
| 137 | `string.toUpperCase` | `s.to_uppercase()` |
| 138 | `string.toLowerCase` | `s.to_lowercase()` |
| 139 | `string.padStart` | `cn_rt::str_pad_start(s, n, f)`; a left-out fill is `" "` |
| 140 | `string.padEnd` | `cn_rt::str_pad_end(s, n, f)`; a left-out fill is `" "` |
| 141 | `string.repeat` | `cn_rt::str_repeat(s, n)` |
| 142 | `string.before` | `s.split_once(t).map(\|(cn_v, _)\| cn_v)` (an `Option<&str>`) |
| 143 | `string.after` | `s.split_once(t).map(\|(_, cn_v)\| cn_v)` (an `Option<&str>`) |
| 144 | `string.beforeLast` | `s.rsplit_once(t).map(\|(cn_v, _)\| cn_v)` (an `Option<&str>`) |
| 145 | `string.afterLast` | `s.rsplit_once(t).map(\|(_, cn_v)\| cn_v)` (an `Option<&str>`) |
| 146 | `string.stripPrefix` | `s.strip_prefix(t)` (an `Option<&str>`) |
| 147 | `string.stripSuffix` | `s.strip_suffix(t)` (an `Option<&str>`) |
| 148 | `string.splitOnce` | `s.split_once(t)`; at a store `.map(\|cn_v\| (cn_v.0.to_string(), cn_v.1.to_string()))` |
| 149 | `array.filled` | `cn_rt::arr_filled::<T>(n, v)` |
| 150 | `array.length` | `xs.len() as i64` |
| 151 | `array.at` | `xs.get(<n>)` for a literal `n >= 0` (a `usize` literal with no suffix: `items.get(0)` in the sample); else `cn_rt::arr_at(&xs, i)` (a view) |
| 152 | `array.first` | `xs.first()` (a view) |
| 153 | `array.last` | `xs.last()` (a view) |
| 154 | `array.push` | `cn_rt::push(&mut xs, v)`; several values `cn_rt::extend(&mut xs, [a, b])` |
| 155 | `array.pop` | `xs.pop()`; `xs.pop().flatten()` on `(T?)[]` (section 4.2) |
| 156 | `array.shift` | `cn_rt::arr_shift(&mut xs)` |
| 157 | `array.unshift` | `cn_rt::arr_insert_front(&mut xs, vec![a, b])` |
| 158 | `array.splice` | `cn_rt::arr_splice(&mut xs, start, count, vec![items])`; a left-out count is `9007199254740991i64` |
| 159 | `array.clear` | `xs.clear()` |
| 160 | `array.swap` | `cn_rt::arr_swap(&mut xs, i, j)` |
| 161 | `array.slice` | `cn_rt::arr_slice(&xs, a, Some(b))`; `None` without an end |
| 162 | `array.concat` | `cn_rt::arr_concat(&xs, &[&ys, &zs])` |
| 163 | `array.find` | `xs.iter().find(\|cn_v\| f(cn_v))` (a view) |
| 164 | `array.findIndex` | `xs.iter().position(\|cn_v\| f(cn_v)).map(\|cn_v\| cn_v as i64)` |
| 165 | `array.findLast` | `xs.iter().rev().find(\|cn_v\| f(cn_v))` (a view) |
| 166 | `array.findLastIndex` | `xs.iter().rposition(\|cn_v\| f(cn_v)).map(\|cn_v\| cn_v as i64)` |
| 167 | `array.filter` | `xs.iter().filter(\|cn_v\| f(cn_v)).cloned().collect::<Vec<T>>()` (a `Chain`, section 7.2) |
| 168 | `array.map` | `xs.iter().map(\|cn_v\| f(cn_v)).collect::<Vec<U>>()` |
| 169 | `array.flatMap` | `xs.iter().flat_map(\|cn_v\| f(cn_v)).collect::<Vec<U>>()` |
| 170 | `array.forEach` | `for cn_v in xs.iter() { f(cn_v); }` |
| 171 | `array.some` | `xs.iter().any(\|cn_v\| f(cn_v))` |
| 172 | `array.every` | `xs.iter().all(\|cn_v\| f(cn_v))` |
| 173 | `array.count` | `xs.iter().filter(\|cn_v\| f(cn_v)).count() as i64` |
| 174 | `array.reduce` | `xs.iter().fold(init, \|cn_a, cn_v\| f(cn_a, cn_v))` |
| 175 | `array.entries` | `(0_i64..).zip(xs.iter().cloned()).collect::<Vec<(i64, T)>>()`; in a `for` head the pairs of section 7.1 |
| 176 | `array.reverse` | `xs.reverse()` |
| 177 | `array.toReversed` | `xs.iter().rev().cloned().collect::<Vec<T>>()` |
| 178 | `array.sort.cmp` | `cn_rt::arr_sort_by(&mut xs, \|cn_a, cn_v\| f(cn_a, cn_v))` |
| 179 | `array.sortBy` | `cn_rt::arr_sort_key(&mut xs, \|cn_v\| f(cn_v))` |
| 180 | `array.toSorted.cmp` | `{ let mut cn_v: Vec<T> = xs.to_vec(); cn_rt::arr_sort_by(&mut cn_v, \|cn_a, cn_v\| f(cn_a, cn_v)); cn_v }` |
| 181 | `array.includes` | `xs.contains(&v)` |
| 182 | `array.indexOf` | `cn_rt::arr_index_of(&xs, &v)` |
| 183 | `array.lastIndexOf` | `cn_rt::arr_last_index_of(&xs, &v)` |
| 184 | `array.join` | `xs.join(sep)` for `string[]`; `cn_rt::join(&xs, sep)` for the other `Joinable` types; a left-out separator is `","` |
| 185 | `array.sort` | `cn_rt::arr_sort(&mut xs)` |
| 186 | `array.toSorted` | `{ let mut cn_v: Vec<T> = xs.to_vec(); cn_rt::arr_sort(&mut cn_v); cn_v }` |
| 187 | `array.min` | `cn_rt::arr_min(&xs)` (a view) |
| 188 | `array.max` | `cn_rt::arr_max(&xs)` (a view) |
| 189 | `map.construct` | `cn_rt::CnMap::<K, V>::new()` |
| 190 | `map.construct.entries` | `cn_rt::CnMap::from_entries(entries)` |
| 191 | `map.size` | `m.len() as i64` |
| 192 | `map.get` | a view: `m.view(&k)`, an `Option` of the read-only form, in a local with `LocalRepr::View` and where the read needs no owner (section 4.2 for `Map<K, V?>`); a copy of the value, `m.get(&k)`, elsewhere |
| 193 | `map.set` | `m.insert(k, v)` with an owned key; `m.entry(k).set(v)` with a borrowed key; `{ let mut cn_e = m.entry(k); cn_e.set(<value of cn_e.get()>) }` for `m.set(k, E[m.get(k)])` |
| 194 | `map.delete` | `m.remove(&k).is_some()`; `m.remove(&k);` when the result is dropped |
| 195 | `map.clear` | `m.clear()` |
| 196 | `map.keys` | `m.keys().cloned().collect::<Vec<K>>()` |
| 197 | `map.values` | `m.values().cloned().collect::<Vec<V>>()` |
| 198 | `map.entries` | `m.iter().map(\|(cn_k, cn_v)\| (cn_k.clone(), cn_v.clone())).collect::<Vec<(K, V)>>()`; in a `for` head `m.iter()` |
| 199 | `map.forEach` | `for (cn_k, cn_v) in m.iter() { f(cn_v, cn_k); }` |
| 200 | `type.Set` | `cn_rt::CnSet<T>` |
| 201 | `set.construct` | `cn_rt::CnSet::<T>::new()` |
| 202 | `set.construct.values` | `cn_rt::CnSet::from_values(values)` |
| 203 | `set.size` | `s.len() as i64` |
| 204 | `set.has` | `s.has(&v)` |
| 205 | `set.add` | `s.add(v)` |
| 206 | `set.delete` | `s.remove(&v)` |
| 207 | `set.clear` | `s.clear()` |
| 208 | `set.values` | `s.iter().cloned().collect::<Vec<T>>()` |
| 209 | `set.forEach` | `for cn_v in s.iter() { f(cn_v); }` |
| 210 | `json.encode` | `cn_rt::json_encode(&x)` |
| 211 | `json.decode` | `cn_rt::json_decode::<T>(text)` |
| 212 | `time.now` | `cn_rt::now()` |
| 213 | `time.monotonic` | `cn_rt::monotonic()` |
| 214 | `time.sleep` | `cn_rt::sleep(ms).await` |
| 215 | `env.get` | `cn_rt::env_get(name)` |
| 216 | `process.exit` | `cn_rt::cn_exit(code)` |
| 217 | `process.args` | `cn_rt::args()` |
| 218 | `html.escape` | `cn_rt::html_escape_text(text)`; in an append place `cn_rt::html_escape(cn_o, text)` |
| 219 | `http.Headers` | `cn_rt::http::Headers` |
| 220 | `http.headers.construct` | `cn_rt::http::Headers::new(entries)`, which takes the list: `entries` at its last use, else a copy |
| 221 | `http.headers.get` | `h.get(name)` (an `Option<&str>`) |
| 222 | `http.headers.set` | `h.set(name, value)` |
| 223 | `http.headers.entries` | `h.entries()` (a `Vec<(String, String)>`) |
| 224 | `http.request.text` | `req.text()` (an `Option<String>`) |
| 225 | `http.request.json` | `req.json::<T>()` |
| 226 | `http.response.text` | `cn_rt::http::Response::text(status, text)` |
| 227 | `http.response.html` | `cn_rt::http::Response::html(status, text)` |
| 228 | `http.response.json` | `cn_rt::http::Response::json(status, &value)` |
| 229 | `http.response.text.read` | `resp.text()` (an `Option<String>`) |
| 230 | `http.response.json.read` | `resp.json::<T>()` |
| 231 | `http.fetch` | none: `fetch` is TypeScript only in 0.1 (STD4) [next] |
| 232 | `http.serve` | `cn_rt::http::serve(options, handler).await` (section 10.5) |

## 14. Costs

The numbers come from the labs that the decisions cite. "Budget" is the start value of TEST4 against hand-written Rust; "lab" is the measured value.

| Form of this chapter | Cost | Source |
| --- | --- | --- |
| a call through `Rc<dyn Fn>` (a kept function value) | 3.21 times a direct call; a called `impl FnMut` parameter costs nothing; a called `&mut dyn FnMut` parameter of a recursive function is one indirect call, with no `Rc` | TGT3 |
| `int` arithmetic with the trap (`cn_rt::int_add`) | numeric loop budget 2.0; lab 1.78 against wrapping 32-bit code. `i32`, `i64` and `float` loops: budget 1.1 | NUM1, TEST4 |
| the index rule (`xs[i as usize]` with the native check) | the proof is worth up to 4.3 times on Rust (`matmul`) | NUM1 |
| module state in `thread_local!`, a scalar and a list of plain elements in place and any other value in a leaked cell (section 5.7) | budget 1.5 for the module-state workload; a hidden `struct CnState` would be 1.48 times faster on a state read [next] | TGT3, C-8, TEST4 |
| `CnMap` (section 12.2) | `m.set(k, f(m.get(k) ?? d))`: 1.25 times a hand-written `HashMap` loop; iteration 7 times faster; map cache budget 1.5 | TGT3, TEST4 |
| templates into one buffer with a capacity (section 7.4) | one page of 1,000 rows: 12.2 µs against 62.0 µs with `format!` | STR4 |
| append forms of functions that return `string` | without them, components cost 13.7 times; with them at most 1.48 times | STR4 |
| `html.escape` in a page of components | budget 1.2; lab 1.11 | TEST4 |
| JSON codecs (section 6.4) | budget: encode 1.3, decode 1.5 against the usual library | TEST4 |
| string positions (`str_at`, `str_slice`) | one pass up to the position (STR2); a loop `s.at(i)` over a text is quadratic, so the cut functions and `chars()` are the fast forms | STR2 |
| the flush test before an `extern fn` (`RtOp::Flush`) | one test of a flag when the buffer is empty | L2, L9 |
| `cn_rt::push` | one compare of length and capacity, which `Vec::push` makes too | section 8 |
| a `RefCell` read of a top-level `let` (`borrow()`) | one flag test and one flag write; `Cell` for a plain type has none | TGT3 |
| a debug thread test (`check_thread`) | one thread-local read per use of module state, in a debug build only | execution.md, section 4.8 |
| an `await` of a call of a recursive `async` function | one heap allocation for the boxed future | TGT3 |
| `split` in the view form (row 131, CD-rust-26) | `text-scan` at n = 2,000: 1.39 times the hand-written Rust (budget 1.5), against 3.46 with one `String` for each part; median of three runs on a host that is not qualified | C19, 2026-12-21 |

## 15. The shared sample

### 15.1 The Canoa text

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

### 15.2 The printed module file

`<out>/shapes.cn.rs`:

```rust
// Generated by canoa from src/shapes.cn. Do not edit.
use crate::canoa::cn_rt;

// src/shapes.cn:1
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Shape {
    Circle { radius: f64 },
    Rect { width: f64, height: f64 },
    Empty,
}

// src/shapes.cn:1
pub(crate) fn cn_cmp_Shape(a: Shape, b: Shape) -> i64 {
    let i: i64 = match a {
        Shape::Circle { .. } => 0i64,
        Shape::Rect { .. } => 1i64,
        Shape::Empty => 2i64,
    };
    let j: i64 = match b {
        Shape::Circle { .. } => 0i64,
        Shape::Rect { .. } => 1i64,
        Shape::Empty => 2i64,
    };
    if i != j {
        return if i < j { -1i64 } else { 1i64 };
    }
    match a {
        Shape::Circle { radius: x1 } => {
            match b {
                Shape::Circle { radius: y1 } => {
                    let c1: i64 = cn_rt::float_compare(x1, y1);
                    if c1 != 0i64 {
                        return c1;
                    }
                    return 0i64;
                }
                _ => {
                    unreachable!();
                }
            }
        }
        Shape::Rect { width: x1, height: x2 } => {
            match b {
                Shape::Rect { width: y1, height: y2 } => {
                    let c1: i64 = cn_rt::float_compare(x1, y1);
                    if c1 != 0i64 {
                        return c1;
                    }
                    let c2: i64 = cn_rt::float_compare(x2, y2);
                    if c2 != 0i64 {
                        return c2;
                    }
                    return 0i64;
                }
                _ => {
                    unreachable!();
                }
            }
        }
        Shape::Empty => {
            match b {
                Shape::Empty => {
                    return 0i64;
                }
                _ => {
                    unreachable!();
                }
            }
        }
    }
}

// src/shapes.cn:1
pub(crate) fn cn_show_Shape(x: Shape) -> String {
    match x {
        Shape::Circle { radius: a1 } => {
            return {
                let mut cn_s1 = String::with_capacity(24);
                cn_s1.push_str("Circle(");
                cn_rt::write_float(&mut cn_s1, a1);
                cn_s1.push_str(")");
                cn_s1
            };
        }
        Shape::Rect { width: a1, height: a2 } => {
            return {
                let mut cn_s2 = String::with_capacity(40);
                cn_s2.push_str("Rect(");
                cn_rt::write_float(&mut cn_s2, a1);
                cn_s2.push_str(", ");
                cn_rt::write_float(&mut cn_s2, a2);
                cn_s2.push_str(")");
                cn_s2
            };
        }
        Shape::Empty => {
            return "Empty".to_string();
        }
    }
}

// src/shapes.cn:1
pub(crate) fn cn_show_Shape_into(cn_out: &mut String, x: Shape) {
    match x {
        Shape::Circle { radius: a1 } => {
            cn_out.push_str("Circle(");
            cn_rt::write_float(cn_out, a1);
            cn_out.push_str(")");
            return;
        }
        Shape::Rect { width: a1, height: a2 } => {
            cn_out.push_str("Rect(");
            cn_rt::write_float(cn_out, a1);
            cn_out.push_str(", ");
            cn_rt::write_float(cn_out, a2);
            cn_out.push_str(")");
            return;
        }
        Shape::Empty => {
            cn_out.push_str("Empty");
            return;
        }
    }
}

// src/shapes.cn:1
impl cn_rt::CnCompare for Shape {
    fn cn_cmp(&self, other: &Self) -> i64 {
        cn_cmp_Shape(*self, *other)
    }
}

// src/shapes.cn:1
impl cn_rt::CnShow for Shape {
    fn cn_show(&self, out: &mut String) {
        cn_show_Shape_into(out, *self)
    }
}

// src/shapes.cn:1
impl cn_rt::CnJson for Shape {
    fn cn_jsonw(&self, w: &mut cn_rt::CnJsonWriter) {
        match *self {
            Shape::Circle { radius: a1 } => {
                w.begin_object();
                w.key("kind");
                w.write_string("Circle");
                w.key("radius");
                w.write_float(a1);
                w.end_object();
            }
            Shape::Rect { width: a1, height: a2 } => {
                w.begin_object();
                w.key("kind");
                w.write_string("Rect");
                w.key("width");
                w.write_float(a1);
                w.key("height");
                w.write_float(a2);
                w.end_object();
            }
            Shape::Empty => {
                w.begin_object();
                w.key("kind");
                w.write_string("Empty");
                w.end_object();
            }
        }
    }

    fn cn_jsonr(r: &mut cn_rt::CnJsonReader<'_>) -> Self {
        let k: Option<String> = r.find_kind();
        if k.is_none() {
            return Shape::Circle { radius: 0f64 };
        }
        match k.as_deref().unwrap() {
            "Circle" => {
                let mut v1: Option<f64> = None;
                let mut e1: Option<cn_rt::json::JsonError> = None;
                if !r.read_object() {
                    return Shape::Circle { radius: 0f64 };
                }
                loop {
                    let k: Option<String> = r.next_key();
                    if k.is_none() {
                        break;
                    }
                    match k.as_deref().unwrap() {
                        "radius" => {
                            v1 = Some(r.read_float());
                            e1 = r.take_error();
                        }
                        _ => {
                            r.skip();
                        }
                    }
                }
                if e1.is_some() {
                    r.put_error(e1.unwrap());
                    return Shape::Circle { radius: 0f64 };
                }
                if v1.is_none() {
                    r.fail_member("radius", "missing field");
                    return Shape::Circle { radius: 0f64 };
                }
                return Shape::Circle { radius: v1.unwrap() };
            }
            "Rect" => {
                let mut v1: Option<f64> = None;
                let mut e1: Option<cn_rt::json::JsonError> = None;
                let mut v2: Option<f64> = None;
                let mut e2: Option<cn_rt::json::JsonError> = None;
                if !r.read_object() {
                    return Shape::Circle { radius: 0f64 };
                }
                loop {
                    let k: Option<String> = r.next_key();
                    if k.is_none() {
                        break;
                    }
                    match k.as_deref().unwrap() {
                        "width" => {
                            v1 = Some(r.read_float());
                            e1 = r.take_error();
                        }
                        "height" => {
                            v2 = Some(r.read_float());
                            e2 = r.take_error();
                        }
                        _ => {
                            r.skip();
                        }
                    }
                }
                if e1.is_some() {
                    r.put_error(e1.unwrap());
                    return Shape::Circle { radius: 0f64 };
                }
                if v1.is_none() {
                    r.fail_member("width", "missing field");
                    return Shape::Circle { radius: 0f64 };
                }
                if e2.is_some() {
                    r.put_error(e2.unwrap());
                    return Shape::Circle { radius: 0f64 };
                }
                if v2.is_none() {
                    r.fail_member("height", "missing field");
                    return Shape::Circle { radius: 0f64 };
                }
                return Shape::Rect { width: v1.unwrap(), height: v2.unwrap() };
            }
            "Empty" => {
                if !r.read_object() {
                    return Shape::Circle { radius: 0f64 };
                }
                loop {
                    let k: Option<String> = r.next_key();
                    if k.is_none() {
                        break;
                    }
                    match k.as_deref().unwrap() {
                        _ => {
                            r.skip();
                        }
                    }
                }
                return Shape::Empty;
            }
            _ => {
                r.fail_member("kind", &cn_rt::json_unknown(k.as_deref().unwrap()));
                r.skip();
                return Shape::Circle { radius: 0f64 };
            }
        }
    }
}

// src/shapes.cn:7
#[derive(Clone, PartialEq)]
pub(crate) struct Item {
    pub(crate) id: i64,
    pub(crate) name: String,
    pub(crate) shape: Shape,
    pub(crate) tags: Vec<String>,
    pub(crate) note: Option<String>,
}

// src/shapes.cn:7
pub(crate) fn cn_show_Item(x: &Item) -> String {
    return {
        let mut cn_s1 = String::with_capacity(121);
        cn_s1.push_str("{ id: ");
        cn_rt::write_int(&mut cn_s1, x.id);
        cn_s1.push_str(", name: ");
        cn_rt::write_quoted(&mut cn_s1, &x.name);
        cn_s1.push_str(", shape: ");
        cn_show_Shape_into(&mut cn_s1, x.shape);
        cn_s1.push_str(", tags: ");
        cn_show_4_into(&mut cn_s1, &x.tags);
        cn_s1.push_str(", note: ");
        if x.note.is_none() {
            cn_s1.push_str("null");
        } else {
            cn_rt::write_quoted(&mut cn_s1, x.note.as_deref().unwrap());
        }
        cn_s1.push_str(" }");
        cn_s1
    };
}

// src/shapes.cn:7
pub(crate) fn cn_show_Item_into(cn_out: &mut String, x: &Item) {
    cn_out.push_str("{ id: ");
    cn_rt::write_int(cn_out, x.id);
    cn_out.push_str(", name: ");
    cn_rt::write_quoted(cn_out, &x.name);
    cn_out.push_str(", shape: ");
    cn_show_Shape_into(cn_out, x.shape);
    cn_out.push_str(", tags: ");
    cn_show_4_into(cn_out, &x.tags);
    cn_out.push_str(", note: ");
    if x.note.is_none() {
        cn_out.push_str("null");
    } else {
        cn_rt::write_quoted(cn_out, x.note.as_deref().unwrap());
    }
    cn_out.push_str(" }");
    return;
}

// src/shapes.cn:7
impl cn_rt::CnShow for Item {
    fn cn_show(&self, out: &mut String) {
        cn_show_Item_into(out, self)
    }
}

// src/shapes.cn:7
impl cn_rt::CnJson for Item {
    fn cn_jsonw(&self, w: &mut cn_rt::CnJsonWriter) {
        w.begin_object();
        w.key("id");
        w.write_whole(self.id);
        w.key("name");
        w.write_string(&self.name);
        w.key("shape");
        cn_rt::CnJson::cn_jsonw(&self.shape, w);
        w.key("tags");
        cn_rt::CnJson::cn_jsonw(&self.tags, w);
        if self.note.is_some() {
            w.key("note");
            w.write_string(self.note.as_deref().unwrap());
        }
        w.end_object();
    }

    fn cn_jsonr(r: &mut cn_rt::CnJsonReader<'_>) -> Self {
        let mut v1: Option<i64> = None;
        let mut e1: Option<cn_rt::json::JsonError> = None;
        let mut v2: Option<String> = None;
        let mut e2: Option<cn_rt::json::JsonError> = None;
        let mut v3: Option<Shape> = None;
        let mut e3: Option<cn_rt::json::JsonError> = None;
        let mut v4: Option<Vec<String>> = None;
        let mut e4: Option<cn_rt::json::JsonError> = None;
        let mut v5: Option<String> = None;
        let mut e5: Option<cn_rt::json::JsonError> = None;
        if !r.read_object() {
            return Item { id: 0i64, name: String::new(), shape: Shape::Circle { radius: 0f64 }, tags: Vec::<String>::new(), note: None };
        }
        loop {
            let k: Option<String> = r.next_key();
            if k.is_none() {
                break;
            }
            match k.as_deref().unwrap() {
                "id" => {
                    v1 = Some(r.read_whole(-9007199254740991i64, 9007199254740991i64));
                    e1 = r.take_error();
                }
                "name" => {
                    v2 = Some(r.read_string());
                    e2 = r.take_error();
                }
                "shape" => {
                    v3 = Some(<Shape as cn_rt::CnJson>::cn_jsonr(r));
                    e3 = r.take_error();
                }
                "tags" => {
                    v4 = Some(<Vec<String> as cn_rt::CnJson>::cn_jsonr(r));
                    e4 = r.take_error();
                }
                "note" => {
                    v5 = <Option<String> as cn_rt::CnJson>::cn_jsonr(r);
                    e5 = r.take_error();
                }
                _ => {
                    r.skip();
                }
            }
        }
        if e1.is_some() {
            r.put_error(e1.unwrap());
            return Item { id: 0i64, name: String::new(), shape: Shape::Circle { radius: 0f64 }, tags: Vec::<String>::new(), note: None };
        }
        if v1.is_none() {
            r.fail_member("id", "missing field");
            return Item { id: 0i64, name: String::new(), shape: Shape::Circle { radius: 0f64 }, tags: Vec::<String>::new(), note: None };
        }
        if e2.is_some() {
            r.put_error(e2.unwrap());
            return Item { id: 0i64, name: String::new(), shape: Shape::Circle { radius: 0f64 }, tags: Vec::<String>::new(), note: None };
        }
        if v2.is_none() {
            r.fail_member("name", "missing field");
            return Item { id: 0i64, name: String::new(), shape: Shape::Circle { radius: 0f64 }, tags: Vec::<String>::new(), note: None };
        }
        if e3.is_some() {
            r.put_error(e3.unwrap());
            return Item { id: 0i64, name: String::new(), shape: Shape::Circle { radius: 0f64 }, tags: Vec::<String>::new(), note: None };
        }
        if v3.is_none() {
            r.fail_member("shape", "missing field");
            return Item { id: 0i64, name: String::new(), shape: Shape::Circle { radius: 0f64 }, tags: Vec::<String>::new(), note: None };
        }
        if e4.is_some() {
            r.put_error(e4.unwrap());
            return Item { id: 0i64, name: String::new(), shape: Shape::Circle { radius: 0f64 }, tags: Vec::<String>::new(), note: None };
        }
        if v4.is_none() {
            r.fail_member("tags", "missing field");
            return Item { id: 0i64, name: String::new(), shape: Shape::Circle { radius: 0f64 }, tags: Vec::<String>::new(), note: None };
        }
        if e5.is_some() {
            r.put_error(e5.unwrap());
            return Item { id: 0i64, name: String::new(), shape: Shape::Circle { radius: 0f64 }, tags: Vec::<String>::new(), note: None };
        }
        return Item { id: v1.unwrap(), name: v2.unwrap(), shape: v3.unwrap(), tags: v4.unwrap(), note: v5 };
    }
}

impl Shape {
    // src/shapes.cn:16
    pub(crate) fn area(self) -> f64 {
        return match self {
            Shape::Circle { radius: r } => 3.141592653589793f64 * r * r,
            Shape::Rect { width: w, height: h } => w * h,
            Shape::Empty => 0f64,
        };
    }
}

// src/shapes.cn:25
fn largest<T: Clone>(items: &[T], mut size: impl FnMut(&T) -> f64) -> Option<T> {
    let mut best: Option<T> = None;
    let mut bestSize: f64 = -1f64;
    for item in items.iter() {
        let s: f64 = size(item);
        if s > bestSize {
            best = Some(item.clone());
            bestSize = s;
        }
    }
    return best;
}

// src/shapes.cn:38
fn rename(item: &mut Item, name: String) {
    item.name = name;
    cn_rt::push(&mut item.tags, "renamed".to_string());
}

// src/shapes.cn:43
fn describe(item: &Item) -> String {
    let note: &str = item.note.as_deref().unwrap_or("no note");
    return {
        let mut cn_s1 = String::with_capacity(71);
        cn_s1.push_str("#");
        cn_rt::write_int(&mut cn_s1, item.id);
        cn_s1.push_str(" ");
        cn_s1.push_str(&item.name);
        cn_s1.push_str(": ");
        cn_rt::write_float(&mut cn_s1, item.shape.area());
        cn_s1.push_str(" (");
        cn_s1.push_str(note);
        cn_s1.push_str(")");
        cn_s1
    };
}

// src/shapes.cn:43
fn cn_describe_into(cn_out: &mut String, item: &Item) {
    let note: &str = item.note.as_deref().unwrap_or("no note");
    cn_out.push_str("#");
    cn_rt::write_int(cn_out, item.id);
    cn_out.push_str(" ");
    cn_out.push_str(&item.name);
    cn_out.push_str(": ");
    cn_rt::write_float(cn_out, item.shape.area());
    cn_out.push_str(" (");
    cn_out.push_str(note);
    cn_out.push_str(")");
    return;
}

// src/shapes.cn:48
fn check(item: &Item) -> Result<Item, cn_rt::CnError> {
    if item.id < 0i64 {
        return Err(cn_rt::CnError::new("negative id"));
    }
    return Ok(item.clone());
}

// src/shapes.cn:55
fn firstValid(items: &[Item]) -> Result<String, cn_rt::CnError> {
    let first: &Item = match items.get(0) {
        Some(cn_v) => cn_v,
        None => return Err(cn_rt::CnError::new("empty")),
    };
    let item: Item = check(first)?;
    return Ok(describe(&item));
}

// src/shapes.cn:61
pub(crate) fn main() {
    let mut items: Vec<Item> = vec![
        Item { id: 1i64, name: "disc".to_string(), shape: Shape::Circle { radius: 2f64 }, tags: Vec::<String>::new(), note: None },
        Item { id: 2i64, name: "card".to_string(), shape: Shape::Rect { width: 3f64, height: 4.5f64 }, tags: vec!["flat".to_string()], note: Some("blue".to_string()) },
    ];
    rename(&mut items[0], "wheel".to_string());
    let mut byTag: cn_rt::CnMap<String, i64> = cn_rt::CnMap::new();
    for item in items.iter() {
        for tag in item.tags.iter() {
            {
                let mut cn_e = byTag.entry(tag);
                cn_e.set(cn_rt::int_add(cn_e.get().copied().unwrap_or(0i64), 1i64));
            }
        }
    }
    let big: Option<Item> = largest(&items, |item: &Item| item.shape.area());
    if big.is_some() {
        cn_rt::print(|cn_o| cn_describe_into(cn_o, big.as_ref().unwrap()));
    }
    cn_rt::print(|cn_o| cn_show_8_into(cn_o, &byTag));
    match firstValid(&items) {
        Ok(text) => {
            cn_rt::print(|cn_o| cn_o.push_str(&text));
        }
        Err(error) => {
            cn_rt::print(|cn_o| {
                cn_o.push_str("error: ");
                cn_o.push_str(&error.message);
            });
        }
    }
    match firstValid(&Vec::<Item>::new()) {
        Ok(text) => {
            cn_rt::print(|cn_o| cn_o.push_str(&text));
        }
        Err(error) => {
            cn_rt::print(|cn_o| {
                cn_o.push_str("error: ");
                cn_o.push_str(&error.message);
            });
        }
    }
}

// src/shapes.cn:61
pub fn cn_main(args: impl IntoIterator<Item = std::ffi::OsString>) -> i32 {
    cn_rt::cn_start();
    crate::canoa::cn_isolate();
    cn_rt::cn_set_args(args);
    cn_rt::cn_main_task(|| main());
    cn_rt::cn_end(0)
}

// src/shapes.cn:7
fn cn_show_4(x: &[String]) -> String {
    let mut s: String = String::new();
    s.push_str("[");
    for (i, e) in (0_i64..).zip(x.iter()) {
        if i > 0i64 {
            s.push_str(", ");
        }
        cn_rt::write_quoted(&mut s, e);
    }
    s.push_str("]");
    return s;
}

// src/shapes.cn:7
fn cn_show_4_into(cn_out: &mut String, x: &[String]) {
    cn_out.push_str("[");
    for (i, e) in (0_i64..).zip(x.iter()) {
        if i > 0i64 {
            cn_out.push_str(", ");
        }
        cn_rt::write_quoted(cn_out, e);
    }
    cn_out.push_str("]");
    return;
}

// src/shapes.cn:79
fn cn_show_8(x: &cn_rt::CnMap<String, i64>) -> String {
    let mut s: String = String::new();
    s.push_str("Map {");
    let mut n: i64 = 0i64;
    for (k, v) in x.iter() {
        s.push_str(if n == 0i64 { " " } else { ", " });
        n = n.wrapping_add(1i64);
        cn_rt::write_quoted(&mut s, k);
        s.push_str(": ");
        cn_rt::write_int(&mut s, *v);
    }
    s.push_str(if n == 0i64 { "}" } else { " }" });
    return s;
}

// src/shapes.cn:79
fn cn_show_8_into(cn_out: &mut String, x: &cn_rt::CnMap<String, i64>) {
    cn_out.push_str("Map {");
    let mut n: i64 = 0i64;
    for (k, v) in x.iter() {
        cn_out.push_str(if n == 0i64 { " " } else { ", " });
        n = n.wrapping_add(1i64);
        cn_rt::write_quoted(cn_out, k);
        cn_out.push_str(": ");
        cn_rt::write_int(cn_out, *v);
    }
    cn_out.push_str(if n == 0i64 { "}" } else { " }" });
    return;
}
```

### 15.3 The root file and the project files

`<out>/cn_root.rs`:

```rust
// Generated by canoa from canoa.json. Do not edit.
#[allow(dead_code, unused_variables, unused_assignments, unreachable_code, bindings_with_variant_name, non_snake_case, non_camel_case_types, non_upper_case_globals)]
#[forbid(unsafe_code)]
pub mod canoa {
    pub mod cn_rt {
        include!("cn_rt.rs");
    }
    pub mod cn_rec {
        include!("cn_rec.rs");
    }
    pub mod shapes {
        include!("shapes.cn.rs");
    }

    // canoa.json
    pub fn cn_isolate() {
        cn_rt::isolate()
    }
}
```

`<out>/cn_rec.rs` (the sample has no inline record type):

```rust
// Generated by canoa from canoa.json. Do not edit.
```

### 15.4 The runtime items of the sample

`<out>/cn_rt.rs`, with the parts `core`, `text`, `error`, `map`, `show`, `compare` and `json` as the sample uses them. In this file the number functions of the sample (`write_int`, `write_float` with its private helpers `StackBuf`, `sci_digits` and `reads_back`, `int_add`, `float_compare`) stand in the part `text`; the full runtime has them in `num`.

```rust
// Generated by canoa from canoa.json. Do not edit.
// The runtime parts that the module `shapes` uses: core, text, error, map, show, compare, json.

// ---- part core ----

use std::cell::{Cell, RefCell};
use std::io::Write;

const _: () = assert!(usize::BITS == 64);

/// The payload of the panic of a trap.
pub struct CnTrap {
    pub line: String,
}

struct CnState {
    under_main: Cell<bool>,
    terminal: Cell<bool>,
    testing: Cell<bool>,
    isolate: Cell<bool>,
    unobserved: Cell<bool>,
    out: RefCell<Vec<u8>>,
    args: RefCell<Vec<String>>,
}

thread_local! {
    static CN: CnState = const {
        CnState {
            under_main: Cell::new(false),
            terminal: Cell::new(false),
            testing: Cell::new(false),
            isolate: Cell::new(false),
            unobserved: Cell::new(false),
            out: RefCell::new(Vec::new()),
            args: RefCell::new(Vec::new()),
        }
    };
}

static ISOLATE: std::sync::OnceLock<std::thread::ThreadId> = std::sync::OnceLock::new();

const OUT_MAX: usize = 65536;

/// Raises a trap: `canoa: trap: <text>`.
pub fn trap(text: &str) -> ! {
    let mut line = String::with_capacity(13 + text.len());
    line.push_str("canoa: trap: ");
    line.push_str(text);
    std::panic::panic_any(CnTrap { line })
}

/// `crate::canoa::cn_isolate()` calls this function.
pub fn isolate() {
    let id = std::thread::current().id();
    let first = *ISOLATE.get_or_init(|| id);
    if cfg!(debug_assertions) && first != id {
        trap("wrong thread");
    }
    CN.with(|s| s.isolate.set(true));
}

fn on_isolate() -> bool {
    CN.with(|s| s.isolate.get())
}

/// The debug check of a use of module state (execution.md, section 4.8).
#[inline(always)]
pub fn check_thread() {
    if cfg!(debug_assertions) && !on_isolate() {
        trap("wrong thread");
    }
}

fn write_stdout(bytes: &[u8]) {
    let mut o = std::io::stdout().lock();
    let _ = o.write_all(bytes);
    let _ = o.flush();
}

fn write_stderr(bytes: &[u8]) {
    let _ = std::io::stderr().lock().write_all(bytes);
}

thread_local! {
    /// Whether `CnState::out` holds lines. Each `extern fn` asks for it.
    static WAITING: Cell<bool> = const { Cell::new(false) };
}

/// Flush points 1 to 6 and the park hook: writes out the buffer of `print`.
/// With an empty buffer it is one test of a flag.
#[inline(always)]
pub fn cn_flush() {
    if WAITING.get() {
        write_waiting();
    }
}

#[cold]
#[inline(never)]
fn write_waiting() {
    WAITING.set(false);
    CN.with(|s| {
        let mut out = s.out.borrow_mut();
        write_stdout(&out);
        out.clear();
    });
}

/// `print(x)`: `f` writes the text of `x`; the runtime adds U+000A.
pub fn print(f: impl FnOnce(&mut String)) {
    let mut line = String::new();
    f(&mut line);
    line.push('\n');
    CN.with(|s| {
        if !s.under_main.get() || !s.isolate.get() || s.terminal.get() {
            if s.under_main.get() && s.isolate.get() {
                cn_flush();
            }
            write_stdout(line.as_bytes());
            return;
        }
        if s.out.borrow().len() + line.len() > OUT_MAX {
            cn_flush();
        }
        if line.len() > OUT_MAX {
            write_stdout(line.as_bytes());
        } else {
            s.out.borrow_mut().extend_from_slice(line.as_bytes());
            WAITING.set(true);
        }
    });
}

/// The trap line of a panic payload (execution.md, sections 5.5 and 5.6).
pub fn trap_line(p: &(dyn std::any::Any + Send)) -> String {
    if let Some(t) = p.downcast_ref::<CnTrap>() {
        return t.line.clone();
    }
    let text = match p.downcast_ref::<String>() {
        Some(s) => s.as_str(),
        None => p.downcast_ref::<&str>().copied().unwrap_or(""),
    };
    if text.starts_with("index out of bounds: ") {
        "canoa: trap: index out of range".to_string()
    } else {
        "canoa: trap: foreign exception".to_string()
    }
}

/// Flush, write the trap line in one write, end with 70.
pub fn cn_trap_exit(line: &str) -> ! {
    cn_flush();
    let mut bytes = Vec::with_capacity(line.len() + 1);
    bytes.extend_from_slice(line.as_bytes());
    bytes.push(b'\n');
    write_stderr(&bytes);
    std::process::exit(70)
}

/// Steps 1 and 2 of the start function.
pub fn cn_start() {
    use std::io::IsTerminal;
    CN.with(|s| {
        s.under_main.set(true);
        s.terminal.set(std::io::stdout().is_terminal());
    });
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if !on_isolate() {
            prev(info);
            return;
        }
        if cfg!(panic = "abort") {
            cn_trap_exit(&trap_line(info.payload()));
        }
    }));
}

/// Step 4: the arguments of the program.
pub fn cn_set_args(args: impl IntoIterator<Item = std::ffi::OsString>) {
    let list: Vec<String> = args.into_iter().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    CN.with(|s| *s.args.borrow_mut() = list);
}

/// Steps 6 and 7: `main` inside the boundary of the main task.
pub fn cn_main_task<R>(f: impl FnOnce() -> R) -> R {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(v) => v,
        Err(p) => cn_trap_exit(&trap_line(&*p)),
    }
}

/// Step 8 for `main(): int`.
pub fn cn_status(v: i64) -> i32 {
    if (0..=255).contains(&v) {
        v as i32
    } else {
        cn_trap_exit("canoa: trap: conversion out of range")
    }
}

/// Steps 9 to 12 of a program that does not use async.
pub fn cn_end(status: i32) -> i32 {
    let status = if CN.with(|s| s.unobserved.get()) { 70 } else { status };
    cn_flush();
    status
}

/// Stops the process when a collection would reach 2^31 elements (TYP3).
#[inline(always)]
pub fn grow(len: usize) {
    if len >= 2147483648 {
        std::process::abort();
    }
}

/// `xs.push(v)`: tests the length only on the growth path.
#[inline(always)]
pub fn push<T>(xs: &mut Vec<T>, v: T) {
    if xs.len() == xs.capacity() {
        grow(xs.len() + 1);
    }
    xs.push(v);
}

// ---- part text ----

/// The nested text of a `string` (STR7).
pub fn write_quoted(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        write_escaped(out, c);
    }
    out.push('"');
}

fn write_escaped(out: &mut String, c: char) {
    match c {
        '"' => out.push_str("\\\""),
        '\\' => out.push_str("\\\\"),
        '\n' => out.push_str("\\n"),
        '\r' => out.push_str("\\r"),
        '\t' => out.push_str("\\t"),
        c if (c as u32) < 0x20 => {
            out.push_str("\\u{");
            write_hex(out, c as u32);
            out.push('}');
        }
        c => out.push(c),
    }
}

fn write_hex(out: &mut String, mut n: u32) {
    let mut buf = [0u8; 8];
    let mut i = buf.len();
    loop {
        i -= 1;
        buf[i] = b"0123456789abcdef"[(n & 15) as usize];
        n >>= 4;
        if n == 0 {
            break;
        }
    }
    for &b in &buf[i..] {
        out.push(b as char);
    }
}

/// The text of a whole number (NUM5, section 7.1).
pub fn write_int(out: &mut String, x: i64) {
    let mut buf = [0u8; 20];
    let mut i = buf.len();
    let mut n = x.unsigned_abs();
    loop {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    if x < 0 {
        out.push('-');
    }
    for &b in &buf[i..] {
        out.push(b as char);
    }
}

/// A buffer on the stack for `write!` (no `String` of its own, STR4).
struct StackBuf {
    b: [u8; 40],
    n: usize,
}

impl std::fmt::Write for StackBuf {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        let end = self.n + s.len();
        if end > self.b.len() {
            return Err(std::fmt::Error);
        }
        self.b[self.n..end].copy_from_slice(s.as_bytes());
        self.n = end;
        Ok(())
    }
}

/// The digits and the decimal exponent of `{:e}`, or of `{:.*e}` with `p` digits after the point.
fn sci_digits(a: f64, p: Option<usize>, d: &mut [u8; 20]) -> (usize, i32) {
    use std::fmt::Write;
    let mut b = StackBuf { b: [0; 40], n: 0 };
    let _ = match p {
        None => write!(b, "{:e}", a),
        Some(p) => write!(b, "{:.*e}", p, a),
    };
    let (mut k, mut e, mut neg, mut in_exp) = (0, 0i32, false, false);
    for &c in &b.b[..b.n] {
        if in_exp {
            if c == b'-' {
                neg = true;
            } else {
                e = e * 10 + (c - b'0') as i32;
            }
        } else if c == b'e' {
            in_exp = true;
        } else if c != b'.' {
            d[k] = c;
            k += 1;
        }
    }
    while k > 1 && d[k - 1] == b'0' {
        k -= 1;
    }
    (k, if neg { -e } else { e })
}

/// Whether the digits `d` with the exponent `e` read back as `a`.
fn reads_back(d: &[u8], e: i32, a: f64) -> bool {
    use std::fmt::Write;
    let mut b = StackBuf { b: [0; 40], n: 0 };
    let _ = b.write_str(std::str::from_utf8(&d[..1]).unwrap_or("0"));
    let _ = b.write_str(".");
    let _ = b.write_str(std::str::from_utf8(&d[1..]).unwrap_or(""));
    let _ = write!(b, "e{}", e);
    std::str::from_utf8(&b.b[..b.n]).ok().and_then(|s| s.parse::<f64>().ok()) == Some(a)
}

/// The text of a `float` (NUM5, section 7.2): ECMAScript Number::toString.
pub fn write_float(out: &mut String, x: f64) {
    if x.is_nan() {
        out.push_str("NaN");
        return;
    }
    if x == 0.0 {
        out.push('0');
        return;
    }
    if x < 0.0 {
        out.push('-');
    }
    let a = x.abs();
    if a.is_infinite() {
        out.push_str("Infinity");
        return;
    }
    if a < 9007199254740992.0 && a == a.trunc() {
        write_int(out, a as i64);
        return;
    }
    let mut d = [0u8; 20];
    let (mut k, mut e) = sci_digits(a, None, &mut d);
    let bits = a.to_bits();
    let field = ((bits >> 52) & 0x7ff) as i32;
    let sig = if field == 0 { bits & 0xf_ffff_ffff_ffff } else { (bits & 0xf_ffff_ffff_ffff) | (1 << 52) };
    if k > 1 && (d[k - 1] - b'0') % 2 == 1 && field.max(1) - 1075 + sig.trailing_zeros() as i32 >= -25 {
        let mut t = [0u8; 20];
        let (tk, te) = sci_digits(a, Some(k - 1), &mut t);
        if (t[..tk] != d[..k] || te != e) && reads_back(&t[..tk], te, a) {
            d = t;
            k = tk;
            e = te;
        }
    }
    let ds = std::str::from_utf8(&d[..k]).unwrap_or("0");
    let n = e + 1;
    let k = k as i32;
    if k <= n && n <= 21 {
        out.push_str(ds);
        for _ in 0..(n - k) {
            out.push('0');
        }
    } else if 0 < n && n <= 21 {
        out.push_str(&ds[..n as usize]);
        out.push('.');
        out.push_str(&ds[n as usize..]);
    } else if -6 < n && n <= 0 {
        out.push_str("0.");
        for _ in 0..(-n) {
            out.push('0');
        }
        out.push_str(ds);
    } else {
        out.push_str(&ds[..1]);
        if k > 1 {
            out.push('.');
            out.push_str(&ds[1..]);
        }
        out.push('e');
        out.push(if n - 1 >= 0 { '+' } else { '-' });
        write_int(out, (n - 1).abs() as i64);
    }
}

/// `compare` on floats (VAL10).
#[inline(always)]
pub fn float_compare(a: f64, b: f64) -> i64 {
    if a < b {
        -1
    } else if a > b {
        1
    } else if a == b {
        0
    } else if a.is_nan() && b.is_nan() {
        0
    } else if a.is_nan() {
        1
    } else {
        -1
    }
}

/// Checked `+` on `int` (NUM1).
#[inline(always)]
pub fn int_add(a: i64, b: i64) -> i64 {
    let r = a + b;
    if r > 9007199254740991 || r < -9007199254740991 {
        trap("integer overflow");
    }
    r
}

// ---- part error ----

/// The prelude type `Error` (ERR5).
#[derive(Clone, PartialEq)]
pub struct CnError {
    pub name: String,
    pub message: String,
}

impl CnError {
    /// `Error(message)`: the name is "Error".
    pub fn new(message: &str) -> CnError {
        CnError { name: "Error".to_string(), message: message.to_string() }
    }
}

// ---- part map ----

/// The ordered map of TGT3.
#[derive(Clone)]
pub struct CnMap<K, V> {
    entries: Vec<Option<(u64, K, V)>>,
    table: Vec<u32>,
    live: usize,
    hasher: std::hash::RandomState,
}

const EMPTY: u32 = u32::MAX;

/// The place of one key: one hash and one probe (TGT3).
pub struct CnEntry<'a, 'q, K, V, Q: ?Sized> {
    map: &'a mut CnMap<K, V>,
    key: &'q Q,
    hash: u64,
    slot: usize,
    found: Option<usize>,
}

impl<K: std::hash::Hash + Eq, V> CnMap<K, V> {
    pub fn new() -> CnMap<K, V> {
        CnMap { entries: Vec::new(), table: Vec::new(), live: 0, hasher: std::hash::RandomState::new() }
    }

    /// `m.size`
    pub fn len(&self) -> usize {
        self.live
    }

    fn hash_of<Q: std::hash::Hash + ?Sized>(&self, key: &Q) -> u64 {
        use std::hash::BuildHasher;
        self.hasher.hash_one(key)
    }

    /// The slot of `key` (its entry, when present) or the empty slot where it goes.
    fn probe<Q>(&self, key: &Q, hash: u64) -> (usize, Option<usize>)
    where
        K: std::borrow::Borrow<Q>,
        Q: Eq + ?Sized,
    {
        let mask = self.table.len() - 1;
        let mut slot = (hash as usize) & mask;
        loop {
            let pos = self.table[slot];
            if pos == EMPTY {
                return (slot, None);
            }
            if let Some((h, k, _)) = &self.entries[pos as usize] {
                if *h == hash && k.borrow() == key {
                    return (slot, Some(pos as usize));
                }
            }
            slot = (slot + 1) & mask;
        }
    }

    /// Makes room for one more entry: grows the table, or packs the holes.
    fn reserve_one(&mut self) {
        if (self.entries.len() + 1) * 2 <= self.table.len() {
            return;
        }
        if self.live * 2 <= self.entries.len() && !self.entries.is_empty() {
            self.entries.retain(|e| e.is_some());
        }
        let mut size = 8;
        while size < (self.live + 1) * 4 {
            size *= 2;
        }
        self.table = vec![EMPTY; size];
        let mask = size - 1;
        for (i, e) in self.entries.iter().enumerate() {
            if let Some((h, _, _)) = e {
                let mut slot = (*h as usize) & mask;
                while self.table[slot] != EMPTY {
                    slot = (slot + 1) & mask;
                }
                self.table[slot] = i as u32;
            }
        }
    }

    /// `m.get(k)`: a view of the value.
    pub fn get<Q>(&self, key: &Q) -> Option<&V>
    where
        K: std::borrow::Borrow<Q>,
        Q: std::hash::Hash + Eq + ?Sized,
    {
        if self.live == 0 {
            return None;
        }
        let (_, found) = self.probe(key, self.hash_of(key));
        match found {
            Some(i) => self.entries[i].as_ref().map(|e| &e.2),
            None => None,
        }
    }

    /// `m.set(k, f(m.get(k) ?? d))`: one lookup for the read and the write.
    pub fn entry<'a, 'q, Q>(&'a mut self, key: &'q Q) -> CnEntry<'a, 'q, K, V, Q>
    where
        K: std::borrow::Borrow<Q>,
        Q: std::hash::Hash + Eq + std::borrow::ToOwned<Owned = K> + ?Sized,
    {
        self.reserve_one();
        let hash = self.hash_of(key);
        let (slot, found) = self.probe(key, hash);
        CnEntry { map: self, key, hash, slot, found }
    }

    /// The entries in insertion order.
    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.entries.iter().filter_map(|e| e.as_ref().map(|(_, k, v)| (k, v)))
    }
}

impl<'a, 'q, K, V, Q> CnEntry<'a, 'q, K, V, Q>
where
    K: std::borrow::Borrow<Q>,
    Q: std::borrow::ToOwned<Owned = K> + ?Sized,
{
    /// The value of the key before the write.
    pub fn get(&self) -> Option<&V> {
        self.found.and_then(|i| self.map.entries[i].as_ref().map(|e| &e.2))
    }

    /// Stores the value; clones the key only when it is new.
    pub fn set(&mut self, value: V) {
        match self.found {
            Some(i) => {
                if let Some(e) = &mut self.map.entries[i] {
                    e.2 = value;
                }
            }
            None => {
                grow(self.map.live + 1);
                let i = self.map.entries.len();
                self.map.entries.push(Some((self.hash, self.key.to_owned(), value)));
                self.map.table[self.slot] = i as u32;
                self.map.live += 1;
                self.found = Some(i);
            }
        }
    }
}

impl<K: std::hash::Hash + Eq, V: PartialEq> PartialEq for CnMap<K, V> {
    /// Same entries, order ignored (TYP7).
    fn eq(&self, other: &Self) -> bool {
        self.live == other.live && self.iter().all(|(k, v)| other.get(k) == Some(v))
    }
}

// ---- part show ----

/// The text of STR7, for the `Display` bound of TYP13.
pub trait CnShow {
    /// The text at the top level.
    fn cn_show(&self, out: &mut String);
    /// The text inside another value.
    fn cn_inner(&self, out: &mut String) {
        self.cn_show(out)
    }
}

impl CnShow for i64 {
    fn cn_show(&self, out: &mut String) {
        write_int(out, *self)
    }
}

impl CnShow for f64 {
    fn cn_show(&self, out: &mut String) {
        write_float(out, *self)
    }
}

impl CnShow for String {
    fn cn_show(&self, out: &mut String) {
        out.push_str(self)
    }
    fn cn_inner(&self, out: &mut String) {
        write_quoted(out, self)
    }
}

impl<T: CnShow> CnShow for Option<T> {
    fn cn_show(&self, out: &mut String) {
        match self {
            Some(v) => v.cn_show(out),
            None => out.push_str("null"),
        }
    }
    fn cn_inner(&self, out: &mut String) {
        match self {
            Some(v) => v.cn_inner(out),
            None => out.push_str("null"),
        }
    }
}

impl<T: CnShow> CnShow for Vec<T> {
    fn cn_show(&self, out: &mut String) {
        out.push('[');
        for (i, e) in self.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            e.cn_inner(out);
        }
        out.push(']');
    }
}

// ---- part compare ----

/// The order of TYP7, for the `Comparable` bound of TYP13.
pub trait CnCompare {
    /// -1, 0 or 1 (VAL10).
    fn cn_cmp(&self, other: &Self) -> i64;
}

impl CnCompare for i64 {
    fn cn_cmp(&self, other: &Self) -> i64 {
        (*self > *other) as i64 - (*self < *other) as i64
    }
}

impl CnCompare for f64 {
    fn cn_cmp(&self, other: &Self) -> i64 {
        float_compare(*self, *other)
    }
}

// ---- part json ----

/// The types of the module `std:json`.
pub mod json {
    /// `json.JsonError`
    #[derive(Clone, PartialEq)]
    pub struct JsonError {
        pub message: String,
        pub path: String,
    }
}

/// The codec of the `Json` bound of TYP13 (STD3).
pub trait CnJson: Sized {
    fn cn_jsonw(&self, w: &mut CnJsonWriter);
    fn cn_jsonr(r: &mut CnJsonReader<'_>) -> Self;
    /// `IsNull`: true only for an optional that holds no value.
    fn cn_is_null(&self) -> bool {
        false
    }
}

/// The JSON writer (STD3, section 17.3).
pub struct CnJsonWriter {
    out: String,
    comma: bool,
}

impl CnJsonWriter {
    pub fn new() -> CnJsonWriter {
        CnJsonWriter { out: String::new(), comma: false }
    }
    fn sep(&mut self) {
        if self.comma {
            self.out.push(',');
        }
    }
    pub fn write_null(&mut self) {
        self.sep();
        self.out.push_str("null");
        self.comma = true;
    }
    pub fn write_bool(&mut self, x: bool) {
        self.sep();
        self.out.push_str(if x { "true" } else { "false" });
        self.comma = true;
    }
    pub fn write_whole(&mut self, x: i64) {
        self.sep();
        write_int(&mut self.out, x);
        self.comma = true;
    }
    pub fn write_float(&mut self, x: f64) {
        self.sep();
        if x.is_finite() {
            write_float(&mut self.out, x);
        } else {
            self.out.push_str("null");
        }
        self.comma = true;
    }
    pub fn write_string(&mut self, s: &str) {
        self.sep();
        json_quote(&mut self.out, s);
        self.comma = true;
    }
    pub fn begin_object(&mut self) {
        self.sep();
        self.out.push('{');
        self.comma = false;
    }
    pub fn key(&mut self, name: &str) {
        self.sep();
        json_quote(&mut self.out, name);
        self.out.push(':');
        self.comma = false;
    }
    pub fn end_object(&mut self) {
        self.out.push('}');
        self.comma = true;
    }
    pub fn begin_array(&mut self) {
        self.sep();
        self.out.push('[');
        self.comma = false;
    }
    pub fn end_array(&mut self) {
        self.out.push(']');
        self.comma = true;
    }
    pub fn finish(self) -> String {
        self.out
    }
}

/// A JSON string with the escapes of STD3.
pub fn json_quote(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 => {
                out.push_str("\\u00");
                out.push(b"0123456789abcdef"[(c as usize) >> 4] as char);
                out.push(b"0123456789abcdef"[(c as usize) & 15] as char);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// The message of an unknown variant: the value as `encode` writes it.
pub fn json_unknown(t: &str) -> String {
    let mut m = String::from("unknown variant ");
    json_quote(&mut m, t);
    m
}

/// The message of an unknown whole-number variant.
pub fn json_unknown_whole(t: i64) -> String {
    let mut m = String::from("unknown variant ");
    write_int(&mut m, t);
    m
}

enum Seg {
    Key(String),
    Member(String),
    Index(usize),
}

/// The JSON reader (STD3, sections 17.4 and 17.5; ir.md, section 7).
pub struct CnJsonReader<'a> {
    s: &'a [u8],
    i: usize,
    bad: bool,
    absent: bool,
    err: Option<json::JsonError>,
    path: Vec<Seg>,
    first: Vec<bool>,
    half: bool,
    map_half: Vec<bool>,
}

/// The kind of a value, for `expected <E>, found <F>`.
fn found(b: u8) -> &'static str {
    match b {
        b'n' => "null",
        b't' | b'f' => "a boolean",
        b'"' => "a string",
        b'[' => "an array",
        b'{' => "an object",
        _ => "a number",
    }
}

impl<'a> CnJsonReader<'a> {
    pub fn new(text: &'a str) -> CnJsonReader<'a> {
        CnJsonReader { s: text.as_bytes(), i: 0, bad: false, absent: false, err: None, path: Vec::new(), first: Vec::new(), half: false, map_half: Vec::new() }
    }

    fn path_text(&self, extra: Option<&str>) -> String {
        let mut p = String::from("$");
        let push = |p: &mut String, seg: &Seg| match seg {
            Seg::Key(k) => {
                p.push('.');
                p.push_str(k);
            }
            Seg::Member(k) => {
                p.push('[');
                json_quote(p, k);
                p.push(']');
            }
            Seg::Index(i) => {
                p.push('[');
                write_int(p, *i as i64);
                p.push(']');
            }
        };
        for seg in &self.path {
            push(&mut p, seg);
        }
        if let Some(name) = extra {
            push(&mut p, &Seg::Key(name.to_string()));
        }
        p
    }

    /// `Fail`: keeps the error of the part that is being read.
    pub fn fail(&mut self, message: &str) {
        if !self.bad && self.err.is_none() {
            let path = self.path_text(None);
            self.err = Some(json::JsonError { message: message.to_string(), path });
        }
    }

    /// `Fail` with the path of the member `name` of the object just read.
    pub fn fail_member(&mut self, name: &str, message: &str) {
        if !self.bad && self.err.is_none() {
            let path = self.path_text(Some(name));
            self.err = Some(json::JsonError { message: message.to_string(), path });
        }
    }

    pub fn take_error(&mut self) -> Option<json::JsonError> {
        if self.bad { None } else { self.err.take() }
    }

    pub fn put_error(&mut self, e: json::JsonError) {
        if !self.bad && self.err.is_none() {
            self.err = Some(e);
        }
    }

    /// `Absent`: a reader of a member that the text does not have.
    pub fn absent(&self, name: &str) -> CnJsonReader<'static> {
        let mut path: Vec<Seg> = self
            .path
            .iter()
            .map(|s| match s {
                Seg::Key(k) => Seg::Key(k.clone()),
                Seg::Member(k) => Seg::Member(k.clone()),
                Seg::Index(i) => Seg::Index(*i),
            })
            .collect();
        if !name.is_empty() {
            path.push(Seg::Key(name.to_string()));
        }
        CnJsonReader { s: b"", i: 0, bad: false, absent: true, err: None, path, first: Vec::new(), half: false, map_half: Vec::new() }
    }

    fn ws(&mut self) {
        while self.i < self.s.len() && matches!(self.s[self.i], b' ' | b'\t' | b'\n' | b'\r') {
            self.i += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.ws();
        self.s.get(self.i).copied()
    }

    fn grammar(&mut self) {
        self.bad = true;
        self.i = self.s.len();
    }

    /// Reads a literal word; false and a grammar error when it does not match.
    fn word(&mut self, w: &[u8]) -> bool {
        if self.s[self.i..].starts_with(w) {
            self.i += w.len();
            true
        } else {
            self.grammar();
            false
        }
    }

    /// The text of a number that matches the grammar.
    fn number_text(&mut self) -> Option<&'a str> {
        let s = self.s;
        let start = self.i;
        let mut i = self.i;
        let digits = |i: &mut usize| {
            let b = *i;
            while *i < s.len() && s[*i].is_ascii_digit() {
                *i += 1;
            }
            *i > b
        };
        if i < s.len() && s[i] == b'-' {
            i += 1;
        }
        if i < s.len() && s[i] == b'0' {
            i += 1;
        } else if !digits(&mut i) {
            self.grammar();
            return None;
        }
        if i < s.len() && s[i] == b'.' {
            i += 1;
            if !digits(&mut i) {
                self.grammar();
                return None;
            }
        }
        if i < s.len() && (s[i] == b'e' || s[i] == b'E') {
            i += 1;
            if i < s.len() && (s[i] == b'+' || s[i] == b'-') {
                i += 1;
            }
            if !digits(&mut i) {
                self.grammar();
                return None;
            }
        }
        self.i = i;
        std::str::from_utf8(&s[start..i]).ok()
    }

    /// A string at `self.i`; each half of a surrogate pair becomes U+FFFD and sets `half`.
    fn string_text(&mut self) -> Option<String> {
        self.half = false;
        let s = self.s;
        let mut i = self.i + 1;
        let mut out = String::new();
        let hex4 = |i: usize| -> Option<u32> {
            let h = s.get(i..i + 4)?;
            u32::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok().filter(|_| h.iter().all(|b| b.is_ascii_hexdigit()))
        };
        loop {
            let Some(&b) = s.get(i) else {
                self.grammar();
                return None;
            };
            match b {
                b'"' => {
                    self.i = i + 1;
                    return Some(out);
                }
                b'\\' => {
                    let Some(&e) = s.get(i + 1) else {
                        self.grammar();
                        return None;
                    };
                    i += 2;
                    match e {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let Some(u) = hex4(i) else {
                                self.grammar();
                                return None;
                            };
                            i += 4;
                            if (0xD800..0xDC00).contains(&u) && s.get(i) == Some(&b'\\') && s.get(i + 1) == Some(&b'u') {
                                if let Some(l) = hex4(i + 2).filter(|l| (0xDC00..0xE000).contains(l)) {
                                    i += 6;
                                    out.push(char::from_u32(0x10000 + ((u - 0xD800) << 10) + (l - 0xDC00)).unwrap_or('\u{FFFD}'));
                                    continue;
                                }
                            }
                            match char::from_u32(u) {
                                Some(c) => out.push(c),
                                None => {
                                    self.half = true;
                                    out.push('\u{FFFD}');
                                }
                            }
                        }
                        _ => {
                            self.grammar();
                            return None;
                        }
                    }
                }
                0..=0x1F => {
                    self.grammar();
                    return None;
                }
                _ => {
                    // The text is a Rust string, so a scalar is whole UTF-8.
                    let len = match b {
                        0..=0x7F => 1,
                        0xC0..=0xDF => 2,
                        0xE0..=0xEF => 3,
                        _ => 4,
                    };
                    out.push_str(std::str::from_utf8(&s[i..i + len]).unwrap_or("\u{FFFD}"));
                    i += len;
                }
            }
        }
    }

    /// `Skip`: one value with the grammar check only, no recursion and no depth limit.
    pub fn skip(&mut self) {
        let mut stack: Vec<u8> = Vec::new();
        loop {
            if self.bad {
                return;
            }
            match self.peek() {
                Some(b'{') => {
                    self.i += 1;
                    if self.peek() == Some(b'}') {
                        self.i += 1;
                    } else {
                        stack.push(b'}');
                        self.member_key();
                        continue;
                    }
                }
                Some(b'[') => {
                    self.i += 1;
                    if self.peek() == Some(b']') {
                        self.i += 1;
                    } else {
                        stack.push(b']');
                        continue;
                    }
                }
                Some(b'"') => {
                    self.string_text();
                }
                Some(b't') => {
                    self.word(b"true");
                }
                Some(b'f') => {
                    self.word(b"false");
                }
                Some(b'n') => {
                    self.word(b"null");
                }
                Some(_) => {
                    self.number_text();
                }
                None => self.grammar(),
            }
            // After a value: close containers or read the next element.
            loop {
                if self.bad {
                    return;
                }
                let Some(&close) = stack.last() else { return };
                match self.peek() {
                    Some(b',') => {
                        self.i += 1;
                        if close == b'}' {
                            self.member_key();
                        }
                        break;
                    }
                    Some(c) if c == close => {
                        self.i += 1;
                        stack.pop();
                    }
                    _ => {
                        self.grammar();
                        return;
                    }
                }
            }
        }
    }

    /// A key and its `:`, inside an object.
    fn member_key(&mut self) -> Option<String> {
        if self.peek() != Some(b'"') {
            self.grammar();
            return None;
        }
        let k = self.string_text()?;
        if self.peek() != Some(b':') {
            self.grammar();
            return None;
        }
        self.i += 1;
        Some(k)
    }

    /// The kind check of one value: true when the next value starts with one of `starts`.
    fn expect(&mut self, starts: &[u8], what: &str) -> bool {
        if self.bad {
            return false;
        }
        if self.absent {
            self.fail("missing field");
            return false;
        }
        match self.peek() {
            Some(b) if starts.contains(&b) => true,
            Some(b) => {
                let mut m = String::from("expected ");
                m.push_str(what);
                m.push_str(", found ");
                m.push_str(found(b));
                self.fail(&m);
                self.skip();
                false
            }
            None => {
                self.grammar();
                false
            }
        }
    }

    pub fn read_null(&mut self) -> bool {
        if self.absent {
            return true;
        }
        if !self.bad && self.peek() == Some(b'n') {
            return self.word(b"null");
        }
        false
    }

    pub fn read_bool(&mut self) -> bool {
        if !self.expect(b"tf", "a boolean") {
            return false;
        }
        if self.s[self.i] == b't' {
            self.word(b"true")
        } else {
            self.word(b"false");
            false
        }
    }

    pub fn read_float(&mut self) -> f64 {
        if !self.expect(b"-0123456789", "a number") {
            return 0.0;
        }
        self.number_text().and_then(|t| t.parse().ok()).unwrap_or(0.0)
    }

    /// `ReadWhole`: rule 2 of STD3 in `lo..=hi`.
    pub fn read_whole(&mut self, lo: i64, hi: i64) -> i64 {
        if !self.expect(b"-0123456789", "a number") {
            return 0;
        }
        let x: f64 = self.number_text().and_then(|t| t.parse().ok()).unwrap_or(0.0);
        if x.fract() != 0.0 || !x.is_finite() {
            self.fail("not a whole number");
            return 0;
        }
        if x < lo as f64 || x > hi as f64 {
            let name = match (lo, hi) {
                (-128, 127) => "i8",
                (-32768, 32767) => "i16",
                (-2147483648, 2147483647) => "i32",
                (0, 255) => "u8",
                (0, 65535) => "u16",
                (0, 4294967295) => "u32",
                _ => "int",
            };
            let mut m = String::from("out of range for ");
            m.push_str(name);
            self.fail(&m);
            return 0;
        }
        x as i64
    }

    pub fn read_string(&mut self) -> String {
        if !self.expect(b"\"", "a string") {
            return String::new();
        }
        let t = self.string_text().unwrap_or_default();
        if self.half {
            self.fail("half of a surrogate pair");
            return String::new();
        }
        t
    }

    fn open(&mut self, b: u8, seg: Seg, what: &str) -> bool {
        if !self.expect(&[b], what) {
            return false;
        }
        if self.path.len() >= 512 {
            self.fail("nesting deeper than 512");
            self.skip();
            return false;
        }
        self.i += 1;
        self.path.push(seg);
        self.first.push(true);
        self.map_half.push(false);
        true
    }

    /// `ReadObject`
    pub fn read_object(&mut self) -> bool {
        self.open(b'{', Seg::Key(String::new()), "an object")
    }

    /// `NextKey`: the next key, or `None` after `}`.
    pub fn next_key(&mut self) -> Option<String> {
        self.next_key_mode(false)
    }

    /// `NextMapKey`: a key with the path step `["key"]`.
    pub fn next_map_key(&mut self) -> Option<String> {
        self.next_key_mode(true)
    }

    fn next_key_mode(&mut self, map_key: bool) -> Option<String> {
        if self.bad {
            return None;
        }
        let first = self.first.last().copied().unwrap_or(true);
        match self.peek() {
            Some(b'}') => {
                self.i += 1;
                self.path.pop();
                self.first.pop();
                if self.map_half.pop().unwrap_or(false) {
                    self.fail("half of a surrogate pair");
                }
                return None;
            }
            Some(b',') if !first => self.i += 1,
            _ if first => {}
            _ => {
                self.grammar();
                return None;
            }
        }
        let k = self.member_key()?;
        if let Some(f) = self.first.last_mut() {
            *f = false;
        }
        if map_key && self.half {
            if let Some(half) = self.map_half.last_mut() { *half = true; }
        }
        if let Some(seg) = self.path.last_mut() {
            *seg = if map_key { Seg::Member(k.clone()) } else { Seg::Key(k.clone()) };
        }
        Some(k)
    }

    /// `ReadArray`
    pub fn read_array(&mut self) -> bool {
        self.open(b'[', Seg::Index(0), "an array")
    }

    /// `NextElem`: true when an element follows.
    pub fn next_elem(&mut self) -> bool {
        if self.bad {
            return false;
        }
        let first = self.first.last().copied().unwrap_or(true);
        match self.peek() {
            Some(b']') => {
                self.i += 1;
                self.path.pop();
                self.first.pop();
                self.map_half.pop();
                false
            }
            Some(b',') if !first => {
                self.i += 1;
                if let Some(Seg::Index(n)) = self.path.last_mut() {
                    *n += 1;
                }
                true
            }
            Some(_) if first => {
                if let Some(f) = self.first.last_mut() {
                    *f = false;
                }
                true
            }
            _ => {
                self.grammar();
                false
            }
        }
    }

    /// `FindKind`: the value of the last member `kind`, by one pass over the object.
    /// `Some` leaves the reader at the object. `None` keeps the error and skips the value:
    /// a value that is not an object, a depth above 512, no member `kind`,
    /// a `kind` that is not a string, or a `kind` with half of a surrogate pair.
    pub fn find_kind(&mut self) -> Option<String> {
        if !self.expect(b"{", "an object") {
            return None;
        }
        if self.path.len() >= 512 {
            self.fail("nesting deeper than 512");
            self.skip();
            return None;
        }
        let start = self.i;
        self.i += 1;
        let mut kind: Option<Result<String, &'static str>> = None;
        let mut first = true;
        loop {
            match self.peek() {
                Some(b'}') => break,
                Some(b',') if !first => self.i += 1,
                _ if first => {}
                _ => {
                    self.grammar();
                    return None;
                }
            }
            first = false;
            let k = self.member_key()?;
            match self.peek() {
                Some(b'"') if k == "kind" => {
                    let t = self.string_text();
                    kind = match t {
                        Some(_) if self.half => Some(Err("")),
                        Some(t) => Some(Ok(t)),
                        None => None,
                    };
                }
                Some(b) if k == "kind" => {
                    kind = Some(Err(found(b)));
                    self.skip();
                }
                _ => self.skip(),
            }
            if self.bad {
                return None;
            }
        }
        self.i = start;
        match kind {
            Some(Ok(t)) => Some(t),
            Some(Err(f)) => {
                if f.is_empty() {
                    self.fail_member("kind", "half of a surrogate pair");
                } else {
                    let mut m = String::from("expected a string, found ");
                    m.push_str(f);
                    self.fail_member("kind", &m);
                }
                self.skip();
                None
            }
            None => {
                self.fail_member("kind", "missing field");
                self.skip();
                None
            }
        }
    }

    /// `json.decode`: the value, or the first error.
    pub fn finish<T>(mut self, v: T) -> Result<T, json::JsonError> {
        self.ws();
        if self.bad || self.i != self.s.len() {
            return Err(json::JsonError { message: "invalid JSON".to_string(), path: "$".to_string() });
        }
        match self.err.take() {
            Some(e) => Err(e),
            None => Ok(v),
        }
    }
}

impl CnJson for i64 {
    fn cn_jsonw(&self, w: &mut CnJsonWriter) {
        w.write_whole(*self)
    }
    fn cn_jsonr(r: &mut CnJsonReader<'_>) -> Self {
        r.read_whole(-9007199254740991, 9007199254740991)
    }
}

impl CnJson for f64 {
    fn cn_jsonw(&self, w: &mut CnJsonWriter) {
        w.write_float(*self)
    }
    fn cn_jsonr(r: &mut CnJsonReader<'_>) -> Self {
        r.read_float()
    }
}

impl CnJson for String {
    fn cn_jsonw(&self, w: &mut CnJsonWriter) {
        w.write_string(self)
    }
    fn cn_jsonr(r: &mut CnJsonReader<'_>) -> Self {
        r.read_string()
    }
}

impl<T: CnJson> CnJson for Option<T> {
    fn cn_jsonw(&self, w: &mut CnJsonWriter) {
        match self {
            Some(v) => v.cn_jsonw(w),
            None => w.write_null(),
        }
    }
    fn cn_jsonr(r: &mut CnJsonReader<'_>) -> Self {
        if r.read_null() { None } else { Some(T::cn_jsonr(r)) }
    }
    fn cn_is_null(&self) -> bool {
        self.is_none()
    }
}

impl<T: CnJson> CnJson for Vec<T> {
    fn cn_jsonw(&self, w: &mut CnJsonWriter) {
        w.begin_array();
        for e in self {
            e.cn_jsonw(w);
        }
        w.end_array();
    }
    fn cn_jsonr(r: &mut CnJsonReader<'_>) -> Self {
        let mut xs = Vec::new();
        if r.read_array() {
            while r.next_elem() {
                push(&mut xs, T::cn_jsonr(r));
            }
        }
        xs
    }
}

/// `json.encode(x)`
pub fn json_encode<T: CnJson>(x: &T) -> String {
    let mut w = CnJsonWriter::new();
    x.cn_jsonw(&mut w);
    w.finish()
}

/// `json.decode<T>(text)`
pub fn json_decode<T: CnJson>(text: &str) -> Result<T, json::JsonError> {
    let mut r = CnJsonReader::new(text);
    let v = T::cn_jsonr(&mut r);
    r.finish(v)
}
```

### 15.5 Commands and result

The TEST3 check puts the tree into one file. `shapes.rs` is the root file with each `include!("X");` replaced by the text of `X`, after these lines:

```rust
#![forbid(unsafe_code)]

fn main() {
    std::process::exit(canoa::shapes::cn_main(std::env::args_os()))
}
```

```text
$ rustc --version
rustc 1.100.1 (20ddd0171 2026-11-25)
$ rustc --edition 2024 -D warnings shapes.rs -o shapes
$ ./shapes > out.txt; echo "status=$?"
status=0
$ cat out.txt
#2 card: 13.5 (blue)
Map { "renamed": 1, "flat": 1 }
#1 wheel: 12.566370614359172 (no note)
error: empty
$ cmp out.txt expected.txt && echo SAME
SAME
```

The compile gives no warning and no error. The four lines are equal to `expected.txt` of the shared sample. The same text also builds in the Cargo form of section 3.2 (an `rlib` with `include!(concat!(env!("OUT_DIR"), "/canoa/cn_root.rs"))` and a binary with `src/main.rs`), with the same four lines.

## 16. Other checks

All checks ran with rustc 1.100.1 on x86-64 Linux, with `-D warnings`. The build output is outside the repository. Crates come from the local Cargo cache (`--offline`).

| What | Command | Result |
| --- | --- | --- |
| the shared sample, one file (section 15.5) | `rustc --edition 2024 -D warnings shapes.rs -o shapes && ./shapes` | status 0; the four lines equal `expected.txt` |
| the include forms (section 3.2) | an `rlib` with `include!(concat!(env!("OUT_DIR"), "/canoa/cn_root.rs"))`, a binary with `--extern app=libapp.rlib`; and `"out": "src/canoa"` | the same four lines; both compile |
| the declarations of sections 5.1 to 5.6, taken from this file, with the runtime | `rustc --edition 2024 -D warnings t.rs` | compiles; `a=2 Some(9) green 2` |
| module state of section 5.7, `CnSet`, the native entry of section 11.4 and the check line of section 5.8 | `rustc --edition 2024 -D warnings t.rs && ./t` | `12 n12 2 10 13p 1 2`, `shared`, then `canoa: trap: again is used while it is being initialized` and status 70 (a cycle in a lazy cell) |
| a local with the name of a `const` or a `static` (section 3.6) | `rustc --edition 2024 a.rs` | E0005 for a parameter `limit` with `const limit`; E0308 for `let count` with a `thread_local!` `count` |
| the task part (section 10.2) with tokio 1.54.1: `spawn` of a child, `Task.all` of three tasks, `await` of a spawned task, an async function value through `cn_f1`, and an unobserved trap | `RUSTFLAGS="-D warnings" cargo build --offline --release && ./target/release/app` | `main`, `child`, `[1, 4, 9]`, `16`, `5`, then `canoa: trap: index out of range` on standard error and status 70 |
| traps (section 11.2) | a program that indexes past the end, and the same with `-C panic=abort` | `canoa: trap: index out of range`, status 70 in both; standard output is written before the trap line |
| JSON (section 6.4) | the `Item` round trip and the lines of `run/json/generic-optional/` | equal to the expected lines |
| the shared sample after the repairs of the verifier (capacities, `cn_rt::push`, literals with suffixes, `grow`), with and without `-O` | `rustc --edition 2024 -D warnings [-O] shapes.rs -o shapes && ./shapes` | no warning; status 0; the four lines equal `expected.txt`; the blocks of sections 6.2 and 6.3 are equal to their text in section 15.2 |
| the declarations of sections 5.1 to 5.7 after the repairs of the verifier (literals with suffixes, `cn_rt::push` through a `RefMut`, `Counter.DEFAULT`), with the runtime of section 15.4 and the part `state` written from its signatures in section 12.2 | `rustc --edition 2024 -D warnings decl.rs -o decl && ./decl` | compiles; `a=2 Some(9) green main=0 ["start", "n1"] n2 [1, 2, 3] 3` |
| a local `Some` and a parameter `None` (section 3.5) | `rustc --edition 2024 a.rs` | E0530 for `let Some = 3`; E0308 for `fn f(None: i64)` |
| `async` function types (CD-rust-17) | `rustc --edition 2024 b.rs`, and the task part of section 10.2 with the core part of section 15.4 and tokio 1.54.1 (`RUSTFLAGS="-D warnings" cargo build --offline --release`) | `Rc<dyn for<'a> Fn(&'a str, i64) -> CnFuture<'a, i64>>` and `Rc<dyn Fn(i64) -> CnFuture<'static, i64>>` compile and run (`[1, 4, 9] 16 5 5`); `'_` in the result is E0106 with no reference parameter and with two |
| the closure call of CD-rust-22, `cn_rt::push` through a `RefMut` (section 5.7) | `rustc --edition 2024 -D warnings b.rs && ./b` | `find`, `filter`, `position` and `sort_by` with `(\|x: &Item\| ...)(cn_v)` compile; `cn_rt::push(&mut cn_rt::state(&LOG).borrow_mut(), v)` compiles |
| literals with suffixes (section 7.2) | `rustc --edition 2024 m2.rs` | `2.0.sqrt()` is E0689; `2f64.sqrt()` compiles |
| parentheses (CD-rust-23) | `rustc --edition 2024 p.rs q.rs` | `unused_parens` for `(a as f64)` as a `let` value, an assigned value, a function or method argument, a `return` value, a closure body, an `if` or `while` condition, a `match` subject and an index; no lint for an operand, a receiver, a struct field or an array element; `xs.len() as i64 < 5` is a parse error |
| the text of a `float` (`write_float`, section 15.4) | `rustc --edition 2024 -D warnings -O wf.rs && ./wf`, and the text of each value compared with `String(x)` of Node 26 | every row of the table of `../language/numbers-and-text.md`, section 7.2, among them `662936471232937.25` as `662936471232937.2`; 199982 random values equal |
| the prelude constants as literals (section 13) | `rustc --edition 2024 -D warnings lit.rs && ./lit` | each literal equals its named Rust constant (`f64::MAX`, `i8::MIN`, `std::f64::consts::PI`, ...) |
| a consumed `match` (section 9) | `rustc --edition 2024 -D warnings m1.rs m2.rs` | bindings by value with an arm that moves a part and returns the subject: E0382; `match &x` with the second destructuring compiles and runs |
| the captures of a kept lambda (section 9) | `rustc --edition 2024 -D warnings cap.rs && ./cap` | the blocks with `x.clone()`, `std::rc::Rc::clone(&f)` and `std::rc::Rc::clone(&c)` compile, and so do the later uses of `x`, `f` and `c` |
| names beside a child module (CD-rust-14) | `rustc --edition 2024 ns.rs` | a `fn`, a `const`, a `thread_local!` static and a `use` of a function beside a `mod` of the same name compile; a `struct` or a type alias gives E0428, and a `use` of an enum gives E0255 |
| child modules with the names of the prelude (CD-rust-14) | `rustc --edition 2024` on a module `ui` with the code of `ui.cn` and child modules, with `-D warnings` for the cases that compile | a child module `ui/Box.cn` gave E0573 at `Box<Node>` in the code of `ui.cn`; child modules `Fn` and `Clone` gave E0404; a child module `std` gave E0433 at `std::rc::Rc`; child modules `Some`, `None`, `drop`, `str`, `i64` and `core`, beside derives, `vec!`, `format!` and `std::` paths, compiled; an imported function with the name of a child module compiled |
| user names that hide the prelude (CD-rust-5) | `rustc --edition 2024` | an imported user type `Box` gave E0107 at `Box<Node>`; a user type `i64` gave E0308 at `let x: i64 = 5`, and `str` and `usize` did the same; `std::boxed::Box` and `std::primitive::i64` compile |
| a user method `clone` (CD-rust-24) | `rustc --edition 2024` | with `fn clone(&self) -> Todo { Todo { id: 0 } }`, `a.clone()` and `Todo::clone(&a)` gave 0; `Clone::clone(&a)`, `Clone::clone(&xs[0])` and `Clone::clone(x)` for `x: &Todo` gave the copied value |
| the test of section 5.10 and the entries of the test program | `rustc --edition 2024 -D warnings` with the runtime of section 15.4 and a stub of `fail_test` | the test passes; with `"a=1"` the failure is `expected "a=1", got "a=0"` at line 62; entries of `CnTest` and `CnTestAsync` compile |
| `std::convert::Infallible` in every type position, `match e {}` around a call, method call, function-value call, await, parameter, field and element | `rustc --edition 2024 -D warnings`, with and without `-O` | compiles, no warning (1.100.1); floor case uses a local enum with no variant, needs `unreachable_code` at calls (R5-057) |
| an only-called parameter of a recursive function | `rustc --edition 2024 -D warnings`, with and without `-O` | `impl FnMut` with changing closure types reaches the recursion limit; `&mut dyn FnMut` works with mutual recursion, a generic function and a method (R5-060) |
| a recursive `async fn` | `rustc --edition 2024 -D warnings`, with and without `-O` | without `Box::pin`: E0733; with a box at each await of a recursive async call: compiles, also with mutual recursion and an async method; a spawn needs no box (R5-060) |
| phantom type parameters (CD-rust-27) | `rustc --edition 2024 -D warnings` | `struct Tag<T> { name: String }` gave E0392 and `enum Chain<T> { Link { next: Box<Chain<T>> }, End }` the error "type parameter `T` is only used recursively"; with the marker field and `#[derive(Clone, Copy, PartialEq)]`, a second use of a copied `Id<String>` gave E0382 and `a == b` on `&Tag<T>` gave E0369; the impls of sections 5.1 and 5.2 compile and run, and so does the case `run/types/unused-type-param/` |

## 17. Chapter decisions

| ID | Rule | Reason | Section |
| --- | --- | --- | --- |
| CD-rust-1 | A plain enum derives `Copy`, and a plain type is passed by value. | A store of a plain value is a use (values-and-ownership.md 3.1); `Copy` lets the printer pass and store it without `clone()` (TGT3; G1, G2). | 4.1, 5.1 |
| CD-rust-2 | The name and the parameters of an `extern fn` are `snake_case` in both forms; two names of one scope that are equal after a conversion are an error. | interop.md sections 3.2 and 3.3 name host and inline functions in `snake_case`; a silent collision would break the build. | 3.5 |
| CD-rust-3 | A top-level `const` or `let` is `UPPER_SNAKE`; a module never imports a `const` or `static` of another module; a local with the Rust name of a top-level binding of its module is an error. | Rust reads such a local as a constant pattern (E0005, E0308), and SYN3 allows the hiding. | 3.6 |
| CD-rust-4 | A local, a parameter or a pattern name `self`, `super`, `crate`, `Self`, `None`, `Some`, `Ok` or `Err` is written `cn_<name>`. | `r#` cannot escape the first four words; Rust reads the last four as variants of its prelude (E0530, E0308; section 16); MOD5 already uses the prefix for fields and methods. | 3.5 |
| CD-rust-5 | A use of a Rust prelude item or of a primitive type in a module that declares that name, or whose `use` lines bring it in, is written with its full path; a path from `std` starts with `::` when the module declares or brings in `std` or `core`; a type parameter with such a name, or `std`, is `cn_<name>`. | A module may declare `Result`, `Box` or `i64`, an import adds a name to the `use` line, and a type parameter hides a name in its function; the generated code must still reach the Rust items. | 3.5 |
| CD-rust-6 | The cell rules of section 7.5; an argument that could reach the cell is bound first to `cn_a<i>`. | No `RefCell` borrow may live across a call that may write the cell (TGT3; execution.md, section 5.10). | 3.7, 7.5 |
| CD-rust-7 | `wrap_div` and `wrap_rem` are generic over the runtime trait `CnFixed`. | numbers-and-text.md 14.1 asks for one function name for eight types, and Rust has no overloading. | 12.2 |
| CD-rust-8 | An `impl` `const` that is not a Rust `const` is an associated function with its own lazy cell. | Rust has no associated `static`; a function keeps the use `Counter::NAME()` local to the type. | 5.4 |
| CD-rust-9 | A test is `cn_test_<index>`, the made name `Test { index }` of `../toolchain/ir.md`, section 12.5; the test program is `<out>/cn_test.rs` with `pub fn cn_test_main` and `cn_rt::cn_test_run`. | `Test::index` is unique in a module, so Rust prints the canonical spelling of ir.md 12.5 (R5-032). | 3.7, 5.10 |
| CD-rust-10 | A type argument for a `Json` constraint that is or holds `i64` or `Bytes` is the error `json-type-argument` with the Rust target (TYP7). It holds one as an element, a key or a value, a part of a tuple or an optional, a field of an inline record type, or a type argument of a named type. The error also applies when the type of a field writes such a type argument (`e: Envelope<i64>` with `type Envelope<T extends Json>`). A field is not this error in any other way. A field or a value of the Canoa type `i64` or `Bytes` calls the codec of its Canoa type. A JSON item whose type holds one at a generic place is not native, also for an instance such as `Box<i64>` or `Result<i64, string>` (`../toolchain/ir.md`, section 8.4, rule 5; section 11.3, step 11). | Two Canoa types share one Rust type and one trait impl (E0119). The generic impls of `Vec<T>`, `CnMap<K, V>`, `CnSet<T>`, `Option<T>`, the tuples, `Result<T, E>` and a named generic type give `i64` the codec of `int`; so `../toolchain/ir.md`, section 8.4, rule 5 makes such items not native, and section 11.3, step 11 writes the items of each instance that a file needs. | 6.4 |
| CD-rust-11 | The printer of the entry module reads `EmitOptions::uses_async` (ASY6). | Only the start function needs the fact, and the lowering of the entry module sees no other module (MOD6); `build` computes the fact and passes it to the emit of the entry module only (`../toolchain/architecture.md`, section 11.3; R5-028). | 10.1 |
| CD-rust-12 | Withdrawn: the form is the closure with a written type of O18, because a nested `fn` cannot hold a capture. | A closure with no expected type cannot name the lifetime of its argument in its result; with the written type it takes the lifetimes from there. | 10.3 |
| CD-rust-13 | In a test build, `finish` calls `cn_test_trap` for an unobserved trap, and the panic hook under `panic = "abort"` calls it for a trap; a program holds these lines only in the conformance name space (section 12.1, rule 4). | execution.md 7.8 `finish`, step 3, and sections 5.5 and 8.5. | 10.2, 11.2 |
| CD-rust-14 | A module file and a folder with the same name share one `mod`; a name of the type name space named like a child module is an error; a child module named like a type or trait of the prelude list, or `std`, is an error when the module file exists. | This is the Rust layout of `x.rs` and `x/`; the output of `ui.cn` does not depend on the folder (MOD6). | 3.1 |
| CD-rust-15 | A lazy `const` holds `T` in `CnLazy<T>`, with no `Cell` or `RefCell`. | Nothing writes a `const`; a view of it needs no borrow. | 5.7 |
| CD-rust-16 | A plain `const` without a Rust constant form is a leaked `&'static T` in a `thread_local!`, read with `cn_rt::constant`. | execution.md 4.7 asks for a `thread_local!` with the native lazy initializer; the leak gives a `&'static` view without a closure. | 5.7 |
| CD-rust-17 | The type of an `async` function value is `Rc<dyn for<'a> Fn(A'a) -> cn_rt::CnFuture<'a, R'>>`, with `'a` on every reference of the parameter forms; with no reference it is `Rc<dyn Fn(A') -> cn_rt::CnFuture<'static, R'>>`. | `'_` in the result is E0106 with no reference parameter and ambiguous with two; `for<'a>` serves every count (section 16). | 4.1, 10.3 |
| CD-rust-18 | The read-only form of `TextWriter` is `&String`; `w.toString()` is `w` at the last use of an owned local and `w.clone()` everywhere else. | numbers-and-text.md 11.4 fixes the type `String` and the two forms of `toString`, but no read-only form; `&String` keeps `w.clone()` a `String` in every position. | 4.1, 7.4, 9 |
| CD-rust-19 | A loop over a map or a set binds views where the IR marks it `View`; a loop with the kind `Consume` walks a list of copies. | `CnMap` and `CnSet` have no consuming iterator in 0.1; a store of the loop variable copies, which is correct and only slower. | 7.1 |
| CD-rust-20 | An only-called parameter of a function with the fact `recursive` is `&mut dyn FnMut`; every other only-called parameter is `impl FnMut`. An `await` of a call of a recursive `async` function boxes the future. | rustc stops at the recursion limit for an `impl FnMut` parameter of a recursive function, and rejects an unboxed recursive `async fn` (E0733) (TGT3, R5-060). | 4.1, 7.2, 10.3 |
| CD-rust-21 | Withdrawn (R5-028): a Rust library follows TGT6 by names. | A library has no start function and no fact "uses async" (ASY6); an `async fn` alone names no item of the part `task` (section 10.1). | 10.1 |
| CD-rust-22 | In an intrinsic row, a lambda argument is printed in parentheses and called inside the printed closure: `(\|x: &T\| ...)(cn_v)`; a function name `g(cn_v)`; a parameter or value `f(cn_v)`. | The rows of section 13 need one meaning for `f(cn_v)`; rustc inlines the inner closure and coerces `&&T` to `&T` (section 16). | 13 |
| CD-rust-23 | The outer parentheses of a printed form stand only where it is an operand, a receiver or the operand of a cast; everywhere else they are dropped. | rustc rejects them under `-D warnings` as a `let` value, an argument, a `return` value, a closure body, a condition, a `match` subject and an index (`unused_parens`), and needs them before `<` after a cast (section 16). | 7.2, 8, 13 |
| CD-rust-24 | A copy of a value whose type has `TypeDecl::clone_method` is printed `Clone::clone(r)`, not `<e>.clone()`. | An inherent method `clone` comes before the trait method and gave another value (section 16). | 3.5, 7, 9 |
| CD-rust-25 | A `const` alias of a part of a top-level `let` takes its reference from a guard `cn_g<n>` of the view of the cell, and `::std::mem::drop(cn_g<n>);` follows the statement of its block that holds its last use or the last use of an alias that takes its reference from it. | The owner adopted alternative (a) of conflict C12 (2026-12-21): the alias of program 8 of values-and-ownership.md, section 12.8 is an alias on all four targets, and a `Ref` that lives to the end of its block made a later write in that block panic "already borrowed". The pass checks the same span (values-and-ownership.md, CD-ownership-42). | 3.7, 7.5, 9 |
| CD-rust-26 | A `split` whose list is held by a local that is never assigned and is only iterated, indexed and measured, and whose text and separator are literals, parts of another view form, or locals that are never assigned, moved or an alias, prints the view form of row 131: its parts are `&str` views of the text, and section 4.4 converts a part to `String` where it is stored, returned, captured or passed owned. The iterator `s.split(t)` stands for the list when one `for` that consumes it is its only use. | The owner adopted alternative (a) of conflict C19 (2026-12-21): the materialized form allocated one `String` for each part, and `text-scan` ran at 3.46 times the hand-written Rust against the budget 1.5 (section 14). A text that is never assigned, moved or an alias outlives the list, so rustc accepts the borrow, and the parts are the values of `../language/numbers-and-text.md`, section 10.4. | 4.4, 13 |
| CD-rust-27 | A record or an enum with a phantom type parameter has the field `cn_marker: ::std::marker::PhantomData<fn() -> T>` (one tuple for several), in an enum in its first variant, and writes the impls of its derive list with no bound on a phantom type parameter. | The owner adopted alternative (a) of conflict C13 (2026-12-21): rustc rejects an unused type parameter (E0392), and a derive bounds every type parameter, so `Id<String>` would not be `Copy` and `==` on `Tag<T>` would ask `T: PartialEq` (section 16). `fn() -> T` holds no data and keeps the type `Copy`, `Send` and `Sync`; no variant is added, so a `match` stays exhaustive. | 5.1, 5.2 |
| CD-rust-28 | A list, a map, a tuple, an optional or an unnamed record of functions that take a value of a type parameter is built again where it enters or leaves a generic declaration. An `&` place and a named generic type with such a function in its arguments are the error `rust-generic-function`. | A `T` of a generic declaration is a `&T`, and the actual `int` an `i64`, so the two functions are two Rust types. The conversion costs one closure for each function. In an `&` place it would run at each call and nest the closures; a named type can hold itself, so its conversion has no end. The other three targets have one form for both. | 4.1 |
| CD-rust-29 | A top-level `let` that is a list of plain elements, whose every use is one access, stands in its thread-local as a `cn_rt::CnList`: the list leaves the cell for the access and goes back at its end. | A `RefCell` in a loop writes its count two times for each access, and each access follows a pointer. | 5.7 |
| CD-rust-30 | A lazy `const`, of the module or of an `impl`, is read through the `&'static T` of its accessor in every place that takes a view, an alias and a loop included. | A const never changes, so nothing can end the view. Before, an argument cloned the whole value at each call: 8.8 µs for a list of 100 records, now 3 ns. | 5.4, 5.7 |
| CD-rust-31 | `json.decode` first reads the text in one pass with a reader made for the type (`cn_jsonq`), which passes the members before the `kind` of an enum value two times and gives up on everything unusual, and on a type that holds itself inside of 32 arrays and objects; then the reader with the list of nodes reads the text again from the start and alone decides the result and the error. | The errors, repeated members and other shapes keep one implementation. A text of 9 KB cost 44 µs with the list of nodes and costs 14 µs in one pass; `serde_json` needs 22 µs. A text on which the first reader gives up near its end is read two times. A valid one takes 1.5 to 2.4 times as long as with the list of nodes alone. An invalid one takes at most that long too, and its time stays linear in the text. But the list alone finds the fault before it reads a value, so against it such a text takes 2 to 7 times as long, and more where a short text makes a large value: 12 times for a list of `{}` for a record with 20 optional fields. A thread of Rust has 2 MiB of stack: 512 levels of a record with 20 strings take 1.1 MiB in the reader with the list, and would take 1.8 MiB in the first one (4.8 and 8.2 MiB without optimization). | 6.4 |
| CD-rust-32 | A function without captures that goes to a generic function, a hidden codec of `Json` included, is made one time in a thread and kept for the life of the program as a `&'static Rc<dyn Fn>` in a thread-local. | Each call of a generic function with `Json` made three `Rc`. The price is some bytes for each such place and each thread, which are never freed; `unsafe` is not needed for it. | 7.2 |
| CD-rust-33 | A capture of an async lambda whose copy allocates stands in an `Rc`, and each call clones the handle; a capture that the body stores is copied there. | The future of each call must own what it reads (section 10.3), and a clone of a text or a list for each call is a cost that no list shows. No code can change a capture that the lambda keeps, so the handle is never visible (TGT3). | 9 |
| CD-rust-34 | A copy of a part of a cell that only fields and indices reach clones the part inside a block that ends the borrow. | The copy of the whole value for one element made a loop over the state quadratic, and `check --copies` named only the part. | 7.5 |
| CD-rust-35 | An argument that a declared function only reads borrows its cell, of the module or of a local, until the call ends, when the pass gave it no copy mark; an `&` argument or a function value beside it does not matter. | The pass proves already that the function changes nothing of the whole binding. The printer copied the value at each call, and `check --copies` said `0 copies`. | 7.5 |
| CD-rust-36 | A lookup in a map or a set borrows its key, and a map of 8 entries or fewer has no table and compares the keys. | A lookup with a `string` parameter made a `String` each time. The maps of a web server (headers, cookies, the members of a JSON object) are small: a JSON text of three small objects becomes a `json.Value` 2.1 times faster, a map of 2000 numbers is built 5.7 times faster than with a `HashMap` of lists. | 12.2 |
| CD-rust-37 | The function that makes the JSON text of a type asks for a buffer of the size of its last text in the thread and an eighth more. The quotes of a text are one constant text with the names and commas next to them. | A buffer that grows by doubling copies the text at each step, and texts of one type often have nearly the same size. The price is one number for each such function and thread. | 6.4, 7.4 |
| CD-rust-38 | The one-pass reader of a type (`cn_jsonq`) also reads the query of a URL as an object, for a generic function that runs inside `cn_rt::json_query`. It gives up on everything unusual, and the package decides then. | A package cannot see the fields of a type, so a typed query became a JSON text first: the names, the quotes and the commas were written and read again for each request. The reader of the type knows all that. In Remo a request with a typed query of two fields takes 0.43 µs in the process without the network, before 0.55 µs, and a query of five fields saves more. The second copy of the reader exists only for a type that a generic function takes. The time of a JSON text is the same: 19.6 µs for 100 records, before 19.8 µs. | 6.4 |
| CD-rust-39 | The one-pass reader runs a default that calls a function when the object of that default is the whole text, after all other members have their value. In an instance of a generic type it gives up. | It gave up on each missing member with such a default, and a list (`tags: string[] = []`) and every default of a type of another file are such calls. So the usual text with a part of the members was read two times. The default must not run two times, and after the last object nothing makes the reader give up. In Remo a request with a query of two fields, for a type that also has a list, takes 0.13 µs in the process, before 0.53 µs. | 6.4 |
| CD-rust-40 | An `async` lambda without captures whose whole body is `await f(a, b)`, where `f` and every argument are parameters of the lambda, calls `f` and returns its future. A plain argument, a result of another type and a body with anything else keep the form with `Box::pin`. | Each function that only hands on made a box and a state machine around a future that was one already; in a chain of them each result moved once more at every level. `f` now runs its first line when the lambda is called and not when its future is polled. No Canoa code can see that: a call of an async function value is awaited or spawned where it stands (ASY1), and an async lambda does nothing before the first poll. | 10.3 |
| CD-rust-41 | A kept `async` function without captures is `Rc::new(move \|cn_a0: A', cn_a1: B'\| Box::pin(f(cn_a0, cn_a1)))`, with no `async` block around the call. | The block was a second state machine: each result moved through it once more, and the box was larger. Nothing had to live in it. With captures it stays, because it holds them. | 10.3 |
| CD-rust-42 | The main task of a program that uses async has a waker of its own, `CnMain`, in one `Arc`. It sets a mark and wakes the waker of tokio, and `cn_rt::cn_main_is_woken()` reads the mark. | A host that works on the thread of the isolate while the runtime waits, such as a driver of sockets, has to give the thread back when the main task can go on. tokio does not show that, so the host gave it back too early or too late. The mark is an atomic value in an `Arc` because a safe waker (`std::task::Wake`) has to be `Send` and `Sync`; the other way is `unsafe` code, which the output does not hold. | 10.4 |
| CD-rust-43 | A temporary that one read-only argument names stands on the stack: a written list of at most 32 elements is an array, and the digits of an `int` stand in a `NumBuffer`. A list that a loop over a list that it only reads fills with one element in each round has its room before the loop. `#[inline(always)]` stands before a function that only forwards one call, and `cn_flush` asks one flag. | A function that takes a slice or a `&str` cannot see who holds it, so the `Vec` and the `String` of the argument were an allocation each that nothing needed. A small native function was one call and one borrow of the runtime state for one line of Rust. | 5.5 |
| CD-rust-44 | The text and the inner text of an enum without payload and without raw values are a `&'static str`. | Each `${tag}` made a `String` of a text that the program holds already. | 7.4 |
| CD-rust-45 | A chain of `replaceAll` calls that each replace one ASCII character by a constant text is one pass over the text, eight bytes at a time. | Each call made a text of its own. This is how a program escapes HTML without a function of the compiler. `html.escape` uses the same function. | 7.4 |
| CD-rust-46 | `cn_rt::CN_REPLACE_SIGNS` holds a function of the host that does the work of `replace_signs_to`. Without one the safe form of the runtime does it. | A text for HTML goes over in parts of a few bytes, and safe Rust tests the room and calls `memcpy` for each part. A host that writes 16 bytes at a time takes two thirds of the time for a text with two signs, and half of it for a long one, but it needs `unsafe` code, which the output does not hold (section 2.3). | 7.4 |
| CD-rust-47 | A loop that only adds one number of each element to a total is `cn_rt::int_sum`. For each 256 elements it adds the values and their sizes. When the size of the total and these sizes together stay in the range, no sum of the part can leave it, so one test is enough. Any other part is added, tested and stored one by one. | LLVM makes no vector code of a loop that tests and stores each sum: `recount` took 2.50 times the hand-written program, and takes 1.2 times. The trap is at the same element, and the total holds the last good sum (ERR3, point 4). | 7.1 |
| CD-rust-48 | The list of a `split` in the view form is `cn_rt::Parts`: up to eight parts stand in the value, and a longer list is a `Vec<&str>`. `parse_int` reads the digits one time. | A `Vec` for the fields of each line was one allocation for each line: `text-scan` took 2.22 times the hand-written program, and takes 1.2 times. | 13 |

## 18. Problems found in decisions and chapters

1. **A module file and a folder with one name.** Answered by MOD5 (R5-033).
2. **The Rust sample of interop.** Answered by MOD5 (R5-033).
3. **Views of string results.** Settled by R5-017. Only `trim` is `@view` (VAL4). The conversion of every other result stays, and section 4.4 records its cost: it builds the new value and is not a copy of VAL9.
4. **The inner text of a type parameter.** Settled by R5-015. The IR has the derived kind `Inner`, and the inner text of a part of a type parameter calls `Callee::Hidden { kind: Inner }`. Rust prints that call as `cn_rt::CnShow::cn_inner` (section 5.6).
5. **Native access to `public` module state.** Settled by R5-042: a `public` binding is only a `const` with the primitive, string or variant literal initializer that MOD2 permits. Section 5.7 serves private and `export` state.
6. **`$Fail` without a member.** Settled by ruling R5-045: `FailMember`, `NextMapKey`, `Unknown` and the exact `FindKind` of `../toolchain/ir.md`, section 7.4. The enum reader skips the object after an unknown `kind`.
7. **One Rust type for two Canoa types.** Settled: `../toolchain/ir.md`, section 8.4, rule 5 makes the JSON item of a type that holds `i64` or `Bytes` at a generic place not native, and step 11 of section 11.3 gives a named type with such type arguments a private writer and reader in the file that uses it (CD-rust-10; ruling R5-046 for `Result`).
8. **The place of the `std` types.** Settled by ruling R5-046: TGT6 gives the home of every type of a declaration file, and lists `json.JsonError` and `json.Value`.
9. **"Uses async" in the IR.** Settled by R5-028. ASY6 defines the fact, and `build` passes it to the emit of the entry module as `EmitOptions::uses_async` (section 10.1, CD-rust-11).
10. **The tokio line of the template.** Closed by R5-117: section 2.4 and the template `api` include `sync`.
11. **SYN3 and Rust constants.** Answered by SYN3 (R5-033).
12. **No made name for a test.** Answered by R5-032 and R5-028. `../toolchain/ir.md`, section 12.5 gives the made name `Test { index }`, and Rust spells it `cn_test_<index>` (section 3.7, CD-rust-9).
13. **The literal `-0.0`.** Settled by R5-018. `../language/numbers-and-text.md`, section 2.4 and the row CD-numtext-4 already print a literal whose value is -0 with its sign: `-0f64`, and `-0f32` for an `f32` (section 7.2).
14. **"Uses async" for a library.** Settled by R5-028. A library has no start function and no such fact (ASY6). Its runtime parts follow TGT6 by names: the part `task` is written when printed code names one of its items (section 12.1). CD-rust-21 is withdrawn.
15. **The number of a structural item across the target chapters.** **Settled** (R5-054). TOOL12 and `../toolchain/ir.md`, section 8.2 say that lowering numbers the structural items on the IR that every target shares, JSON items included, and that `legalize` keeps every number. The four target chapters print `cn_show_8`.
16. **The `f32` literal in CD-numtext-4.** Settled by R5-018. `../language/numbers-and-text.md`, section 2.4 and the row CD-numtext-4 already print the `D` of the binary32 value read as a binary64 value: `0.10000000149011612f32` for `0.1` (section 7.2).
