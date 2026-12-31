# Values, places and the ownership pass

Status: chapter of the Canoa specification, stage [0.1]. Normative.

This chapter says what a value is in Canoa, when a value is copied, and how the compiler removes copies without a change of meaning. It defines places, views, stores, overlap and liveness. It gives the order of evaluation, the facts and their solver, the errors of ownership that step 3 decides, and the ownership pass of step 5 as one algorithm. It makes the decisions VAL1 to VAL13 and MOD7 exact, with the parts of TYP, ASY, MOD, TGT, TOOL, TEST and ROAD that the pass needs. It is the reference for the implementation of the pass (VAL, first paragraph).

Other chapters hold rules that this chapter uses and does not repeat:

- `types-and-checking.md`: names, types, places that can change (section 7), narrowing, the control-flow graph of step 3 (section 14) and the list of local facts (section 16).
- `prelude-and-std.md`: the declaration of every prelude function with its summary marks `@called`, `@stored`, `@view` and `@consuming`.
- `execution.md`: module state at run time, traps, tasks, tests.
- `interop.md`: foreign values and the boundary (FFI5a).
- `../toolchain/ir.md`: the IR, `legalize` and its rewrite rules, the printers.
- `../targets/*.md`: the exact text that each emitter prints for each mark.
- `diagnostics.md`: the numeric code of each diagnostic.

A sentence marked "(CD-ownership-n)" is a chapter decision: the decisions do not fix the point, and this chapter fixes it with the simplest rule that fits the goals. Section 16 lists all chapter decisions. A row of section 16 that starts with "Now" or "Replaced by" names the decision that fixes the point today: the text cites that decision in place of the mark, and the row keeps its number. A part marked **[next]** comes in the first releases after 0.1, **[later]** after them (ROAD). Section 15 lists them.

## Contents

1. [Terms and notation](#1-terms-and-notation)
2. [The model for a developer](#2-the-model-for-a-developer)
3. [Types and copies](#3-types-and-copies)
4. [Places, views and stores](#4-places-views-and-stores)
5. [The order of evaluation](#5-the-order-of-evaluation)
6. [Module state and effects](#6-module-state-and-effects)
7. [The facts](#7-the-facts)
8. [The errors of step 3](#8-the-errors-of-step-3)
9. [The ownership pass](#9-the-ownership-pass)
10. [Warnings and lints of step 5](#10-warnings-and-lints-of-step-5)
11. [`canoa check --copies`](#11-canoa-check---copies)
12. [The eight lab programs](#12-the-eight-lab-programs)
13. [What must be tested](#13-what-must-be-tested)
14. [The plain form first: a staged plan](#14-the-plain-form-first-a-staged-plan)
15. [Parts after 0.1](#15-parts-after-01)
16. [Chapter decisions](#16-chapter-decisions)

## 1. Terms and notation

### 1.1 Terms

These terms have one meaning in this chapter. The terms of `types-and-checking.md`, section 1.1 (binding, place, foreign value, fact, local fact) keep their meaning.

- **Value.** The content of a binding. A value has no identity: two values with the same content are the same value (VAL1).
- **Binding.** A name for a value: a top-level or local `const` or `let`, a parameter, `self`, a name that a pattern binds, a loop variable.
- **Declared function.** A function that a `fn` or `extern fn` declaration names, called by that name: a top-level function or a function of an `impl`, of this build unit or of another one, and a prelude or `std` function. A call of a function value is not a call of a declared function. Section 7.3 lists the declared functions whose declaration fixes some of their facts.
- **Facts.** The closed list of MOD7, solved in step 4 (section 7). **Local facts**: what step 3 records about one body (section 7.2).
- **Direct lambda** and **lambda value.** A lambda is direct only when it is written as an argument of a prelude function whose parameter is marked `@called`. Every other lambda is a lambda value (VAL7). The class is syntax.
- **Borrowing lambda.** A direct lambda, or a lambda value that is written as the argument of a parameter whose fact is "only called", except an argument of the call of a `spawn` (VAL7, MOD7). A borrowing lambda uses its captures in place. Every other lambda value is **keeping**: its captures are stores.
- **Shared variable.** A top-level `let`, or a local `let` that a lambda value captures and that is changed inside a lambda or at a node that the lambda node can reach (VAL1). Step 3 decides it (`types-and-checking.md`, section 14.3, point 3). It is syntax: it reads no fact.
- **Cell.** The storage of a shared variable that a keeping lambda captures. Rust prints `Rc<Cell<T>>` or `Rc<RefCell<T>>`; the other targets capture the variable itself (VAL7).
- **Place.** An expression that names storage: the forms 1 to 6 of `types-and-checking.md`, section 7.1. This chapter writes a place as a root and a path: `(root, path)`.
- **Root.** The binding at the start of a place. Each root has one kind:
  - **owner local**: a local `let` that is not a shared variable, a local `const`, or an owned parameter (VAL4, VAL5), also when a lambda captures it (a use inside the body of that lambda follows section 9.6); also the hidden bindings that lowering makes, the variable of a consuming loop (section 9.8), a moved pattern binding (section 9.9) and a lambda parameter that gets an owner (section 7.7);
  - **read-only parameter**: a parameter that is not owned and not `&` (`self` included), and every data parameter of a lambda value;
  - **`&` root**: an `&` parameter, `&self`, and the variable of `for (&x of ...)`;
  - **top-level `let`** and **top-level `const`**: module state (VAL8);
  - **cell**: a local shared variable that a keeping lambda captures (section 9.4);
  - **shared local**: a local shared variable that is not a cell, because only borrowing lambdas capture it. A shared local is a shared root (section 4.2). It is live at every node and never moves (section 9.6).
- **Step.** One part of a path: a field `.f`; a payload field `.V.f` of a narrowed value or of a pattern; a tuple element `.k`, which a pattern or a literal index `t[k]` names (TYP5; a tuple has no member, `types-and-checking.md`, section 4.7); an unwrap `!` of an optional; an **index step** `[*]`, an element of an array or of a set at any position; an **entry step** `[k]`, the entry of a map at any key, with its key and its value. `m.get(k)!` and `m.get(k)` give an entry step. The results of `at`, `first`, `last` and `find` give an index step.
- **Path.** The list of steps of a place, from the root. A narrowing path of TYP9 (`types-and-checking.md`, section 8.1) is a place whose path holds only field steps.
- **Cut.** The cut of a path is the path up to and with its first index step or entry step; a path with neither is its own cut.
- **Overlap.** Section 4.3.
- **Place set.** The place of a `const` view that names one of several places, or one place or a string literal, as the program chooses when it runs (section 9.8).
- **Temporary.** A value that no binding names: a literal, a call result, the result of an operator, a template, a lambda, the name of a declared function used as a value, and a projection of a temporary (a field, an element, an entry, `!`, or a `@view` result of a temporary, VAL4).
- **View.** A name for a place of another binding that owns no value: a `const` view, a read-only parameter, a read-only argument, the callee of a call of a function value, the variable of `for (const x of ...)`, a pattern binding, and an operand that is a place (section 4.4). A view has a **range**: the nodes where the view is used.
- **Store.** An operation that keeps a value in a new place: the list of section 4.5.
- **Copy site.** A store, or the start of a view (section 4.6). Lowering writes a copy at every copy site.
- **Mark.** A decision that the IR records: `move`, `alias`, `view`, `share`, `copy` and the others of section 9.2. A `copy` carries a reason from the closed list of VAL9 (section 11.2).
- **Shared type**, and the four classes of types **plain**, **handle**, **shared heap** and **owned**: section 3.1.
- **Part.** A unit of liveness: section 9.6.
- **Live**, **dead after**, **last use.** A part is live at a node when some path from the node reaches a use of the part before a node that defines it again. A place is dead after a node when no part under it is live at the exit of the node. A use is a last use when the place is dead after it (VAL4).
- **Plain form.** The IR without the marks of the pass: a copy at every copy site (section 4.6). `--ownership=off` builds it, and `--facts=conservative` gives the plain form of the facts (ROAD rule 4). Section 14.

### 1.2 Notation

Algorithms are numbered steps or pseudocode. Pseudocode uses `=` for a definition, `and`, `or`, `not`, `for each`, and `--` for a comment. A set is written `{ ... }`. `p.root` is the root of a place `p`, and `p.path` is its path. `a ⊑ b` means that the path `a` is a prefix of the path `b` (also when they are equal).

Samples are Canoa files with the extension `.cn`. A comment `// 2` after a `print` gives the printed line. A comment `// error X1` marks the line of an error; in a sample with an error, the printed lines are those of the sample without the lines that carry such a comment. A comment `// warning W1`, `// hint W3` or `// lint filter-length` marks a diagnostic of step 5 (section 10).

## 2. The model for a developer

This section is informative. It shows the model with samples. The rules are in sections 3 to 10.

### 2.1 Every binding has its own value

A binding never shares its value with another binding. `const b = a` gives `b` its own value, so a later change of `a` does not reach `b`.

```canoa
type Point = { x: int, y: int }

export fn main() {
  let a: Point = { x: 1, y: 2 }
  const b = a
  a.x = 10
  print(`${a.x} ${b.x}`)     // 10 1
}
```

The same holds for arrays, maps, sets and enums with a payload. There are no classes and no shared objects in portable code (VAL1). Shared state exists in exactly three forms: shared variables (section 2.5), what a `Task` refers to, and what a foreign value refers to.

### 2.2 `const` and `let`

`const` protects the whole value, at every depth. `let` allows a change in place: an assignment to a field or an element, `op=`, `++`, a method with `&self` (VAL2). Parameters are `const`.

```canoa
type Point = { x: int, y: int }

export fn main() {
  const p: Point = { x: 1, y: 2 }
  p.x = 3                    // error assign-to-read-only: `p` is a `const`
  let q: Point = { x: 1, y: 2 }
  q.x = 3
  print(q.x)                 // 3
}
```

A `const` whose value is a string literal on every path is a view of the literal and allocates nothing (VAL2).

### 2.3 `&` parameters

An `&` parameter changes the variable of the caller. The call writes `&` before the argument (VAL6).

```canoa
type Point = { x: int, y: int }

fn bump(&p: Point) {
  p.x += 1
}

export fn main() {
  let point: Point = { x: 1, y: 2 }
  bump(&point)
  bump(&point)
  print(point.x)             // 3
}
```

A method with `&self` changes its receiver. `for (&x of xs)` changes each element in place. The argument of `&` must be a place that can change, and two `&` arguments of one call must not overlap (section 8).

### 2.4 Closures capture variables

A lambda captures variables, not values, as in TypeScript and Swift (VAL7). A lambda that changes a captured `let` changes the variable itself.

```canoa
fn makeCounter(): () => int {
  let n = 0
  return () => {
    n += 1
    return n
  }
}

export fn main() {
  const next = makeCounter()
  print(next())              // 1
  print(next())              // 2
}
```

### 2.5 Shared variables

A top-level `let` is a shared variable. A local `let` is a shared variable when a lambda value captures it and it is changed inside a lambda, or by code that can run after the lambda is made. Every function that can name a shared variable sees one value.

```canoa
export fn main() {
  let total = 0
  const add = (x: int) => {
    total += x
  }
  add(5)
  total += 100
  print(total)               // 105
}
```

The type of a local shared variable holds no function, no `Task` and no foreign value (the no-cycle rule, section 8.9).

### 2.6 What a copy is and when one happens

A copy makes a new value with the same content. The compiler starts from a copy at every store and removes each copy that it can prove useless (VAL3). So a developer sees this behaviour:

- A store of a value that is used afterwards copies it: `const b = a` above copies, because `a` changes while `b` lives.
- A store of a value that is not used afterwards moves it: no copy.
- A `const` that is only read and whose source does not change while it lives is an alias: no copy.
- A read never copies. A read-only parameter is a view of the argument.
- A copy happens at the store, never later.

```canoa
type Todo = { title: string, done: bool }

export fn main() {
  let todos: Todo[] = [{ title: "write", done: false }]
  const first = todos[0]     // alias: `todos` does not change while `first` lives
  print(first.title)         // write
  todos[0].done = true       // changes the element in place
  for (&t of todos) {
    t.title = t.title.toUpperCase()
  }
  print(`${todos[0].title} ${todos[0].done}`)    // WRITE true
}
```

`let t = todos[0]` gives `t` its own value. A change of `t` does not change the element. When `t` is not read afterwards, that change is the error `dead-change` (section 8.8). When `todos` is read afterwards, the hint W3 says so (section 10.3).

`canoa check --copies` lists every copy that remains, with its reason (section 11).

### 2.7 Module state

A top-level `let` is a shared variable. A view of it never lives across a call that may change it: the compiler copies (VAL8).

```canoa
let queue: int[] = []

fn add(x: int) {
  queue.push(x)
}

export fn main() {
  add(1)
  const before = queue       // copy: `add` writes `queue` while `before` lives
  add(2)
  print(`${before.length} ${queue.length}`)    // 1 2
}
```

## 3. Types and copies

### 3.1 Classes of types

VAL3 defines the **shared types**: numbers, `bool`, `char`, `string`, `Bytes`, a range (SYN7), `Error` (ERR5), function values, `Task<T>`, foreign types (TYP12), and enums, tuples and optionals whose parts are all shared. A foreign value (FFI5a) is shared too. A value of a shared type has no part that can change. Every other type is **not shared** and has a generated copy function.

A function value, a `Task<T>`, a value of a foreign type and a foreign value are handles: a second binding refers to the same function, task or native object, and what it refers to is state outside the value (VAL1, VAL3). A value of a foreign type is a handle that Canoa never copies (TYP12). A `Task<T>` is a handle in the same way: a second binding refers to the same task (`execution.md`, section 7.3). A store keeps the handle and never copies what it refers to (VAL3). The opaque prelude types `Error` and `Range` have no part that can change (`prelude-and-std.md`, sections 11.2 and 12), so they are shared types (VAL3). An opaque `std` type that VAL3 does not name, such as `http.Headers`, is not shared: `Headers` has the `&self` method `set` (`prelude-and-std.md`, section 19.2). `json.Value` is an enum whose payloads hold an array and a map, so it is not shared either (`prelude-and-std.md`, section 17.7).

The pass sorts every type into one of four classes. The class says which marks a store of that type can get.

| Class | Types | Marks at a store |
| --- | --- | --- |
| **plain** | numbers, `bool`, `char`, an enum without payload; a tuple, optional or enum whose parts are all plain, and that has no indirect field (VAL10) | none: a store of a plain value is a use |
| **handle** | a function type, `Task<T>`, a foreign type, a foreign value (FFI5a); a tuple, optional or enum whose parts are plain or handle, with at least one handle part | `move` or `share` |
| **shared heap** | every other shared type: `string`, `Bytes`, `Error`, `Range`, a shared enum with an indirect field, and a tuple, optional or enum with such a part | `move`, `alias`, `view` or `copy` |
| **owned** | every type that is not shared: a record, `T[]`, `Map<K, V>`, `Set<T>`, `TextWriter`, a type parameter, and a tuple, optional or enum with an owned part | `move`, `alias`, `view` or `copy` |

A type with an indirect field (VAL10) is never plain and never a handle, because the emitters box the field. It is shared heap when it is shared, and owned otherwise. To decide whether a recursive type is shared, the fields that refer back to the type count as shared. The class of a type is the same on four targets, because the set of shared types is (VAL3).

The pass gives no mark for a plain value. Copying a plain value costs nothing on any target. (CD-ownership-2)

A `share` keeps a second reference to the same handle. It is not a copy: it has no reason, and `canoa check --copies` does not list it. Rust prints `Rc::clone` for a function value, and `.clone()` for a value of a foreign type (TYP12) and for a `Task`, whose Rust runtime type is a handle that is `Clone`; the other targets print a plain use. (CD-ownership-3)

### 3.2 The copy of a value on each target

| Class | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| owned | the generated copy function `cn_copy_<T>` (a record literal that names every field, TGT2) | `.clone()` | a plain expression (Swift values copy themselves) | the generated copy function `cn_copy_<T>` |
| shared heap | a plain use | `.clone()` | a plain expression | a plain use |
| plain, handle | a plain use | a plain use; section 3.1 for a handle | a plain expression | a plain use |

TypeScript and Kotlin make no object for a store of a plain enum with a payload, a plain tuple or a `Result` of shared types, also with `--ownership=off`: no part of such a value can change, and a write to a payload field replaces the whole value (VAL3). So two names can hold one object.

The same holds for a private record or enum with owned parts when the file proves that no code changes any part of a value of it (`../toolchain/ir.md`, section 11.3, step 18). This is a speed form: `--ownership=off` keeps the copies.

The copy function of a named type `T` is `cn_copy_<T>`, and the copy function of a structural type is the numbered `cn_copy_<n>` (ID3; `../toolchain/ir.md`, sections 8.2 and 12.5). A copy is deep: it copies every part that can change. A copy of a `TextWriter` copies its buffer (VAL3, STR4). A copy of a value of a type parameter uses the copy function of the real type (section 3.3). The four targets keep the count of copies equal: a copy mark in the IR is one copy on every target, also where the printed text is a plain expression (VAL9).

### 3.3 Type parameters

Inside a generic body a value of a type parameter `T` is owned: the pass decides as for a record (TYP13). A `copy` of a value whose type holds `T` uses the copy function of the real type:

- Rust: the bound `T: Clone` and `.clone()`.
- TypeScript and Kotlin: a hidden parameter that holds the copy function of `T`. Its name is `cn_p<i>_copy`, where `i` is the position of `T` among the type parameters (`../toolchain/ir.md`, section 12.5). The caller passes the copy function of the real type, or the identity for a shared type. A function gets the parameter when the fact "needs the copy function" holds for `T` (MOD7, section 7.2). A `public` function, an `extern fn` and a generic function used as a value always get it (TYP13, issue 4).
- Swift: a plain expression.

The pass analyses a generic function one time, not once for each use.

## 4. Places, views and stores

### 4.1 Places and temporaries

`place(e)` gives the place of an expression `e`, or "temporary". Views are replaced by their places: a use of a view is a use of its place (VAL4).

| Expression `e` | `place(e)` |
| --- | --- |
| a name `x` of a binding that is a view of the place `q`, or of a place set (sections 4.1, 9.8, 9.9) | `q`, or that place set |
| a name `x` of every other binding, and `self` | `(x, [])` |
| `a.f`, a field or a payload field of a narrowed value | `place(a)` with `.f`, or temporary when `a` is a temporary |
| `a[i]` | `place(a)` with `[*]`; with `.k` when `a` is a tuple and `i` is the `int` literal `k` (TYP5) |
| `a!` | `place(a)` with `!` |
| `m.get(k)`, `m.get(k)!` | `place(m)` with `[k]` |
| `xs.at(i)`, `xs.first()`, `xs.last()`, `xs.find(f)` (`@view` results of an array) | `place(xs)` with `[*]` |
| `s.trim()` (the `@view` result of a string) | `place(s)` |
| `try e` | `place(e)` with the payload step `.Ok.value`, or temporary when `e` is a temporary |
| `c ? a : b`, `a ?? b`, a `match` expression, `a?.f` | a **conditional**: not one place; each result operand is decided alone (section 4.5, point 10, and section 4.4). The result operand of `a ?? b` that comes from `a` is `a!`. The result operands of `a?.f` are `null` and `a!.f` |
| every other expression: a literal, a template, a call, an operator, a lambda, the name of a declared function used as a value, `await e` (section 9.14) | temporary |

A **projection of a temporary is a temporary** (VAL4): `makeList()[1]`, `load().user`, `makeList().first()!`. Its binding is an owner. A field, payload, tuple or unwrap step takes the part out. An index or entry step uses the consuming form of the prelude, which traps as `xs[i]` does (section 7.7).

**Pattern paths.** A name `b` that a pattern binds has a path `s(b)` inside the matched value: one step for each pattern around `b`, from the outside in. A pattern other than `_`, a name and `null`, matched against an optional type, adds `!` (`types-and-checking.md`, section 9.1). A variant pattern `.V(p1, ..., pk)` adds `.V.f` for its part `pi`, where `f` is payload field `i` of `V`. A tuple pattern `[p0, ..., pn]` adds `.k` for its part `pk`. A record pattern adds `.f` for its part at the field `f` (`{ f }` and `{ f: p }`). A guard `p if (c)` adds nothing. In an alternative `p | q`, `s(b)` is the longest common prefix of the paths of `b` in `p` and in `q`. (CD-ownership-35) The place of a pattern binding is the place of its matched value with `s(b)`. Each form of pattern uses it as follows:

- `const <pattern> = e` is one `const b = e'` for each name `b`, in the order of the pattern, where `place(e')` is `place(e)` with `s(b)`. When `e` is a place, each `b` is a candidate of section 9.8. When `e` is a temporary, `e'` is a temporary too, and each name owns its part of the value.
- `let <pattern> = e` is one `let b = e'` for each name `b`, in the order of the pattern, with `e'` as above: a store that `decideStore` (section 9.10) decides. Each name holds its own value (`types-and-checking.md`, section 6.8).
- `for (const <pattern> of P)`: each name is a view of the element place of section 9.8 with `s(b)`: `place(P)` with `[*]` (`[k]` for a map), or the element of the snapshot. In a consuming loop each name owns its part of the element.
- An arm of `match (P)`: section 9.9, with `q = place(P)` with `s(b)`.
- A parameter pattern `{ a, b }: T` or `[a, b]: T` (`types-and-checking.md`, section 11.1) binds a hidden parameter `i` of the kind of section 9.5, and each name `b` is a view of `(i, s(b))`; when `i` is an owner, each name owns its part. A hidden parameter has no name, so no store has the whole parameter as its source (section 7.2), and the hidden parameter of a `fn` is never owned.

### 4.2 The root of a place

The root kinds are the kinds of section 1.1. Step 3 knows them, except two that the pass decides from the facts: whether a parameter is owned (VAL5) and whether a local shared variable is a cell or a shared local. A **shared root** is a root that is a shared variable (VAL1): a top-level `let`, or a local `let` that is a shared variable, whether it is a cell or a shared local. It is syntax: step 3 knows it, and it reads no fact. So overlap (section 4.3), and the errors X1 to X3 that use overlap, read no fact (G11). Every cell and every shared local is a shared root.

### 4.3 Overlap

```text
cut(path)     = the path up to and with its first index step or entry step;
                the whole path when it has neither
overlap(p, q) = p.root == q.root
                and (p.root is a shared root
                     or cut(p.path) ⊑ cut(q.path)
                     or cut(q.path) ⊑ cut(p.path))
```

| `p` | `q` | Overlap | Why |
| --- | --- | --- | --- |
| `p.x` | `p.y` | no | different fields |
| `p` | `p.y` | yes | prefix |
| `todos[0]` | `todos[3]` | yes | both cut to `todos[*]` |
| `grid[0].cells` | `grid[1].count` | yes | both cut to `grid[*]` |
| `state.items[2]` | `state.total` | no | `state.items[*]` and `state.total` |
| `queue[0]` | `queue.length` | yes | `queue` is a top-level `let`: the root decides |

The cut makes one answer on four targets: rustc and swiftc treat an element access as an access to the whole collection (VAL4, P2-C1).

### 4.4 Views and their ranges

A view names a place and owns no value. A view is **valid** when no node in its range may change an overlapping place (section 9.7). A valid view costs nothing. Otherwise the value is copied at the start of the range (VAL4).

| View | Place | Range |
| --- | --- | --- |
| a `const b = e` whose every use is a read | `place(e)`; for a conditional `e`, the places of its result operands that are place expressions (section 9.8) | the nodes where `b` is live, from its declaration |
| a read-only argument `a` of a call `c`, the receiver `a` of a method whose `self` is read-only, and the callee `a` of a call `c` of a function value | `place(a)` | the nodes after `a`, up to and with `c` |
| an operand view: an operand of an operator, or a hole of a template, that is a place of a type that is not plain | the place | the nodes after the operand, up to and with the operator or the template |
| the variable `x` of `for (const x of P)` | `place(P)` with `[*]` (for a map, `[k]`); a name `b` of a pattern in the head adds `s(b)` (section 4.1) | the body of the loop |
| a name `b` that the pattern of an arm of `match (P)` binds | `place(P)` with `s(b)` (section 4.1) | the nodes of the arm where `b` is live, its guard included |
| a read-only parameter, inside its function | the place of the argument in the caller | the whole body |

A read-only parameter is always valid inside its function: the caller keeps the argument stable for the whole call (section 9.11). A view of a temporary is not a view: it is an owner of the temporary (section 4.1). The receiver of a method whose `self` is owned is not a view: it is a store (section 4.5, point 4).

### 4.5 Stores

These operations store a value (VAL4). The **source** is the stored expression; the **target** is the new place.

1. A binding: the initializer of a `const` or a `let`.
2. An assignment: the right side of `p = e` and of `p ??= e`.
3. A field of a record literal, an element of an array, tuple, map or set literal, a payload of an enum constructor. The arguments of a rest parameter are the elements of an array literal that the call builds, in their order; that array is a temporary argument.
4. An owned argument: the argument of an owned parameter (VAL5), the receiver of a method whose `self` is owned included; the argument of a `@stored` prelude parameter (each element of a `@stored` rest parameter); a function value at a parameter of function type that is kept (VAL7; section 9.11, point 5); and at a `spawn`, the callee when it is a function value, the receiver, every argument and the default value of each parameter that the call leaves out (VAL4, ASY1; `execution.md`, section 7.3, point 2).
5. `return e`, and the result expression of a lambda body.
6. A spread `...e` in a record literal: each field of `e` that the literal does not name. In an array literal: each element of `e`.
7. A capture by a keeping lambda value (VAL7, section 9.13).
8. A value given to foreign code (FFI5a): the positions of `interop.md`, section 6.5: an argument of a foreign operation, a value assigned to a foreign member or index, an element of an object or array literal in a foreign argument position. A branch of `? :` in such a position follows point 10, and a `return` in a lambda in a foreign argument position is a store of point 5. An argument of a foreign function that a conversion made into a Canoa function value is stored by the wrapper of the conversion (section 9.14).
9. The element stores of a prelude function with a consuming form: a function that builds a collection from the elements of another stores each element (VAL4, C-9; section 7.7).
10. A conditional is transparent: `c ? a : b`, `a ?? b`, a `match` expression, `a?.f`, `x!` and `try e`. Each result operand is a store of its own, decided alone (VAL4). `try e` stores the payload of `e`.
11. The result of a task (VAL4): `await t`, where the operand `t` is a value of type `Task<T>` and not a call of an `async` function, stores the result that the task holds into the awaiting task; `Task.all(ts)` stores the result of each task into its result array (`execution.md`, section 7.4). Section 9.14 decides it.

### 4.6 Copy sites and the plain form

Lowering in step 5 writes a copy at every **copy site** (VAL3):

1. every store whose source type is not plain;
2. the start of the range of every view in the table of section 4.4 whose type is not plain, except a `const` view (its binding is a store, point 1) and a read-only parameter inside its function (its caller decides). For `for (const x of P)` the copy site is the collection `P` before the first iteration, and the type that counts is the type of `P`.

Point 2 adds the starts of views to the stores of VAL3, so that the plain form fixes every value when it is evaluated (VAL12, point 3) and every loop sees the collection from before the loop (TYP5). (CD-ownership-4)

The pass then replaces copies by moves, aliases and views where it can prove them (section 9). The **plain form** is the IR when the pass does not run: every copy site copies (a value of a handle type is shared, section 3.1), every `&` argument and every `for (&x of P)` of a shared root is copy in, copy out, every lambda value is keeping, every local shared variable is a cell, and no prelude call or chain node is consuming. Section 9.2 gives the plain value of each mark. `--ownership=off` builds the plain form (TEST1). The marks that lowering sets (section 9.2: `split` of section 6.5, `changed`, the adapters, the wraps of TYP6 and the hidden copy arguments) are the same in the plain form. The plain form of the facts is a separate mode, `--facts=conservative` (section 7.5).

### 4.7 Changes

A node **changes** a place `q` when it:

1. assigns `q` or a place under it: `=`, `op=`, `++`, `--`, `??=`;
2. calls a method with `&self` on `q` or on a place under it: a prelude or `std` method with `&self` (the row `&self` of section 7.7 lists those of 0.1), or a user method with `&self`;
3. passes `q`, or a place under it, as an `&` argument; the change spans the call;
4. starts `for (&x of q)`; the change spans the loop.

A change of the length or of the order of a collection changes the whole collection: `xs.push(v)` changes `xs`, which overlaps every `xs[i]` (VAL4). `m.get(k)!.push(x)` changes the entry `m[k]` (TYP5). An assignment through `find`, `first`, `last` or `at` is the error X6 (section 8.7).

### 4.8 Movable places

```text
movable(p) = p.root is an owner local
             and no step of p.path is an index step or an entry step
```

A move never goes through an index, a map entry, an `&` parameter or a shared variable (VAL4). The root kinds of section 1.1 already keep `&` roots and shared roots out of "owner local". A place set (section 9.8) is never movable: the program chooses its place when it runs, so a store from it cannot take the value out of one known place. (CD-ownership-41) A place that can change is defined in `types-and-checking.md`, section 7.1.

## 5. The order of evaluation

### 5.1 The rules

These rules are VAL12. They hold on four targets.

1. **Left to right, one time.** The callee of a call of a function value, then the receiver, then the arguments. The operands of an operator. The fields of a record literal in the order written, not the order of the type; a spread at its written position. The elements of an array, tuple, map or set literal. The holes of a template. The arguments that a rest parameter collects are arguments like the others: each one is finished, with every call and `await` in it, before the next one starts. `&&`, `||`, `??`, `?.` and `? :` evaluate their right side only when it is needed. The subject of a `match`, the collection of a `for`, and the bounds and the step of a range are evaluated one time, before the first iteration.
2. **Assignment.** `place = value`: first the index and key expressions inside `place`, left to right; then `value`; then the checks of the store (an index in range, a present key for `m.get(k)!`, a present value for `p!`) and the store. `place op= value`, `place++`, `place--`: first the index and key expressions inside `place`, one time; then the old value is read, with its check; then `value`; then the operation with its checks (NUM1); then the store. `place ??= value`: the index and key expressions; the old value with its check; when it is not `null`, nothing more; else `value` and the store.
3. **A value is fixed when it is evaluated.** A later operand of the same expression, and the callee, cannot change the value that an earlier operand gave. The pass makes this true: it copies a view that a later operand or the callee may change (sections 9.7 and 9.11).
4. **`&` arguments.** For an `&` argument and a `&self` receiver, the index and key values of its place are evaluated at its position in the argument order. The access starts when every argument, a default value included, is evaluated and ends when the call returns. The checks of its place (an index in range, a present key for `m.get(k)!`, a present value for `p!`) run when the access starts. The access of `for (&x of P)` starts before the first iteration and ends after the last.
5. **Defaults.** A default value of a parameter is evaluated at each call that leaves the argument out, after the written arguments, in the order of the parameters. A field default of a record is evaluated at each literal that leaves the field out, after the written fields, in the order of the type.
6. **One place decides.** `legalize` (TGT7) rewrites every expression whose native order differs on a target into temporaries, from the table of section 5.2. An emitter never reorders. The rewrite rules are in `../toolchain/ir.md`.

### 5.2 Native orders

The table lists every form whose native order differs from the rules on some target, and who makes the result the same. "Same" means that the native form already follows section 5.1. A row that `legalize` fixes names its row of TGT7. A conformance case checks each row (VAL12, point 6).

| Form | Rule | TypeScript | Rust | Swift | Kotlin | Who fixes it |
| --- | --- | --- | --- | --- | --- | --- |
| `x op= f()`, where `f` changes `x` (`x` was 1, `f` sets 10 and returns 1) | old value, then `f`: 2 | same: 2 | **`f` first: 11** on a native place (rustc 1.100.1: `a[0] += f(&mut a)` and a local in the same form give 11); the printed form of a cell of module state reads the old value first: 2 | **`f` first: 11**, because `+=` takes `x` `inout` (E1) | same: 2 | `legalize`, the row "the old value is read before the value in `place op= v`" of TGT7, for Swift and Rust: the old value into a temporary |
| `a[i()] = v()` | `i`, then `v` | same | **`v`, then `i`** (E1) | same | same | `legalize`, the row "the place is evaluated before the value in `a[i] = v` and `a[i] op= v`" of TGT7, for Rust |
| `a[i()] op= v()` | `i`, old value, then `v` | same | **`v`, then `i`** (E1) | **`i`, `v`, then the old value** (TGT7) | same | `legalize`, the same row of TGT7, for Rust, and the row "the old value is read before the value in `place op= v`", for Swift and Rust |
| `xs[i] = v()`, with `i` out of range and a `v` that prints | `v`, then the trap | **the trap before `v`** | same | **the trap before `v`** | **the trap before `v`** | `legalize`, the row "the checks of the place run after the value in `a[i] = v`" of TGT7, for TypeScript, Swift and Kotlin |
| `p.f = v()` and `p.f op= v()`, where `v` gives the variable `p` a new value | `v`, then the store into the new value of `p` | **the object of `p` is read before `v`**, and the store is lost | same | same | **the object of `p` is read before `v`**, and the store is lost | `legalize`, the row "the object that `p.f = v` changes is read after the value" of TGT7, for TypeScript and Kotlin: the value into a temporary, where `v` may change `p` by the facts (MOD7) |
| a record literal whose fields are written in another order than the type declares them | written order | **the key order of the type**: one object shape for each type (TGT2) | same | **declaration order**: the labels of an initializer follow the declaration | same: named arguments run in the written order (probe) | `legalize`, row "literal fields evaluated in the order written" of TGT7 |
| a spread `{ ...e, f: v }` | `e`, then `v` | same | **`v`, then `e`**: the base of `..e` runs after the written fields (probe) | no spread form | same | lowering, on every target: the spread becomes reads of the fields of `e`, and `e` goes into a temporary first when it is not stable (`../toolchain/ir.md`, sections 9.5 and 10.2.7) |
| an `&` argument or a `&self` receiver whose place has an index, a key or `!`, followed by other arguments: `f(&xs[i()], v())` | `i`, `v`, then the checks of the place | **the element is read, and checked, at the argument** | **borrowed and checked at the argument** (probe: the trap comes before `v`) | same with the runtime accessors of `../targets/swift.md`, section 7.6 (Swift 6.4.2: `i`, `v`, then the trap of ERR2); the native subscript also checks there but stops with the message of Swift, and `cnIndex(i, xs.count)` in the index would check at the argument | **checked at the argument** (probe) | `legalize`, the row "the checks of the place of an `&` argument or of a `&self` receiver run when the access starts, after the later arguments" of TGT7, for TypeScript, Rust and Kotlin: the index and key values and the later arguments into temporaries, then the access; on Swift, the accessors of `../targets/swift.md`, section 7.6 |
| a read-only argument that a later argument or the callee changes: `rd(p, bump())`, `p` a top-level record, `bump` sets `p.n` to 10 | the value of `p` before `bump`: 2 | **11**: the object is passed | **panic: already borrowed** | same: 2 | **11** | the pass: a copy before the call (section 9.11) |
| a loop over a collection that the body changes | the collection from before the loop (TYP5) | **the loop sees the change** | **borrow error** | same: `for` iterates a copy | **`ConcurrentModificationException`** | the pass: a snapshot (section 9.8) |
| a pattern binding whose subject the arm assigns | the old payload | same | **borrow error** | same | same | the pass: a moved or copied binding (section 9.9) |
| a default parameter value or a field default, with written arguments | after the written arguments and fields | same: the callee evaluates defaults | no default parameters: `legalize` passes the default at the call, after the written arguments (TGT7) | same (probe) | same (probe) | `legalize`, the row "a default parameter" of TGT7, for Rust |

A cell marked "probe" was checked with swiftc 6, rustc, Bun and Kotlin 2 on the JVM when this chapter was written. E1 of `canoa-specs/survey/critique-semantics-soundness.md` holds the evidence of the other cells. The Why of TGT7 holds the later probes of the rows of `op=` and of `a[i] = v`, with Swift 6.4.2 and rustc 1.100.1. The Swift cell of the row of an `&` argument was measured with Swift 6.4.2: `f(&xs[cnIndex(i(), xs.count)], v())` prints `i` and traps before `v` runs; `f(&xs[i()], v())` prints `i` and `v` before the message of Swift; the accessors `f(&xs[cnPlace: i()], v())`, `f(&m[cnPlace: k()], v())` and `f(&o.cnPlace, v())` print the parts, `v`, then the trap of ERR2, in the four builds of `../targets/swift.md`, section 16 (R5-070). The conformance case of each row keeps the check (VAL12, point 6).

### 5.3 Samples

```canoa
let x = 1

fn setTen(): int {
  x = 10
  return 1
}

fn i(): int {
  print("i")
  return 0
}

fn v(): int {
  print("v")
  return 7
}

export fn main() {
  x += setTen()
  print(x)                   // 2
  let xs = [0, 0]
  xs[i()] = v()              // i, then v
  print(xs[0])               // 7
}
```

The printed lines are `2`, `i`, `v`, `7` on four targets.

## 6. Module state and effects

This section gives what the pass needs from VAL8. The run-time rules of module state (the lazy cell, its four states, the traps, the warning for an initializer with an effect, the form on each target) are in `execution.md`, section 4.

### 6.1 Module state as roots

- A top-level `let` is a shared variable (VAL1) and a shared root. Its parts are live at every node: other functions can read it later. So a store from it never moves.
- A top-level `const` never changes after its initializer ran. A view of it is always valid. Its parts are live at every node too, so a store from it copies.
- A constant initializer is a native constant (VAL8; `execution.md`, section 4.1). The pass treats it like any other top-level binding.
- In Swift the run-time exclusivity check stays on for module state (C-18). It is the only run-time check of the pass on Swift (TGT4). An exclusivity failure in Swift output is a bug of the pass (TEST7).

### 6.2 Points that may change every shared variable

These nodes may read and write every shared variable, top-level or local (VAL8, MOD7). This chapter calls them **wild points**:

1. a call of a function value, also of a parameter of the function, also of a parameter that is only called;
2. a call that passes a function value that is not a lambda or the name of a declared function written at the call; a wrap of TYP6 or an adapter (section 9.11, point 5) counts as the function value that it calls;
3. a call of an `extern fn`, and a call of a function whose fact `unknown` holds;
4. an operation on a foreign value that can run TypeScript code: a call, `new`, a member access, indexing, an assignment to a member or an index, a conversion to a Canoa value (FFI5a, point 11);
5. an `await`.

A hidden call (VAL8; section 7.2, point 1) is a call of a declared function at the node that makes it: the use of a top-level binding calls its initializer, and a call or a record literal that leaves out a default calls the hidden function of that default. So it is a wild point by point 3 when the fact `unknown` of its hidden function holds.

A call of a declared function `g` that is not a wild point may change exactly:

- the top-level `let`s in `writes(g)` (section 7.1);
- every place that the body of a lambda written as an argument of the call changes, and the effects of that body (MOD7), or of the declared function whose name is the argument.

A call of a function never changes a local `let` of the caller that is not a cell, except through an `&` argument or through a lambda written at the call.

### 6.3 Initializers

The first use of a top-level binding runs its initializer (VAL8). So a use of a top-level `const` adds the effects of its initializer to the function that uses it (VAL8, P2-C3). A use of a top-level `let` whose initializer is not constant adds the effects of its initializer too: it runs at the first use in the same way, and the use is a hidden call of VAL8. The solver adds an edge from the using function to the initializer (section 7.4). In the same way, a call that leaves out an argument with a default, and a record literal that leaves out a field with a default, add the effects of the default value, which runs there: each is a hidden call too (VAL8; VAL12, point 5; section 5.1, point 5).

The same holds inside one function body. Where the pass names a place again in place of a temporary that holds it, the access must not pass a point of the evaluation order (VAL12) where the program can see the change. So when the root of the temporary is a lazy cell, or its access may trap, a use of it stays at the place of the temporary in these cases (CD-ownership-47):

1. a later operand that keeps its place reads a variable that the initializer changes: `two(LAZY, st)`, where the initializer of `LAZY` changes `st`;
2. the call or the store borrows for an `&` argument or a `&self` receiver a variable that the initializer reads or changes, or a place whose own access may trap or run an initializer: `put(&st, LAZY)`. The borrow starts after every argument (VAL12, point 4), so the initializer runs before it. The check of an argument that may trap runs before it too, when the two traps have different texts: `put(&xs[9], none!)`;
3. a later operand that keeps its place is the first use of another binding, and both accesses may do more than give a value (output, input, a trap), or one initializer changes what the other reads or changes: `A.concat(B)`. A trap of the access itself then keeps its place too.

The use that stays reads the cell and copies nothing. A binding with a constant initializer, and an initializer that has no such effect, leaves nothing. No fact tells whether the initializer of a binding of another module writes output or traps, so point 3 counts each such initializer that is not of the form of TYP9, point 4.

### 6.4 `await`, `spawn` and tasks

- An `await` is a wild point (ASY2). A view of a shared variable never lives across it: the pass copies (VAL8).
- `spawn f(args)` stores the callee when it is a function value, the receiver, every argument and the default value of each parameter that the call leaves out now (VAL4, ASY1; `execution.md`, section 7.3, point 2): each is an owned argument (section 4.5, point 4). The task runs at a later `await` of the isolate, so the `spawn` node changes nothing now. An `&` argument or a `&self` receiver in a `spawn` is the error X4 (VAL13). After lowering, each stored part is a temporary, a literal or a declared function (`../toolchain/ir.md`, section 9.5); the store into the temporary is the store of this bullet.
- A call of an `async` function stands under `await`: the node is both a call and a wild point.
- `await t` of a task value stores the result of the task (VAL4; section 4.5, point 11; section 9.14).
- 0.1 has one isolate. A `Task` is a handle (section 3.1).

### 6.5 Reads and writes of one shared root in Rust

Rust prints a top-level `let` as a `thread_local!` cell and a local cell as `Rc<Cell<T>>` or `Rc<RefCell<T>>` (TGT3). Every read of a cell ends before a write of the same cell starts, and no borrow is held across a node that may change the cell (VAL7, TGT3). The pass makes this true in two ways:

- A view of a shared root is valid only when no node in its range may change it (section 9.7). The Rust guard of the view lives for the range and never meets a write. For a `const` alias of a top-level `let` the range runs to the end of the statement that holds the last use of the alias, where Rust ends the guard (section 9.8, CD-ownership-42).
- Lowering gives the mark `split` to a statement that reads and writes the same shared variable. Step 3 gives the shared variables (section 1.1), and every cell and every top-level `let` is one, so lowering needs no decision of the pass. `legalize` evaluates the reads into temporaries before the write on Rust (row 16 of `../toolchain/ir.md`, section 11.1). `user.visits = user.visits + 1` on a cell becomes a read into a temporary, then the write. The mark is needed for correctness, not for speed, so the plain form has it (section 4.6). (CD-ownership-7)

## 7. The facts

### 7.1 The list

The facts are the closed list of MOD7. The compiler infers them from bodies, only for speed. A fact never changes a type, an error or a meaning (G11).

| Fact | Values | What reads it | Conservative value |
| --- | --- | --- | --- |
| the mode of each data parameter that is not `&` | owned or read-only; and stored on no path, some paths or every path | the pass (section 9.11), the take-over fix (section 11.3) | read-only |
| "only called", for each parameter of function type | yes or no ("kept") | the representation: a borrowing or keeping lambda, a cell, `impl FnMut` or `Rc<dyn Fn>`, the Swift type and isolation (VAL7, ASY3) | no |
| `reads`, `writes` | the top-level `let`s that the function may read and may write by name, through every call | the pass (section 9.7, 9.12), W1 | every top-level `let` |
| Swift `const` reads | the top-level `const`s that are not native constants that the function reads | ASY3 | every such `const` |
| `unknown` | yes or no | the pass (wild points), ASY3 | yes |
| `spawns` | yes or no | ASY3 | yes |
| `recursive` | yes or no | the Rust form of an only-called parameter (`impl FnMut` or `&mut dyn FnMut`) and the box of an `await` of a call (`Box::pin`), both TGT3; the Kotlin `inline fun` (TGT5) | yes |
| "needs the copy function", for each type parameter | yes or no | the hidden copy parameters of TypeScript and Kotlin (TYP13) | yes |

`--facts=conservative` gives every fact the value of the last column (TEST1). (CD-ownership-8 for the conservative value of each row; MOD7 fixes the value of `recursive`.)

### 7.2 Local facts of one body

Step 3 records local facts for each `fn`, each function of an `impl`, each `test` body, each top-level initializer and each default value of a parameter or a field (`types-and-checking.md`, section 16). The facts of a lambda belong to the body that holds it. A local fact is a set, a boolean or a **condition**:

```text
Cond = true | false
     | Owned(g, j)        -- parameter j of g is owned
     | Kept(g, j)         -- parameter j of g, of function type, is kept
     | Unknown(g)         -- the fact `unknown` of g
     | NeedsCopy(g, U)    -- type parameter U of g needs the copy function
     | all(Cond, ...)
     | any(Cond, ...)
```

A condition has no negation, so every condition grows when an atom grows: the least fixpoint exists and propagation finds it (section 7.4). Step 3 stores conditions as a graph of gates, with one gate for each node of the control-flow graph at most, so that equal parts are shared.

The local facts of a body `f`:

1. **Calls.** For each call node, in source order and with its span: the callee (a declaration, a function value, an `extern fn`, a foreign value), and for each argument whether it is data, a lambda written at the call, or another function value. Three **hidden calls** are calls of a declared function too (VAL8; `types-and-checking.md`, section 16, point 1): each use of a top-level binding calls its initializer; each call that leaves out an argument with a default calls the hidden function of that default; each record literal that leaves out a field with a default calls the hidden function of that default. Step 3 records the edge for every top-level binding, because it cannot see the initializer of a binding of another file; a constant initializer runs no code, and its local facts are empty, with the mark `constant` (`../toolchain/architecture.md`, section 9), so its edge adds nothing. A record literal that leaves out a field with a default is not a constant initializer, because the default runs at the literal (VAL8).
2. **Stores of each data parameter** `i` that is not `&`: the conditions `every(i)` and `some(i)` below. `self` of a `self` method is such a parameter (VAL5).
3. **Each parameter of function type** `k`: the condition `kept(k)` below, and whether the body calls `k`.
4. **Effects.** The top-level `let`s that the body reads and writes by name, each with the span of the first node that names it, and the top-level `const`s that it reads. A write is an assignment, a change in place, an `&` argument, a `&self` receiver and the collection of `for (&x of ...)` (section 4.7). Each top-level initializer also records whether it is a constant initializer (`execution.md`, section 4.1). Step 3 cannot see the initializer of a `const` of another file, so the solver keeps the `const`s that are not native constants (section 7.4, step 3.3).
5. **Unknown**: the condition `unknownLocal` below.
6. **Spawns**: the body holds `spawn`.
7. **The copy function**: the condition `copy(T)` below, for each type parameter `T`.

**The store condition of a node.** `storeCond(n, i)` says whether the node `n` stores the whole parameter `i`. It takes the first row that holds:

| Node `n`, with the whole parameter `i` as its source | `storeCond(n, i)` |
| --- | --- |
| a store of kind 1, 2, 3, 5, 6 or 8 of section 4.5 | `true` |
| the receiver or an argument of a `spawn` | `true` (VAL5) |
| an argument of parameter `j` of a declared function `g` | `Owned(g, j)` |
| an argument of a `@stored` prelude parameter | `true` |
| an argument of a function value, of an `extern fn`, of a foreign value | `false` (read-only) |
| a capture by a lambda value `L` that is written as argument `j` of a call of a declared function `g`, when that call is not the operand of a `spawn` | `Kept(g, j)` |
| a capture by every other lambda value | `true` (VAL7) |
| every other node | `false` |

The row of a `spawn` comes before the rows of a declared function, of a function value, of an `extern fn` and of a foreign value. So `spawn g(doc)` stores `doc` also when `g` takes it read-only. A lambda value in a `spawn` falls to the row "a capture by every other lambda value". The receiver of a method is its argument 0, so the row "an argument of parameter `j` of a declared function `g`" covers it (VAL5). The source is the whole parameter `i` when it is the name `i` itself. A part of `i` (`i.f`, `i[0]`), a `@view` result of `i` (`i.trim()`) and the name of another binding are not the whole parameter: step 3 knows no views, and a store of a part copies only that part (VAL5). Each name of `const { a, b } = i` or `let [a, b] = i` stands for a part of `i` (section 4.1, pattern paths), so such a binding does not store the whole parameter. (CD-ownership-9) A transparent conditional puts each result operand on its own path of the graph, so `return c ? doc : other` stores `doc` on one path only.

**Every path.** The graph of step 3 is reducible: a language with structured control flow has a back edge only from inside a loop to its head. A path with a cycle passes every node of the same path without the cycle, so only the paths without a back edge matter. Compute on the graph without its back edges, in reverse postorder:

```text
in(entry) = false
in(n)     = all(out(p) for each predecessor p of n on an edge that is not a back edge)
out(n)    = any(in(n), storeCond(n, i))
every(i)  = in(exit)
```

A path that traps or ends in `never` does not reach the exit, so it does not count. An edge of `try` to the exit does count: that path returns without a store. (CD-ownership-10)

**Some path.** `some(i) = any(storeCond(n, i) for each node n that the entry reaches)`.

**Kept.** `kept(k) = any(keepCond(n, k) for each node n that the entry reaches)`, where `keepCond` is `storeCond` with these changes:

- A call of `k` gives `false`, except `spawn k(...)`, which stores `k` and gives `true` (VAL5).
- An argument of a `spawn` gives `true` (VAL5): in `spawn g(k)` the task stores `k`, also when `g` only calls it.
- An argument of a function value, of an `extern fn` or of a foreign value gives `true`.
- Outside a `spawn`, an argument of a declared function `g` at its parameter `j` gives `Kept(g, j)` (VAL5).
- A call node in which one part holds `k` and another part names `k` gives `true` (VAL5), also when its callee is `k`. The parts are the callee, the receiver and the arguments. A part holds `k` when it is `k`, a conditional with `k` as a result operand, or a lambda whose body names `k`. A part names `k` when `k` occurs anywhere in it. An argument that calls `k` names `k` and does not hold it: that call ends before the next part. The test reads only the call node.

Samples: `return f(f(x))` keeps `f`, because the callee holds `f` while the argument calls it; `twice(f, f)` and `twice(f, (x) => f(x))` keep `f`, and Rust then passes `&*f` or a lambda that uses `f` through a shared borrow; `return add(f(1), f(2))` keeps nothing. The last change exists for Rust: rustc lends an own `impl FnMut` parameter to one part of a call at a time (E0499; VAL7, TGT3).

**Unknown.**

```text
unknownLocal = any(
  true          for each call of a function value that is not a parameter of f,
  Kept(f, k)    for each call of the parameter k of f,
  true          for each call of an extern fn, and each operation on a foreign value that can
                run TypeScript code (FFI5a, point 11),
  Kept(f, k)    for each call that passes the parameter k of f,
  true          for each call that passes another function value that is not a lambda or the name
                of a declared function written at the call,
  Unknown(g)    for each call of a declared function g)
```

A call of a parameter `k` that is only called, and a call that passes `k` on, leave `f` known: each caller adds the effects of the lambda that it passes (MOD7). Inside `f` both calls are still wild points (section 6.2).

**The copy function.**

```text
copy(T) = any(
  true            for each copy site of f whose type holds T and whose source is not a temporary,
  true            for each `&` argument, `&self` receiver and `for (&x of P)` of f whose place has
                  a shared root and whose type holds T,
  true            for each use of a generic declared function as a value with a type argument
                  that holds T,
  NeedsCopy(g, U) for each call of a declared function g that binds its type parameter U to a
                  type that holds T)
```

A temporary never needs a copy. Every copy that the pass can make stands at a copy site or is a copy in, copy out (section 9.12), and a generic function used as a value always takes the copy function (section 3.3), so the condition holds whenever step 5 prints a copy of `T` or passes the copy function of `T`. (CD-ownership-11)

### 7.3 Declared facts

Some functions have facts that their declaration fixes:

| Function | Modes | Function parameters | Effects | Copy functions |
| --- | --- | --- | --- | --- |
| `public fn` (C-2), and a method of a `public` type: a method has the visibility of its type (SYN12, VAL5) | every data parameter read-only, `self` included; the result owned | kept | from its body | every type parameter (TYP13) |
| `extern fn` | read-only, as declared | kept | `unknown`; `reads` and `writes` empty | every type parameter (TYP13) |
| a prelude or `std` function | from its marks (section 7.7) | `@called` only called; else kept | none: a prelude or `std` function changes no Canoa state (`prelude-and-std.md`) | not a fact: the emitter expands the call |
| a function of another build unit | the facts recorded with its summary (MOD6) | the same | the same | the same |

When the recorded facts of a function of another build unit are missing, it gets the conservative facts. (CD-ownership-12)

A named function used as a value keeps its inferred facts for its direct calls. When it has an owned parameter, its value is an **adapter**: a function with the fixed signature of C-2 that copies each owned argument and then calls the named function (section 9.11). A call of a function value is a wild point.

### 7.4 The solver

Step 4 solves the local facts of the build unit in one sequential pass (TOOL2). The answer is the least fixpoint (MOD7, VAL5).

1. **The graph.** One node for each body with local facts. One edge `f → g` for each call of a declared function `g` in `f`, the hidden calls of VAL8 (section 7.2, point 1) included.
2. **Components.** Find the strongly connected components with an iterative Tarjan algorithm. It gives the components callees first. Within a component, order the members by their position in the source: module path, then offset. (CD-ownership-13) A function is `recursive` (MOD7) when its component holds two nodes or more, or when it has an edge to itself. A call inside a lambda of `f` is an edge from `f`, because the facts of a lambda belong to the body that holds it (section 7.2).
3. **For each component `C`, in that order:**
   1. **Booleans.** The atoms `Owned(f, i)`, `Kept(f, k)` and `NeedsCopy(f, T)` of the members of `C` are unknown; every other atom already has its value. A declared fact (section 7.3) is a constant. Solve by propagation:
      ```text
      every gate starts false
      for each `all` gate: pending = its number of inputs that are not yet true
      queue = every input that is true: `true`, and the atoms of earlier components that are true
      while the queue is not empty:
        take x from the queue
        for each gate g with x as an input:
          if g is `any`: g becomes true
          if g is `all`: pending(g) -= 1; g becomes true when pending(g) == 0
          a gate that becomes true goes into the queue one time
        if x is every(i) of f, and the modes of f are not declared:     Owned(f, i) becomes true
        if x is kept(k) of f, and the function parameters of f are not declared:
                                                                        Kept(f, k) becomes true
        if x is copy(T) of f:                                           NeedsCopy(f, T) becomes true
        an atom that becomes true goes into the queue one time
      every atom that is not true is false
      ```
      A parameter is owned when `every(i)` is true. The fact also records "some paths" when `some(i)` is true and `every(i)` is false, and "no path" otherwise. `some(i)` is solved with the same propagation.
   2. **Unknown.** With the atoms of step 1, evaluate `unknownLocal` of each member. `unknown(C)` holds when one of them holds. Every member gets `unknown(C)`: in a component every member reaches every other one through calls. `Unknown(g)` of a member of `C` inside its own conditions counts as false in this step; that is exact, because the answer is the same for every member.
   3. **Sets.** `reads(C)` is the union of the local reads of the members and the `reads` of every callee outside `C`. The same holds for `writes`, the Swift `const` reads and `spawns`. The Swift `const` reads keep only the `const`s whose initializer is not a constant initializer (section 7.2, point 4). Every member gets the sets of `C`. `reads` and `writes` keep only named variables; `unknown` stands for "every variable" (section 6.2).
   4. **Witnesses.** For each top-level `let` `x` in the sets of `C`, each member `f` gets one witness, a node of `f`:
      - the first node of `f` that names `x` (section 7.2, point 4);
      - else the first call of `f`, in source order, whose callee is outside `C` and has `x` in its sets;
      - else the first call of `f`, in source order, to a member of `C` at a lower level. The levels come from a breadth-first walk backward over the calls inside `C`: the members of the first two cases are at level 0, and every other member is at level `d + 1` when it calls a member at level `d` and no member at a lower level.

      Every member gets a witness: some member is at level 0, and each member of `C` reaches every other member. At each call a chain of witnesses goes to a lower level or out of `C`. So it holds no body twice, and it ends at a node that names `x`. W1 prints the chain (section 10.1). (CD-ownership-14)
4. **Output.** The facts of each function, in a table that step 5 reads.

The solver reads no type, gives no error and decides no meaning. A body with an error gets conservative facts (MOD7). A body has an error when an error of steps 1 to 3 has its primary span inside its declaration, or when an expression, a pattern or a local of it has the type `{error}`, as at a use of a name whose import has an error (MOD7). A body reaches an error when it has an error or calls a body that reaches an error, a hidden call included. Step 4 marks this for each component, in the order of step 3: a component reaches an error when a member has an error or a callee outside it reaches one. The mark is no fact: it only removes the warnings that read facts (section 10).

### 7.5 Conservative facts

The conservative value of each fact is the last column of section 7.1. It gives a correct program with more copies (G11):

- a read-only parameter copies at its stores in the body;
- a kept function parameter makes the lambdas of the callers keeping, so their captures are stores and their changed captures are cells;
- `unknown` and the full sets make every call a wild point, so every view of a shared variable across a call copies, and every `&` of a shared variable is copy in, copy out;
- every type parameter takes the copy function;
- every function is `recursive`: on Rust every only-called parameter is `&mut dyn FnMut` and every `await` of a call is boxed, and on Kotlin no function is an `inline fun`.

Every conformance case gives the same output under `--facts=conservative` (TEST1). The conservative facts of a body with an error give no warning: a warning that reads facts is not given in a body that reaches an error, and none reads the facts of a function whose body reaches an error (MOD7).

### 7.6 Cost and incremental builds

- Tarjan: `O(V + E)` for `V` bodies and `E` edges.
- Propagation: each gate and each input of a gate is visited one time: linear in the size of the conditions. The conditions of a body have at most one gate for each node of its graph and each parameter, so their size is linear in the size of the body for each parameter.
- Sets: one union for each member of a component and for each edge that leaves it. A set is a bit set over the top-level `let`s of the build unit.

Measured on the input of E7 of `canoa-specs/survey/critique-compiler-architecture.md`: 3.3 ms for 20,000 functions with 100,000 calls, with the order of components; a plain worklist took 48,953 ms (MOD7). TEST4 gives the budget: 10 ms.

After an edit, step 4 runs again for the build unit. A function whose facts changed lowers again only the files that call it (MOD6).

### 7.7 Prelude summaries

The prelude text declares a summary for each prelude function with the marks `@called`, `@stored`, `@view` and `@consuming` (`prelude-and-std.md`, section 2.2, point 3). The pass reads the marks in place of a body. The declaration files are the normative list; this table repeats the 0.1 functions for the pass.

| Mark | 0.1 functions | What the pass does |
| --- | --- | --- |
| `@called` on a parameter of function type | array: `find`, `findIndex`, `findLast`, `findLastIndex`, `filter`, `map`, `flatMap`, `forEach`, `some`, `every`, `count`, `reduce` (the callback), `sort(comparator)`, `sortBy(key)`, `toSorted(comparator)`; map and set: `forEach`; `Result`: `map`, `mapErr` | a lambda written as the argument is a direct lambda (VAL7): it borrows its captures, and its body counts at the call |
| no mark on a parameter of function type | for example the handler of `http.serve` | the parameter is kept: a lambda written as the argument is a keeping lambda value |
| `@view` on a method | array: `at`, `first`, `last`, `find`; map: `get`; string: `trim` | the result is a view of a place of the receiver (section 4.1) |
| `@stored` on a parameter | array: `push`, `unshift`, `splice` (the items), `concat` (the other arrays), `reduce` (the initial value); `Map(entries)`, map `set` (key and value); `Set(values)`, set `add` | the argument is an owned argument: a store |
| `@consuming` on a method | array: `slice`, `concat`, `filter`, `map`, `flatMap`, `entries`, `toReversed`, `toSorted`, `toSorted(comparator)`; map: `keys`, `values`, `entries`; set: `values`; `Result`: `map`, `mapErr`, `ok`, `err`; `TextWriter`: `toString`; string: `bytes`; the `std` function `http.Headers(entries)`, whose argument takes the place of the receiver | the consuming form below |
| `&self` | array: `push`, `pop`, `shift`, `unshift`, `splice`, `clear`, `swap`, `reverse`, `sort`, `sort(comparator)`, `sortBy`; map: `set`, `delete`, `clear`; set: `add`, `delete`, `clear`; `TextWriter.write`; the `std` method `http.Headers.set` (`prelude-and-std.md`, section 19.2) | a change of the receiver (section 4.7) |

A parameter with no mark is read-only. A result with no `@view` is a new value: a temporary. This holds also when a runtime returns a part of its input (`trimStart`, `trimEnd`, `slice`, the cut functions; STD2). A prelude function changes no shared variable, so a call of it is not a wild point, unless it passes a function value that is not a lambda written at the call.

**The consuming form** (VAL4, C-9). A call of a `@consuming` method is **consuming** when its receiver is a temporary, or a movable place that is dead after the node of the receiver. The node of the receiver comes before the arguments, and the call node uses every place that a lambda argument uses, so `xs.map((x) => x + xs.length)` is not consuming (P2.6). A receiver with the mark `copy-before` (section 9.11, point 3) is a temporary of the call, so that call is consuming. In a consuming call:

- each element of the receiver moves into the result;
- a callback gets each element as an owner: its element parameter is an owner local of the lambda.

In a call that is not consuming, also a call of a method without `@consuming`, two rules hold (CD-ownership-38):

- **Stores.** The function stores each part of the receiver that it puts into its result: the elements that `slice`, `concat`, `filter`, `toReversed` and `toSorted` keep; the element in each pair of array `entries`; the keys, the values or the entries of map `keys`, `values` and `entries`; the elements of set `values`; the payload of `Result.ok` and `Result.err`; the payload that `Result.map` and `Result.mapErr` carry over unchanged. These stores are one copy mark for the call when their type is not plain. Its reason is `param-stored` when the root of the receiver is a read-only parameter, `cannot-move` when the receiver is another place that is not movable (section 4.8), and `used-later` otherwise (section 9.10). The other arrays of `concat` are `@stored` arguments, decided alone.
- **Callbacks.** A callback gets each element as a view of its place in the receiver: `place(receiver)` with `[*]` for an array or a set, with `[k]` for a map (the key and the value), with `.Ok.value` or `.Err.error` for a `Result`. What `map` and `flatMap` put into their result is the result of the callback: a store of kind 5 (section 4.5) in the body of the lambda, decided there.

In a consuming call of `TextWriter.toString` the buffer moves into the result (STR4): Rust moves it; Swift and the JVM copy the text inside the runtime, with no copy mark. Swift releases a buffer above 1 MiB part by part during this copy, so a long text does not stand in memory two times. A call that is not consuming builds a new string and stores no part of the receiver. The consuming form of `string.bytes` and of `http.Headers(entries)` follows the same rule: Rust moves the text or the list into the result, the other targets make the result as in every other call, and no form has a copy mark.

The callback of `reduce` gets its accumulator as an owner: `reduce` owns the accumulator and passes it by value. (CD-ownership-15)

**Chain nodes** (STD1). A chain is a receiver, one or more combinators (`filter`, `map`, `flatMap` and `entries` of an array) and an optional end: a reducer (`length`, `join`, `includes`, `some`, `every`, `find`, `reduce`, `count`) or a `for` over the chain. With the option `chain_nodes`, lowering makes a chain one IR node where `../toolchain/ir.md`, section 10.2.10 allows it; every other chain is one call for each combinator, decided by the rules above. Rust prints one iterator chain; Swift prints `lazy` before a reducer. The elements flow through the node with no list between two combinators. The pass decides a chain node by these rules (CD-ownership-38):

1. The node is consuming when its receiver meets the condition of a consuming call.
2. An element is a **receiver element** up to the first `map` or `flatMap` step (`entries` keeps it, inside its pair), and a new value of the node after that step. A callback gets a new value as an owner. It gets a receiver element as an owner when the node is consuming, and as a view of `place(receiver)` with `[*]` otherwise.
3. A node that is not consuming stores each receiver element that leaves it: the elements that it collects when it has no end, the element that `find` gives, and the element that each round of a `for` over it gets. These stores are one copy mark for the node when their type is not plain, with the reason of the rule **Stores** above. Every other end stores no receiver element. The results of `map` and `flatMap` are stores of their lambda bodies.
4. The variable of a `for` over a chain owns each element (section 9.8: the collection is a temporary).

The plain form is one call for each combinator (STD1, ROAD rule 4).

## 8. The errors of step 3

### 8.1 Common rules

- Step 3 decides X1 to X6, the dead-change error and the no-cycle error on the control-flow graph of each body (VAL13, TOOL2; `types-and-checking.md`, section 14.3).
- Each error reads only the text of one body and declared signatures: `&`, `async`, `const`, `public`, the prelude marks. It reads no fact (G11). "Shared variable" and "lambda value" are syntax (VAL1, VAL7). So an edit inside another function never makes one appear or disappear. A check case holds this: a callee that starts to store its callback creates no error in a caller (VAL13, TEST2).
- Each report has a code, one sentence, the primary span, a second span with a label, a note when one helps, and a fix when one exists. The editor applies a fix that is marked "safe" without a question.
- Everything else that looks like a conflict is not an error: the pass answers it with a copy. `addLen(&todos[0], todos.length)` is legal, because the read-only argument is evaluated before the access starts (VAL12, point 4).
- A body with an error gets conservative facts, and its file is not lowered (MOD7, G6).

Each error has one name and one code. The names below are the names of the rows of the code table, and `diagnostics.md`, section 8.5 gives the code of each. A TEST2 mark writes the name, as in `//~ X1`, or the code (`diagnostics.md`, section 6.6). X1 to X6 are the names of VAL13; the names `dead-change` (section 8.8) and `shared-variable-type` (section 8.9) are chapter decisions. (CD-ownership-40)

### 8.2 X1: two `&` accesses overlap

**Rule.** Two `&` places of one call overlap (section 4.3). The receiver of a `&self` method is an `&` place of its call.

**Message.** "`xs` is passed with `&` twice in one call". Second span: the first `&` place, "first `&` access to `xs`". Note, when both places have an index step: "two elements of `xs` count as one place; the check does not compare indexes".

**Fix.** When both places are elements of one array: "write `xs.swap(i, j)`" for a call that exchanges them; else "split the call into two statements".

```canoa
fn exchange(&a: int, &b: int) {
  const t = a
  a = b
  b = t
}

export fn main() {
  let xs = [1, 2, 3]
  exchange(&xs[0], &xs[2])   // error X1
  xs.swap(0, 2)              // the fix
  print(xs.join(","))
}
```

### 8.3 X2: a lambda argument uses an `&` place

**Rule.** A lambda written as an argument of a call uses a place that overlaps an `&` argument or the `&self` receiver of the same call. A use inside a lambda of its body counts, as in X3 (section 8.4).

**Message.** "this lambda uses `todos` while `todos` is passed with `&`". Second span: the `&` argument or the receiver.

**Fix.** "read it into a `const` before the call"; the editor applies it when the lambda only reads one value.

```canoa
type Todo = { title: string, done: bool }

fn finishIf(&t: Todo, test: () => bool) {
  if (test()) {
    t.done = true
  }
}

export fn main() {
  let todos: Todo[] = [{ title: "a", done: false }]
  finishIf(&todos[0], () => todos.length > 0)    // error X2
  const some = todos.length > 0                  // the fix
  finishIf(&todos[0], () => some)
  print(todos[0].done)
}
```

### 8.4 X3: the body of an `&` loop uses its collection

**Rule.** The body of `for (&x of P)` uses a place that overlaps `place(P)` other than through `x`. A use inside a lambda of the body counts.

**Message.** "`xs` is in use by this loop". Second span: the loop header, "the loop changes `xs` here".

**Fix.** "use `x`", or "loop over `0..<xs.length`".

```canoa
export fn main() {
  let xs = [1, 2, 3]
  for (&x of xs) {
    x = x + xs.length        // error X3
  }
  const n = xs.length        // the fix
  for (&x of xs) {
    x = x + n
  }
  print(xs.join(","))        // 4,5,6
}
```

### 8.5 X4: `&` across a task or an `await`

**Rule.** One of:

1. `spawn f(...)` with an `&` argument or an `&self` receiver;
2. a place whose root is a shared variable, passed with `&` (or as a `&self` receiver) to an `async` function;
3. `for (&x of P)`, where the root of `P` is a shared variable, with an `await` in its body.

**Message.** Form 1: "a task cannot hold `&count`". Forms 2 and 3: "`count` can change at an `await`". Second span: the `spawn` or the `await`.

**Fix.** "pass the value and return the new value".

```canoa
import * as time from "std:time"

let count = 0

async fn addLater(&n: int) {
  await time.sleep(1)
  n += 1
}

async fn plusLater(n: int): int {
  await time.sleep(1)
  return n + 1
}

export async fn main() {
  await addLater(&count)         // error X4: `count` can change at an `await`
  spawn addLater(&count)         // error X4: a task cannot hold `&count`
  count = await plusLater(count) // the fix
  print(count)
}
```

### 8.6 X5: a lambda value captures an `&` place

**Rule.** A lambda value captures an `&` parameter, `&self`, or the variable of `for (&x of ...)` (VAL13). The class of the lambda is syntax: a lambda written as an argument of a user function is a lambda value, also when that function only calls it (VAL7). The variable of `for (&x of ...)` counts as an `&` parameter of the loop body.

**Message.** "this lambda can outlive the call, and `total` belongs to the caller". Second span: the place where the lambda is passed, stored or returned.

**Fix.** "copy it to a local `let` and assign it back".

```canoa
fn repeat(times: int, f: () => void) {
  let i = 0
  while (i < times) {
    f()
    i += 1
  }
}

fn addThree(&total: int) {
  repeat(3, () => {
    total += 1               // error X5
  })
}

fn addThreeFixed(&total: int) {
  let t = total
  repeat(3, () => {
    t += 1
  })
  total = t
}

export fn main() {
  let n = 0
  addThreeFixed(&n)
  print(n)                   // 3
}
```

`t` in `addThreeFixed` is a shared variable. When the facts say that `repeat` only calls `f`, the lambda borrows `t`, and no cell is made (VAL7): `t` is a shared local (section 1.1).

### 8.7 X6: `&` on a place that cannot change

**Rule.** One of:

1. an `&` argument, a `&self` receiver or the collection of `for (&x of ...)` whose place cannot change (`types-and-checking.md`, section 7.1) or is a temporary;
2. an assignment of any form (`=`, `op=`, `++`, `--`, `??=`) through `find`, `first`, `last` or `at`.

The places that cannot change are: a `const`, a read-only parameter, a view (a loop variable without `&`, a pattern binding, a result of `find`, `first`, `last`, `at`, or of `m.get(k)` without `!`), a temporary, and a place inside a tuple. A field, an element or `p!` of a `let` or `&` place is not such a view: it can change (VAL4). `user!.name = "Ann"` on a `let user: User?` is not X6: it changes the value inside `user`, and it traps with `null value` when `user` is `null` (VAL4, ERR2). `m.get(k)!` on a `let` or `&` map can change (TYP5), so it is not X6. An assignment to every other place that cannot change is an error of `types-and-checking.md`, section 7.2: `not-a-place` for a temporary, `tuple-part-assignment` for a place inside a tuple, and `assign-to-read-only` for the others.

**Message**, by the kind of the place:

| Place | Message | Fix |
| --- | --- | --- |
| a `const` | "`todos` is a `const`" | "declare it with `let`" |
| a read-only parameter | "`todo` is a read-only parameter" | "write `&todo` in the signature, or copy it into a `let`" |
| a loop variable without `&` | "`t` is a view of an element" | "write `for (&t of todos)`" |
| a pattern binding | "`draft` is bound by a pattern" | "assign the whole value" |
| a temporary | "this value is a temporary" | "store it in a `let` first" |
| a place inside a tuple | "a part of a tuple cannot change" | "replace the whole tuple" |
| a result of `find`, `first`, `last`, `at`, `get` | "`find` gives a view that cannot change" | "find the index with `findIndex`, then write `xs[i]`" |

```canoa
type Todo = { title: string, done: bool }

fn finish(&t: Todo) {
  t.done = true
}

export fn main() {
  const fixed: Todo[] = [{ title: "a", done: false }]
  finish(&fixed[0])                              // error X6: `fixed` is a `const`
  let todos: Todo[] = [{ title: "b", done: false }]
  todos.find((t) => t.title == "b")!.done = true // error X6: `find` gives a view
  const i = todos.findIndex((t) => t.title == "b")
  if (i != null) {
    todos[i].done = true                         // the fix
  }
  print(todos[0].done)
}
```

### 8.8 The dead-change error

**Rule.** A change of a local `let` that no later code reads and that no lambda captures (VAL9). A change is an assignment to the `let` or to a place under it, `op=`, `++`, `--`, `??=`, and a call of a method with `&self` on it. "Reads" counts every use of a part of the `let`: a read, a store from it, an `&` argument, a `&self` receiver, the collection of a loop. A later change is not a read. Step 3 decides it with the liveness of the binding on the graph (`types-and-checking.md`, section 14.3). A body whose control-flow graph holds a broken `match` gets no `dead-change`, because the read can stand after that `match` (`types-and-checking.md`, section 11.4, point 5). A change inside a statement that no path reaches gets no `dead-change` (`types-and-checking.md`, section 11.4, point 4).

**Message.**

- When the `let` was made from a place of another variable (its initializer is a place expression): "This changes a copy of `todos[0]`, and the copy is not used afterwards. To change the element write `todos[0].done = true`".
- When the initializer is a result of `find`: "This changes a copy of an element of `todos`, and the copy is not used afterwards. To change the element write `for (&t of todos)`, or find the index with `findIndex`".
- Otherwise: "This changes `total`, and `total` is not read afterwards".

**Fix.** For the first form, when the `let` has no other use: replace the target with the place (safe). Otherwise: remove the change.

```canoa
type Todo = { title: string, done: bool }

export fn main() {
  let todos: Todo[] = [{ title: "a", done: false }]
  let first = todos[0]
  first.done = true          // error dead-change: this changes a copy of `todos[0]`
  todos[0].done = true       // the fix
  print(todos[0].done)       // true
}
```

### 8.9 The no-cycle error

**Rule.** The type of a local `let` that is a shared variable through a capture (VAL1) holds no function type, no `Task` and no foreign type at any depth. A type parameter at that position needs the constraint `extends Equatable`. Otherwise it is the error `shared-variable-type` (VAL7). The rule reads only the body. So a cell never reaches a lambda, and no cycle of references exists on any target: Rust has no leak (E11 of `canoa-specs/survey/critique-semantics-soundness.md`).

**Message.** "`handlers` is shared by a lambda, so its type cannot hold a function type: `() => void`". The message names the part. The primary span is the declaration of the `let`. Second span: the lambda that captures it, "captured here".

**Fix.** "keep the functions out of the shared variable, or make it a top-level `let`". A top-level `let` is module state: a lambda reaches it by name and holds no reference to it.

```canoa
export fn main() {
  let handlers: (() => void)[] = []    // error shared-variable-type
  const add = () => {
    handlers.push(() => print("hi"))
  }
  add()
}
```

## 9. The ownership pass

### 9.1 Contract

- **Input.** The IR of one module after lowering in step 5, with a copy at every copy site (section 4.6); the types; the control-flow graphs of step 3; the facts of step 4 (TOOL2).
- **Output.** The same IR with the marks of section 9.2. The pass writes its result into the IR; the four emitters only print it (VAL3, TGT7).
- **Safety.** `copy` is always correct. Every other mark has a condition in this section. When the pass cannot prove the condition, the mark is `copy`. A `copy-in-out` is always correct for an `&` argument.
- **No error.** The pass reports no error (VAL3). It reports the warnings and hints of section 10, which come with tier 2 (TOOL7).
- **One run.** The pass runs one time for all targets, and for a file with `#if` one time for each different list of chosen branches (TOOL2). Its output depends only on its input: it visits nodes in the order of evaluation and components in a fixed order.

### 9.2 The marks in the IR

| On | Marks |
| --- | --- |
| a store | `move`, `alias(place)`, `share`, or `copy(reason, targets)` |
| a read-only argument, a read-only receiver, the callee of a call of a function value, an operand view | `view`, `copy-before(reason)`, or `share` for a value of a handle type |
| an `&` argument, a `&self` receiver | `in-place` or `copy-in-out` |
| `for (const x of P)` | `view`, `consume` or `snapshot(reason)` |
| `for (&x of P)` | `in-place` or `copy-in-out` |
| a pattern binding | `view(place)`, `moved` or `copied(reason)` |
| a `match` | `consumed` |
| a lambda | `direct` or `value`; `borrowing` or `keeping` |
| a capture of a keeping lambda | none (a plain type), `share` (a handle type), `shared`, `moved`, `copied(param-stored)`, `copied(capture)`, or `copied(frozen-capture)` with the bit `frozen` |
| a binding | `owner`, `view(P)` (a set of places, section 9.8), `cell`, `stack-cell(call)`; `changed` when the binding is assigned or changed in place (Rust `mut`) |
| a call of a prelude method, a chain node | `consuming` |
| a function value that is not a lambda | its adapter (VAL5, TYP13) or its wrap (TYP6), where one is due |
| a call of a generic function | the hidden copy arguments (TYP13) |
| a statement | `split` (section 6.5) |
| a copy | its span, its type, its reason, what it copies, its targets (section 11) |

`targets` is the set of targets that make the copy: all four, except for the reasons `swift-payload` (Swift), `copy-in-out` of one of two `&` places of a call that are apart (Swift; `../toolchain/ir.md`, section 11.4, row 27), and `boundary` (TypeScript for a foreign value, Kotlin for a primitive list, Rust for an argument of a generic function).

Lowering sets `split`, `changed`, the class of each lambda (`direct` or `value`), the chain nodes (`../toolchain/ir.md`, section 10.2.10), the adapters and the wraps of TYP6 (section 9.11, point 5), the hidden copy arguments (section 3.3) and the copies of a boundary conversion (the `ToCanoa` node, and the Kotlin `ListOf` node, section 9.14). A Swift payload copy has no node: the Swift printer makes it (section 9.14; `../toolchain/ir.md`, section 6.2, point 8). The adapters, the wraps, the hidden copy arguments, the copies of the boundary conversions and the Swift payload copies follow from the facts, the types and the `@called` marks alone, so they are the same with and without the pass. Lowering also writes one `CopySite` for the copies of each boundary conversion and one for each Swift payload copy (`../toolchain/ir.md`, section 6.2, points 3 and 7). So `FileIr::copies` lists these two kinds in both builds, with and without the pass. With `--ownership=off` it lists only them. An argument that Rust copies for a type parameter has the reason `boundary` too, but it depends on which names are views (section 9.14, CD-ownership-46), so its entry comes from the pass and `--ownership=off` does not list it. The golden file `copies.txt` (VAL9; section 11.4) comes from the normal build. Lowering writes the plain value of every other mark, and the pass replaces it; sections 9.4 to 9.14 give the rule of each one. With `--ownership=off` the pass does not run, and the plain values stay (section 4.6). Every copy among them has the IR reason `Unproved` (`../toolchain/ir.md`, section 6.2, point 3):

| On | Plain value |
| --- | --- |
| a store | `copy`; `share` for a handle type; no mark for a plain type |
| a read-only argument, a read-only receiver, the callee of a call of a function value, an operand view | `copy-before`, `share` for a handle type; no mark for a temporary and for a plain type |
| an `&` argument, a `&self` receiver, `for (&x of P)` | `copy-in-out` when the root of the place is a shared root; else `in-place` |
| `for (const x of P)` | `consume` when `P` is a temporary; else `snapshot` |
| a pattern binding | `copied`; the owner of its part when the subject is a temporary |
| a `match` | not `consumed` |
| a lambda | `borrowing` for a direct lambda; `keeping` for every lambda value |
| a capture of a keeping lambda | `shared` for a cell; `share` for a handle type; no mark for a plain type; else `copied` |
| a local binding | `owner`; `cell` for every local shared variable; no `stack-cell` |
| a call of a prelude method, a chain node | not `consuming` |

### 9.3 The steps for one function

The pass analyses one function together with its lambdas. A node inside a borrowing lambda counts at the call node of that lambda: for liveness, for stability and for effects.

```text
own(f):
   1. Graph and classes      the graph of step 3; the class of each lambda      (9.4)
   2. Representation         borrowing or keeping lambdas; cells; stack cells   (9.4)
   3. Kinds                  the kind of each binding                           (9.5)
   4. Binding liveness       the range of each binding                          (9.6)
   5. Views                  const views, loops, pattern bindings               (9.8, 9.9)
   6. Place liveness         the parts and their liveness                       (9.6)
   7. Stores                 the mark of each store                             (9.10, 9.14)
   8. Calls                  arguments, `&` arguments, consuming forms          (9.11, 9.12, 7.7)
   9. Captures               the captures of keeping lambdas                    (9.13)
  10. Marks                  `consumed` and the copy records                    (9.9, 11)
  11. Warnings               W1, W2, W3 and the lints                           (10)
```

Each step reads the results of the steps before it and nothing after it.

### 9.4 Graph, classes and representation

1. **Graph.** The pass takes the graph of each body from step 3; it builds none (`types-and-checking.md`, section 14). The graph of a lambda hangs from its lambda node.
2. **Classes.** A lambda is direct or a lambda value by syntax (VAL7). Shared variables come from step 3.
3. **Borrowing or keeping.** A direct lambda is borrowing. A lambda value written as the argument of parameter `j` of a call of a declared function `g` is borrowing when the fact `Kept(g, j)` is false and the call is not the operand of a `spawn`. A lambda value written as an argument of the call of a `spawn` is keeping: the task stores it (VAL7). Every other lambda value is keeping (VAL7). The fact chooses the representation and nothing else: no error and no result depends on it (G11).
4. **Cells.** A local shared variable is a cell when a keeping lambda captures it. A shared variable that only borrowing lambdas capture is no cell: the lambdas use it in place, and Rust prints `impl FnMut` for the parameter, or `&mut dyn FnMut` in a function whose fact `recursive` holds (VAL7, TGT3).
5. **Stack cells.** When a borrowing lambda of a call changes a captured `let`, and another lambda argument of the same call uses that `let`, the `let` is a `stack-cell` for that call: Rust prints a `Cell` or `RefCell` without `Rc` (VAL7, C05a). When the other argument is data, the argument is copied before the call instead (section 9.11).

### 9.5 Kinds of bindings

| Binding | Kind |
| --- | --- |
| an `&` parameter, `&self`, the variable of `for (&x of P)` | `&` root |
| a data parameter whose fact is "owned", `self` included | owner local |
| a data parameter that is read-only (`self` included), a data parameter of a lambda value | read-only parameter |
| a local `let` that is a cell | cell |
| `const b = e`, where `e` is a place expression, or a conditional (section 4.5, point 10) whose result operands are place expressions, string literals and expressions of type `never`, at least one of them a place expression | candidate: `view` or owner, decided in section 9.8 |
| a local `let` that is a shared variable and not a cell | shared local |
| every other local `let` or `const`, also when a lambda captures it | owner local |
| the variable of `for (const x of P)` | decided in section 9.8 |
| a name that a pattern binds | section 4.1, pattern paths: the kind of the `const b = e'` or `let b = e'` that it stands for, or a view; for an arm of a `match`, section 9.9 |
| a parameter of a direct lambda | a view of the element that the prelude passes; an owner in a consuming form, for a new value of a chain node and for the accumulator of `reduce` (section 7.7) |

A `const` is never changed, so every use of a candidate is a read (VAL4). A candidate that a lambda captures stays a candidate: a keeping lambda stores at its lambda node (section 9.13), and the body of a borrowing lambda counts at its call node.

### 9.6 Liveness

**Binding liveness** (step 4). For each local binding `b`, standard backward liveness on the graph:

- a **use** of `b` is every node that names `b`: a read, the source of a store, an `&` argument, a receiver, a test, a capture at a lambda node, and a node of a borrowing lambda body at the call node of that lambda;
- a **definition** of `b` is its declaration and an assignment `b = e` of the whole binding;
- `range(b)` is the set of nodes where `b` is live, from its declaration on.

`range(b)` reads no kind, so it exists before the views of step 5 (P2.9).

**Parts** (step 6). Place liveness tracks the owner locals and the owner variables of loops and patterns. A shared local is a shared root, so it has no parts. For each tracked root `r`:

```text
T(r)     = the cuts of the paths of every place with root r in f, after the views of step 5
           are replaced by their places, closed under prefixes
parts(r) = { own(a) for each path a in T(r) }       -- own(a): the value at a that no longer
                                                    -- path of T(r) names, and its storage
under(p) = { own(a) for each a in T(p.root) with cut(p.path) ⊑ a }
```

`use(n)` and `def(n)`, for a node `n`:

| Node | `use(n)` | `def(n)` |
| --- | --- | --- |
| a read, a test, the source of a store, a read-only argument (at the call node), an operand view (at the operator) | `under(p)` | none |
| an assignment to `q` | `own(b)` for each proper prefix `b` of `cut(q.path)` | `under(q)` when `q.path` has no index step and no entry step; else none |
| a change in place of `q`: `&self`, an `&` argument, the start of `for (&x of q)` | `under(q)`, and `own(b)` for each proper prefix `b` of `cut(q.path)` | none |
| a declaration of `x` | none | `under((x, []))` |
| a call with a borrowing lambda argument | every part that a node of the lambda body uses | none |
| a lambda node of a keeping lambda | `under(v)` for each captured `v` | none |

`op=`, `++`, `--` and `??=` read the old value of `q` before they assign it, so their node is a read of `q` and an assignment to `q`: `use(n)` holds both rows, and `def(n)` is none.

An assignment to a place below `p` writes into the storage of `p`, so it is a use of `p`, and a move of `p` cannot come before it (VAL4): after `let pos = u.pos`, the line `u.pos.x = 0` makes `let pos = u.pos` a copy.

```text
liveOut(n) = union of liveIn(s) for each successor s of n
liveIn(n)  = use(n) + (liveOut(n) - def(n))
deadAfter(n, p) = no part of under(p) is in liveOut(n)
```

Solve backward to a fixpoint with bit sets and a worklist in postorder: a node goes back into the worklist only when `liveIn` of one of its successors grows. A set grows at most `B + P` times, so the solve costs `O((N + E) · (B + P) · ⌈(B + P) / 64⌉)` whatever the loop depth; on a reducible graph it also ends after at most `d + 2` passes, with `d` at most 256 (TOOL6). `N`, `E`, `B`, `P` and the loop depth `d` are those of section 9.16.

**Last uses.** A use is a last use when its place is dead after it (VAL4). Two consequences hold:

- A use in a loop of a variable declared outside the loop is live at the back edge, so it is not a last use, unless no path from the use reaches a use of the variable before an assignment of the whole variable. `b = reduce(b, action)` in a loop moves `b`: the call uses `b`, and the assignment defines it before the back edge. This is liveness ("last use is liveness", VAL4), and the lab gives the same mark (program 3, section 12.3).
- A use, in a lambda body, of a variable that the lambda captures is never a last use (VAL4): the lambda can run again. The pass never moves from a captured place inside a lambda body. The locals and parameters of the lambda body itself follow the general rule.

Shared roots are live at every node: they are module state or reachable from a lambda. `&` roots are live at the exit: the caller reads them. Read-only parameters and top-level `const`s never move. The pass tracks no parts for them.

### 9.7 Stability

```text
stable(p, R) = no node n in R with mayChange(n, p)

mayChange(n, p):
  1. p.root is a read-only parameter or a top-level const:                   false
  2. n changes a place q (section 4.7) with overlap(p, q):                    true
  3. n is a call, and a lambda written as an argument of n has a body
     with a node m where mayChange(m, p):                                     true
  4. p.root is a shared root, and n is a wild point (section 6.2):            true
  5. p.root is a top-level let g, n is a call of a declared function h
     (a hidden call of VAL8, section 7.2, point 1, included), and g is
     in writes(h):                                                            true
  6. otherwise:                                                               false
```

A read-only parameter is stable inside its function, because each caller makes it stable for the whole call (section 9.11, P2.7). A move is not a change here: a view keeps its place live, so a store from that place cannot move while the view lives (section 9.6). A cell changes only at the nodes of rules 2 to 4: a function that does not get the lambda that holds the cell cannot reach the cell, except through a function value, and a call of a function value is a wild point.

**The reason of an unstable view.** When the view is not stable, its copy gets `shared-across-call` when `p.root` is a shared root and every node of `R` with `mayChange` holds it by rule 4 or 5; else `changes-while-viewed`. For a place set (section 9.8), `p` is its first place, in the written order, that is not stable. (CD-ownership-41)

### 9.8 `const` views and loops

**`const` views.** For each candidate `const b = e`, in program order (so the views of earlier candidates are already replaced):

```text
P = the places of the result operands of e that are place expressions, in the written order
                                             -- { place(e) } when e is a place expression
if some p in P is a temporary:               kind(b) = owner       -- the temporary moves (9.10)
elif stable(p, range(b)) for every p in P:   kind(b) = view(P)     -- each p gets `alias(p)`, a string
                                                                   -- literal the alias of VAL2 (9.10)
else:                                        kind(b) = owner       -- the store copies (9.10)
```

An owner `b` is an owner local (VAL4, section 1.1). A use of a view of `P` is a use of each place of `P`. So `const note = item.note ?? "no note"` and `const first = items.at(0) ?? return .Err(Error("empty"))` alias (VAL4: a conditional is transparent).

**The place of a `const` view.** When `P` holds one place `q`, `q` does not come from a place set, and every other result operand of `e` has the type `never`, `b` names `q` at each of its uses, and `place(b)` is `q` (section 4.1). `first` is such a view. Otherwise `b` names one place of `P` or a string literal, and the program chooses which one when it runs. Then `place(b)` is the **place set** `P`. `note` is such a view, because it may name the literal. Steps added to a place set (by a field, an element, an entry, `!`, a loop or a pattern) are added to each of its places. A rule of this chapter that reads one place reads each place of a place set: the set is stable when each place is stable, and an alias into a `const` view needs each place of the set in the `P` of that view. A place set is never movable (section 4.8). The reason of a copy from it follows sections 9.7 and 9.10, and a capture of it follows section 9.13.

**An alias of module state.** Rust holds the borrow of an alias of a place whose root is a top-level `let` in a guard that ends after the statement of the block of the alias that holds its last use (`../targets/rust.md`, section 7.5, rule 6). So when `b` would alias such a place (rule 8 of section 9.10), or would be a view of a place that starts at such an alias, `range(b)` in the test above runs from `b` to the end of the statement of the block of `b` that holds the last use of `b`, not only to that use. With `head` an alias of `queue[0]`, `const tags = head.tags` is such a view, and so is the temporary that lowering binds to the subject of `match (head.kind)`. A node of that statement after the last use that may change the root makes `b` an owner on every target, and its copy has the reason of section 9.7: `grow()` in `if (c) { print(head.id); grow() }` makes `head` a copy, and `grow()` in an arm of `match (head.kind)` makes the subject a copy. `const head = queue[0]` of program 8 (section 12.8) is an alias. (CD-ownership-42)

**Two parts of one value on Rust.** (CD-ownership-49) A view and a write of another part of the same variable are apart (section 4.3), also below one `!`, in one payload, or behind another view: `for (const x of r.q!.xs) { r.q!.sum += x }`. No target copies. Rust gets marks for it, because a reference of Rust holds all that its text names:

1. When a place that changes in the range of a view `b`, or of a loop over `b`, has a way through a `!` or into a payload in common with `place(b)`, the root gets `LocalRepr::Parts`. The Rust printer then borrows each part with a pattern (`../targets/rust.md`, section 7.3).
2. When `b` starts at another view `h` and that place is in the place that the reference of `h` borrows, `b` starts at the root of `h`. That place is `place(h)`, or the place that a third view borrows when `h` starts at it. So with `const h = line`, `const words = h.words` and `line.width += 2`, `words` reads `line.words`. A view with an index in its path is no such `h`, because its index has one evaluation.
3. No pattern goes through a `Box`. When the common way goes into an indirect field after the first `!` or payload (`n.next!.next!.kids` beside `n.next!.next!.sum`), a `const`, a name of a `match` arm or a loop copies the part that it names, on Rust only. A name of an entry of a map in such a part copies the entry. A loop over a map copies the map. A name that starts at a copy needs no copy of its own. The copy is an entry with the reason `changes-while-viewed` and the target Rust, and gives no W2. The name has `LocalRepr::Copied`. An `&` argument beside another argument needs no copy there, because one pattern borrows both.

**`for (const x of P)`.** The collection is evaluated one time, before the first iteration (VAL12). The loop sees the content from before the loop (TYP5).

```text
if P is a temporary:
    loop = consume;  x is an owner of each element
elif P is an owner local v with an empty path, v is not live after the node that
     evaluates P (binding liveness), and the body uses no place that overlaps v:
    loop = consume;  x is an owner of each element
elif stable(place(P) with [*], the body):
    loop = view;     x is view(place(P) with [*])
else:
    loop = snapshot(reason);  the copy site of the collection copies P into a hidden
                              owner t before the loop;  x is view(t with [*])
```

The second case lets a loop take over a local that nothing uses afterwards. (CD-ownership-19) For a map, `for (const [k, v] of m)` makes `k` and `v` views of the entry `m[k]`, with the paths `.0` and `.1` (section 4.1, pattern paths). So a store of `v` or of a part of it is a copy with the reason `cannot-move`, also where `m` is a temporary or is not live afterwards.

**A loop over a map or a set.** A loop over a map, a set or a call of `keys()`, `values()` or `entries()` in the head, and a `forEach` over a map or a set, has one of two forms (CD-ownership-44):

1. **The walk.** The loop reads the entries in place (`LoopKind::View` over the listing) when `m` is a place and `stable(place(m), R)` holds, where `R` is the nodes where the loop still needs `m`: from its head to the last read of an entry in each round, so a round that changes `m` and then leaves the loop is no change. When the root of `m` is a shared root, `R` is every node of the loop, because Rust holds the borrow of the cell to the end of the loop. Each name of a part of an entry is then a view of its place in `m`, and a store of it copies with the reason of section 9.10 (a key of the type `string` included).
2. **The listing.** Any other loop walks a list of the entries that it makes before the first round, so only a change inside an entry can reach a view: the loop is a snapshot when a node of the body may change a place below an entry of `m`, passes `m` or a part of it with `&`, or is a wild point or a call that may change the shared root of `m`. `m.set`, `m.delete`, `m.clear` and an assignment of `m` replace entries, and make no snapshot. The copy is one entry at `m`, `each element: (K, V)`. The reason of a snapshot follows section 9.7.

**`for (&x of P)`.** X3, X4 and X6 are errors of step 3. The loop is `copy-in-out` when the root of `P` is a shared root and the body may reach it by name: a node of the body, or of a lambda written in the body, is a wild point, or calls a declared function `h` (a hidden call of section 7.2, point 1, included) with the root in `reads(h)` or `writes(h)` (VAL6). Then the loop copies `P` into a temporary, loops over the temporary in place and assigns it back after the loop (VAL6, P2-C5). Otherwise the loop is `in-place`.

### 9.9 `match`

**Pattern bindings.** For each `match (P)`:

```text
if P is a temporary:
    every binding owns its part of the value
else, for each arm A and each binding b of A, with q = place(P) with s(b) (section 4.1)
and R = the nodes of A where b is live, its guard included:
    if stable(q, R):
        binding(b) = view(q)
    elif P is an owner local v with an empty path, and v is not live at the start of A
         when the uses of the bindings of A are not counted as uses of v:
        binding(b) = moved          -- the old value of v is dead: b takes its part over
    else:
        binding(b) = copied(reason) -- this binding is copied at the start of the arm
```

A store from a binding with the mark `view(q)` is a store from `q`: it moves when `q` is movable and dead after the store (section 9.10). A moved binding is an owner local. Narrowing by `if` and `is` gives no binding, so it needs no mark.

**`consumed`.** A `match` gets the mark `consumed` when its subject is an owner local `v` with an empty path, `v` is not live after the whole `match`, and in some arm a binding is `moved` or a store from a binding moves. Swift prints `switch consume v` with `var` bindings, and prints each use of the old value of `v` inside an arm as the variant built again from the bindings (TGT4). Rust prints a second destructuring at the moving store. TypeScript and Kotlin print nothing for it. (CD-ownership-20)

### 9.10 The decision for a store

```text
decideStore(n, e, target):
  1. if the type of e is plain:                              no mark;  stop
  2. if target is a const, and every result operand of e is a string literal:
                                                             alias of the literal (VAL2);  stop
  3. if e is a conditional (section 4.5, point 10):          decideStore for each result operand;  stop
  4. if e is a temporary:                                    move;  stop
  5. p = place(e)
  6. if the type of e is a handle type:
         move when movable(p) and deadAfter(n, p);  else share;  stop
  7. if movable(p) and deadAfter(n, p)
        and not (n is in a lambda body and p.root is captured by that lambda):
                                                             move;  stop
  8. if target is a const b with kind(b) = view(P) and p in P:
                                                             alias(p);  stop
  9. copy(reason(n, p))
```

**A move through a second name.** `const d = doc` is an alias, so `d` and `doc` name one value, and points 6 and 7 can move `d.title` out while the text names `doc` or `d` again later for another part. Rust forbids a move out of a value that a reference still names (E0505). So before such a move each alias that covers `p` and that a later node names gives way to its place: the printed text writes `doc.tags` for `d.tags`, and has no `let d = &doc;`. When the alias stands for more than a plain path (an element, an unwrap that is not proved), the value does not move and point 9 copies it.

**A spread** `{ ...e, f: v }` is one store for each field of `e` that the literal does not name, from `place(e)` with that field, or from the part of a temporary. So `{ ...state, items: state.items.map(g) }` moves `state.meta` and moves `state.items` into `map` when `state` is an owner local that is dead after (section 7.7).

**The reason of a copy** is the first row that holds:

| Condition | Reason |
| --- | --- |
| `p.root` is a read-only parameter | `param-stored`; when `p` is the whole parameter and the fact says "some paths", the copy carries the take-over fix (section 11.3) |
| the target is a candidate whose kind is owner because its view was not stable | the reason of section 9.7 |
| a view argument, an operand view, a loop or a binding that is not stable | the reason of section 9.7 |
| `p` has an index step or an entry step, or `p.root` is an `&` root, a shared root or a top-level `const` | `cannot-move` |
| every other case | `used-later` |

`used-later` covers a movable source that is live after the store, and a captured variable inside its lambda body (VAL9). For a place set `p` (section 9.8), the first row holds when some place of the set has a read-only parameter as its root, and the copy then carries no take-over fix. The fourth row holds for every place set, because a place set never moves (section 4.8). (CD-ownership-41)

### 9.11 Calls and parameter modes

For each call `c`, in the order of evaluation, the modes come from the facts of a declared function, from C-2 for a `public` function, an `extern fn` and a function value (data read-only, functions kept), and from the marks for a prelude function.

1. **`&` arguments** and the `&self` receiver: section 9.12.
2. **Owned arguments** (section 4.5, points 4 and 8: an owned parameter, the receiver of a method whose `self` is owned, a `@stored` parameter, a kept parameter of function type, the callee value, the receiver and every argument of `spawn`, a value given to foreign code): `decideStore`. An argument after an `&` argument of `c` that overlaps its place is copied before the call, because Rust borrows the place first: `cut(&xs, x.name)` with `const x = xs[0]`, or in a loop over `xs` that the round leaves. The key of an entry on the way to a place that a node changes is read in the same way (`../toolchain/ir.md`, row 23).
3. **Read-only arguments**, the receiver of a method whose `self` is read-only, and the callee of a call of a function value:
   - a temporary or a plain value: no mark;
   - else `p = place(a)` and `R` = the nodes after `a` up to and with `c`. The mark is `view` when `stable(p, R)`. Else it is `copy-before(reason)` with the reason of section 9.7; for a value of a handle type it is `share`: a second reference taken before the later arguments, which is not a copy (section 3.1; VAL4, VAL7).
   The node `c` is in `R`. So the argument is copied when the callee may change it: an `&` argument of `c` that overlaps it (VAL6), a lambda written at `c` that changes it (C04), or a wild point or a write of the callee when its root is shared (`sizeThen(queue, grow())`). A call of a function value is a wild point, so a callee whose root is a shared root is always shared before the call: Rust never calls a closure while it holds a borrow of the cell of the closure (section 6.5).
4. **Operand views.** An operand of an operator and a hole of a template follow point 3 with `R` = the nodes after the operand up to and with the operator or the template (VAL12, point 3).
5. **Function arguments.** A lambda written at the call is borrowing or keeping (section 9.4). A named function `h` used as a value, with an owned parameter, becomes an adapter (section 7.3): it copies each owned argument and then calls `h` (VAL5, C07). A generic function used as a value gets an adapter where its type parameters become real types (TYP13). A function value that is not a lambda becomes the wrap of TYP6 as the argument of a `@called` prelude parameter, whatever its count, and where the parameter type has more parameters than the value (`../toolchain/ir.md`, section 10.2.8). A named function that needs an adapter and the wrap gets one lambda: its adapter. A wrap or an adapter is a lambda at the call for its class, its representation and its captures (sections 9.4 and 9.13). It captures nothing for a named function or a function of the prelude or of `std`. Otherwise it captures the local, the parameter or the `const` temporary that holds the value. For section 6.2 and for "may reach" of section 9.12, the call passes the function value that the wrap or the adapter calls, as in the source (VAL6, MOD7; `Lambda::wrap`). Every other function value `a` depends on its parameter (VAL4, VAL7):
   - at a parameter that is only called (parameter `j` of a declared function `g` whose fact `Kept(g, j)` is false), `a` is a read-only argument (point 3): Rust passes `&*a` for an `Rc<dyn Fn>` value, also for a temporary, and `&mut a` for an own `impl FnMut` parameter (VAL7, TGT3); at a `&mut dyn FnMut` parameter, and for an own `&mut dyn FnMut` parameter, it passes the forms of TGT3; a call in which one part holds an own only-called parameter and another part names it keeps that parameter (section 7.2); the Swift isolation of the caller follows ASY3; in a `spawn`, `a` is stored (point 2);
   - at every other parameter, `a` is stored: `decideStore` gives `move` or `share`.
6. **Prelude calls.** The consuming form and the chain nodes of section 7.7.
7. **The result** of a call is a temporary that the caller owns (VAL5). So is the value of a left-out argument or field with a default: it is the result of a hidden call (VAL8; section 7.2, point 1).

The callee relies on point 3: a read-only parameter is stable for the whole call. A `public` function takes every data parameter read-only (C-2), so a `public` function that stores an argument copies it, one copy for each call (VAL5, known cost). A TypeScript file that calls an `export` function that is not `public` runs no pass. It calls the internal form, whose parameters follow the facts, so the function may keep an argument. So that caller does not use or change an argument of a type that is not shared after the call (`interop.md`, section 10.1, CD-interop-45).

**The take-over line.** A body that starts with `const d = doc` or `let d = doc` stores the whole parameter on every path, so `doc` is owned, and every caller that does not use its argument afterwards moves it (VAL5, C-1).

### 9.12 `&` arguments

For each `&` argument or `&self` receiver with the place `p`, of a call `c`. X1 to X6 were decided in step 3.

1. When `p.root` is not a shared root, the mark is `in-place`.
2. When `p.root` is a shared root, the callee **may reach** the variable by its name when one of these holds (VAL6):
   - the callee is a declared function `h`, and the root is a top-level `let` in `reads(h)` or `writes(h)`;
   - the callee is `unknown`, an `extern fn`, a function value or a foreign value;
   - `c` passes a function value that is not a lambda written at `c`; a wrap or an adapter counts as the function value that it calls (section 9.11, point 5);
   - a lambda written at `c`, direct or a lambda value, has a body that calls a declared function `h` with the root in `reads(h)` or `writes(h)`, or that holds a wild point (section 6.2); a hidden call of section 7.2, point 1 counts as a call, and a lambda written at a call inside that body is part of that body (VAL6).
   (A lambda written at `c` that names the variable is X2, also when the name stands in a lambda inside its body: section 8.3.) Then the mark is `copy-in-out`: store the value of `p` into a temporary, pass the temporary, and assign it back to `p` when the call returns. When the type of `p` is neither plain nor a handle, that store is a copy with the reason `copy-in-out`. It is a real copy on four targets, also for a record or a collection in TypeScript and Kotlin (P2-C5). For a plain type the store has no mark, and for a handle it is a `share`. Neither is a copy (section 3.1), so the access has no reason and no entry in the list of copies (section 11.1; lead decision L15). When the callee cannot reach the variable, the mark is `in-place`. The pass makes this test from one summary for each lambda, built inner lambdas first. The summary holds a bit set of the top-level `let`s that its body may reach in this way (section 7.6) and one bit for a wild point. So each body is read one time (section 9.16).

   When `p` has a step to a payload field, the temporary holds the whole enum value before the first such step, the access works on the field inside the temporary, and the whole value is assigned back. The callee may give the variable another variant, and then the field is no longer a place. So in `if (shape is .Dot) { bump(&shape.n) }`, where `bump` assigns `shape = .Empty`, that write is lost as W1 says, and `shape` is a `.Dot` with the new `n`. The same holds for `for (&x of P)` (section 9.8) and for the changed array of `sort` and `sortBy`. The type of the temporary is the enum type, and so is the type of its entry in the list of copies. (CD-ownership-48)
3. W1 is section 10.1.
4. After a trap during the call, `p` holds a valid value that this specification does not fix (VAL6, G10 point 5): the value changed so far for `in-place`, the old value for `copy-in-out`.

**The print of `in-place`** (VAL6). Rust: `&mut`. Swift: `inout`. TypeScript and Kotlin: a record, an array, a map, a set and a `TextWriter` are passed themselves; a value of every other type is returned and stored back by the caller; a function with a result, or with two such parameters, returns a generated holder. Kotlin passes an `&string` parameter as a `StringBuilder`.

### 9.13 Closures and captures

For each lambda `L`:

- **Borrowing lambda.** Its captures are used in place; nothing is stored. Its body counts at its call node.
- **Keeping lambda.** For each variable `v` that `L` captures, the captured place `p` is `(v, [])`, or `place(v)` when `v` is a view (a candidate with `kind(v) = view(P)`, a loop variable, a pattern binding; section 4.1). When `p` is a place set (section 9.8), the row of a read-only parameter holds when it holds for some place of the set, with no take-over fix, and the test of `frozen` below must hold for each place of the set. (CD-ownership-41) The capture is decided by this table, the first row that holds, not by `decideStore`:

| Capture | Mark |
| --- | --- |
| `v` is a top-level `let` or `const` | none: the lambda names it and does not capture it |
| `v` is an `&` root | the error X5 of step 3 |
| `v` is a cell | `shared`: Rust captures the cell (`Rc<Cell<T>>` for a plain type, `Rc<RefCell<T>>` otherwise); the other targets capture the variable |
| `v` has a plain type | no mark |
| `v` has a handle type | `share` |
| `v` is an owner local that is dead after the lambda node | `moved` |
| `p.root` is a read-only parameter | `copied(param-stored)`; with the take-over fix of section 11.3 when `p` is the whole parameter and its fact says "some paths" (VAL9) |
| every other case | `copied(capture)`, or `copied(frozen-capture)` with the bit `frozen` when the test below holds |

The capture is a store at the lambda node (VAL7). The row `moved` lets a capture move at the last use (VAL4, VAL7). A later capture by another lambda is a use, so liveness already sees it. The row of a read-only parameter gives the reason that VAL9 names for "a read-only parameter, or a part of it, is stored", so a parameter that only some paths capture gets the take-over line as every other store of it does. Each copy has one reason, and this capture has `param-stored`, not `capture` (VAL9).

**`frozen`** (VAL7, P2.8). A copied capture of the place `p` by `L`, at the lambda node `n`, is frozen when:

```text
p.root is an owner local (VAL7)
and no node m that n reaches has mayChange(m, p) (section 9.7),
    or is a store whose source overlaps p
and the body of L only reads the captured value
```

The root must be an owner local (VAL7): only the function can change it, so the test sees every change, and after the function returns nothing can reach it. A view of a top-level `let`, of a shared variable, of an `&` root or of a read-only parameter can change through another name, in the function or after it returns. A view of a top-level `const` cannot change, but it is not an owner local either. A capture whose root is not an owner local is never frozen. Rust prints `.clone()`. TypeScript and Kotlin print the plain capture, and Swift the capture list `[x]`, which binds the value without a copy of its storage (copy on write; CD-swift-35 of `../targets/swift.md`): the lambda and the function share the value, and nobody changes it. The copy keeps its place in the count of VAL9 with its own reason.

**Function values in Rust.** A borrowing parameter is `impl FnMut`, or `&mut dyn FnMut` in a function whose fact `recursive` holds (MOD7, TGT3); both accept a lambda that changes a capture and one that does not. A function value is `Rc<dyn Fn>` (VAL7, TGT3). At an `impl FnMut` parameter a function value is passed as `&*f`, and an own `impl FnMut` parameter as `&mut f` (VAL7, TGT3). At a `&mut dyn FnMut` parameter, and for an own `&mut dyn FnMut` parameter, Rust passes the forms of TGT3 (section 9.11, point 5). A call that would lend `&mut f` to one part while another part names `f` keeps `f` (section 7.2).

### 9.14 Effects, `await` and foreign values

- The wild points of section 6.2 and the calls of section 9.7 decide every view of a shared root.
- `spawn` stores its callee value, its receiver and its arguments (VAL4; section 6.4).
- **The result of a task** (VAL4; section 4.5, point 11). The source is the result that the task holds. Another holder of the task can await it again (`execution.md`, section 7.4), so the source is never a temporary and never moves: the store is `share` for a handle type, no mark for a plain type, and `copy(cannot-move)` for every other type, a `string` and `Bytes` included, with the explanation "a task can be awaited again" (VAL9). Each target prints the copy by section 3.2 (VAL3, VAL4). Rust clones the value that the task keeps, a `String` included. TypeScript and Kotlin print a plain use for a shared heap type, and the generated copy function for an owned type (the hidden `cn_p<i>_copy` for a type parameter, section 3.3). Swift prints a plain expression. A plain result needs no mark, and a shared heap result needs no copy text, because no target changes a value of a shared type in place: TypeScript and Kotlin write a payload change of a shared enum as a replacement of the whole value (TYP3). For `Task.all` it is one copy mark for the call, `<what>` `each element: T`. The value of `await` is then a temporary of the awaiting task. `await f(x)` with a call of an `async` function gives the result of the call: a temporary, with no store of point 11.
- **A value given to foreign code** is a store: `decideStore` (section 9.10). A value of a shared heap type gets no mark: it is passed as it is (VAL4, FFI5a; `interop.md`, section 6.5, rule 1). A foreign function that a conversion made into a Canoa function value is a function value for the pass: a call of it is a wild point, and its arguments are read-only arguments of a function value (section 9.11, point 3). The wrapper of the conversion copies each argument whose type is not shared, because it cannot know whether the argument is dead. These copies belong to the conversion: `canoa check --copies` lists the conversion as one entry with the reason `boundary`, target TypeScript (`interop.md`, section 6.4, CD-interop-44). The entry sits on the `ToCanoa` node of the conversion, because its conversion function, a `FromForeign` item, has no IR body (`../toolchain/ir.md`, section 4.3). Section 11.1 gives its `<what>` and its source.
- **A foreign value that becomes a Canoa record, array, map or set, or an enum or a tuple with a part that can change,** is copied by the conversion of lowering: reason `boundary`, target TypeScript (FFI5a, point 3; `interop.md`, section 6.4, point 4).
- **Kotlin primitive lists.** A list from generic or native code stored into a primitive list class (`CnLongList.of`) is a copy with reason `boundary`, target Kotlin (TGT5).
- **An argument for a type parameter on Rust.** (CD-ownership-46) A read-only parameter of a type `T` or `T?`, where `T` is a type parameter, takes a reference to a whole value: a `&T`, so for a `string` a `&String`. Two arguments are a copy with reason `boundary`, target Rust. The copy has no mark in the IR, because the other targets pass the value as it is.
  - **A view of a text or a list.** A read-only parameter, a view binding, a name of a pattern, a payload, a narrowed optional, a `const` that is a plain binding and a part of a `split` whose parts stay views of the text (`../targets/rust.md`, row 131 of section 13) hold a `&str` or a `&[E]`, and Rust makes no `&String` of it without a new `String`. A place that holds the whole value gives a reference to it and copies nothing: an owned local, a field, an element, the variable of a loop over any other array, a lazy `const`, and a shared variable, top-level or local, that the call does not change. The same holds for an optional text or list that goes to a parameter `T?`.
  - **A value that becomes an optional.** When the type argument for `T` is `V?` and the argument has the type `V`, the function takes a reference to a new optional, which holds the value itself: `same<string?>(s)`. So the value is copied, whatever place holds it. A new value that only this argument reads moves, and a value of a plain type or of a handle is no copy (section 3.1).
- **Swift payload.** A change in place of a payload field (TYP3) has one of three forms on Swift, by the declaration of the enum (TGT4; lead decision L13; `../toolchain/ir.md`, section 6.2, point 8):
  - a non-`public` enum whose variants all have payloads: "bind, empty the place with the hidden case `cnMoved`, change, store back", with no copy;
  - a non-`public` enum with a variant without payload: "bind, empty the place with its first variant without payload, in declaration order, change, store back", with no copy;
  - a `public` enum: the Swift emitter adds no hidden case, and the change copies the payload, with the reason `swift-payload` and the target Swift (issue 24).

### 9.15 Generic code

Inside a generic function a value of a type parameter is owned (section 3.3). A `copy` of a type that holds `T` uses the copy function of `T`: the condition `copy(T)` of the local facts makes sure that the hidden parameter exists in TypeScript and Kotlin (section 7.2). Prelude collection methods are expanded at the call, where the element type is known (STD2).

### 9.16 Cost

For a function with `N` nodes and `E` edges in its graphs, `B` bindings with a range, `P` parts, the loop depth `d`, and the range `R(v)` of each view `v`:

| Step | Time |
| --- | --- |
| graph, classes, representation, kinds, stores, calls, captures, marks | `O(N + E)` |
| binding liveness and place liveness, with bit sets and the worklist of section 9.6 | `O((N + E) · (B + P) · ⌈(B + P) / 64⌉)`: for a bounded `B + P` it does not grow with the loop depth. On a reducible graph the solve also ends after at most `d + 2` passes; `d` is at most 256, because TOOL6 bounds nesting at 256 levels |
| stability, the lists: one pass over the graph lists the change nodes of each root (section 9.7, rules 2, 3 and 5), and the wild points one time for all shared roots (rule 4) | `O(N + E + C)`, where `C` is the number of pairs of a node and a root that the node may change |
| stability, the views: each view `v` reads only the nodes of its range `R(v)` in the list of its root | `O(Σ \|R(v)\|)` |

No step reads the whole body for each view or each read (`../toolchain/architecture.md`, section 17, point 2). The POC did: each read of a `let` in a loop walked the whole loop body, and 8,000 reads took 33 s.

So the pass is linear in the size of the function when `B + P` is bounded and `C` and `Σ |R(v)|` grow linearly (VAL3). TEST4 checks this linear-time contract on four hard inputs. The table gives the shape of each input. The POC measured the reads, the nested calls and the chain (`canoa-specs/survey/poc-impl-checker.md`, section 18.3). Each input grows in size, but `B + P` does not grow, and each range holds a bounded number of nodes:

| Hard input of TEST4 | Shape | `B + P` | The range of each view |
| --- | --- | --- | --- |
| many reads of a `let` in a loop | one loop whose body has `N` statements, and each statement reads one `let` | the same for each `N`: a read adds a use, not a binding or a part | a read is an operand view or a read-only argument, and its range ends at its operator or its call (section 9.11, points 3 and 4) |
| deep nesting | blocks, `if`s and `while` loops inside each other, up to 256 levels, and many such nests side by side | the same for each size: a level adds a block, a branch or a loop, and no binding; a `for` adds its variable, a binding, at each level | as for the reads: a read in a condition or in a statement ends at its operator or its call |
| nested calls | `id(id(…(x)…))`, up to 256 levels, and many such nests side by side | the same for each size: the result of a call is a temporary, not a binding | the result of each inner call is a temporary, so the only view is the innermost argument, and its range is the innermost call |
| a long chain of operators | `a + a + … + a`, up to 256 links, and many such chains side by side | the same for each size: the result of an operator is a temporary | an operand ends at its operator: its range holds the next operand and the operator at most |

In each input a node changes a bounded number of roots, and each range holds a bounded number of nodes. So `C` and `Σ |R(v)|` grow linearly with the input. A deeper input is a syntax error (TOOL6).

## 10. Warnings and lints of step 5

Step 5 reports the diagnostics of this section (TOOL2). They come with tier 2 (TOOL7). They are never errors, and a build with them succeeds. Plain `canoa check` does not report them. `canoa build`, `canoa check --copies` and the language server at tier 2 report them. W1 and W2 are warnings, W3 is a hint, and `filter-length` is a lint (VAL9, VAL13). A TEST2 mark names each of them by its name or by its code: `//~ W1`, `//~ W2`, `//~ W3`, `//~ filter-length` (`diagnostics.md`, section 6.6). The names W1, W2 and W3 come from VAL13. The name `filter-length` is a chapter decision; `diagnostics.md` gives the numeric codes. (CD-ownership-23) W1 and W2 read facts. They are not given in a body that reaches an error, and W1, point 2, is not given when the body of `k` reaches an error (MOD7). W3 and `filter-length` read no fact.

**A dependency.** W2 and `filter-length` name a cost, and only the owner of the code can remove it. So a build gives them for the files of the root package only (PRJ4). A build of the dependency itself, where it is the root package, gives them all. Every other warning and every error of a dependency is given. `canoa check --copies` lists the copies of every file (section 11.1). (CD-ownership-45)

### 10.1 W1: a write by name is lost

**Rule.** An `&` argument, a `&self` receiver or a `for (&x of P)` loop has the mark `copy-in-out` (sections 9.8 and 9.12), and the compiler can see a use of the variable by its name during the call. It sees one when one of these holds:

1. the callee is a declared function `h`, and the root is a top-level `let` in `reads(h)` or `writes(h)`;
2. an argument of the call is a named function `k` used as a value, and the root is in `reads(k)` or `writes(k)`;
3. an argument of the call is the name of a local binding whose initializer is a lambda, and the body of that lambda names the root, or calls a declared function `h` with the root in `reads(h)` or `writes(h)`;
4. a lambda written at the call calls a declared function `h`, and the root is in `reads(h)` or `writes(h)`.

A hidden call (section 7.2, point 1) in a lambda body or in the body of a loop counts as a call (VAL8), and a lambda written at a call inside a lambda body is part of that body (VAL6). In points 2 and 3, a wrap or an adapter counts as the function value that it calls, as in the source (section 9.11, point 5). For a `for (&x of P)` loop, points 1 to 4 read each call in the body of the loop, a call in a lambda written in the body included. In point 3, the callee of such a call counts as an argument (section 9.8). A `copy-in-out` that comes only from a wild point (an `unknown` callee, an `extern fn`, a function value of another origin) gives no W1, also when that point is in a lambda body: the compiler does not know a use by name (VAL6).

**Message.** "`counter` is passed with `&`, and `bumpTwice` also uses `counter` by name: it sees the old value, and its write is lost". The note lists the chain of witnesses of the solver (section 7.4, step 3.4): "`bumpTwice` writes `counter` at line 5", or "`run` calls `tick` at line 9; `tick` writes `counter` at line 14". Step 5 knows the lines of its own file only, so it gives each witness of the chain as a label with its file and span, and the client prints the line of each label (`../toolchain/architecture.md`, section 10, CD-architecture-60).

**Fix.** "pass the value and return the new value", or "remove the use of `counter` by name from `bumpTwice`". No fix is safe.

```canoa
let counter = 0

fn bumpTwice(&n: int) {
  n = n + 1
  counter = counter + 10
}

export fn main() {
  bumpTwice(&counter)        // warning W1: the write of `bumpTwice` to `counter` is lost
  print(counter)             // 1
}
```

All four targets print `1`: the call works on a temporary that holds the value of `counter`, and the temporary is stored back when the call returns (VAL6, C09c). `counter` is an `int`, so the store into the temporary is not a copy (section 3.1). W1 reports the lost write, and `canoa check --copies` lists no entry for the call (section 11.1; lead decision L15).

### 10.2 W2: a copy in every round of a loop

**Rule.** A copy of a type that is not shared (section 3.1) whose node is inside a loop of its function (the body of a `for` or a `while`, or the condition of a `while`), or inside the body of a direct lambda of an array, map or set method: the prelude calls such a lambda for each element. VAL9 gives these places, and VAL13 names the warning. The direct lambdas of `Result.map` and `Result.mapErr` run at most one time and give no W2. A snapshot and a copy before a loop are outside the loop and give no W2. A copy of a `string` or a `Bytes` value is a copy of a shared type and gives no W2. A copy that only one target makes (the reasons `boundary` and `swift-payload`; section 9.14) gives no W2 either: a warning is the same for every target, and the other targets make no copy there. `canoa check --copies` lists it with its target.

**Message.** "this copies a `State` in every round of the loop". The note gives the reason of the copy, in the words of section 11.2: "`c` is used later at line 12".

**Fix.** No fix. The copy keeps an old value, as the source says.

```canoa
type State = { items: int[], version: int }

fn next(s: State): State {
  return { ...s, version: s.version + 1 }
}

export fn main() {
  let history: State[] = []
  let c: State = { items: [1, 2, 3], version: 0 }
  let i = 0
  while (i < 3) {
    history.push(c)          // warning W2: this copies a `State` in every round of the loop
    c = next(c)
    i += 1
  }
  print(`${history.length} ${c.version}`)    // 3 3
}
```

`next` stores its parameter with a spread on every path, so `s` is owned, and `c = next(c)` moves `c` (section 9.6). `history.push(c)` copies, because `c` is used later.

### 10.3 W3: a changed copy of a place

**Rule.** A local `let x = e`, where `e` is a place expression whose root is another binding (a name, a field, an element, a payload, a result of `find`, `first`, `last`, `at` or `get`, with or without `!`). A later node changes `x` or a place under `x` (section 4.7). W3 fires at the first such node, except an assignment to the whole of `x`, when both hold (VAL9):

1. `x` is read after the node; otherwise the node is the error `dead-change` of section 8.8;
2. the root of `e` is used after the node, or it is a top-level `let`.

(CD-ownership-26) A spread says that the copy is wanted: `let user = { ...users[0] }` is a record literal, not a place expression, so it gives no W3.

(CD-ownership-43) An assignment to the whole variable gives no W3: `x = e`, `x += 1`, `x++`. It means the same in TypeScript, so there is nothing to explain, and a counter such as `let j = i` in a nested loop needs no way to say that the copy is wanted. A change of a part of `x`, a method that changes it and an argument `&x` still give the hint.

**Message.** "This changes a copy; `users[0]` keeps its value. To change the element write `users[0].active = true` or `for (&u of users)`." For a field the message names the place: "To change it write `order.address.city = ...`". For a result of `find` it names `findIndex`.

**Fix.** Two fixes, neither safe: "change the place itself" (it replaces `x` by the place in the change, when `x` has no other change), and "write `{ ...users[0] }` to say that the copy is wanted".

```canoa
type User = { name: string, active: bool }

fn save(u: User) {
  print(`${u.name} ${u.active}`)
}

export fn main() {
  let users: User[] = [{ name: "Ana", active: false }]
  let user = users[0]
  user.active = true         // hint W3: this changes a copy; `users[0]` keeps its value
  save(user)                 // Ana true
  print(users[0].active)     // false
  users[0].active = true     // the fix: change the element itself
  print(users[0].active)     // true
}
```

### 10.4 Lints

**`filter-length`** (VAL9). The chain `xs.filter(f).length` names `xs.count(f)`. The fix is safe: `count` calls `f` in the same order and builds no list.

```canoa
type Todo = { title: string, done: bool }

export fn main() {
  const todos: Todo[] = [{ title: "a", done: true }, { title: "b", done: false }]
  print(todos.filter((t) => t.done).length)    // lint filter-length: write `todos.count((t) => t.done)`
  print(todos.count((t) => t.done))            // 1
}
```

The first `print` prints `1` too. As a chain node it builds no list; its plain form copies the kept elements (section 7.7).

## 11. `canoa check --copies`

### 11.1 The command and its output

`canoa check --copies [files]` runs steps 1 to 5 (TOOL2, TOOL5). It writes no file.

1. When steps 1 to 3 give an error, it prints the diagnostics and no list.
2. Otherwise it prints the warnings and hints of steps 1 to 5 (section 10 gives those of step 5), then the list of copies, then one summary line.

The exit code follows `../toolchain/architecture.md`, section 3.3: 1 for an error of the program in case 1, and 0 in case 2, because a warning or a hint never changes it.

With `files`, the list and the warnings hold only the copies of those files; the facts still come from the whole build unit. For a file with `#if`, the list holds the copies of each configuration that differs, and an entry that some configuration does not have names the configurations that have it.

**An entry** is one copy mark of the IR (section 9.2): a store with the mark `copy`, a `copy-before`, a `snapshot`, a `copied` pattern binding, a `copy-in-out` of a place whose type is neither plain nor a handle, a copied capture, the copies of one boundary conversion (a `ToCanoa` node, or a Kotlin `ListOf` node, section 9.14), a Swift payload copy (section 9.14). An argument that Rust copies for a type parameter is an entry with no mark (section 9.14, CD-ownership-46), and so are a part in a `Box` that Rust copies (section 9.8, CD-ownership-49) and one of two `&` places that Swift copies (CD-ir-56). A `share` is not a copy and is not listed (section 3.1). A copy in, copy out of a place of a plain type or of a handle is not listed either (lead decision L15). Its store is `Plain` or `Share` (`../toolchain/ir.md`, section 11.4, row 17), and neither is a copy: a store of a plain value has no mark, and a store of a handle is a `share` (section 3.1). W1 still reports a lost write (section 10.1). The human form of an entry is:

```text
<path>:<line>:<column>  copy  <reason>  <what>  <source>[  <targets>]
    <explanation>
    fix: <fix>
```

- `<path>` is the path of the file from the project root. `<line>` and `<column>` give the start of the **source** of the copy, in the form of every diagnostic of the command line (TOOL5). The source is: for a store, the stored expression; for a `copy-before`, the argument, the receiver, the callee or the operand; for a `snapshot`, the collection; for a `copied` pattern binding, the name in the pattern; for a `copy-in-out`, the place after `&`, or `P` of `for (&x of P)`; for a copied capture, the first use of the captured name in the body of the lambda; for the copy mark of a prelude call or of a chain node (section 7.7), the receiver; for the result of a task, the operand of `await` or the argument of `Task.all`; for a boundary conversion, a converted foreign function included, the converted expression (the operand of the `ToCanoa` or `ListOf` node); for a Swift payload copy, the place of the enum value whose payload changes.
- `<reason>` is a code of section 11.2.
- `<what>` names what is copied. The first row that holds gives it:

  | Copy | `<what>` |
  | --- | --- |
  | the stores of a prelude call or of a chain node that is not consuming (section 7.7), of the stored type `T` | `each kept element: T` when a `filter` chooses the stored elements (a call of `filter`, or a chain node with a `filter` step, no `map`, no `flatMap` and no end); `one T` for a payload of a `Result` and for the element that `find` gives; `each element: T` otherwise |
  | the results of `Task.all` (section 9.14), of the result type `T` | `each element: T` |
  | the copies of the wrapper of a foreign function converted to a Canoa function type `F` (section 9.14) | `the arguments of` and `F` as written: `the arguments of (t: Todo) => void` |
  | a value of a record or enum type `T`, or of a type parameter `T` | `one T` |
  | a value of type `T[]` | `a list of T` |
  | a value of type `Map<K, V>` | `a map of K to V` |
  | a value of type `Set<T>` | `a set of T` |
  | a value of type `string`, `Bytes`, `TextWriter`, `Error` or `Range` | `one` and the name of the type: `one string` |
  | a value of a tuple or optional type | `one` and the type as written: `one (int, User)`, `one User?` |

- `<source>` is the text of the source, cut after 40 characters with `...`.
- `<targets>` appears only for a reason that names targets: `[swift]`, `[ts]`, `[kotlin]`, `[rust]`.
- `<explanation>` is one line from the template of section 11.2.
- The line `fix:` appears only for the take-over fix (section 11.3).

Entries come in the order of path, then line, then column. A blank line follows each entry. The summary line counts the entries for each reason, in the order of the table of section 11.2, and leaves out a reason with no entry: `5 copies: used-later 2, param-stored 3`. With one entry it starts with `1 copy`, and with no entry it is `0 copies`.

`--message-format json` prints the messages of TOOL5 (`../toolchain/cli-and-projects.md`, sections 3.7 and 3.8): the diagnostics as `diagnostic` messages, then one `copy` message for each entry in the order of the list, then the `summary` message. With `--timings`, `timing` messages stand where their phases end. The fields of a `copy` message, in this order: `type` (`"copy"`), `file` (the workspace path), `line` and `column` (from 1, the column in UTF-16 code units), `reason`, `what`, `source`, `targets` (an array of target names), `explanation`, `fix` (`null`, or an object with `title`, `safe` and `edits` in the form of a fix of TOOL5; the fix of section 11.3 has `safe` false) and `configs` (the configurations that have the entry, empty when every configuration has it). The field `summary` of the `summary` message maps each reason to its count, in the order of section 11.2, without a reason that has no entry; with no entry it is `{}`. When steps 1 to 3 give an error, there is no list, and the `summary` message has no field `summary`. (CD-ownership-27)

### 11.2 The closed list of reasons

The list is VAL9. The codes are the names that the output, the golden files and the IR use. (CD-ownership-28)

| Code | The reason of VAL9 | Section | Explanation |
| --- | --- | --- | --- |
| `used-later` | the source is used later | 7.7, 9.10 | "`a` is used later at line 26"; "`items` is captured by a lambda, which can run again" |
| `cannot-move` | the source cannot move | 7.7, 9.10, 9.14 | "an element does not move", "a map entry does not move", "`n` is an `&` parameter", "`self` is changed in place (`&self`)", "`t` is the variable of `for (&t of ...)`", "`queue` is module state", "`count` is shared with a lambda", "`LIMITS` is a top-level `const`", "a task can be awaited again", "`note` names a place that the program chooses when it runs" |
| `changes-while-viewed` | the source can change while the view lives | 9.7 to 9.9, 9.11 | "line 22 changes `a` while `b` lives" |
| `param-stored` | a read-only parameter, or a part of it, is stored | 7.7, 9.10, 9.13 | "`action` is a read-only parameter"; for the whole parameter: "`doc` is a read-only parameter, and only some paths of `step` store it"; for a capture: "`doc` is a read-only parameter, and a lambda keeps it" |
| `shared-across-call` | a shared variable across a call or an `await` | 9.7 | "`drain()` at line 88 may change `queue`"; "the `await` at line 9 may change `count`" |
| `copy-in-out` | copy in, copy out | 9.12 | "`bumpBox` may use `box` by name"; with the target Swift: "Swift changes only one part of the value in place in one call" |
| `capture` | a capture | 9.13 | "the lambda keeps its own value of `items`" |
| `frozen-capture` | a `frozen` capture | 9.13 | "nobody changes `items` after the capture: only Rust copies it" |
| `swift-payload` | Swift payload; target Swift | 9.14 | "the payload of the `public` enum `Doc` changes in place" |
| `boundary` | boundary; target TypeScript, Kotlin or Rust | 9.14 | "a foreign value becomes a `User`"; "a list from generic code becomes a primitive list"; "a generic function takes the whole value, and only a view of it stands here"; "a generic function takes a new optional with the value in it" |

Each copy has one reason (VAL9). A copied capture whose root is a read-only parameter has `param-stored`. Every other copied capture has `capture` or `frozen-capture`, also when its source is used later or cannot move (section 9.13).

A `frozen-capture` names no target: it counts on four targets, also where the printed text shares the value (VAL9).

### 11.3 The take-over fix

A copy gets the take-over fix when its reason is `param-stored`, its source is the whole parameter `p` of a function `f` that is not `public`, and the fact of `p` says "stored on some paths" (VAL9, C-1). The fix:

1. The new name `d` is the first letter of the name of `p`. When that name is already in scope somewhere in the body, it is the first letter followed by the smallest number from 2 that is free.
2. It inserts `const d = p`, the line of VAL9, as the first statement of the body.
3. It replaces every use of `p` in the body and in its lambdas with `d`.

For `self`, rule 1 gives the name `s`: the fix inserts `const s = self` and writes `s` for `self` in the body (VAL5).

After the fix the body stores the whole parameter on every path, so `p` is owned (VAL5). The fix is not marked safe: it moves the copy to each caller that uses its argument afterwards. A `public` function never gets the fix: its data parameters stay read-only (C-2). A method has the visibility of its type (SYN12), so a method of a `public` type never gets it either. (CD-ownership-29)

```canoa
type Draft = { title: string, lines: string[] }

fn orEmpty(draft: Draft): Draft {
  if (draft.lines.length == 0) {
    return { title: "empty", lines: [] }
  }
  return draft
}

export fn main() {
  const kept = orEmpty({ title: "a", lines: ["x"] })
  print(kept.title)          // a
}
```

`canoa check --copies` prints:

```text
main.cn:7:10  copy  param-stored  one Draft  draft
    `draft` is a read-only parameter, and only some paths of `orEmpty` store it
    fix: add `const d = draft` as the first line of `orEmpty`, and write `d` for `draft` in the body

1 copy: param-stored 1
```

After the fix, `draft` is owned, and `main` passes a temporary that moves:

```canoa
fn orEmpty(draft: Draft): Draft {
  const d = draft
  if (d.lines.length == 0) {
    return { title: "empty", lines: [] }
  }
  return d
}
```

The list is then `0 copies`.

### 11.4 Golden files

Each conformance case folder (TEST1) holds the golden file `copies.txt` (VAL9, TEST7 point 6). It holds the first line of each entry of `canoa check --copies` for the case, in the order of the list, without the explanation and the fix, and then the summary line. The file comes from the normal build (section 9.2). `--bless` writes it. A change of it needs a review (ROAD, gate of M2). (CD-ownership-30) The file of program 1 (section 12.1), when its source is the `main.cn` of the case:

```text
main.cn:21:13  copy  changes-while-viewed  one User  a
main.cn:25:19  copy  used-later  one User  a
2 copies: used-later 1, changes-while-viewed 1
```

The pass runs one time for all targets, and for a file with `#if` one time for each different list of chosen branches (section 9.1), so one file serves four targets. The numbers are the same on four targets, with two exceptions: an entry with `[swift]`, `[ts]` or `[kotlin]` counts on that target only, and an entry that only some configurations have (section 11.1) counts in those configurations only (VAL9). A copy counts also where a target prints no copy text: Swift prints a copy as a plain expression, and TypeScript and Kotlin print a plain use for a shared heap type (section 3.2) and the variable itself for a `frozen-capture` (section 9.13). A unit test of each printer checks that each copy mark prints as a copy of that target (section 13.4).

## 12. The eight lab programs

The eight programs of the ownership lab (`canoa/labs/ownership-model/programs`) are conformance cases (TEST7, point 7). This section gives each one in the final syntax, the decision of the pass for each store, the copies that remain, and the printed lines where the four targets differ. The expected output is the same on four targets (G9) and under both differential modes (section 13.2).

Two changes bring the lab files to the final syntax, and neither changes a line number: `html.length` becomes `html.count()` in program 4, and `t.length` becomes `t.count()` in program 7 (STR2: a string has no `length`).

Each table lists the stores whose source is a place, and the stores that the text discusses. Every other store has a temporary as its source and moves. A store of a plain value has no mark (section 3.1). The printed lines follow the lab outputs under the rules of this chapter; `../targets/*.md` gives the exact text.

### 12.1 Program 1: a record copy

```canoa
// 01: a record with a nested record and an array.
// `const b = a`, then `a` changes, then a function takes a value, changes its own copy and returns it.

type Address = { city: string, zip: string }
type User = { name: string, age: int, address: Address, tags: string[] }

fn show(u: User): string {
  return `${u.name} ${u.age} ${u.address.city} [${u.tags.join(",")}]`
}

fn older(u: User): User {
  let v = u
  v.age = v.age + 1
  v.address.city = "Porto"
  v.tags.push("older")
  return v
}

export fn main() {
  let a: User = { name: "Ana", age: 30, address: { city: "Lisboa", zip: "1000" }, tags: ["admin"] }
  const b = a
  a.age = 31
  a.address.city = "Faro"
  a.tags.push("dev")
  const c = older(a)
  print(show(a))
  print(show(b))
  print(show(c))
}
```

```text
Ana 31 Faro [admin,dev]
Ana 30 Lisboa [admin]
Ana 32 Porto [admin,dev,older]
```

| Store | Mark | Why |
| --- | --- | --- |
| `let v = u` in `older` | move | `u` is owned: the body stores it on every path; `u` is dead after |
| `return v` | move | `v` is dead after |
| `const b = a` | copy, `changes-while-viewed` | the next three lines change `a` while `b` lives |
| `older(a)` | copy, `used-later` | `show(a)` reads `a` later |
| `show(a)`, `show(b)`, `show(c)` | view | read-only arguments; nothing changes them during the call |

Two copies remain.

| Canoa | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `const b = a` | `const b = cn_copy_User(a)` | `let b = a.clone();` | `let b = a` | `val b = cn_copy_User(a)` |
| `const c = older(a)` | `const c = older(cn_copy_User(a))` | `let c = older(a.clone());` | `let c = older(a)` | `val c = older(cn_copy_User(a))` |
| `fn older(u: User): User` | `function older(u: User): User` | `fn older(u: User) -> User` | `func older(_ u: consuming User) -> User` | `fun older(u: User): User` |
| `fn show(u: User): string` | `function show(u: User): string` | `fn show(u: &User) -> String` | `func show(_ u: User) -> String` | `fun show(u: User): String` |

### 12.2 Program 2: a todo list

```canoa
// 02: a todo list. push, toggle one element through a `&` parameter, `for (&t of todos)`,
// `filter` / `map` chains, a method with `&self`.

type Todo = { id: int, title: string, done: bool }

impl Todo {
  fn label(self): string {
    const mark = self.done ? "[x]" : "[ ]"
    return `${mark} ${self.id}. ${self.title}`
  }

  fn toggle(&self) {
    self.done = !self.done
  }
}

fn add(&todos: Todo[], &nextId: int, title: string) {
  todos.push({ id: nextId, title: title, done: false })
  nextId = nextId + 1
}

fn complete(&t: Todo) {
  t.done = true
}

fn rename(&t: Todo, title: string) {
  t.title = title
}

export fn main() {
  let todos: Todo[] = []
  let nextId = 1
  add(&todos, &nextId, "write spec")
  add(&todos, &nextId, "build lab")
  add(&todos, &nextId, "measure")
  add(&todos, &nextId, "ship")

  complete(&todos[0])
  todos[1].toggle()
  rename(&todos[3], "ship it")

  for (&t of todos) {
    t.title = t.title.toUpperCase()
  }

  const first = todos[0]
  print(first.label())

  const open = todos.filter((t) => !t.done)
  const titles = open.map((t) => t.title)
  print(titles.join(", "))

  const doneCount = todos.filter((t) => t.done).length
  print(`${doneCount} of ${todos.length} done`)

  let copy = todos[2]
  copy.toggle()
  print(copy.label())

  for (const t of todos) {
    print(t.label())
  }

  let scores = [1, 2, 3]
  for (&s of scores) {
    s = s * 2
  }
  print(`${scores.join(",")} next ${nextId}`)
}
```

```text
[x] 1. WRITE SPEC
MEASURE, SHIP IT
2 of 4 done
[x] 3. MEASURE
[x] 1. WRITE SPEC
[x] 2. BUILD LAB
[ ] 3. MEASURE
[ ] 4. SHIP IT
2,4,6 next 5
```

| Store | Mark | Why |
| --- | --- | --- |
| `const mark = self.done ? "[x]" : "[ ]"` | alias of the literal | every result operand is a string literal (VAL2) |
| `title: title` in `add`; `t.title = title` in `rename` | move | `title` is owned in both functions (stored on every path) and dead after |
| `add(&todos, &nextId, ...)`, `complete(&todos[0])`, `todos[1].toggle()`, `rename(&todos[3], ...)` | in place | no root is a shared root |
| `for (&t of todos)` | in place | |
| `const first = todos[0]` | alias | nothing changes `todos` while `first` lives |
| `todos.filter((t) => !t.done)` | copy of each kept element, `used-later` | `todos` is used later, so the call is not consuming |
| `open.map((t) => t.title)` | consuming; `t.title` moves | `open` is dead after its node |
| `todos.filter((t) => t.done).length` | a chain node: no list and no copy | lint `filter-length` |
| `let copy = todos[2]` | copy, `cannot-move` | an element does not move; hint W3 at `copy.toggle()` |
| `for (const t of todos)` | view | |
| `for (&s of scores)` | in place | |

Two copies remain. In the plain form the chain node is two calls, and its `filter` copies the kept elements too.

| Canoa | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `add(&todos, &nextId, "write spec")` | `nextId = add(todos, nextId, "write spec")` | `add(&mut todos, &mut next_id, "write spec".to_string());` | `add(&todos, &nextId, "write spec")` | `nextId = add(todos, nextId, "write spec")` |
| `complete(&todos[0])` | `complete(todos[0])` | `complete(&mut todos[0]);` | `complete(&todos[0])` | `complete(todos[0])` |
| `const open = todos.filter((t) => !t.done)` | `todos.filter((t) => !t.done).map(cn_copy_Todo)` | `todos.iter().filter(\|t\| !t.done).cloned().collect()` | `todos.filter { t in !t.done }` | `todos.filter { t -> !t.done }.mapTo(ArrayList()) { t -> cn_copy_Todo(t) }` |
| `let copy = todos[2]` | `let copy = cn_copy_Todo(todos[2])` | `let mut copy = todos[2].clone();` | `var copy = todos[2]` | `val copy = cn_copy_Todo(todos[2])` |
| `for (&s of scores)` | a loop by index that assigns `scores[i]` | `for s in scores.iter_mut()` | `for i in scores.indices` | `for (i in 0 until scores.size)` |

`&nextId` is an `int`, so TypeScript and Kotlin return it and the caller stores it back (VAL6).

### 12.3 Program 3: a reducer

```canoa
// 03: a reducer over 10,000 records in two styles (change in place, and the immutable style),
// and a history list that keeps every old state.

export type Item = { id: int, name: string, qty: int, tags: string[] }
export type Meta = { owner: string, labels: string[] }
export type State = { items: Item[], total: int, version: int, meta: Meta }

export enum Action {
  Add(id: int, amount: int),
  Rename(id: int, name: string),
  Clear,
}

export fn initial(n: int): State {
  let items: Item[] = []
  let total = 0
  for (const i of 0..<n) {
    const qty = i % 7
    items.push({ id: i, name: `item ${i}`, qty: qty, tags: ["new", "stock"] })
    total = total + qty
  }
  return { items: items, total: total, version: 0, meta: { owner: "lab", labels: ["a", "b"] } }
}

export fn script(n: int, count: int): Action[] {
  let out: Action[] = []
  for (const i of 0..<count) {
    const id = (i * 7919) % n
    if (i % 10 == 9) {
      out.push(.Rename(id, `renamed ${i}`))
    } else if (i == 25) {
      out.push(.Clear)
    } else {
      out.push(.Add(id, i + 1))
    }
  }
  return out
}

// Style 1: change in place.
export fn apply(&state: State, action: Action) {
  match (action) {
    .Add(id, amount) => {
      state.items[id].qty = state.items[id].qty + amount
      state.total = state.total + amount
    }
    .Rename(id, name) => {
      state.items[id].name = name
    }
    .Clear => {
      for (&it of state.items) {
        it.qty = 0
      }
      state.total = 0
    }
  }
  state.version = state.version + 1
}

// Style 2: the immutable style.
export fn reduce(state: State, action: Action): State {
  match (action) {
    .Add(id, amount) => {
      return {
        ...state,
        items: state.items.map((it) => it.id == id ? { ...it, qty: it.qty + amount } : it),
        total: state.total + amount,
        version: state.version + 1,
      }
    }
    .Rename(id, name) => {
      return {
        ...state,
        items: state.items.map((it) => it.id == id ? { ...it, name: name } : it),
        version: state.version + 1,
      }
    }
    .Clear => {
      return {
        ...state,
        items: state.items.map((it) => ({ ...it, qty: 0 })),
        total: 0,
        version: state.version + 1,
      }
    }
  }
}

// The loop reads `state.items` and the body changes `state.total`: two parts of one root.
export fn recount(&state: State) {
  state.total = 0
  for (const it of state.items) {
    state.total = state.total + it.qty
  }
}

export fn checksum(state: State): int {
  let sum = 0
  for (const it of state.items) {
    sum = (sum * 31 + it.qty + it.id) % 1000000007
    if (it.name.startsWith("renamed")) {
      sum = sum + 1
    }
  }
  return sum + state.total + state.version
}

export fn main() {
  const n = 10000
  const actions = script(n, 40)

  let a = initial(n)
  for (const action of actions) {
    apply(&a, action)
  }
  print(`in place:  total ${a.total} version ${a.version} checksum ${checksum(a)}`)

  let b = initial(n)
  for (const action of actions) {
    b = reduce(b, action)
  }
  print(`immutable: total ${b.total} version ${b.version} checksum ${checksum(b)}`)
  print(`same result: ${a == b}`)

  let history: State[] = []
  let c = initial(n)
  for (const action of actions) {
    history.push(c)
    c = reduce(c, action)
  }
  let versions = 0
  let totals = 0
  for (const old of history) {
    versions = versions + old.version
    totals = totals + old.total
  }
  print(`history: ${history.length} states, versions ${versions}, totals ${totals}, first ${history[0].total}, last ${history[39].total}`)
  print(`current: total ${c.total} version ${c.version} same ${c == a}`)

  let log: State[] = []
  let d = initial(n)
  for (const action of actions) {
    log.push(d)
    apply(&d, action)
  }
  print(`log: ${log.length} states, same history ${log == history}`)

  recount(&a)
  print(`recount: ${a.total}`)
}
```

```text
in place:  total 399 version 40 checksum 696339265
immutable: total 399 version 40 checksum 696339265
same result: true
history: 40 states, versions 780, totals 785010, first 29994, last 399
current: total 399 version 40 same true
log: 40 states, same history true
recount: 399
```

| Store | Mark | Why |
| --- | --- | --- |
| `state.items[id].name = name` in `apply` | copy, `param-stored` | `name` is a view of a part of the read-only parameter `action` |
| `for (&it of state.items)` in `apply` | in place | |
| `...state` in `reduce` | move of `meta` | `state` is owned: every path spreads it (VAL5) |
| `items: state.items.map(...)` | consuming: each element moves | `state.items` is dead after the node of the receiver |
| `{ ...it, qty: it.qty + amount }`, `{ ...it, qty: 0 }`, the operand `it` | move | `it` is an owner of its element (section 7.7) |
| `name: name` in the lambda of `Rename` | copy, `param-stored` | a part of `action` |
| `for (const it of state.items)` in `recount` | view | `state.items[*]` and `state.total` do not overlap |
| `apply(&a, action)` | in place; `action` is a view | |
| `b = reduce(b, action)`, `c = reduce(c, action)` | move | the assignment defines the variable before the back edge (section 9.6) |
| `history.push(c)` | copy, `used-later`; warning W2 | `reduce(c, action)` uses `c` later |
| `log.push(d)` | copy, `used-later`; warning W2 | `apply(&d, action)` uses `d` later |
| `items: items` in `initial`, `return out` in `script` | move | dead after |

Four copies remain. `name` is a `string`, a shared type, so its two copies give no W2.

| Canoa | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `export fn reduce(state: State, action: Action): State` | `export function reduce(state: State, action: Action): State` | `pub(crate) fn reduce(state: State, action: &Action) -> State` | `func reduce(_ state: consuming State, _ action: Action) -> State` | `fun reduce(state: State, action: Action): State` |
| `items: state.items.map((it) => ...)` | `items: state.items.map((it) => ...)` | `items: state.items.into_iter().map(\|it\| ...).collect()` | a consuming `map` | `state.items.mapTo(ArrayList()) { ... }` |
| `{ ...it, name: name }` | `{ id: it.id, name: name, qty: it.qty, tags: it.tags }` | `Item { name: name.clone(), ..it }` | `name` is a plain use | `name` is a plain use |
| `history.push(c)` | `history.push(cn_copy_State(c))` | `history.push(c.clone());` | `history.append(c)` | `history.add(cn_copy_State(c))` |

Lab measurements, in µs for one action: the immutable reducer in Rust takes 1029.51 under the first draft of the rules and 28.02 with the marks of this table; in Bun 199.63 and 72.20, where hand-written `map` code takes 72.22. `recount` in Rust takes 942.71 with a copy of the array and 8.44 with the view, where hand-written code takes 8.15. TEST4 bounds them at 1.2 and 1.5.

### 12.4 Program 4: server-side rendering

```canoa
// 04: server-side rendering. An HTML table of 1,000 rows from records, with templates and a
// writer passed down to helper functions.

export type Row = { id: int, name: string, email: string, score: float, active: bool }
export type Page = { title: string, rows: Row[] }

export fn makePage(n: int): Page {
  let rows: Row[] = []
  for (const i of 0..<n) {
    const name = i % 10 == 3 ? `Tom & "Jerry" <${i}>` : `User ${i}`
    rows.push({ id: i, name: name, email: `user${i}@example.com`, score: i * 0.5, active: i % 3 == 0 })
  }
  return { title: "Users <all>", rows: rows }
}

fn writeEscaped(&w: TextWriter, text: string) {
  if (!(text.includes("&") || text.includes("<") || text.includes(">") || text.includes("\""))) {
    w.write(text)
    return
  }
  w.write(text.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll("\"", "&quot;"))
}

fn renderCell(&w: TextWriter, text: string) {
  w.write("<td>")
  writeEscaped(&w, text)
  w.write("</td>")
}

fn renderRow(&w: TextWriter, row: Row) {
  w.write(`<tr class="${row.active ? "on" : "off"}"><td>${row.id}</td>`)
  renderCell(&w, row.name)
  renderCell(&w, row.email)
  w.write(`<td>${row.score}</td></tr>\n`)
}

fn renderPage(&w: TextWriter, page: Page) {
  w.write("<h1>")
  writeEscaped(&w, page.title)
  w.write(`</h1>\n<table data-rows="${page.rows.length}">\n`)
  for (const row of page.rows) {
    renderRow(&w, row)
  }
  w.write("</table>\n")
}

export fn render(page: Page): string {
  let w = TextWriter()
  renderPage(&w, page)
  return w.toString()
}

export fn main() {
  const page = makePage(1000)
  const html = render(page)
  const lines = html.split("\n")
  print(lines.length)
  print(lines[0])
  print(lines[1])
  print(lines[2])
  print(lines[5])
  print(lines[1001])
  print(html.count())
}
```

```text
1004
<h1>Users &lt;all&gt;</h1>
<table data-rows="1000">
<tr class="on"><td>0</td><td>User 0</td><td>user0@example.com</td><td>0</td></tr>
<tr class="on"><td>3</td><td>Tom &amp; &quot;Jerry&quot; &lt;3&gt;</td><td>user3@example.com</td><td>1.5</td></tr>
<tr class="on"><td>999</td><td>User 999</td><td>user999@example.com</td><td>499.5</td></tr>
94277
```

| Store | Mark | Why |
| --- | --- | --- |
| `name: name` in `makePage` | move | `name` is an owner of a template and dead after |
| `rows: rows` | move | |
| `w.write(text)`, `renderCell(&w, row.name)`, `renderRow(&w, row)`, `renderPage(&w, page)` | `&w` in place; the other arguments are views | the parameter of `write` is read-only |
| `for (const row of page.rows)` | view | |
| `return w.toString()` | the buffer moves | `w` is dead after the node of the receiver (section 7.7) |

No copy remains.

| Canoa | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `fn renderRow(&w: TextWriter, row: Row)` | `function renderRow(w: TextWriter, row: Row): void` | `fn render_row(w: &mut TextWriter, row: &Row)` | `func renderRow(_ w: inout TextWriter, _ row: Row)` | `fun renderRow(w: TextWriter, row: Row)` |
| `renderCell(&w, row.name)` | `renderCell(w, row.name)` | `render_cell(w, &row.name);` | `renderCell(&w, row.name)` | `renderCell(w, row.name)` |
| `return w.toString()` | `return w.toString()` | the buffer moves into the result | `toString` copies the bytes | `toString` copies the characters |

A `TextWriter` passed with `&` is passed itself on TypeScript and Kotlin (VAL6). Swift and the JVM have no form that moves the buffer into a string, so their `toString` copies inside the runtime; that is not a copy mark (`prelude-and-std.md`, section 14). Lab measurement for one page in Rust: 269.9 µs under the first draft of the rules, 151.6 µs with this table, 136.8 µs for hand-written code with the same escape algorithm (TEST4 bound: 1.2).

### 12.5 Program 5: closures

```canoa
// 05: closures. A counter factory; two lambdas that share one `let`; a lambda passed to
// `map` / `filter` that reads locals; a record of functions.

type Counter = { next: () => int, reset: () => void }
type Ops = { inc: (n: int) => int, label: (n: int) => string }
type Visitor = { name: string, visits: int }

fn makeCounter(start: int): () => int {
  let n = start
  return () => {
    n = n + 1
    return n
  }
}

fn makeCounterRecord(start: int): Counter {
  let n = start
  return {
    next: () => {
      n = n + 1
      return n
    },
    reset: () => {
      n = start
    },
  }
}

fn applyTwice(f: (n: int) => int, x: int): int {
  return f(f(x))
}

export fn main() {
  // 1. a counter factory
  const a = makeCounter(0)
  const b = makeCounter(10)
  print(`${a()} ${a()} ${b()} ${a()}`)

  // 2. two lambdas share one `let`
  let total = 0
  const add = (x: int) => {
    total = total + x
  }
  const get = () => total
  add(5)
  add(7)
  total = total + 100
  print(`${get()} ${total}`)

  // 3. lambdas passed to `filter`, `map`, `forEach` read and change locals
  const limit = 3
  let seen: int[] = []
  const xs = [1, 2, 3, 4, 5, 6]
  const big = xs.filter((x) => x > limit)
  const scaled = big.map((x) => x * limit)
  xs.forEach((x) => {
    seen.push(x * 2)
  })
  print(`${big.join(",")} | ${scaled.join(",")} | ${seen.length}`)

  // 4. a record of functions
  const ops: Ops = { inc: (n) => n + limit, label: (n) => `#${n}` }
  print(ops.label(applyTwice(ops.inc, 1)))
  const c = makeCounterRecord(5)
  const d = c
  print(`${c.next()} ${d.next()} ${c.next()}`)
  c.reset()
  print(`${d.next()}`)

  // 5. a captured record: a call of the lambda changes the variable
  let user: Visitor = { name: "Ana", visits: 0 }
  const visit = () => {
    user.visits = user.visits + 1
  }
  visit()
  visit()
  user.name = "Bia"
  const snapshot = user
  visit()
  print(`${user.name} ${user.visits} ${snapshot.visits}`)
}
```

```text
1 2 11 3
112 112
4,5,6 | 12,15,18 | 6
#7
6 7 8
6
Bia 3 2
```

| Binding or store | Mark | Why |
| --- | --- | --- |
| `n` in `makeCounter` and in `makeCounterRecord` | cell | a keeping lambda captures it, and a lambda changes it |
| `start`, captured by `reset`; `limit`, captured by `inc` | no mark | `int` is plain |
| the lambdas bound to `add`, `get`, `visit`, the lambdas returned or held by a literal | keeping | lambda values that are not an argument of a call |
| `total`, `user` | cell | a keeping lambda changes it |
| `seen` | no cell | only the direct lambda of `forEach` captures it; it borrows |
| `xs.filter(...)`, `big.map(...)` | no copy | the elements are `int` |
| `f` in `applyTwice` | kept | in `f(f(x))` the callee holds `f` while the argument calls it (section 7.2) |
| `applyTwice(ops.inc, 1)` | `move`: Rust passes `ops.inc`; the call is a wild point | `applyTwice` keeps `f` (section 7.2), so `ops.inc` is stored at a kept parameter (section 9.11, point 5); `ops` is an owner local, and `ops.inc` is dead after the call, so the store moves the handle (section 9.10, step 6; VAL4) |
| `const d = c` | alias | nothing changes `c` while `d` lives; `c.next()` changes the cell `n`, not `c` |
| `n = n + 1`, `total = total + x`, `total = total + 100`, `user.visits = user.visits + 1` | `split` | the statement reads and writes one cell (section 6.5) |
| `const snapshot = user` | copy, `shared-across-call` | `visit()` is a call of a function value: a wild point that may change the cell `user` |

One copy remains.

| Canoa | Rust | TypeScript, Swift, Kotlin |
| --- | --- | --- |
| `let n = start` in `makeCounter` | `let n = Rc::new(Cell::new(start));` | the variable itself, captured by the closure |
| `fn makeCounter(start: int): () => int` | `fn make_counter(start: i64) -> Rc<dyn Fn() -> i64>` | a native function type |
| `fn applyTwice(f: (n: int) => int, x: int): int` | `fn apply_twice(f: Rc<dyn Fn(i64) -> i64>, x: i64) -> i64` | a native function type; Swift prints `applyTwice` as `@MainActor`, because it calls a kept parameter (ASY3) |
| `xs.forEach((x) => { seen.push(x * 2) })` | `xs.iter().for_each(\|x\| { seen.push(*x * 2); });` | the native `forEach` |
| `let user: Visitor = ...` | `let user = Rc::new(RefCell::new(Visitor { ... }));` | the variable itself |
| `user.visits = user.visits + 1` | the read into a temporary, then `user.borrow_mut().visits = ...` | `user.visits = user.visits + 1` |
| `const snapshot = user` | `let snapshot = user.borrow().clone();` | `cn_copy_Visitor(user)` in TypeScript and Kotlin, `let snapshot = user` in Swift |

Without the copy of `snapshot`, TypeScript and Kotlin print `Bia 3 3`, and Rust holds a borrow of the cell across `visit()` (C20).

### 12.6 Program 6: nested collections

```canoa
// 06: nested records with a map and a set; a function that returns a part of its parameter
// (`first(xs)`); a function that stores its parameter in a list.

type Member = { name: string, roles: Set<string> }
type Team = { name: string, members: Member[], scores: Map<string, int> }
type Org = { teams: Map<string, Team>, tags: Set<string> }

fn first(xs: Member[]): Member {
  return xs[0]
}

fn firstOf<T>(xs: T[]): T? {
  return xs.length > 0 ? xs[0] : null
}

fn register(&all: Member[], m: Member) {
  all.push(m)
}

fn addTeam(&org: Org, team: Team) {
  org.tags.add(team.name)
  org.teams.set(team.name, team)
}

fn teamSize(org: Org, name: string): int {
  const team = org.teams.get(name)
  return team == null ? 0 : team.members.length
}

fn roles(m: Member): string {
  let text = ""
  for (const role of m.roles) {
    if (!text.isEmpty) {
      text += "+"
    }
    text += role
  }
  return `${m.name}:${text}`
}

fn describe(team: Team): string {
  let parts: string[] = []
  for (const m of team.members) {
    parts.push(roles(m))
  }
  for (const [who, score] of team.scores) {
    parts.push(`${who}=${score}`)
  }
  return `${team.name} [${parts.join(" ")}]`
}

export fn main() {
  let org: Org = { teams: Map(), tags: Set() }

  let ana: Member = { name: "Ana", roles: Set(["admin"]) }
  const bia: Member = { name: "Bia", roles: Set(["dev"]) }

  let core: Team = { name: "core", members: [], scores: Map() }
  register(&core.members, ana)
  register(&core.members, bia)
  ana.roles.add("owner")
  core.scores.set("ana", 10)
  core.scores.set("bia", 7)

  addTeam(&org, core)
  core.name = "core-2"
  core.members[0].roles.add("lead")
  core.scores.set("ana", 11)
  addTeam(&org, core)

  print(roles(ana))
  print(describe(org.teams.get("core")!))
  print(describe(org.teams.get("core-2")!))

  const f = first(org.teams.get("core")!.members)
  let g = firstOf(org.teams.get("core-2")!.members)
  if (g != null) {
    g.roles.add("guest")
    print(roles(g))
  }
  print(roles(f))
  print(roles(org.teams.get("core-2")!.members[0]))
  print(`${teamSize(org, "core")} ${teamSize(org, "none")} ${org.tags.size} ${org.tags.has("core-2")}`)

  // a view of a map entry; the map changes after the last use of the view
  const team = org.teams.get("core")!
  const size = team.members.length
  org.teams.set("empty", { name: "empty", members: [], scores: Map() })
  print(`${size} ${org.teams.size}`)
}
```

```text
Ana:admin+owner
core [Ana:admin Bia:dev ana=10 bia=7]
core-2 [Ana:admin+lead Bia:dev ana=11 bia=7]
Ana:admin+lead+guest
Ana:admin
Ana:admin+lead
2 0 2 true
2 3
```

| Store | Mark | Why |
| --- | --- | --- |
| `return xs[0]` in `first` | copy, `param-stored` | a part of the read-only parameter `xs` |
| the operand `xs[0]` in `firstOf` | copy, `param-stored`, with the copy function of `T` | the same; `copy(T)` holds, so TypeScript and Kotlin get the hidden parameter |
| `all.push(m)` in `register` | move | `m` is owned and dead after |
| `org.tags.add(team.name)` in `addTeam` | copy, `used-later` | `team` is owned; the next statement uses `team.name` |
| the key `team.name` of `org.teams.set(team.name, team)` | copy, `used-later` | the next argument uses `team` |
| the value `team` of the same call | move | `team` is dead after |
| `const team = org.teams.get(name)` in `teamSize` | alias | a view of the read-only parameter `org` |
| `for (const role of m.roles)`, `for (const m of team.members)`, `for (const [who, score] of team.scores)` | view | |
| `register(&core.members, ana)` | copy, `used-later` | `ana.roles.add("owner")` and `roles(ana)` use `ana` later |
| `register(&core.members, bia)` | move | `bia` is dead after |
| the first `addTeam(&org, core)` | copy, `used-later` | the next lines change and pass `core` |
| the second `addTeam(&org, core)` | move | `core` is dead after |
| `const team = org.teams.get("core")!` in `main` | alias | `org.teams.set("empty", ...)` comes after the last use of `team` |

Six copies remain.

| Canoa | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `return xs[0]` in `first` | `return cn_copy_Member(xs[0])` | `xs[0].clone()` in `fn first(xs: &[Member]) -> Member` | `return xs[0]` | `return cn_copy_Member(xs[0])` |
| `fn firstOf<T>(xs: T[]): T?` | `function firstOf<T>(xs: T[], cn_p0_copy: (v: T) => T)` | `fn first_of<T: Clone>(xs: &[T]) -> Option<T>` | `func firstOf<T>(_ xs: [T]) -> T?` | `fun <T> firstOf(xs: MutableList<T>, cn_p0_copy: (T) -> T): T?` |
| `firstOf(org.teams.get("core-2")!.members)` | passes `cn_copy_Member` | no extra argument | no extra argument | passes `::cn_copy_Member` |
| `register(&core.members, ana)` | `register(core.members, cn_copy_Member(ana))` | `register(&mut core.members, ana.clone());` | `register(&core.members, ana)` | `register(core.members, cn_copy_Member(ana))` |
| `org.teams.set(team.name, team)` | `team.name` is a plain use | `org.teams.set(team.name.clone(), team);` | a plain use | a plain use |

### 12.7 Program 7: a state machine

```canoa
// 07: an enum state machine with payloads that is replaced as a whole, `match`, `Result` with
// `try`, optional values with narrowing.

type Draft = { title: string, lines: string[] }

enum Doc {
  Empty,
  Editing(draft: Draft, dirty: bool),
  Saved(draft: Draft, revision: int),
  Failed(reason: string),
}

enum Event {
  Open(title: string),
  Type(line: string),
  Save,
  Fail(reason: string),
}

enum ParseError {
  Empty,
  Unknown(word: string),
}

fn parse(line: string): Result<Event, ParseError> {
  const text = line.trim()
  if (text.isEmpty) {
    return .Err(.Empty)
  }
  if (text.startsWith("open ")) {
    return .Ok(.Open(text.slice(5)))
  }
  if (text.startsWith("type ")) {
    return .Ok(.Type(text.slice(5)))
  }
  if (text == "save") {
    return .Ok(.Save)
  }
  if (text.startsWith("fail ")) {
    return .Ok(.Fail(text.slice(5)))
  }
  return .Err(.Unknown(text))
}

fn step(doc: Doc, event: Event): Doc {
  match (doc) {
    .Empty => {
      match (event) {
        .Open(title) => {
          return .Editing({ title: title, lines: [] }, false)
        }
        _ => {
          return doc
        }
      }
    }
    .Editing(draft, dirty) => {
      match (event) {
        .Type(line) => {
          let next = draft
          next.lines.push(line)
          return .Editing(next, true)
        }
        .Save => {
          return dirty ? .Saved(draft, 1) : doc
        }
        .Fail(reason) => {
          return .Failed(reason)
        }
        .Open(_) => {
          return doc
        }
      }
    }
    .Saved(draft, revision) => {
      match (event) {
        .Type(line) => {
          let next = draft
          next.lines.push(line)
          return .Editing(next, true)
        }
        .Save => {
          return .Saved(draft, revision + 1)
        }
        _ => {
          return doc
        }
      }
    }
    .Failed(_) => {
      return doc
    }
  }
}

fn run(script: string[]): Result<Doc, ParseError> {
  let doc = Doc.Empty
  for (const line of script) {
    const event = try parse(line)
    doc = step(doc, event)
  }
  return .Ok(doc)
}

fn title(doc: Doc): string? {
  return match (doc) {
    .Editing(draft, _) => draft.title,
    .Saved(draft, _) => draft.title,
    _ => null,
  }
}

fn describe(doc: Doc): string {
  const t = title(doc)
  if (t == null) {
    return "no title"
  }
  return `"${t}" (${t.count()})`
}

fn show(doc: Doc): string {
  return match (doc) {
    .Empty => "empty",
    .Editing(draft, dirty) => `editing ${draft.title}: ${draft.lines.join("|")}${dirty ? " *" : ""}`,
    .Saved(draft, revision) => `saved ${draft.title} r${revision}: ${draft.lines.join("|")}`,
    .Failed(reason) => `failed: ${reason}`,
  }
}

export fn main() {
  const ok = run(["open notes", "type hello", "type world", "save", "save", "type again"])
  match (ok) {
    .Ok(doc) => {
      print(describe(doc))
      print(show(doc))
    }
    .Err(_) => {
      print("error")
    }
  }

  const bad = run(["open x", "dance", "save"])
  match (bad) {
    .Ok(_) => {
      print("unexpected")
    }
    .Err(e) => {
      match (e) {
        .Empty => {
          print("empty line")
        }
        .Unknown(word) => {
          print(`unknown: ${word}`)
        }
      }
    }
  }
  const blank = run(["open x", "   "])
  print(blank is .Err ? "blank line rejected" : "unexpected")

  // An enum value is replaced as a whole. A const keeps the old value.
  let doc = Doc.Editing({ title: "a", lines: ["1"] }, false)
  const before = doc
  doc = step(doc, .Type("2"))
  doc = step(doc, .Save)
  print(show(before))
  print(show(doc))

  // Optional values with narrowing.
  let current: Draft? = null
  print(current == null ? "no draft" : current.title)
  current = { title: "b", lines: [] }
  if (current != null) {
    current.lines.push("x")
    const kept = current
    current.lines.push("y")
    print(`${kept.lines.length} ${current.lines.length}`)
  }
  print(describe(.Failed("disk")))
  print(describe(doc))
}
```

```text
"notes" (5)
editing notes: hello|world|again *
unknown: dance
blank line rejected
editing a: 1
saved a r1: 1|2
no draft
1 2
no title
"a" (1)
```

**As written.** `step` stores the whole `doc` on some paths only (`return doc`), so `doc` is read-only (C-1).

| Store | Mark | Why |
| --- | --- | --- |
| `const text = line.trim()` in `parse` | alias | a view of the read-only parameter `line` |
| `.Unknown(text)` | copy, `param-stored` | `text` is a view of `line` |
| `return doc` (four times) and the operand `doc` of `dirty ? .Saved(draft, 1) : doc` | copy, `param-stored`, with the take-over fix | the whole read-only parameter |
| `title` in `{ title: title, lines: [] }`; `line` in `next.lines.push(line)` (two arms); `reason` in `.Failed(reason)` | copy, `param-stored` | parts of the read-only parameter `event` |
| `let next = draft` (two arms); `draft` in `.Saved(draft, 1)` and in `.Saved(draft, revision + 1)` | copy, `param-stored` | parts of `doc` |
| `return .Editing(next, true)` | move | `next` is dead after |
| `const event = try parse(line)` in `run` | move | the payload of a temporary |
| `doc = step(doc, event)` in `run` | `doc` is a view; the result moves | `step` takes `doc` read-only |
| `return .Ok(doc)` | move | |
| `draft.title` in `title` (two arms) | copy, `param-stored` | a part of `doc` |
| `const before = doc` | copy, `changes-while-viewed` | `doc = step(...)` assigns `doc` while `before` lives |
| `const kept = current` | copy, `changes-while-viewed` | `current.lines.push("y")` changes `current` while `kept` lives |

Eighteen copies remain: one in `parse`, thirteen in `step`, two in `title`, `before` and `kept`.

The lab table marks the store `.Err(.Unknown(text))` MOVE. That row predates VAL4: `trim` gives a view, and a read-only parameter is a view, so `text` is a view of `line`, and the store copies with the reason `param-stored`. The table above is the expected result.

**With the take-over line.** The fix of section 11.3 gives this `step`; the rest of the program stays:

```canoa
fn step(doc: Doc, event: Event): Doc {
  const d = doc
  match (d) {
    .Empty => {
      match (event) {
        .Open(title) => {
          return .Editing({ title: title, lines: [] }, false)
        }
        _ => {
          return d
        }
      }
    }
    .Editing(draft, dirty) => {
      match (event) {
        .Type(line) => {
          let next = draft
          next.lines.push(line)
          return .Editing(next, true)
        }
        .Save => {
          return dirty ? .Saved(draft, 1) : d
        }
        .Fail(reason) => {
          return .Failed(reason)
        }
        .Open(_) => {
          return d
        }
      }
    }
    .Saved(draft, revision) => {
      match (event) {
        .Type(line) => {
          let next = draft
          next.lines.push(line)
          return .Editing(next, true)
        }
        .Save => {
          return .Saved(draft, revision + 1)
        }
        _ => {
          return d
        }
      }
    }
    .Failed(_) => {
      return d
    }
  }
}
```

| Store | Mark | Why |
| --- | --- | --- |
| `const d = doc` | alias | `doc` is owned now (stored on every path), and nothing changes it |
| `return d` (four times) and the operand `d` | move | `doc` is dead after |
| `let next = draft` (two arms), `draft` in `.Saved(...)` | move | `draft` is a view of `doc.V.draft`, and `doc` is dead after |
| `match (d)` | `consumed` | `doc` is not live after the `match`, and stores from bindings move (section 9.9) |
| `doc = step(doc, event)` in `run`; `doc = step(doc, .Type("2"))` and `doc = step(doc, .Save)` in `main` | move | `doc` is an owned argument and the assignment defines it again |
| `title`, `line` (two arms), `reason` | copy, `param-stored` | parts of `event`: unchanged |

Nine copies remain: one in `parse`, four in `step`, two in `title`, `before` and `kept`.

| Canoa | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `fn step(doc: Doc, event: Event): Doc`, as written | `function step(doc: Doc, event: Event): Doc` | `fn step(doc: &Doc, event: &Event) -> Doc` | `func step(_ doc: Doc, _ event: Event) -> Doc` | `fun step(doc: Doc, event: Event): Doc` |
| `return doc`, as written | `return cn_copy_Doc(doc)` | `return doc.clone();` | `return doc` | `return cn_copy_Doc(doc)` |
| `fn step(doc: Doc, event: Event): Doc`, with the take-over line | unchanged | `fn step(doc: Doc, event: &Event) -> Doc` | `func step(_ doc: consuming Doc, _ event: Event) -> Doc` | unchanged |
| `match (d)` with the take-over line | a `switch` on the kind | a `match`; the payload moves at `let next = draft` | `switch consume doc` with `var` bindings | a `when` |

After `switch consume doc` the name `doc` is gone in Swift, so Swift prints `return d` in the arm `.Editing(draft, dirty)` as `return .editing(draft: draft, dirty: dirty)`: the arm builds the value again from its bindings (section 9.9).

Lab measurements for one `Type` event on a draft of 10,000 lines: Rust takes 243.99 µs when the payload is copied and 0.05 µs when it moves; Swift takes 67.69 µs with a `consuming` parameter alone and 0.00 µs with `switch consume` (TEST4 bound: 1.1).

### 12.8 Program 8: a loop that changes its collection

```canoa
// 08: a loop that changes the array it iterates; a `match` on a value that the arm changes;
// a top-level `let` read while a called function changes it.

type Job = { id: int, retries: int }

enum Phase {
  Idle,
  Running(job: Job, step: int),
  Done(summary: string),
}

let queue: Job[] = []
let log: string[] = []
let processed = 0

fn enqueue(id: int) {
  queue.push({ id: id, retries: 0 })
}

fn note(text: string) {
  log.push(text)
}

fn grow(): int {
  enqueue(99)
  return queue.length
}

fn sizeThen(jobs: Job[], after: int): string {
  return `${jobs.length} then ${after}`
}

// The loop reads `queue`. The body calls `enqueue`, which changes `queue`.
fn drain(): int {
  let count = 0
  for (const job of queue) {
    count = count + 1
    if (job.id < 3) {
      enqueue(job.id + 10)
    }
  }
  processed = processed + count
  return count
}

fn phaseText(phase: Phase): string {
  return match (phase) {
    .Idle => "idle",
    .Running(job, step) => `running ${job.id} step ${step}`,
    .Done(summary) => `done: ${summary}`,
  }
}

export fn main() {
  // 1. a loop that changes the array it iterates
  let xs = [1, 2, 3]
  for (const x of xs) {
    if (x < 3) {
      xs.push(x * 10)
    }
  }
  print(xs.join(","))

  let jobs: Job[] = [{ id: 1, retries: 0 }, { id: 2, retries: 0 }]
  for (const job of jobs) {
    jobs[0].retries = jobs[0].retries + job.id
    jobs.push({ id: job.id + 100, retries: job.retries })
  }
  print(`${jobs.length} ${jobs[0].retries} ${jobs[2].id} ${jobs[3].id} ${jobs[2].retries}`)

  // 2. a match on a value that the arm changes
  let phase = Phase.Running({ id: 7, retries: 1 }, 1)
  match (phase) {
    .Running(job, step) => {
      phase = .Done(`job ${job.id}`)
      print(`${job.id} ${job.retries} ${step} -> ${phaseText(phase)}`)
    }
    _ => {
      print("not running")
    }
  }

  // 3. a top-level `let` read while a called function changes it
  enqueue(1)
  enqueue(2)
  enqueue(5)
  const before = queue
  const n = drain()
  print(`${before.length} ${n} ${queue.length} ${processed}`)

  const head = queue[0]
  note(`head ${head.id}`)
  print(`${head.id} ${log.length}`)

  print(sizeThen(queue, grow()))
  print(`${queue.length} ${queue[5].id}`)
}
```

```text
1,2,3,10,20
4 3 101 102 0
7 1 1 -> done: job 7
3 3 5 3
1 1
5 then 6
6 99
```

| Store | Mark | Why |
| --- | --- | --- |
| `log.push(text)` in `note` | move | `text` is owned and dead after |
| `for (const job of queue)` in `drain` | snapshot, `shared-across-call` | `enqueue` writes `queue` (rule 5 of section 9.7) |
| `for (const x of xs)` | snapshot, `changes-while-viewed` | the body pushes to `xs`, and `xs` is used after the loop |
| `for (const job of jobs)` | snapshot, `changes-while-viewed` | the body changes `jobs` |
| the binding `job` of `.Running(job, step)` | moved; the `match` is `consumed` | the arm assigns `phase`; `phase` is an owner local that is not live at the start of the arm |
| `const before = queue` | copy, `shared-across-call` | `drain()` writes `queue` while `before` lives |
| `const head = queue[0]` | alias | `note` writes only `log` |
| the argument `queue` of `sizeThen(queue, grow())` | copy before the call, `shared-across-call` | `grow` writes `queue` after the argument is evaluated |

Five copies remain.

The pass makes the four targets agree. When one mark of this table is left out, the native form of its line differs:

| Mark left out | With the pass | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- | --- |
| the snapshot in `drain` | `3 3 5 3` | `3 5 5 5`: the loop sees the new jobs | panic "already borrowed" | the same as with the pass: `for` iterates a copy | `ConcurrentModificationException` |
| the copy of `before` | `3 3 5 3` | `5 3 5 3` | panic "already borrowed" | the same as with the pass | `5 3 5 3` |
| the snapshot of `jobs` | `4 3 101 102 0` | the loop never ends | a borrow error | the same as with the pass | `ConcurrentModificationException` |
| the moved binding `job` | `7 1 1 -> done: job 7` | the same | a borrow error | the same | the same |
| the copy of `queue` before `sizeThen` | `5 then 6` | `6 then 6` | panic "already borrowed" | `5 then 6` | `6 then 6` |

| Canoa | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| `for (const job of queue)` | a copy of `queue` into a temporary, then the loop | a copy inside `QUEUE.with_borrow`, then the loop over the copy | `for job in queue` | a copy into a temporary, then the loop |
| `match (phase)` | `const job = phase.job` at the start of the arm | `match &phase`, then at the start of the arm, where `job` moves, the second destructuring `let Phase::Running(job, step) = phase else { unreachable!() };` (section 9.9, CD-ownership-20) | `switch consume phase` with `var job` | `val job = phase.job` at the start of the arm |
| `sizeThen(queue, grow())` | a copy of `queue` into a temporary before `grow()` | the same, inside `QUEUE.with_borrow` | `sizeThen(queue, grow())`: Swift reads the array value first | a copy into a temporary before `grow()` |

## 13. What must be tested

### 13.1 The seven points of TEST7

| Point of TEST7 | What it requires | How it applies here |
| --- | --- | --- |
| 1 | The `--ownership=off` build is the oracle. | Lowering writes a copy at every copy site (section 4.6), and the pass does not run. Every conformance case gives the same standard output and the same end with the pass and without it. |
| 2 | `rustc` accepts the Rust output with `-D warnings` and no `unsafe`. | Every Rust output of every case compiles. A borrow error in Rust output is a bug of the pass, not of the program. |
| 3 | The alias probe of TypeScript and Kotlin. | Section 13.3. |
| 4 | A Rust panic "already borrowed" and a Swift exclusivity failure are bugs of the pass. | Every case with a shared variable, a lambda value or a task runs on four targets; compiling it is not enough. |
| 5 | Random programs compare the `--ownership=off` build with the normal build. | Section 13.3. |
| 6 | Golden copy counts with reasons. | The file `copies.txt` of section 11.4, in every case. |
| 7 | The eight programs and the 32 counter-examples of the lab are cases: a program with an error of VAL13 is a check case, and the others are run cases. | Section 13.5. |

### 13.2 The two differential modes

Every conformance case is built three times: normally, with `--ownership=off`, and with `--facts=conservative` (TEST1). The three builds must give the same output on every target (G11, ROAD rule 4). No other mode exists for the pass.

- `--ownership=off` checks the marks: every mark that the pass sets (`move`, `alias`, `view`, `in-place`, `consume`, `consuming`, `moved`, `consumed`, `borrowing`, `stack-cell`, `frozen` and the others of section 9.2) against its plain value.
- `--facts=conservative` checks that no fact changes a meaning: the parameter modes, "only called", the effects, `unknown`, the copy functions and `recursive` take the values of section 7.5.

### 13.3 The alias probe and random programs

**The alias probe** (TEST7, point 3). Lowering writes the probe after the pass (`LowerOptions::probe`; `../toolchain/ir.md`, section 10.1, CD-ir-37): after each statement of a function, one line for each local binding that is live after the statement (binding liveness, section 9.6) and whose type has a text (STR7). When the pass is off, lowering computes the liveness for the probe alone, so both builds probe the same bindings. A point leaves out a binding when the code stores a part of its value and no later code reads that part (`parts(r)`, section 9.6, on the plain IR), because the part can belong to its new owner. The TypeScript and Kotlin printers have no probe option: they print the probe that lowering wrote. The line holds the function, the position of the statement, the name of the binding and its text, and it goes to standard error. The runner builds each case with the probe on TypeScript and Kotlin two times, with the pass and with `--ownership=off`, and the two streams must be equal (TEST7, point 3). A wrong move, alias or view then shows as a difference, also when the output of the program does not show it.

**Random programs** (TEST7, point 5). A generator writes programs from the forms of sections 4 to 9: records, enums with payloads, arrays, maps, sets, `&` parameters, lambdas of both classes, loops, `match`, module state, `spawn` and `await`. Each program ends with a `print` of the text of each of its bindings that has a text. CI runs a fixed list of seeds on each change and compares the normal build with the `--ownership=off` build on four targets; a seed that finds a difference joins the fixed list. `../toolchain/testing.md` gives the generator. (CD-ownership-32)

### 13.4 Unit tests and budgets

- **The pass.** Each step of section 9.3 has unit tests on IR: the input IR and the facts, and the expected marks. One test exists for each row of the tables of sections 9.5, 9.6, 9.9, 9.10 and 9.13, and for each rule of `mayChange` (section 9.7).
- **The solver.** One test for each form of condition (section 7.2), for a component with a cycle, and for each declared fact (section 7.3). One test passes an only-called parameter on: `fn each(f: (x: int) => void) { xs.forEach(f) }` is known, and the call `each((x) => { total += x })` changes `total` and nothing else (MOD7).
- **The printers.** Each copy mark prints as a copy of its target: `cn_copy_<T>` in TypeScript and Kotlin (the hidden parameter `cn_p<i>_copy` for a type parameter), `.clone()` in Rust, a plain expression in Swift. Each mapping of an `&` argument of section 9.12 has a test.
- **The speed forms** (ROAD, rule 4). The chain node and the consuming form each have a unit test against their plain form (STD1). A `frozen` capture has one against a copied capture, and a `toString` that moves has one against a copy.
- **The order of evaluation.** Each row of the table of section 5.2 is a conformance case (VAL12, point 6).
- **Budgets** (TEST4). The facts step runs inside 10 ms on the generated project of 100,000 lines. The pass keeps the linear-time contract on the four hard inputs: the time grows at most as the size (TEST4). The benchmarks of the reducer forms, `recount`, the state machine (section 12), the derived list and the tree walk (`../toolchain/testing.md`, section 12.1) are gates of M2.

### 13.5 Conformance and check cases

**The eight programs** of section 12 are run cases in `run/ownership/<name>/`, where `<name>` is the name of the lab file without its extension (`run/ownership/01-record-copy/main.cn`), each with `expected.txt` and `copies.txt`. The `copies.txt` of each lab case is the output of `canoa check --copies`, reviewed against the tables of section 12. It is never copied from the lab tables.

**The counter-examples** (TEST7, point 7). The lab has 26 counter-examples in its first part and 6 in its second part (P2-C1 to P2-C6). All 32 are cases. A program with an error of VAL13 is a check case (TEST2). There are three: C09b (X1) in `tests/check/ownership-c09b.cn`, C16b (X4) in `tests/check/ownership-c16b.cn`, and the call `swap2(&grid[0].count, &grid[1].total)` of P2-C1, with its X1 mark, in `tests/check/ownership-p2-c1.cn`. The others are run cases of `tests/conformance/` (TEST1) in `run/ownership/<id>/`, where `<id>` is the name of the table in lower case (`run/ownership/c05a/`, `run/ownership/p2-c1/`), each with `main.cn`, `expected.txt` and `copies.txt`. `run/ownership/p2-c1/` holds the program of P2-C1 without that call. Its `expected.txt` comes from a run of the case that agrees with the `--ownership=off` build (TEST7, point 1), not from the lab output, because the lab ran the call.

| Case | Shape | Rule |
| --- | --- | --- |
| C01 | `const b = a; let c = a; c.n = 99; print(b.n)` | a use of `b` is a use of `a`, so `let c = a` copies (sections 9.6, 9.10) |
| C02 | `for (const t of todos) { out.push(t) }` | a store from a view is a store from `todos[*]`: copy (9.10) |
| C03 | `for (const i of 0..<3) { out.push(a) }` | `a` is live at the back edge: copy (9.6) |
| C04 | `sumAfter(list, () => { list.push(100) })` | the read-only argument is copied before the call (9.11) |
| C05a | `both(() => { n = n + 1 }, () => n)` | a stack cell (9.4, point 5) |
| C05b | `each(xs, (x) => { total = total + x })` | `impl FnMut` (9.13) |
| C06 | `fn greeter(user: User) { return () => user.name }` | a capture by a lambda value stores `user`: owned (7.2) |
| C07 | `fn keep(t: Todo) { saved.push(t) }` and `each(todos, keep)` | an adapter copies (9.11, point 5) |
| C08 | `let next = draft` in an arm of `match (doc)`, and `const before = doc` | payloads move; `before` copies (9.9, 9.10) |
| C09a | `addLen(&todos[0], todos.length)` | legal: values first (8.1, VAL12) |
| C09b | `exchange(&xs[0], &xs[2])` | check case: X1 (8.2) |
| C09c | `bumpTwice(&counter)`, where `bumpTwice` writes `counter` by name | copy in, copy out, and W1 (9.12, 10.1); `counter` is an `int`, so `copies.txt` has no entry for the call (11.1) |
| C10 | `fn pair<T>(x: T): T[] { return [x, x] }` | the copy function of `T` (3.3) |
| C11a | `const xs = load(); return xs[0]` | an element does not move: copy, `cannot-move` (9.10) |
| C11c | `fn take(&s: State): Item[] { const items = s.items; s.items = []; return items }` | nothing moves out of an `&` root: copy (4.8) |
| C12 | `[1, 2, 3].forEach((x) => { out.push(a) })` | a use in a lambda body is never a last use (9.6) |
| C13 | a recursive function that passes its parameter to itself | the least fixpoint: read-only, no copy (7.4) |
| C14a | the loop of `drain` in program 8 | a snapshot (9.8) |
| C14b | `fn each(f: (j: Job) => void) { for (const job of queue) { f(job) } }`, where `f` calls `enqueue` | a call of a function value is a wild point (6.2, 9.7) |
| C15 | `fn bumpThenTrap(&n: int) { n = n + 1; trap("boom") }` on a top-level `let`, in a task | the case prints no value of `n` (9.12, point 4; G10, point 5); `unsupported` on Swift (ERR3, point 5) |
| C16a | `const s = sessions.get(id)!; await pause(); return s.user` | a view of a shared variable never lives across `await` (6.4) |
| C16b | `spawn bump(&count)` | check case: X4 (8.5) |
| C18 | `bump(&state.total, state.items.length)`, `swapParts(&p.x, &p.y)`, `recount` | paths that do not overlap: no copy and no error (4.3) |
| C19 | `const first = todos[0]; todos[i].done = true; print(first.done)` | an index matches every index: copy (4.3) |
| C20 | `const snapshot = user; visit(); print(snapshot.visits)` | a cell across a wild point: copy (9.7) |
| C21 | `let s = try load(); s.items.push(2)`, where `load` returns a top-level value | `load` copies at its `return`; the payload of the result moves (9.10) |
| P2-C1 | views and `&` arguments through `grid[0]` and `grid[1]` | the cut (VAL4): the two elements overlap, so the views copy, and the two `&` arguments of `swap2(&grid[0].count, &grid[1].total)` are X1, a check case (4.3) |
| P2-C2 | `onTick(() => { scores.push(4) })`, `const before = scores`, `runTicks()` with `extern fn`s | an `extern fn` is `unknown`: copy (7.3) |
| P2-C3 | `describe(&counter)`, where `describe` reads a top-level `const` whose initializer reads `counter` | the initializer adds its effects (6.3), so `counter` is in `reads(describe)`: copy in, copy out, and W1 (9.12, 10.1, point 1); no entry in `copies.txt`, because `counter` is an `int` (11.1; lead decisions L15 and L16) |
| P2-C4 | `for (...) { n = n + 1; fs.push(() => n) }` | a change at a node that the lambda node reaches makes a cell: four targets print `3` (VAL1) |
| P2-C5 | `bumpBox(&box)`, where `bumpBox` writes the top-level record `box` by name | a real copy in, copy out on four targets: all print `2` (9.12) |
| P2-C6 | `const first = makeList().first()!` and `makeList()[1]` | a projection of a temporary is a temporary (4.1, 7.7) |

**A foreign getter** (the gate of M5; FFI5a, point 11). One run case for TypeScript only, because foreign values exist only for `ts:` imports (FFI5a, point 10): a library getter calls a Canoa lambda that changes a top-level `let` while a view of that `let` is live. The read of the member is a wild point (section 6.2, point 4), so the view copies with the reason `shared-across-call` (section 9.7, rule 4). The case prints what the `--ownership=off` build prints.

**A lambda that reaches the variable** (VAL6). One run case: `apply(&total, (x) => { addToTotal(x) })`, where `apply` changes its `&` parameter, passes its only-called `f` to `forEach`, and changes the parameter again, and `addToTotal` writes the top-level `let` `total`. The mark is `copy-in-out` with W1 (section 9.12, point 2; section 10.1, point 4), and four targets print `2`.

**The `&self` receiver of a prelude method** (VAL6). One run case for the `&self` receiver of a prelude method with a direct lambda. Its `main.cn` holds `let xs = [30, 10, 20]`, `fn peek(): int { return xs[0] }`, `fn sortWith(f: (v: int) => int) { xs.sortBy((v) => f(v)) }`, and in `main`: `xs.sortBy((v) => (v - peek()) * (v - peek()))`, `print(xs.join(","))`, `xs = [30, 10, 20]`, `sortWith((v) => (v - peek()) * (v - peek()))`, `print(xs.join(","))`.

- Both `sortBy` calls get `copy-in-out`, and `copies.txt` holds two entries with the reason `copy-in-out`.
- Four targets print `30,20,10` two times (VAL6).
- In place, Rust panics and Swift stops with an exclusivity conflict. TEST7, point 4 counts that as a bug of the pass.
- The first call gives W1 by section 10.1, point 4: the lambda calls `peek`, which reads `xs`.
- The second call gives no W1, because its copy comes only from the wild point `f(v)` (VAL6; section 10.1).

**The cases of the newer rules.** These run cases of `tests/conformance/` live in `run/ownership/<name>/`, each with `main.cn`, `expected.txt` and `copies.txt`. Each runs on four targets (TEST7, point 4), and rustc compiles each Rust output (TEST7, point 2).

| Case | Shape | Rule |
| --- | --- | --- |
| `spawn-lambda` | `let total = 0`, then `const t = spawn each([1, 2, 3], (x) => { total += x })`, `await t` and `print(total)`, where the `async fn each` only calls its parameter | a lambda value written as an argument of the call of a `spawn` is keeping: the task stores it, and `total` is a cell (9.4, point 3; VAL7); four targets print `6` |
| `spawn-kept-param` | the `async fn g` calls its parameter `k` with 1 and does nothing else with it; `fn f` takes a parameter `k` of function type and returns `spawn g(k)`; `main` runs `let n = 0`, then `const t = f((x) => { n += x })`, `await t` and `print(n)` | the task stores `k`, so `k` of `f` is kept (7.2; VAL5): Rust stores an `Rc<dyn Fn>` in the task, and `n` is a cell; four targets print `1`. With `k` only called, rustc rejected the task (E0310) |
| `await-twice` | `const t = spawn load()`, `let a = await t`, `const b = await t`, `a.items.push(4)`, `print(b.items.length)`, where the `async fn load` returns a record whose field `items` holds three elements | each `await t` stores the result that the task holds: `copy(cannot-move)`, "a task can be awaited again" (9.14; VAL4); four targets print `3`, and `copies.txt` holds two copies |
| `frozen-module-state` | the top-level `let` `settings` has the field `theme`, a record with the `int` field `level`, first 1; `fn mk(): () => int { const t = settings.theme; return () => t.level }`; `main` runs `const f = mk()`, then `settings.theme.level = 2` and `print(f())` | the root of the captured place is a top-level `let`, not an owner local, so the capture is not `frozen` (9.13; VAL7); four targets print `1`, and `copies.txt` holds one copy, `capture`. A frozen capture would print `2` in TypeScript and Kotlin |
| `frozen-ref-loop` | `xs[0].inner.v` is first 1; the body of `for (&x of xs)` binds `const t = x.inner` and pushes `() => t.v` into a `let` array of functions; after the loop, `xs[0].inner.v = 9`, and a call of the stored lambda prints | the root of the captured place is the variable of `for (&x of ...)`, so the capture is `copied(capture)`, not `frozen` (9.13; VAL7); four targets print the old value `1`. A frozen capture would print `9` in TypeScript and Kotlin |
| `fn-value-view` | `const inc = (x: int) => x + 1`, then `print(apply(inc, 1))` and `print(apply(make(), 2))`, where `apply` only calls its parameter and `make` returns a lambda | a function value at an only-called parameter is a read-only argument: `inc` is a `view`, and the temporary gets no mark; Rust passes `&*inc` and `&*make()` (9.11, point 5; VAL7). Without `&*`, rustc rejects the call (E0277) |
| `fn-value-twice` | `fn h(f: (x: int) => int): int { return twice(f, f) }`, where `twice` only calls its two parameters | one part of the call holds `f` and another part names it, so `f` is kept (7.2; VAL5); with `&mut f` in both parts, rustc rejects the call (E0499); four targets print the same |
| `fn-value-calls` | `fn h(f: (x: int) => int): int { return add(f(1), f(2)) }` | each call of `f` ends before the next part, so the call keeps nothing: `f` stays only called, and Rust keeps it an own `impl FnMut` parameter (7.2; VAL7); four targets print the same |
| `pattern-paths` | `let state: State = { items: [1, 2, 3], meta: { n: 1 } }`, then `const { items, meta } = state`, `state.items.push(4)`, `print(items.length)` and `print(meta.n)` | the names are candidates with the places `state.items` and `state.meta` (4.1, pattern paths; 9.8); the push changes `state.items` while `items` lives, so `items` copies, `changes-while-viewed`; `meta` stays a view; four targets print `3` and `1`, and `copies.txt` holds one copy |
| `optional-chain` | `let cur: Doc? = { meta: { n: 1 } }`, then `let m = cur?.meta`, `m!.n = 5` and `print(cur!.meta.n)` | `cur?.meta` is a conditional with the result operands `null` and `cur!.meta`, each a store of its own (4.1; 4.5, point 10); `cur!.meta` is used later: copy, `used-later`; four targets print `1` |
| `conditional-view` | `type User = { nick: string? }`; `const user: User = { nick: null }`, then `const label = user.nick ?? "anon"`, `print(label)`, `let names: string[] = []`, `names.push(label)` and `print(names[0])` | `label` is a view whose place is the place set of `user.nick!`, because it may name the literal (9.8): `print(label)` reads it with no copy, and the push copies it, `cannot-move`, and does not move `user.nick!` (4.8, 9.10); four targets print `anon` two times, and `copies.txt` holds one copy |
| `state-alias` | `queue` and `log` are top-level `let`s, and `note` writes only `log`; `const head = queue[0]` lives across `note(...)`, then `queue.push(...)` follows; `const tags = first.tags`, with `first` an alias of `queue[0]`, then `grow()`; `const second = queue[1]`, whose last use stands in an `if` that calls `grow()` after it; `const job = queue[i]` in a loop body that writes `queue[i].id` after it; `match (third.kind)` with an arm that calls `grow()` | an alias of module state holds a Rust guard to the end of the statement of its last use (9.8; `../targets/rust.md`, section 7.5, rule 6): `head`, `first`, `tags` and `job` alias; `second` and the subject of the `match` copy, `shared-across-call`; four targets print the same lines, Rust never panics "already borrowed", and `copies.txt` holds two copies |

A `run` case compares the output, the end and `copies.txt`, and `copies.txt` holds no warning (section 11.4). So each W1 that this section names for a run case (C09c, P2-C3, the `apply` case and the `sortBy` case) is also a `check` case. That case holds the same program, with a `//~ W1` mark on the line of the call (TEST2). In the `sortBy` case the line in `sortWith` has no mark, so that case also shows that no W1 fires there.

**Check cases.** One `check` case for each error of section 8 and for each form of X4 and X6 (ROAD, gate of M3), with a TEST2 mark on the line. One X2 case has the name only in a lambda inside the lambda argument: `apply(&total, (x) => { [x].forEach((y) => { print(total.n) }) })    //~ X2`. The case also holds `type Acc = { n: int }`, the top-level `let total: Acc = { n: 0 }` and `fn apply(&acc: Acc, f: (x: int) => void) { acc.n += 1; f(10); acc.n += 1 }` (section 8.3). One case marks each warning and hint of section 10 (`//~ W1`, `//~ W2`, `//~ W3`). One case holds the rule of TEST2 for G11: a callee that starts to store its callback creates no error in a caller (VAL13).

## 14. The plain form first: a staged plan

The pass exists only for speed. ROAD rule 4 and A1 say how it lands: the plain form first, with its conformance cases, and then each fast form behind its benchmark. The stages below are that order for this chapter. (CD-ownership-34)

Four rules hold for every stage:

1. A stage lands on four targets at once, with its cases (ROAD, rule 1).
2. After a stage, every conformance case gives the same output as before it, and the same output under `--ownership=off` and `--facts=conservative` (section 13.2).
3. Only the marks change, and with them the list of `canoa check --copies` from S3 on. The golden files change with the list, and S7 reviews them all.
4. A stage that misses its gate goes back to the stage before it, which is always correct.

Lab L6 runs first, as the first task of M2. It can change the rule "every path" of C-1 one time, in writing (ROAD).

| Stage | What lands | Sections | Gate |
| --- | --- | --- | --- |
| S0 | The plain form: a copy at every copy site, copy in, copy out for every `&` of a shared root, every lambda value keeping, no consuming form, every chain node as one call for each combinator. The facts are conservative. The errors of step 3 land with the checker. | 4.6, 7.5, 8 | Every case of M2 passes on four targets; `rustc` accepts the output with `-D warnings`; no case stops with "already borrowed" or an exclusivity failure (TEST7, points 2 and 4). |
| S1 | The facts step: the local facts and the solver. `--facts=conservative` becomes a differential mode of CI. | 7 | The facts step inside 10 ms on the project of TEST4, and on the input of E7 (section 7.6). |
| S2 | Liveness and moves: binding liveness, parts, `decideStore`, owned arguments, the reasons `used-later`, `cannot-move` and `param-stored`. | 9.5, 9.6, 9.10, 9.11 | The alias probe (section 13.3) on every case. |
| S3 | Views: stability, `const` aliases, read-only arguments and operand views, loops (view, consume, snapshot), pattern bindings and `consumed`. From this stage on, the pass decides every copy site and gives each copy its reason, so `canoa check --copies` and the take-over fix land here. | 9.7 to 9.9, 9.11, 11 | The cases of shared variables, lambdas and tasks run on four targets (TEST7, point 4). |
| S4 | `&` arguments of shared roots: `in-place` when the callee cannot reach the variable, and W1. | 9.12, 10.1 | C09c and P2-C5. |
| S5 | Closures: borrowing lambda values from the fact "only called", stack cells, `moved` and `frozen` captures. | 9.4, 9.13 | C05a, C05b, C06, C12, P2-C4. |
| S6 | The prelude speed forms: consuming forms, chain nodes, the move of `toString`. Each has a unit test against its plain form. | 7.7 | The benchmarks of the reducer forms, `recount`, the state machine and the derived list inside their budgets (TEST4). |
| S7 | W2, W3 and the lint `filter-length`; a reviewed `copies.txt` for every case. | 10, 11.4 | The gate of M2 (ROAD). |

The marks of four stores of program 3 show the order. The output stays the same at every stage.

| Stage | `b` in `b = reduce(b, action)` | `action` in the same call | `history.push(c)` | the loop of `recount` |
| --- | --- | --- | --- | --- |
| S0 | copied before the call: `state` is read-only under the conservative facts | copied before the call | copy | snapshot |
| S1 | copy: `state` is owned | copied before the call | copy | snapshot |
| S2 | move | copied before the call | copy, `used-later` | snapshot |
| S3 to S7 | move | view | copy, `used-later` | view |

## 15. Parts after 0.1

**[next]** (VAL5, VAL9, VAL11, TOOL7):

- immutable record types (C-10): a value of such a type is never changed in place, so a copy of it is free on four targets;
- wider views (C-9): results of user functions that are views of a parameter or of module state, and selection views (`filter`, `slice`, `keys`, `values` bound to a name and only read);
- a second, owning entry of a function for callers that can move (lab L6);
- more than one isolate (ASY4), with the rules for a value that crosses isolates.

**[later]** (VAL11), each behind a benchmark:

- `take(&place)`;
- persistent collections in `std`;
- `Rc<str>` strings and a borrowed record type in Rust;
- a view through an index whose element is known to be the same;
- a loop over the first length in place of a copy when the body only appends;
- a `final class` for an immutable record in Swift;
- a form by which an `extern fn` declares that it touches no shared state.

## 16. Chapter decisions

| Decision | Rule | Section |
| --- | --- | --- |
| CD-ownership-1 | Now VAL3: a function value, a `Task<T>`, a value of a foreign type and a foreign value are handles, and a store keeps the handle. `Error` and `Range` are shared heap types; an opaque `std` type that VAL3 does not name is not shared. | 3.1 |
| CD-ownership-2 | A store of a plain value gets no mark. | 3.1 |
| CD-ownership-3 | A store of a handle that is not a move is a `share`: not a copy, no reason, not listed; Rust prints `Rc::clone` for a function value. | 3.1 |
| CD-ownership-4 | The start of the range of a view is a copy site, besides the stores of VAL3. | 4.6 |
| CD-ownership-5 | Now TGT7: the rows of `op=`, of the checks of the place of `a[i] = v` and of the checks of the place of an `&` argument are rows of TGT7; a spread has no row, because lowering writes it as reads of its fields. | 5.2 |
| CD-ownership-6 | Now VAL8: a use of a top-level `let` whose initializer is not constant is a hidden call, and it adds the effects of the initializer. | 6.3 |
| CD-ownership-7 | Lowering marks a statement that reads and writes one shared variable with `split`; `legalize` reads into temporaries before the write on Rust. | 6.5 |
| CD-ownership-8 | The conservative value of each fact. | 7.1 |
| CD-ownership-9 | The source of a store is the whole parameter only when it is the name of the parameter itself. | 7.2 |
| CD-ownership-10 | "Every path" is computed on the graph without back edges; a path that traps or ends in `never` does not count; the edge of `try` counts. | 7.2 |
| CD-ownership-11 | `copy(T)` comes from the copy sites of a type that holds `T` whose source is not a temporary, from the `&` accesses of a shared root of such a type, from the uses of a generic function as a value with such a type argument, and from the calls that bind a type parameter to a type that holds `T`. | 7.2 |
| CD-ownership-12 | A function of another build unit without recorded facts gets the conservative facts. | 7.3 |
| CD-ownership-13 | The members of a component are ordered by their position in the source. | 7.4 |
| CD-ownership-14 | The solver records one witness for each top-level `let` in `reads` or `writes`; inside a component a witness call goes to a member at a lower level of a breadth-first walk, so each chain ends at a node that names the `let`; W1 prints the chain as labels with file and span. | 7.4, 10.1 |
| CD-ownership-15 | The callback of `reduce` gets its accumulator as an owner. | 7.7 |
| CD-ownership-16 | Now VAL13: X5 covers `&self` and the variable of `for (&x of ...)`. | 8.6 |
| CD-ownership-17 | Now VAL4: an assignment to a place below `p` writes into the storage of `p`, so it is a use of `p`, and a move of `p` cannot come before it. | 9.6 |
| CD-ownership-18 | Now VAL4: a use inside a loop of a variable declared outside the loop is a last use when no path from the use reaches a use of the variable before an assignment of the whole variable. | 9.6 |
| CD-ownership-19 | `for (const x of v)` consumes an owner local `v` that is not live after the node of the collection and that the body does not use. | 9.8 |
| CD-ownership-20 | The mark `consumed` on a `match`: Swift prints `switch consume` with `var` bindings and builds a use of the old value again from the bindings; Rust destructures a second time at the moving store. | 9.9 |
| CD-ownership-21 | Replaced by VAL9: a copy from a source that cannot move has the reason `cannot-move`. | 9.10 |
| CD-ownership-22 | Now VAL4 and VAL7: an owner local that is dead after the lambda node moves into the capture. | 9.13 |
| CD-ownership-23 | The lint of step 5 is named `filter-length`. The names W1, W2 and W3 come from VAL13. | 10 |
| CD-ownership-24 | Now VAL6 and VAL13: W1 fires only when the compiler sees a use by name: in the effects of the callee or of a named function passed to it, in the body of a lambda bound in the same function, or in the effects of a declared function that a lambda passed to the call calls. | 10.1 |
| CD-ownership-25 | Now VAL9: W2 covers a copy in the body of a loop, in the condition of a `while` and in the body of a direct lambda of an array, map or set method; not in a direct lambda of `Result.map` or `Result.mapErr`. | 10.2 |
| CD-ownership-26 | W3 fires at the first change of a `let` made from a place, when the `let` is read later and the root of the place is used later or is a top-level `let`. | 10.3 |
| CD-ownership-27 | The output of `canoa check --copies`: one entry for each copy mark, its fields, its order, the summary line, and the JSON form as `copy` and `summary` messages of TOOL5. | 11.1 |
| CD-ownership-28 | The codes of the ten reasons of VAL9. | 11.2 |
| CD-ownership-29 | The take-over fix inserts `const d = p`, names the binding with the first letter of the parameter, renames the uses in the body and its lambdas, and does not apply to a `public` function. | 11.3 |
| CD-ownership-30 | The golden file `copies.txt` holds the first line of each entry and the summary line. | 11.4 |
| CD-ownership-31 | Now TEST7, point 3: lowering writes the alias probe after the pass, and the probe streams of the normal build and of the `--ownership=off` build on TypeScript and Kotlin must be equal. | 13.3 |
| CD-ownership-32 | Random programs run from a fixed list of seeds in CI; a seed that finds a difference joins the list. | 13.3 |
| CD-ownership-33 | Now TEST7, point 7: the cases are the eight programs and the 32 counter-examples; C09b, C16b and the call `swap2(&grid[0].count, &grid[1].total)` of P2-C1 are check cases; the run cases are in `run/ownership/<name>/`. | 13.5 |
| CD-ownership-34 | The pass lands in the stages S0 to S7, the plain form first. | 14 |
| CD-ownership-35 | A pattern binding has the path `s(b)` inside its matched value; a `const`, `let`, `for` or parameter pattern is one binding for each name with that path; an alternative takes the common prefix. | 4.1 |
| CD-ownership-36 | Now VAL4: `await` of a task value and `Task.all` store the result of the task; that source never moves: `copy(cannot-move)` for a type that is not plain and not a handle, a `string` included. | 4.5, 9.14 |
| CD-ownership-37 | Now VAL4 and VAL7: a read-only argument, a read-only receiver or the callee of a function value of a handle type is a `view` or a `share` before the call; a function value at a parameter that is only called is a read-only argument, and at a kept parameter it is a store. | 9.11 |
| CD-ownership-38 | A prelude call or chain node that is not consuming stores the receiver parts that it puts into its result: one copy mark, `param-stored`, `cannot-move` or `used-later`; its callbacks get views; a receiver copied before the call makes the call consuming. | 7.7 |
| CD-ownership-39 | Now VAL9: a copied capture whose root is a read-only parameter has the reason `param-stored`, and the take-over fix when it is the whole parameter stored on some paths. | 9.13 |
| CD-ownership-40 | The dead-change error and the no-cycle error have the names `dead-change` and `shared-variable-type` in the code table. | 8.1 |
| CD-ownership-41 | A place set never moves. A copy of it, a copied capture included, has `param-stored`, with no take-over fix, when some place of the set has a read-only parameter as its root; the copy of a view of it that is not stable has the reason of section 9.7 for its first place that is not stable; every other copy of it, except a capture, has `cannot-move`. A capture of it is frozen only when the test holds for each place. | 4.8, 9.7, 9.10, 9.13 |
| CD-ownership-42 | The range of a `const` alias of a place whose root is a top-level `let`, and of a view of a place that starts at such an alias, runs to the end of the statement of its block that holds its last use; Rust ends the guard of the alias there (rust.md, CD-rust-25). The owner adopted alternative (a) of conflict C12 on 2026-12-21. | 6.5, 9.8 |
| CD-ownership-43 | An assignment to the whole variable (`x = e`, `x += 1`, `x++`) gives no W3, because it means the same in TypeScript. | 10.3 |
| CD-ownership-44 | A loop over a map or a set that nothing changes, moves or can reach before the loop ends reads the entries in place; any other loop walks a list of them. A call of `keys()`, `values()` or `entries()` in the head is the same loop. | 9.8 |
| CD-ownership-45 | W2 and `filter-length` are given for the files of the root package only; a build of the dependency itself gives them. | 10 |
| CD-ownership-46 | A view of a text or a list that goes to a read-only parameter of a type parameter, and a value that becomes a new optional there, is a copy with the reason `boundary` on Rust only. | 9.14 |
| CD-ownership-47 | A use of a lazy cell, or an access that may trap, stays where a temporary was when the program can see that the pass moves it to a later point: past a read of what the initializer changes, past the start of an `&` access, or past the first use of another binding. | 6.3 |
| CD-ownership-48 | Copy in, copy out of a place below a payload field takes the whole enum value, because the code that runs can give the variable another variant. | 9.12 |
| CD-ownership-49 | A view and a write of two parts below one `!`, in one payload or behind one view copy nothing: Rust borrows each part with a pattern. Only a part in a `Box` below a `!` or a payload is a copy, on Rust only. | 9.8 |
