# B-01 · The next value and interop features

**Status.** Proposal, not scheduled. It changes no decision and nothing in 0.1. [README.md](README.md) explains the marks of the samples.

This note holds three independent proposals, in the order of the list [next] of [ROAD](../decisions/ROAD-scope-and-order.md). Each one can be adopted or rejected alone.

| Proposal | ROAD [next] | Decision | Recommendation |
| --- | --- | --- | --- |
| [A. Foreign types in signatures](#a-foreign-types-in-signatures) | 1 | [FFI5b](../decisions/FFI-interop.md), [O5](../decisions/O-open-questions.md) | **Adopt.** An imported TypeScript name may stand as a type in a signature that is not `public`. Only `tsc` knows what it means. |
| [B. Immutable records](#b-immutable-records) | 2 | [VAL11](../decisions/VAL-values.md), [O6](../decisions/O-open-questions.md) | **Adopt first by value.** `readonly type Item = { ... }`. A copy of such a value is a share. |
| [C. Interfaces](#c-interfaces) | 3 | [TYP7, TYP13](../decisions/TYP-types.md) | **Adopt in two steps.** First `interface` as a constraint, compiled as TYP13 says. Interface values come later, and only with evidence that programs need them. |

**Where each item of the card is answered**

| Item of the card | Section |
| --- | --- |
| History workload | [B.1](#b1-the-problem), [B.7](#b7-test-cases-and-graduation-criteria) |
| ABI compatibility | A.2 rule 3, [B.4](#b4-abi-and-the-four-targets), C.2 rule 7 |
| Copy counts | [B.3](#b3-copy-counts) |
| Swift constraints | [B.4](#b4-abi-and-the-four-targets), [C.4](#c4-swift-constraints) |
| TypeScript user examples | A.1, B.2, C.1 |
| Alternatives, one invalid example, four-target cases, graduation criteria | in each of A, B and C |
| No change to 0.1 | [Compatibility with 0.1](#compatibility-with-01) |

## A. Foreign types in signatures

### A.1 The problem

In 0.1 a name from a `ts:` import is a value, and no type expression names it (FFI5a, point 9). A TypeScript developer writes `function label(link: URL)`. The same line in Canoa is the error "`URL` is a TypeScript type; declare an `extern type` for it.":

<!-- sample: today error CN4205 -->
```canoa
import { URL } from "ts:global"

fn label(link: URL): string {
  return link.host
}
```

The way out is an `extern type`. Its value is opaque (TYP12), so each member that the function reads needs an `extern fn` too:

<!-- sample: today run ts -->
```canoa
import { URL } from "ts:global"

extern type Link { ts`URL` }

extern fn hostOf(link: Link): string { ts`link.host` }
extern fn pathOf(link: Link): string { ts`link.pathname` }

fn parse(text: string): Link {
  return new URL(text)
}

fn label(link: Link): string {
  return `${hostOf(link)}${pathOf(link)}`
}

export fn main() {
  print(label(parse("https://example.com/docs")))
}
```

```text
example.com/docs
```

So a developer who moves two lines of DOM code into a function must leave the typed world and write raw text. The CRM shows the same cost: `canoa-specs/canoa-crm/app/client.cn`, lines 9 and 10, declares `View` and `Label`, and 23 signatures name `View`.

### A.2 The proposed form

<!-- sample: proposed -->
```canoa-proposed
import { URL } from "ts:global"

fn parse(text: string): URL {
  return new URL(text)
}

fn label(link: URL): string {
  const host: string = link.host
  const path: string = link.pathname
  return `${host}${path}`
}
```

The `main` of A.1 does not change. Rules:

1. **Place.** A name of a `ts:` import may stand as a type in the parameters and the result of a function, in a written type of a binding, and in a function type. The first version has no type arguments (`Signal<Todo>`) and no field of a record: a record with a handle inside is not data, and `extern type` already covers it.
2. **Meaning.** The value stays a foreign value. Every operation of FFI5a works on it, and none needs a type of Canoa. An argument for a parameter `link: URL` is a conversion position, so an `any` is still an error (FFI5a, point 4). There is no copy: a second binding names the same object.
3. **Visibility.** The type is legal in a private and in an `export` signature. A `public` signature stays closed (FFI9), so no file of `.canoa/api/` changes and the native API of a package does not follow a TypeScript library. The declaration mirror (FFI8) prints the import of the type.
4. **No evaluation.** Canoa records only "the name `URL` of the module `ts:global`". A summary is still syntax (TYP8, MOD6). The project's `tsc` decides if the name is a type and if a value fits (FFI11).
5. **Targets.** The rules of `#if` do not change. On a target other than TypeScript the name does not exist, and a use is CN4402, as today.
6. **Engine.** The editor may give the generated text to a 7.1 engine as a file-system layer, not through `.canoa/check/ts/`. [Lab L4](../../labs/typescript-check/README.md) ran that form. A content mapper, by which `tsc` starts `canoa` for a `.cn` file, needs `--runExternalCode` (`canoa-specs/survey/research-npm-vite.md`, section 18.4). It stays off by default.

What each target prints:

| Target | Output for `label` |
| --- | --- |
| TypeScript | `function label(link: URL): string { const host: string = cn_known(link.host); ... }` |
| Rust, Swift, Kotlin | nothing: the function stands inside `#if (ts)`, or the package has only the target `ts` |

### A.3 Invalid example

<!-- sample: proposed -->
```canoa-proposed
import { URL } from "ts:global"

public fn open(link: URL) {}
```

```text
error[CN4005]: `URL` is a TypeScript type and cannot stand in a `public` signature.
  help: Declare an `extern type`, or take a `string` and build the `URL` inside.
```

CN4205 stays for a name in a place that rule 1 does not list. A value in the place of a type (`fn f(d: document)`) is an error of `tsc` (TS2749) at the Canoa position.

### A.4 Alternatives

| Alternative | Why not |
| --- | --- |
| Keep `extern type` only | It is right for one type that four targets share. For TypeScript-only code it hides the members, and each member needs raw text. |
| Let an `extern type` value take foreign operations on TypeScript | TYP12 makes it opaque on every target. The same function would check on TypeScript and fail on the other three. |
| Read `.d.ts` files in Rust | [no] in FFI5: 27 to 38% of signatures need the real checker. |

### A.5 Test cases

| Case | TypeScript | Rust, Swift, Kotlin |
| --- | --- | --- |
| `run`: the program of A.2 inside `#if (ts)`, with an `#else` that prints the same text | `example.com/docs` | `example.com/docs`, from the `#else` branch |
| `run`: an `export` function with a `URL` parameter, called from a second module in `#if (ts)` | the host | the text of the `#else` branch |
| `check`: A.3 | CN4005 | CN4005: the rule reads the signature of every configuration |
| `check`: the program of A.2 without `#if`, four targets | no error | CN4402 at `URL`, one error that names the three targets |
| `check`: a foreign `any` as an argument for `link: URL` | an error of `tsc` at the argument | not in the configuration |
| Workspace test: an edit of the body of `label` | the importers are not checked again (MOD6) | the same |

### A.6 Graduation criteria

1. In a port of the CRM, `extern type View` is gone, and no new `extern fn` replaces it. The number of `extern` lines of `client.cn` is recorded before (4) and after.
2. Every error of the `check` cases lands on the Canoa line and column that `//~` marks, with each version of the table of supported `tsc` versions (TOOL9).
3. The TypeScript stage takes at most 1.1 times the time of the same project with `extern type`. The tool is `labs/typescript-check/run.py`; its baseline is in the lab.

### A.7 Cost and risk

The cost is small: one variant of the type model in step 2, the TypeScript printer, the mirror, the hover. No IR for three targets. **Risk 1:** a user takes a foreign type for a portable one. Rule 5 and CN4402 answer that. **Risk 2:** `tsc` finds the errors, so without a `typescript` package nothing checks these signatures. That is the state of every foreign value today (warning CN5202).

## B. Immutable records

### B.1 The problem

A program that keeps its old states pays one deep copy for each step. A TypeScript developer writes this code every day, and there it copies nothing but the changed record.

<!-- sample: today run -->
```canoa
type Item = { id: int, name: string, qty: int, tags: string[] }
type State = { items: Item[], version: int }

fn add(state: State, id: int, amount: int): State {
  return {
    ...state,
    items: state.items.map((it) => it.id == id ? { ...it, qty: it.qty + amount } : it),
    version: state.version + 1,
  }
}

export fn main() {
  const items: Item[] = [0, 1, 2].map((i) => ({ id: i, name: `item ${i}`, qty: 0, tags: ["new"] }))
  let state: State = { items: items, version: 0 }
  let history: State[] = []
  for (const i of 0..<3) {
    history.push(state)
    state = add(state, i, i + 1)
  }
  print(history.map((s) => s.items.map((it) => it.qty)))
  print(state.items.map((it) => it.qty))
}
```

```text
[[0, 0, 0], [1, 0, 0], [1, 2, 0]]
[1, 2, 3]
```

`canoa check --copies` finds the cost, and no rule of 0.1 can remove it:

```text
src/main.cn:17:18  copy  used-later  one State  state
    `state` is used later at line 18
```

The ownership lab measured this workload with 10,000 items, 50 actions and every old state kept ([README of the lab](../../labs/ownership-model/README.md), section 5.2 and part 2). µs for one action:

| Form | Rust | Swift | Kotlin | Bun | Node |
| --- | --- | --- | --- | --- | --- |
| Canoa, in place and one deep copy | 586.66 | 126.68 | 149.43 | 170.08 | 485.78 |
| by hand, items shared (`map`; `Rc` in Rust; a plain struct in Swift) | 40.64 | 129.69 | 39.84 | 68.81 | 81.57 |
| an immutable `Item`, immutable style | not measured | not measured | not measured | 66.22 | 87.21 |

So the cost is 14 times in Rust, 3.8 times in Kotlin, 2.5 and 6 times on Bun and Node, and nothing in Swift. With an immutable item, TypeScript is at 0.96 and 1.07 of the hand-written code.

### B.2 The proposed form

<!-- sample: proposed -->
```canoa-proposed
readonly type Item = { id: int, name: string, qty: int, tags: string[] }
type State = { items: Item[], version: int }
```

The TypeScript that a reader has in mind is `type Item = Readonly<{ ... }>`, with `readonly string[]` for the tags. In TypeScript that form protects one level. In Canoa it holds at every depth. The rest of the program of B.1 does not change by one character.

Rules. Rules 1 to 3 are VAL11; the others fill its gaps.

1. No part of a value of a `readonly type` changes in place, at any depth. This covers an assignment, a `&` argument, a method with `&self` and a prelude method that changes its receiver.
2. No part moves out. A part that is stored into a changeable place is copied: `let tags = item.tags` copies the list.
3. A store of the whole value is a share. It is not a copy, and `--copies` does not list it.
4. `readonly` stands directly before `type`, after `export` or `public`. It is one property of the whole type. A field has no `readonly`.
5. A new value comes from a literal or a spread. An `impl` of the type has no `&self` method.
6. A place that holds the value can still be replaced: `items[0] = { ...items[0], qty: 2 }` is legal when `items` is a `let`.
7. Equality, order, text and JSON are those of a record. No operator shows that two places share one object.
8. A value that is given to foreign TypeScript code is still copied (FFI5a, point 6). JavaScript code can write to the object, and nothing would report it.

### B.3 Copy counts

The numbers for the program of B.1. Column 1 was run; the others follow from the rules and must be confirmed by the golden file.

| Program | 0.1 | `readonly type Item` | `Item` and `State` both `readonly` |
| --- | --- | --- | --- |
| Entries of `--copies` | 1 (`used-later`) | 1 (`used-later`) | 0 |
| What that copy does | copies the state, the list and each item with its tags | copies the state and a list of shared items | nothing |

**One gap in VAL9.** A spread of a `readonly` record keeps the parts that it does not name. On TypeScript, Kotlin and Swift the new record shares the list `tags`. In Rust the field is a `Vec<String>`, so the printer clones it. The clone changes no result, but it costs time, and the list of copies should show it. The proposal adds one reason to the closed list: `readonly-part`, target Rust only, beside `swift-payload`, which also names one target.

### B.4 ABI and the four targets

| | TypeScript | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| Declaration of `Item` | an object type; in a `public` type each field is `readonly` and a list is `readonly string[]` | `struct Item { ... }`, held as `Rc<Item>` | `struct Item: Sendable` with `let` fields | `class Item(val id: Long, ..., val tags: List<String>)` |
| A store | the same object | `Rc::clone` | a plain copy of the struct | the same object |
| A copy function | none | none | none | none |
| In a `public` signature | the type above | `Rc<Item>`; `&Item` for a read-only parameter | the struct | the class |

- **The native API changes.** `type` to `readonly type` turns `var` into `val` and `Vec<Item>` into `Vec<Rc<Item>>`. The recorded API (MOD2) reports it on each target. So it is a breaking change of a `public` type, and the text of the warning must say so.
- **The list of `Rc` forms** in [TGT3](../decisions/TGT-targets.md) is closed, and a check of the gate of M2 reads it. The change that builds this feature adds the form there.
- **An `Rc` is not `Send`.** Plain data is `Send` in 0.1. Data with a `readonly` part is not. [B-02](B-02-concurrency-and-std.md) must copy such a part when it crosses isolates. The lab measured `Vec<Arc<Item>>` at 79.14 µs against 28.01 µs for `Rc` for one copy of 10,000 items, so `Arc` for every program costs too much.

**Swift constraints.** Swift stays a plain `struct`. Three facts of the lab decide it: the history costs what hand-written code costs (126.68 against 129.69 µs); a `final class` with `let` fields makes the history cheaper (84.03 µs) but a change of one item dearer (1.17 against 0.05 µs); and a struct of `Sendable` parts stays `Sendable` with no annotation. The class form stays [later], as VAL11 says. A `public` struct with `let` fields still needs a written `init`.

### B.5 Invalid example

<!-- sample: proposed -->
```canoa-proposed
readonly type Item = { id: int, tags: string[] }

export fn main() {
  let item: Item = { id: 1, tags: ["new"] }
  item.tags.push("sale")
  print(item.tags.length)
}
```

```text
error[readonly-change]: `Item` is a `readonly type`: no part of its value changes.
 --> src/main.cn:5:3
  help: Write a new value: `item = { ...item, tags: [...item.tags, "sale"] }`.
```

The message shows the form and offers no automatic fix, because the right new value depends on the change. Today the compiler answers `readonly type` with CN1508, "Canoa has no `readonly`", and its fix deletes the word. That row must keep only the field form (`{ readonly x: int }`) in the change that builds this feature. Before that, SYN4 asks for the text of a reserved word (CN1101) here; this is a small gap of 0.1, and this note does not change it.

### B.6 Alternatives

| Alternative | Why not |
| --- | --- |
| `readonly` on a field, as in TypeScript | It protects one level. A shared object needs every level, so the compiler would still copy. |
| Persistent collections in `std` ([later] in VAL11) | They change the type of the list in every signature. Immutable records keep `T[]`. |
| Reference counts or marks on every value, and copy on write | TYP13 rejects a mark on a value. The POC had them, and VAL1 replaced that model. |
| The user stores the inverse of each action | It works in 0.1 and needs no feature. It is a second program to write and to test for each action. |

### B.7 Test cases and graduation criteria

| Case | Expected on the four targets |
| --- | --- |
| `run`: B.1 with `readonly type Item` | the two lines of B.1 |
| `run`: `let tags = item.tags`, a push into `tags`, print both | the old list, then the new one |
| `run`: `items[0] = { ...items[0], qty: 2 }` with an older holder of the first item | the older holder prints the old `qty` |
| `run`: `readonly type` inside a `Map`, an enum payload, an optional and a generic record; `==`, text and JSON of each | the text of the same program with a plain `type` |
| `check`: B.5, a `&` argument, a `&self` method, `for (&t of item.tags)` | `readonly-change`, one error each |
| `boundary`: a native test changes nothing and calls a `public` function with an `Item[]` | the same value; the TypeScript, Swift and Kotlin compilers reject a write to a field |

Each `run` case also runs with `--ownership=off` and `--facts=conservative` (TEST7), where a share may become a copy and the output stays.

Graduation:

1. The workload [reducer-history](../../benchmarks/reducer-history/README.md) gets a second program with `readonly type Item`, and a row in `budgets.toml`. Proposed start values, against the hand-written code that shares items: 1.2 on TypeScript, Rust and Kotlin, 1.1 on Swift. Only the TypeScript value has a measurement behind it; the first run on the machine of [testing §12.4](../toolchain/testing.md) confirms or changes the other three. The same ratio bounds peak memory.
2. The golden file `copies.txt` of B.1 matches B.3 on four targets.
3. `reducer-in-place` and `reducer-immutable` do not move by more than the noise rule of TEST4 (10%).

**Cost and risk.** One more kind of record, on four emitters, in the ownership pass and in the validator of the IR. The largest risk is a write that the checker does not see. A shared object then changes in two places on TypeScript and Kotlin and in one on Swift. The random programs of TEST7 must generate `readonly` types before the feature lands.

## C. Interfaces

### C.1 The problem

A library cannot ask its user for a type with two methods. The five capabilities are closed (TYP7), and `impl Shape for Circle` is CN1123 in 0.1. The two ways out are an enum, which only its own module can extend, and a record of functions:

<!-- sample: today run -->
```canoa
type Shape = { area: () => float, name: () => string }
type Circle = { r: float }

impl Circle {
  fn shape(self): Shape {
    return { area: () => self.r * self.r * 3.0, name: () => "circle" }
  }
}

export fn main() {
  const circle: Circle = { r: 2.0 }
  const square: Shape = { area: () => 9.0, name: () => "square" }
  const shapes = [circle.shape(), square]
  print(shapes.map((s) => `${s.name()} ${s.area()}`))
}
```

```text
["circle 12", "square 9"]
```

Each value allocates its closures. A `Shape` has no `==`, no text and no JSON. A call of a function value costs 3.2 times a direct call in Rust ([O13](../decisions/O-open-questions.md)).

**Evidence of need is thin.** No example of the repository needs an interface, now that `Json` is a capability (`canoa-specs/survey/critique-scope-roadmap.md`, TYP7). So the proposal has two steps and a gate between them.

### C.2 The proposed form

**Step 1: a constraint.**

<!-- sample: proposed -->
```canoa-proposed
interface Shape {
  fn area(self): float
  fn name(self): string
}

type Circle = { r: float }

impl Shape for Circle {
  fn area(self): float {
    return self.r * self.r * 3.0
  }

  fn name(self): string {
    return "circle"
  }
}

fn total<T extends Shape>(shapes: T[]): float {
  return shapes.reduce((sum, s) => sum + s.area(), 0.0)
}
```

**Step 2: a value of any type that implements it.** `const shapes: Shape[] = [circle, square]`.

Rules:

1. A type has an interface only through a written `impl Shape for T`. Equal method names are not enough.
2. The `impl` stands in the module of `T`, as every `impl` does (CN2616). So a pair of an interface and a type has one home. Rust (E0119) and Swift (a redeclaration) reject two.
3. The body of an interface holds signatures of methods with `self` or `&self`. It has no field, no default body, no static function, no type parameter and no `async` method in the first version.
4. Step 1 uses the scheme of TYP13. There is no run-time type test and no mark on a value.
5. In step 2 a value of type `Shape` owns its value. A store copies the value by VAL4, with the copy function of the real type.
6. In step 2 there is no way back: no `is Circle` and no cast. A program that needs it has a closed set of types, and an enum says so. An interface value has no derived capability and does not cross isolates.
7. `interface` is not `public` in the first version, so no recorded API changes. A `public` signature that names one is CN4005.

What each target prints:

| | Step 1 | Step 2 |
| --- | --- | --- |
| TypeScript | one hidden parameter: an object with the methods of `T` | a pair of the value and that object |
| Rust | `trait Shape`, `T: Shape` | `Box<dyn Shape>`, with a clone method in the trait |
| Swift | `protocol Shape`, `T: Shape` | `any Shape` |
| Kotlin | one hidden parameter, as TypeScript | a pair, as TypeScript |

Step 2 prints the line of C.1 on each target. Step 1 has no mixed list, so it needs one call of `total` for each type.

### C.3 Invalid example

<!-- sample: proposed -->
```canoa-proposed
type Square = { side: float }

impl Shape for Square {
  fn area(self): float {
    return self.side * self.side
  }
}
```

```text
error[interface-method-missing]: `impl Shape for Square` has no `name`.
  note: `Shape` asks for `fn name(self): string`.
```

An `interface` that holds only fields keeps the row CN1507 ("A record type is written with `type`") and its fix, because that is what a TypeScript developer means there (G3).

### C.4 Swift constraints

- **Isolation.** ASY3 gives each function its isolation from its effects. A protocol has one signature for every `impl`, and an `impl` in another module may read module state. Swift rejects a `@MainActor` method for a `nonisolated` requirement. So the isolation cannot follow the bodies: a new `impl` would change the interface and every caller (MOD6). The proposal takes the rule of a stored function value: a call through an interface counts as a call of an unknown function, and the requirement is `@MainActor`.
- **The price** is that a generic function with an interface constraint is `@MainActor` on Swift, also when every `impl` is pure. The author of the interface cannot see that in the source. Lab work must show if a mark such as `pure` is worth its cost.
- **`Sendable`.** A type with a function field is not `Sendable`, so `any Shape` is not either. Rule 6 keeps it inside one isolate.

### C.5 Alternatives

| Alternative | Why not |
| --- | --- |
| Structural interfaces, as in TypeScript | Methods of Canoa are functions beside plain data, not fields of the object. Rust and Swift need a named conformance. A type would also gain an interface by accident. |
| Records of functions, as today | It works and stays legal. It has the costs of C.1, and the error for a missing function stands at the adapter, not at the type. |
| Classes with inheritance | FFI7 plans `class` for foreign code only. Shared mutable objects contradict VAL1. |

### C.6 Test cases and graduation criteria

| Case | Expected on the four targets |
| --- | --- |
| `run`: `total` with `Circle[]`, then with `Square[]` | `12`, then `9` |
| `run`: a method with `&self` through a constraint, on a `let` and through `for (&s of shapes)` | the changed values |
| `run`: a generic function that passes `T` to a second one with the same constraint | the hidden parameter arrives: the same text |
| `run`: a method that reads a top-level `let` | the value; the Swift build has no isolation error |
| `run`, step 2: C.1 with `Shape[]`, a copy of the list, a change of the copy | the first list keeps its values |
| `check`: C.3; an `impl` in another module; two `impl`s; a wrong signature; a field in the body | one error each, with its name |

Graduation of step 1:

1. Two programs that people use (the examples, the CRM or a later application) replace a record of functions or a `match` with an interface and get shorter. The count of lines is recorded.
2. A call through a constraint costs at most 1.1 times a direct call on each target, on a new workload `interface-static`.
3. A build of the four targets with a new `impl` in a leaf module prints no other module again (MOD6).

Graduation of step 2: all of step 1; two more programs that need a mixed list and cannot use an enum; and a call that costs no more than the call of a function value on the same target.

**Cost and risk.** Step 1 touches the grammar, steps 2 and 3, TYP13 and four printers. Step 2 adds a copy function to every value of an interface and a second meaning to a type name. The largest risk is the Swift isolation of C.4. A lab with the program of `run` case 4 comes before any compiler work.

## Compatibility with 0.1

No program that checks in 0.1 changes its meaning. `readonly` and `interface` are reserved words, so no program declares such a name: `const interface = 1` is CN1101 today. A foreign name in the place of a type is CN4205 today. The three proposals only give a meaning to text that is an error now. No conformance case, budget or diagnostic of 0.1 changes before one of them is adopted.

## Open questions for the owner

1. **O6, the form.** Is `readonly type Item = { ... }` the form? The other candidate is a new word for the whole declaration (`value Item = { ... }`), which is shorter and has no TypeScript reading.
2. Does `readonly` also apply to an enum? An enum is already replaced as a whole (TYP3), but a payload with a list is copied at a store.
3. Is the reason `readonly-part` (B.3) right, or must Rust hold the lists inside an immutable record in an `Rc` too?
4. Is the order still A, B, C? By measured cost, B helps more programs than A.
5. Must an `impl` of an interface be legal in the module of the interface too (C.2, rule 2)? It would let a library implement its interface for prelude types.
