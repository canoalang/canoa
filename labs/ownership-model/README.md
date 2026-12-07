# Lab: ownership-model (part 1: Rust and TypeScript)

Status: finished for Rust and TypeScript (sections 1 to 6). Swift, Kotlin and the review of the pass are in the
last section, "Part 2: Swift, Kotlin, and review". It corrects rule R4 (overlap through an index) and other points
of section 2: the order of evaluation, `extern fn`, cells, temporaries, copy in and copy out of a record.
Date of the measurements: 2026-12-06. Draft under test: `spec/decisions/README.md`, draft 1.

## 1. Question and result

### 1.1 Question

Draft 1 decides ownership with one static pass (VAL3 to VAL8). Every store is a move, an alias or a copy.
The data is plain native data. There is no run-time mark.

Is that model sound and fast when the emitters follow the rules mechanically?
The lab answers with real code:

1. Eight Canoa programs in the draft-1 syntax (`programs/`).
2. For each program, the Rust and the TypeScript that an emitter prints when it follows the text of the draft
   (`rust/`, `ts/`). Every store has a comment: MOVE, ALIAS or COPY, and the reason.
3. An adversarial test for the TypeScript: no two live bindings may share a changeable object (`tools/alias-test.ts`).
4. Programs that try to break the rules (`counter/`), and the same programs with their fix
   (`counter/fixes.ts`, `counter/rust/ok_fixes.rs`).
5. Measurements of the generated style against hand-written code for programs 3 and 4 (`bench/`).

### 1.2 Result

**The model holds. The text of the draft does not.**

- All eight programs print the expected output on rustc, Bun and Node. The TypeScript passes `deno check` under the
  flags of TGT2. The alias test finds no problem in the eight programs (26 probe points) and it catches all
  12 negative controls.
- rustc accepts the eight programs with exactly the clones that the rules predict. So "the borrow checker checks
  the pass" is true for local variables.
- The text of VAL3 to VAL8 has holes. Followed by the letter, or by a reading that the text allows, it gives:
  - **12 alias bugs in TypeScript** (two bindings share one object, a change of one is seen through the other);
  - **3 more wrong or different results in TypeScript** (a lost write, a different state after a trap, a view
    across an `await`);
  - **13 programs that rustc rejects**;
  - **4 programs that rustc accepts and that panic at run time** (`RefCell already borrowed`). So for top-level
    state, captured variables and `await` the borrow checker does **not** check the pass;
  - **7 copies that a reasonable developer does not expect** (findings F2-2, F3-1, F4-1, F4-2, F7-1, the spread
    in program 3 and the `match` in program 8), up to 116 times slower than hand-written code.
- Every counter-example has a fix that stays inside the static model. The fixes are the refined rules of section 2.
  Each fix is code that runs (section 4).
- With the refined rules the generated code is at 1.0x to 1.5x of hand-written code on all measured tasks but two.
  One is a state machine that lives in a field of a larger state: TYP3 forces a copy of its payload at every step
  (section 5.4).
- **The other is the one real limit of the model:** a program that keeps old states (history, undo, snapshots). A static model must copy the
  state for each snapshot. Hand-written TypeScript shares the unchanged items. The gap is 2.5x to 6x against the
  usual `map` style and 18x to 57x against the best hand-written style. Immutable record types close it
  (rule R10, measured: 0.96x to 1.07x).

### 1.3 Folder and commands

```
programs/   NN-name.canoa and NN-name.expected.txt          the eight programs
rust/       NN-name.rs, cn_rt.rs                             Rust by the letter of draft 1
ts/         NN-name.ts, cn_rt.ts, probe.ts, deno.json        TypeScript by the letter of draft 1
refined/    rust/, ts/                                       the functions that change under the refined rules
counter/    alias-cNN-*.ts, cNN-*.ts, rust/cNN_*.rs          counter-examples (each must fail)
            fixes.ts, rust/ok_*.rs                           the fixes and the predicted moves (each must pass)
bench/      reducer*, ssr*, machine*                         hand-written code and the measurement programs
tools/      run-all.sh, run-counter.sh, alias-test.ts, bench.sh
results/    bench.txt, counter-rust.txt, counter-ts.txt, alias-test.txt     raw results of the last run
```

```sh
cd canoa/labs/ownership-model
export CANOA_LAB_BUILD=/some/folder/outside/the/repository   # build output; the scripts have a default
tools/run-all.sh              # the 8 programs and the refined forms on rustc, Bun, Node; then `deno check`
bun run tools/alias-test.ts   # the alias test (also: node tools/alias-test.ts)
tools/run-counter.sh          # the Rust counter-examples: rustc error codes, or output, or panic
tools/bench.sh                # the measurements; writes results/bench.txt
```

Tools of the last run: rustc 1.100.1, Bun 1.4.5, Node 26.14.0 (it runs `.ts` files itself), Deno 2.9.8 (only for
`deno check`). `NODE=/path/to/node` selects another Node. No file is written into the repository except
`results/*.txt`.

### 1.4 How the "generated" code was written

The code in `rust/` and `ts/` is written by hand. It follows the text of the draft, with no clever step.

Rust: a record is a `struct` with `#[derive(Clone, Debug, PartialEq)]`. A read-only parameter is `&T`, `&str` or
`&[T]`. An owned parameter is `T`. An `&` parameter is `&mut T`. A copy is `.clone()`. A template is one `String`
and one push for each part (`template!` in `cn_rt.rs` stands for that code). A top-level `let` is a `thread_local!`
with a `RefCell` or a `Cell`. A lambda that does not escape is a plain closure. A function value is `Rc<dyn Fn>`.
A captured `let` of an escaping lambda is `Rc<Cell<T>>` or `Rc<RefCell<T>>`. Build: `rustc --edition 2024 -O -D warnings`.

TypeScript: a record is an object literal. A copy is a generated function `Type_copy`. An enum is a union on `kind`
with `readonly` fields and **no** copy function (VAL3: "enums ... are shared, never copied"). `xs[i]` is `idx(xs, i)`
with a bounds check. A method is `Type_method`. Erasable syntax only.

The draft is silent or has two readings in eleven places. The lab chose one reading and marked it:

| # | Text of draft 1 | Two readings | Reading in `rust/` and `ts/` |
|---|---|---|---|
| A1 | VAL4 "a local at its last use" | last place in the text; or dead on every path after the use | liveness. The text reading gives C03 and C12 |
| A2 | VAL4 "while that `const` lives" | to the end of the scope; or to the last use | last use (program 6, line 86). rustc accepts it |
| A3 | VAL4 "the source is not changed" | the element `todos[0]`; or the array | the array. The other reading gives C19 |
| A4 | VAL4 "a local": is a loop variable or a pattern binding a local? | yes: it can move; no: it is a view | a view, a store from it copies. "Yes" gives C02 |
| A5 | VAL5 "stores or returns" and a spread `{ ...state }` | the spread stores the whole parameter; or only parts | only parts: `state` is read-only (program 3). Costs 37x |
| A6 | VAL5 "a function result is always owned" and `map.get(k)`, `x!`, `find` | a call: a copy of the entry; or an access: a view | a view (program 6, line 26) |
| A7 | VAL7 "does not escape (passed straight to a parameter that only calls it)" and `const add = (x) => ...` | a lambda bound to a local escapes; or not | it escapes: its captured `let` is a shared cell (program 5) |
| A8 | VAL4 "a place whose root the body changes" | the root variable; or the path | the root: `recount` copies the array (program 3). Costs 116x |
| A9 | VAL5 in a recursive function | start from read-only; or from owned | read-only (C13: both answers are consistent) |
| A10 | VAL4 and `doc = step(doc, e)` | `doc` is used again later, so no move; or the old value is dead | a move (program 7, line 100) |
| A11 | VAL4 and a conditional `c ? a : b` in a store | the conditional is a temporary; or each branch is a store | each branch is decided alone (program 7, line 65) |

The Canoa programs also needed syntax that the draft does not define: the constructors `Map()`, `Set()`,
`Set(["admin"])`, `TextWriter()`; `else if`; a lambda that returns a record literal (`(it) => ({ ...it, qty: 0 })`);
a `match` arm with a block (`=> { ... }`, so a record literal cannot be an arm); `value is .Err`; `forEach`;
`text.isEmpty` and `text += x` on a `let` string.

## 2. The refined rules

These rules replace the text of VAL4 to VAL8. Every rule came from a program that failed. The pass that applies
them is given in pseudo-code in `canoa-specs/survey/critique-ownership-model.md`.

**P0. What may fail and what may not.** "Copy" is always a correct answer for a store. A move or an alias is an
optimization that the pass must prove. A declared thing (`const`, `&`, `async`) can give a compile error. An inferred
thing (a parameter mode, an effect, "only called") only selects move, alias, copy or cell. So an inexact summary
costs time. It never changes a result and it never gives an error. (The principle is from
`canoa-specs/survey/critique-semantics-soundness.md`; the lab confirms that the pass can work this way.)

**R1. Bindings and last use.**
- A binding is an **owner**, a **view** or a **cell**. An owner holds its value. A view is a name for a place of
  another binding: a read-only parameter, a loop variable, a pattern binding, the result of a projection
  (`xs[i]`, `p.f`, `map.get(k)`, `x!`, `find`), and a `const x = place` that the pass could alias. A cell is a
  shared variable (R7).
- **Every rule speaks about places.** A use of a view is a use of its place. A store from a view is a store from
  its place. So a view keeps its source alive (C01), and a view of `todos[i]` can never move (C02).
- **Last use is liveness.** A use of a place is its last use when no path of the control-flow graph reaches a use of
  an overlapping place before that place is assigned. A use inside a loop of a variable declared outside the loop
  is live at the back edge (C03). A use inside a lambda body is never a last use of a captured variable (C12).
  "While that `const` lives" means: until its last use.
- **Decision for a store**, in this order: (1) a scalar (a number, `bool`, `char`, an enum with no payload) is
  used as it is; (2) a temporary moves; (3) a movable place (R3) that is dead after the store moves; (4) if the
  target is a `const`, a pattern binding or a loop variable that is only read, and the place is stable while the
  target lives (R4, R5), the target is a view; (5) otherwise the store copies.
- The decision is taken for strings and function values too. They are shared types (R8), so TypeScript and Kotlin
  print a move, an alias and a copy in the same way: a plain use. Rust prints a move, a reference or `.clone()`.
- A conditional (`c ? a : b`, `??`, a `match` expression, `x!`, `try`) is transparent: each result operand gets the
  context of the whole expression.

**R2. Parameter modes.**
- A parameter is **owned** when the body stores the whole parameter on some path: a binding, an assignment, a field
  of a literal, an owned argument, `return`, a spread `{ ...p }`, or a capture by a lambda value (R7, C06).
  A parameter whose parts are only read, or stored (`return xs[0]`), is **read-only**, and the part is copied.
  (Known cost: a function that stores a large part and never the whole copies that part. The copy hint of VAL9
  shows it, and `let d = doc` at the top of the body makes the parameter owned.)
- Modes are the **least** answer: start every parameter of a group of functions that call each other as read-only,
  and repeat until nothing changes (C13).
- A named function that is used as a value gets an adapter with the read-only convention. The adapter copies each
  owned parameter (C07).
- The mode of a parameter of a `public` function is part of its native signature. It must not change silently.

**R3. Moves of parts.** A place `local.f.g`, an enum payload or a tuple element moves when its root is an owner
local (a `let`, a `const` or an owned parameter that no lambda captures), every step is a field, a payload or a
tuple element, and no overlapping place is live after. Nothing moves through an index, a map entry, an `&` parameter,
a captured variable or a top-level `let` (C11a, C11c). Rust prints a partial move, `..state` for a spread, and a
second destructuring by value for a payload (`counter/rust/ok_moves.rs`).

**R4. Overlap by path.** Two places overlap when they have the same root and one path is a prefix of the other. An
index step matches every index of the same array. A change of the length or the layout of a collection (`push`,
`set`, `sort`) is a write to the collection itself, so it overlaps every element (C19). `state.items` and
`state.total` do not overlap (C18). For a top-level `let` and for a cell the root decides: two places with the same
root overlap. (Swift checks globals that way. Part 2 must confirm it.)

**R5. Calls.**
- The values of the non-`&` arguments are evaluated first, left to right. Then the `&` accesses start. So
  `addLen(&todos[0], todos.length)` is legal. The emitter prints the read before the call (C09a).
- A read-only argument is a view. It must be stable until the call returns. The argument is **copied before the
  call** when (a) it overlaps an `&` argument of the same call (`merge(&a, a)`); (b) a later argument or a lambda
  argument of the same call may change an overlapping place (C04, `sizeThen(queue, grow())`); (c) its root is a shared
  variable and the callee may change it; (d) its root is a shared variable and the call is `async`.
- **Shared variables** are the top-level `let`s and the cells (R7). Code that the current function does not see can
  change them.
- **Effect summary** of a function: the top-level `let`s that it may read, the ones that it may write, "calls its
  function parameter k", "calls a function value that it did not get as a parameter" (this may change every shared
  variable, C14b), and "is `async`". An `await` may change every shared variable (C16).
- **`&` and a shared variable: copy in, copy out.** When a shared variable, or a place inside it, is passed with `&`
  and the callee may reach that variable by its name, the callee works on a copy and the copy is stored back when
  the call returns. A write by name inside the call is lost, and the compiler warns. When the summary shows that the
  callee cannot reach the variable, the variable itself is passed. Nobody can observe the difference (C09c).
- A view of a shared variable does not live across a call that may change it, and not across an `await`. The pass
  copies instead (C14a, C16, C20).

**R6. Prelude functions have summaries.** A prelude function has parameter modes like a function of the user.
A projection (`xs[i]`, `xs.at(i)`, `map.get(k)`, `find`, `first`, `last`, `x!`, `trim`) gives a view. A function
that builds a collection from the elements of another (`filter`, `map`, `slice`, `concat`, a spread) stores each
element; when the receiver is a temporary or moves in, the function is the consuming form and its lambda gets each
element as an owner. `w.toString()` at the last use of `w` moves the buffer.

**R7. Closures.**
- A lambda written as an argument of a parameter that the callee **only calls** is a **direct** lambda. It borrows
  its captures. In Rust it is `impl FnMut`, not `impl Fn` (C05b). When a `let` is written by one lambda argument and
  used by another argument of the same call, the `let` is a cell on the stack (C05a).
- Every other lambda is a **lambda value** (bound to a name, stored, returned, passed to a parameter that keeps it).
  A captured `let` that is assigned or changed in place after the capture, or inside a lambda, becomes a **cell**:
  a shared variable. Every other capture is a store into the closure: shared, moved at the last use, or copied.
  So a captured read-only parameter becomes an owned parameter (C06).
- A cell is `Rc<Cell<T>>` or `Rc<RefCell<T>>` in Rust and a plain captured variable in TypeScript. In Rust every read
  of a cell ends before a write of the same cell starts (finding F5-2).

**R8. Shared types.** A type is shared only when no part of a value can change: numbers, `bool`, `char`, `string`,
function values, and enums, tuples and optionals whose parts are all shared. TypeScript and Kotlin never copy a
value of a shared type. An enum or a
tuple with a changeable part (a record, an array, a map, a set) is copied like a record, with a generated copy
function, and its payload can move (C08, C21). The decision is the same on four targets.

**R9. A template written to a writer.** `w.write(template)` pushes each part into the writer. No temporary string.

**R10 (proposal). Immutable record types.** A record type can be declared immutable. A value of it is never changed
in place, at any depth, and no part of it moves out; a part that is stored into a changeable place is copied. Then
the value is shared: a copy is free on every target. This is the rule that TYP3 already has for enums ("replaced as
a whole"), offered for records. It is the one item of VAL11 that the measurements ask for now.

**R11. Type parameters.** Inside a generic function a value of type `T` is treated as not shared. A copy of it
needs the copy function of the real type: the bound `T: Clone` in Rust, a hidden parameter in TypeScript and Kotlin
(C10). The summary says which type parameters need it.

**R12. Traps and tasks.** After a trap, a place that the trapped task was changing through `&`, or a shared variable
that it was changing, holds a valid value that the specification does not fix (C15). `spawn f(&x)` is a compile
error. A shared variable is never passed with `&` to an `async` call (C16b). A view of a local may live across an
`await`.

**Compile errors.** All are decided from the text of one function and the declared signatures:

| # | Error | Fix that the message offers |
|---|---|---|
| X1 | two `&` arguments of one call overlap (`swap(&xs[i], &xs[j])`); the receiver of a `&self` method counts | `xs.swap(i, j)`, or two calls |
| X2 | a lambda argument names a place that overlaps an `&` argument of the same call | read the value into a `const` before the call |
| X3 | the body of `for (&x of xs)` uses a place that overlaps `xs`, other than through `x` | use `x`; or loop over indices |
| X4 | `spawn f(&x)`; or a shared variable passed with `&` to an `async` call | pass a value and return the new value |
| X5 | a lambda value captures an `&` parameter | copy it to a local `let` and assign it back |
| X6 | `&` on a place that cannot change (a `const`, a read-only parameter, a view, a temporary, a place inside an enum or a tuple) | "use `let`", or replace the whole value |

## 3. Decision table for each program

"Letter" is the decision in `rust/` and `ts/` (draft 1 with the readings of section 1.4). "Refined" is the decision
under section 2 when it differs. Stores of literals, of call results and of numbers are moves or shares; the
tables list them only when they teach something. `F2-1` and so on are the findings; the same labels are in the
code.

### Program 1: record with a nested record and an array

| Line | Store | Letter | Why |
|---|---|---|---|
| 12 | `let v = u` | MOVE | `u` is an owned parameter (the body stores it) at its last use |
| 16 | `return v` | MOVE | a local at its last use |
| 20 | `let a = { ... }` | MOVE | a literal is a temporary; its fields too |
| 21 | `const b = a` | COPY | `a` is changed (lines 22 to 24) while `b` lives (line 27) |
| 22-24 | `a.address.city = "Faro"`, `a.tags.push("dev")` | MOVE | temporaries. Rust: one `String` for each literal |
| 25 | `older(a)` | COPY | owned parameter, and `a` is read at line 26 |
| 25 | `const c = ...` | MOVE | a call result |
| 8 | the template | read | no copy |

Result: 2 copies predicted, 2 clones in Rust, 2 calls of `User_copy` in TypeScript. No finding.

### Program 2: todo list

| Line | Store | Letter | Refined | Note |
|---|---|---|---|---|
| 8 | `const mark = c ? "[x]" : "[ ]"` | MOVE of a temporary | ALIAS of a literal | F2-1: by the letter Rust allocates a `String`. A literal is a place that never changes: `&'static str` |
| 18 | `todos.push({ id: nextId, title: title, done: false })` | MOVE, MOVE | | `title` is an owned parameter at its last use |
| 27 | `t.title = title` | MOVE | | |
| 33 | `add(&todos, &nextId, "write spec")` | `&`, `&`, MOVE | | TypeScript: `nextId = add(todos, nextId, "write spec")` (store back, VAL6) |
| 38 | `complete(&todos[0])` | `&` | | Rust `&mut todos[0]` |
| 39 | `todos[1].toggle()` | `&self` | | |
| 42 | `for (&t of todos)` | in place | | Rust `iter_mut()` |
| 46 | `const first = todos[0]` | ALIAS | | only read; `todos` does not change before line 47 |
| 49 | `todos.filter((t) => !t.done)` | COPY of each kept element | | the result is owned by the caller |
| 50 | `open.map((t) => t.title)` | COPY of each title | MOVE | Rust by the letter: one `String` clone each. R6: `open` is at its last use and moves into `map` |
| 53 | `todos.filter((t) => t.done).length` | COPY of each kept element | same | F2-2: copies only to count. The copy is visible (VAL9); `count(f)` in the prelude avoids it |
| 56 | `let copy = todos[2]` | COPY | | the target is a `let` |
| 60 | `for (const t of todos)` | views | | the body does not change `todos` |
| 65 | `for (&s of scores) { s = s * 2 }` | in place | | TypeScript: a loop by index that stores back |

Result: rustc accepts with the predicted clones. Findings F2-1 and F2-2.

### Program 3: reducer over 10,000 records

| Line | Store | Letter | Refined | Note |
|---|---|---|---|---|
| 19, 22 | `items.push({ ... })`, `return { items: items, ... }` | MOVE | | |
| 48 | `state.items[id].name = name` | COPY | | `name` is a view of a part of the read-only `action` |
| 51 | `for (&it of state.items)` | in place | | |
| 61 | parameter `state` of `reduce` | read-only | **owned** | A5: the spread `{ ...state }` stores the whole value (R2) |
| 65 | `...state` (gives `meta`) | COPY | MOVE | Rust `..state` |
| 66 | `state.items.map(...)` | each element is a view | the array MOVES into `map` | R3, R6: `into_iter().map().collect()` |
| 66 | `{ ...it, qty: it.qty + amount }` | COPY of `name` and `tags` | MOVE | `it` is an owner |
| 66 | `: it` | COPY of the item | MOVE | **by the letter every item is copied at every action** |
| 74 | `name: name` | COPY | COPY | a view of a part of `action`: one `String` |
| 92 | `for (const it of state.items)` in `recount` | COPY of the array | no copy | F3-1, A8: the body changes `state.total`, another path (R4). rustc accepts the loop without the copy |
| 120 | `b = reduce(b, action)` | no copy at the call | MOVE | the old value of `b` is dead |
| 128 | `history.push(c)` | COPY | COPY | `c` is used below. **The one deep copy of each step. No static rule removes it** |
| 143 | `log.push(d)` | COPY | COPY | `d` is changed below |
| 123 | `a == b` | read | | |

Result: rustc accepts both forms with the predicted clones. Three findings about copies: line 66 (37x in Rust,
2.2x to 2.8x in TypeScript), line 92 (116x in Rust, 12x in TypeScript), line 128 (section 5.2).

### Program 4: server-side rendering of a table

| Line | Store | Letter | Refined | Note |
|---|---|---|---|---|
| 10, 11, 13 | `const name = ...`, `rows.push({ name: name, ... })`, `return { rows: rows }` | MOVE | | |
| 18 | `w.write(text)` | read | | `text` is `&str` |
| 26, 32, 42 | `writeEscaped(&w, text)`, `renderCell(&w, row.name)`, `renderRow(&w, row)` | `&` passed down, views | | Rust reborrows `w`. No copy of a row or of a field |
| 31, 34, 40 | `w.write(template)` | one temporary `String`, then a copy into the writer | each part is pushed into the writer | F4-1, R9 |
| 50 | `return w.toString()` | COPY of the buffer | MOVE | F4-2, R6: `w` is an owner at its last use |
| 54, 55 | `const page = makePage(1000)`, `const html = render(page)` | MOVE | | `page` is passed as a view |

Result: rustc accepts with one clone (the buffer). Findings F4-1 and F4-2: 1.78x between letter and refined in Rust.
The TypeScript is the same under both rule sets.

### Program 5: closures

| Line | Store | Letter | Note |
|---|---|---|---|
| 9-13 | `let n`, captured by the returned lambda | cell | Rust `Rc<Cell<i64>>`. The lambda is `Rc<dyn Fn() -> i64>` |
| 17-26 | `n` captured by two lambdas of one record; `start` captured | one cell, two shares; `start` is copied in | |
| 40-44 | `total`, captured by `add` and `get` (bound to `const`s) | cell | A7. Nothing leaves the function, and the variable is still an `Rc<Cell<i64>>` |
| 54, 55 | `xs.filter((x) => x > limit)`, `big.map((x) => x * limit)` | direct lambdas, borrow | |
| 56 | `xs.forEach((x) => { seen.push(x * 2) })` | direct lambda, changes a captured `let` | F5-1: the parameter must be `FnMut`. TGT3 says `impl Fn` (C05b) |
| 62 | `{ inc: (n) => n + limit, label: ... }` | lambda values; `limit` is copied in | F5-3: a record of functions is not `Send` and has no `==` |
| 63 | `applyTwice(ops.inc, 1)` | a function value as a read-only argument | Rust `&dyn Fn(i64) -> i64` |
| 65 | `const d = c` | ALIAS | `c.reset()` changes the cell, not the record: a function value is a reference (VAL7) |
| 71-73 | `user`, captured by `visit` | cell | Rust `Rc<RefCell<Visitor>>`. F5-2: `user.borrow_mut().visits = user.borrow().visits + 1` compiles and panics. The read must end first |
| 78 | `const snapshot = user` | COPY | the call `visit()` changes `user` while `snapshot` lives. The draft does not say it (C20) |

Result: rustc accepts with one copy of a record (line 78). The other `clone()` calls share an `Rc` cell or copy
numbers. Findings F5-1, F5-2, F5-3.

### Program 6: nested records with a map and a set

| Line | Store | Letter | Note |
|---|---|---|---|
| 9 | `return xs[0]` | COPY | a part of a read-only parameter; the result is owned by the caller |
| 13 | `xs.length > 0 ? xs[0] : null` in `firstOf<T>` | COPY of a `T` | F6-1: `T: Clone` in Rust, a hidden `T_copy` parameter in TypeScript (R11) |
| 17 | `all.push(m)` | MOVE | `m` is an owned parameter |
| 21 | `org.tags.add(team.name)` | COPY | a string; `team` is used below |
| 22 | `org.teams.set(team.name, team)` | COPY of the key, MOVE of the value | the key is evaluated first |
| 26 | `const team = org.teams.get(name)` | ALIAS | A6. By the other reading a whole team is copied to read one length |
| 59 | `register(&core.members, ana)` | `&` of a field; COPY | `ana` is used at lines 61 and 71 |
| 60 | `register(&core.members, bia)` | MOVE | last use |
| 65 | `addTeam(&org, core)` | COPY | `core` is changed and used below |
| 69 | `addTeam(&org, core)` | MOVE | last use |
| 72 | `describe(org.teams.get("core")!)` | view | no copy |
| 75, 76 | `const f = first(...)`, `let g = firstOf(...)` | MOVE of the result | the copy is inside the callee |
| 78 | `g.roles.add("guest")` | in place | `g` has its own value: line 82 does not show "guest" |
| 86 | `const team = org.teams.get("core")!` | ALIAS | A2: `org` changes at line 88, after the last use of `team` |

Result: rustc accepts with the predicted clones. Finding F6-1. Two places where the draft has two readings (A2, A6).

### Program 7: enum state machine

| Line | Store | Letter | Refined | Note |
|---|---|---|---|---|
| 26 | `const text = line.trim()` | MOVE of a new `String` | ALIAS | R6: `trim` is a projection |
| 31, 42 | `.Ok(.Open(text.slice(5)))`, `.Err(.Unknown(text))` | MOVE | | |
| 45 | parameters of `step` | `doc` owned (returned whole), `event` read-only | | |
| 50 | `.Editing({ title: title, lines: [] }, false)` | COPY of `title` | | a view of a part of `event` |
| 53, 71, 86, 91 | `return doc` | MOVE | | |
| 60, 78 | `let next = draft` | COPY of the whole draft | MOVE | F7-1: `draft` is a view of the payload of `doc`, and `doc` is dead. R3 |
| 61 | `next.lines.push(line)` | COPY | | a string |
| 65 | `dirty ? .Saved(draft, 1) : doc` | COPY of `draft`; MOVE of `doc` | MOVE; MOVE | A11 |
| 83 | `.Saved(draft, revision + 1)` | COPY | MOVE | |
| 99 | `const event = try parse(line)` | MOVE | | the payload of a temporary |
| 100 | `doc = step(doc, event)` | MOVE | | A10 |
| 107 | `draft.title` in `title` | COPY | | a string |
| 163 | `const before = doc` | Rust: COPY. TypeScript: the same object (VAL3) | COPY on both | R8. With the move of line 60, the shared enum is an alias bug (C08) |
| 175 | `const kept = current` | COPY | | `current` is changed while `kept` lives |

Result: rustc accepts the letter with the predicted clones. Finding F7-1: with a draft of 10,000 lines one `Type`
event costs 244 µs by the letter and 0.05 µs with the move (section 5.4). The TypeScript by the letter is right
only because the letter copies the payload. With `try` it is wrong even by the letter (C21).

### Program 8: code that changes what it reads

| Line | Store | Letter | Refined | Note |
|---|---|---|---|---|
| 17, 21 | `queue.push({ ... })`, `log.push(text)` | MOVE | | Rust `QUEUE.with_borrow_mut(...)` |
| 36 | `for (const job of queue)` in `drain` | COPY of the array before | same | the body calls `enqueue`; its summary says "writes `queue`". Without the copy rustc accepts and the program panics (C14a) |
| 57 | `for (const x of xs) { xs.push(...) }` | COPY before | same | an array of numbers: one `memcpy` |
| 65 | `for (const job of jobs) { jobs[0].retries = ...; jobs.push(...) }` | COPY before | same | a deep copy |
| 73 | `match (phase) { .Running(job, step) => { phase = .Done(...) ... } }` | COPY of `phase` before | the payload MOVES into `job` and `step` | `phase` is an owner and its old value is dead at the assignment (`P8-match` in `ok_fixes.rs`) |
| 87 | `const before = queue` | COPY | same | `drain()` may change `queue` while `before` lives |
| 91 | `const head = queue[0]` | ALIAS | same | `note` writes only `log`. F8-1: in Rust the view lives only inside `with_borrow(...)`, so three statements move into a closure |
| 95 | `sizeThen(queue, grow())` | COPY of the first argument before | same | the second argument changes `queue`. Expected "5 then 6" |

Result: rustc accepts with the predicted clones. Findings F8-1 (the fix is in `counter/rust/ok_static_view_toplevel.rs`)
and F8-2 (generated Rust needs `#![allow(dead_code)]`: a variant that is never built is an error under `-D warnings`).

## 4. Counter-examples and fixes

Column "Kind": **L** the text of the draft with no interpretation; **I** a reading that the text allows; **E** an
extension that the measurements ask for (a move of a part). The raw results are in `results/counter-rust.txt`,
`results/counter-ts.txt` and `results/alias-test.txt`. Every fix runs in `counter/rust/ok_fixes.rs` or
`counter/fixes.ts`, unless the table names another file.

| ID | Kind | Canoa | Decision of the draft | Rust | TypeScript | Fix |
|---|---|---|---|---|---|---|
| C01 | L | `const b = a; let c = a; c.n = 99; print(b.n)` | `b` aliases (`a` never changes); `let c = a` is the last use of `a`: move | E0505 | prints 99, expected 1 | R1: a use of `b` is a use of `a`. `let c = a` copies |
| C02 | I (A4) | `for (const t of todos) { out.push(t) }` | `t` is a local at its last use: move | E0507 | `out` and `todos` share the todo | R1: a store from a view is a store from `todos[i]`: copy |
| C03 | I (A1) | `for (i of 0..<3) { out.push(a) }` | the last place of `a` in the text: move | E0382 | one object three times in `out` | R1: liveness; `a` is live at the back edge: copy |
| C04 | L | `sumAfter(list, () => { list.push(100) })` | a read-only argument never copies; the lambda borrows | E0502 | prints 106, expected 6 | R5: the argument is copied before the call |
| C05a | L | `both(() => { n = n + 1 }, () => n)` | both lambdas borrow | E0502 | correct | R7: `n` is a cell on the stack |
| C05b | L | `each(xs, (x) => { total = total + x })` | TGT3: `impl Fn` | E0594 | correct | R7: `impl FnMut` |
| C06 | L | `fn greeter(user: User) { return () => user.name }` | a capture is not "stores or returns": `user` is read-only | lifetime error | prints "hi Bia", expected "hi Ana" | R2: a capture by a lambda value is a store: `user` is owned |
| C07 | L | `fn keep(t: Todo) { saved.push(t) }` ... `each(todos, keep)` | function values use the read-only convention; no rule for a named function | E0631 | `saved` and `todos` share the todo | R2: an adapter that copies |
| C08 | E | `match (doc) { .Editing(draft) => { let next = draft; next.lines.push(line) ... } }`, and `const before = doc` | enums are shared; the payload of a dead owner moves | correct (it clones) | `before` shows the new line | R8: an enum with a changeable part is copied like a record |
| C09a | L | `addLen(&todos[0], todos.length)` | VAL6: compile error | E0502 as written; accepted when the read is first | correct | R5: values first. Legal. No error is needed |
| C09b | L | `swap(&xs[0], &xs[2])` | VAL6: compile error | E0499 | - | error X1 stays; the message names `xs.swap(i, j)` |
| C09c | L | `fn bumpTwice(&n: int) { n = n + 1; counter = counter + 10 }` ... `bumpTwice(&counter)` | VAL6 looks only at the arguments: accepted | compiles; panics "already borrowed" | prints 1 (the write by name is lost), "expected" 11 | R5: copy in, copy out, and a warning. Both targets print 1 |
| C10 | L | `fn pair<T>(x: T): T[] { return [x, x] }` | a copy is "a generated copy function of the type"; `T` has none | needs `T: Clone` | one object twice in the result | R11: a hidden copy function |
| C11a | E | `const xs = load(); return xs[0]` | a part of a dead local moves | E0507 | - | R3: nothing moves through an index: copy |
| C11c | E | `fn take(&s: State) { const items = s.items; s.items = []; return items }` | `s.items` is dead after the read: move | E0507 | - | R3: nothing moves out of an `&` parameter: copy. (Later: a prelude `take(&place)`, `std::mem::take` in Rust) |
| C12 | I (A1) | `[1, 2, 3].forEach((x) => { out.push(a) })` | the last place of `a` in the text: move | E0507 | one object three times in `out` | R1: a use in a lambda body is never a last use |
| C13 | L (A9) | `fn depth(x: Big, n: int): int { ...; return depth(x, n - 1) }` | "owned when the body stores it"; the recursive call is a store only when `x` is owned | both answers compile | - | R2: the least answer. 0 clones against 1 clone for each outside call (`ok_recursion_modes.rs`) |
| C14a | (pass bug) | program 8 `drain` with no copy before the loop | - | compiles; panics | - | shows that rustc does not check the pass for a top-level `let` |
| C14b | L | `fn each(f) { for (const job of queue) { f(job) } }` and `f` calls `enqueue` | the summary of `each` has no write of `queue` | compiles; panics | - | R5: a call of an unknown function value may change every shared variable |
| C15 | L | `fn bumpThenTrap(&n: int) { n = n + 1; trap("boom") }` on a top-level `counter`, in a task that the server survives | VAL6 mapping and ERR3 | prints 1 | prints 0 (the store back never runs) | R12: the value after a trap is valid and not fixed |
| C16a | L | `const s = sessions.get(id)!; await pause(); return s.user` while another task renames | no statement of the function changes `sessions`: alias | compiles; panics | prints "changed", expected "ana" | R5: an `await` may change every shared variable: copy. A view of a local across `await` is fine |
| C16b | L | `spawn bump(&count)` | no rule | E0502, E0597 | - | error X4 |
| C18 | L (A8) | `bump(&state.total, state.items.length)`; `swapParts(&p.x, &p.y)`; `recount` | "the same variable": error or copy | compiles, correct | - | R4: paths. rustc accepts all three with no copy |
| C19 | I (A3) | `const first = todos[0]; todos[i].done = true; print(first.done)` | the element `todos[0]` is not changed: alias | E0502 (with `push`) | prints true, expected false | R4: an index matches every index: copy |
| C20 | I | `const snapshot = user; visit(); print(snapshot.visits)` (`visit` captured `user`) | no statement changes `user`: alias | not run (a `Ref` held across `visit()`: the shape of C14a) | prints 1, expected 0 | R7: a cell is a shared variable: copy |
| C21 | L | `fn load(): Result<State, string> { return cached }` ... `let s = try load(); s.items.push(2)` | an enum is shared (VAL3); the payload of a temporary moves (VAL4) | prints "2 2" | prints "2 3" and changes `cached` | R8 |

Totals. TypeScript: 12 alias bugs (C01, C02, C03, C04, C06, C07, C08, C10, C12, C19, C20, C21) and 3 other wrong
or different results (C09c, C15, C16a). Rust: 13 rejections (C01, C02, C03, C04, C05a, C05b, C06, C07, C11a, C11c,
C12, C16b, C19), 2 rejections that agree with VAL6 (C09a, C09b), and 4 programs that compile and panic (C09c,
C14a, C14b, C16a).

Three things follow.

1. **TypeScript has no checker.** `deno check` accepts all twelve alias bugs. The only guard is a test like
   `tools/alias-test.ts`. It should become a test mode of the TypeScript and Kotlin emitters.
2. **rustc checks local variables only.** A shared variable is behind a `RefCell`, and `RefCell` checks at run
   time. The pass must be right there by itself.
3. **Three rules are needed in any case**, whatever the wording: places instead of variables (R1, R4), shared
   types by content instead of by kind (R8), and a rule for every way a function can reach a variable that it did
   not get as an argument (R5, R7).

Moves that the refined rules predict and that rustc accepts with no clone are in `counter/rust/ok_moves.rs`:
a spread of an owned parameter, a payload that moves out of an owned enum, an immutable insert into a tree with no
clone, a move in one branch and a read in the other, `s = reduce(s, a)` in a loop, two fields that move out of one
local.

## 5. Measurements

Machine: Intel Core i9-10850K, Linux, governor `powersave`. rustc flags: `--edition 2024 -C opt-level=3
-C codegen-units=1 -C panic=unwind`. The Rust programs run with `MALLOC_TRIM_THRESHOLD_`, `MALLOC_TOP_PAD_` and
`MALLOC_MMAP_THRESHOLD_` set, so that glibc keeps freed memory; without them the history tasks pay page faults in
every run and vary by 40%. Each number is the best of 9 runs (reducer, state machine) or the best of 15 runs of 200
pages (SSR). Raw output: `results/bench.txt`. Repeat with `tools/bench.sh`. Numbers below 1 µs and the TypeScript
SSR numbers move by about 10% between runs.

Names: **letter** is `rust/` and `ts/` (draft 1). **refined** is section 2. **hand** is idiomatic code in `bench/`.

### 5.1 Reducer, no history (200 actions on 10,000 items), µs for one action

| Form | Rust | Bun | Node |
|---|---|---|---|
| change in place (`apply`), generated (letter = refined) | 0.07 | 0.20 | 0.29 |
| change in place, hand | 0.08 | 0.20 | 0.36 |
| immutable style (`reduce`), letter | 1029.51 | 199.63 | 179.71 |
| immutable style, refined | 28.02 | 72.20 | 80.10 |
| immutable style, hand (`map` and spread) | (the refined code) | 72.22 | 80.60 |
| immutable style, hand (`slice`, one new item) | - | 11.92 | 5.78 |
| hand, by value, changes one element | 0.08 | - | - |

- Change in place: generated = hand (1.0x).
- Immutable style by the letter: **2.8x (Bun) and 2.2x (Node) slower than hand `map`; 37x slower than refined in
  Rust.** Refined: 1.00x and 0.99x of hand `map`.
- In Rust the refined code is what a Rust developer writes for this source (`into_iter().map().collect()`): 2.8 ns
  for each item. A developer who may change the algorithm changes one element: that is style 1, and it is equal.
- `slice` style is 6x (Bun) to 14x (Node) faster than `map` style. A developer can write it in Canoa too
  (`let items = state.items; items[id] = ...`), but then the copy of `items` is a deep copy, not a `slice`.
  See 5.2.

### 5.2 Reducer with a history (50 actions, every old state is kept), µs for one action

| Form | Rust | Bun | Node |
|---|---|---|---|
| in place and `log.push(state)`, generated (letter = refined) | 586.66 | 170.08 | 485.78 |
| immutable style and `history.push(state)`, letter | 1765.36 | 353.29 | 734.63 |
| immutable style, refined | 659.00 | 228.21 | 521.15 |
| hand, clone for each step | 653.89 | - | - |
| hand, `Rc` sharing of items | 40.64 | - | - |
| hand, `map` and spread (items are shared) | - | 68.81 | 81.57 |
| hand, `slice` (items are shared) | - | 9.65 | 8.46 |
| R10: immutable `Item`, immutable style | - | 66.22 | 87.21 |
| R10: immutable `Item`, in place (an element is replaced) | - | 9.80 | 5.99 |

- The best form that draft 1 can generate (in place, one deep copy for each step) against hand `map`:
  **2.5x (Bun), 6.0x (Node)**. Against hand `slice`: **18x and 57x**. In Rust: equal to hand code that clones
  (0.9x to 1.0x), and **14x slower than hand code that shares items with `Rc`**.
- This copy is line 128 of program 3. It is not a defect of the pass. Two live bindings (`c` and an element of
  `history`) each need a value, and a static model without shared immutable data has no other answer.
- With immutable `Item` (R10, `bench/reducer-g2.ts`): 0.96x and 1.07x of hand `map`; 1.02x and 0.71x of hand
  `slice`.
- One deep copy of the 10,000 items costs 587 µs in Rust, 170 µs on Bun and 486 µs on Node. Rust pays four
  allocations for each item (a `String`, a `Vec`, two `String`s in it); TypeScript shares the strings.

One deep copy of the 10,000 items in Rust, with other representations (µs):

| `String`, `Vec<String>` (TGT3) | `Arc<str>`, `Vec<Arc<str>>` | `Rc<str>`, `Rc<[Rc<str>]>` | `Vec<Arc<Item>>` | `Vec<Rc<Item>>` |
|---|---|---|---|---|
| 634.90 | 258.48 | 49.11 | 79.14 | 28.01 |

### 5.3 `recount`: a loop over one field, a change of another field (100 calls), µs for one call

| Form | Rust | Bun | Node |
|---|---|---|---|
| letter (copy of the array, by root) | 942.71 | 219.31 | 160.83 |
| refined (by path) | 8.44 | 20.01 | 19.97 |
| hand | 8.15 | 17.72 | 13.38 |

Letter against hand: **116x (Rust), 12x (Bun), 12x (Node)**. Refined: 1.04x, 1.13x, 1.49x. The rest of the gap is
the program, not the pass: the source writes `state.total` in every round and the hand code adds into a local.

### 5.4 State machine with a large payload (a draft of 10,000 lines, 200 `Type` events), µs for one event

| Form | Rust | Bun | Node |
|---|---|---|---|
| `doc = step(doc, event)`, letter (the payload is copied) | 243.99 | 12.36 | 12.66 |
| the same, refined (the payload moves) | 0.05 | 0.01 | 0.06 |
| the enum is a field of an `&` record (`editor.doc = step(editor.doc, event)`): copy under both rule sets | 244.99 | 12.57 | 17.27 |
| the same field, payload changed in place (not legal under TYP3) | 0.05 | 0.01 | 0.06 |

The third row is a limit of R3: nothing moves out of an `&` parameter. With TYP3 ("an enum is replaced as a
whole") a state machine that lives in a field of a larger state copies its payload at every step. The fix is in
TYP3, not in the pass: allow a change in place of a payload field after narrowing, on a `let` and through `&`.

### 5.5 Server-side rendering (1,000 rows, 94,277 characters), µs for one page

| Form | Rust | Bun | Node |
|---|---|---|---|
| letter | 269.9 | 291.0 | 259.3 |
| refined (R9, and `toString` moves) | 151.6 | (same code) | (same code) |
| hand, the same escape algorithm | 136.8 | - | - |
| hand | 98.8 | 221.1 (`+=`) / 223.8 (`join`) | 206.7 (`+=`) / 234.7 (`join`) |

- Rust: letter 2.73x of hand; refined 1.53x of hand and **1.11x of hand with the same escape algorithm**. The rest
  is the escape function of the program (four `includes` and four `replaceAll` against one pass).
- TypeScript: 1.32x (Bun) and 1.25x (Node) of hand `+=`. The same page taken apart (`bench/ssr-writer-variants.ts`,
  Bun / Node): object writer and four `includes` 258.3 / 262.3; object writer and one regular expression
  239.2 / 229.4; hand structure with four `includes` 228.9 / 227.8; a string passed through returns 285.0 / 252.4;
  an array of parts and `join` 275.6 / 322.7. So the writer object costs about 1.13x, it is the best of the three
  writer shapes, and the rest is the escape check.
- No row and no field is copied on either target. The ownership rules cost nothing here.

### 5.6 Summary of the ratios (generated time / hand-written time)

| Task | Letter | Refined |
|---|---|---|
| reducer, in place | 1.0x | 1.0x |
| reducer, immutable style, TypeScript | 2.2x to 2.8x | 1.0x |
| reducer, immutable style, Rust | 37x of refined | = hand for the same algorithm |
| reducer with history, TypeScript | 2.5x to 6.0x (`map`), 18x to 57x (`slice`) | the same; with R10: 0.7x to 1.1x |
| reducer with history, Rust | 0.9x of hand clone, 14x of hand `Rc` | the same |
| `recount` | 12x to 116x | 1.0x to 1.5x |
| state machine with a large payload | 200x to 5,000x | 1.0x for a local; no gain for a field (TYP3) |
| SSR, Rust | 2.7x | 1.5x (1.1x with the same escape algorithm) |
| SSR, TypeScript | 1.25x to 1.32x | the same |

## 6. Limits of this lab

- Swift and Kotlin were not run. Part 2 must check at least: the copy functions of Kotlin; `inout` and the
  exclusivity check of Swift for a top-level `let` (R4 assumes "by root" there); a loop that changes its array in
  Kotlin; the order of evaluation of `&` arguments on both.
- The "generated" code was written by hand, by one reader of the draft. A second reader can choose other readings.
  That is the point of the table in section 1.4.
- The alias test checks the points where the programs call `probe(...)`. It is a test, not a proof.
- The async probes use a hand-made executor (Rust) and `setTimeout` (TypeScript), not tokio.
- R10 was measured in TypeScript only. In Rust it needs `Rc<Item>` or `Arc<Item>`; the table in 5.2 gives the cost
  of a copy for both.
- The numbers are from one machine and one day.

## Part 2: Swift, Kotlin, and review

Status: done. Part 2 wrote the eight programs by hand as the Swift emitter and the Kotlin emitter would print
them, measured programs 3, 4 and 7 against hand-written Swift and Kotlin, and reviewed the pass of part 1 as an
adversary. Tags `[S…]` and `[K…]` are findings of the Swift and Kotlin code. Tags `[P2-C…]` are counter-examples
of the review. Every number below was printed by a program of this lab.

**Result in one paragraph.** The model holds on four targets. Swift and Kotlin need no new ownership rule. The
review found four real holes in the algorithm of part 1 and five cases that it does not define; each has a
program that fails and a fix of a few lines. The claim "the four emitters only print" holds after three additions
to the IR. One rule of part 1 (`overlap` by path) was too fine for Rust and Swift when a path passes through an
index, and one summary rule (`extern fn`) was not sound.

### P2.1 Files and how to run

| Path | Content |
|---|---|
| `swift/cn_rt.swift`, `swift/NN-name.swift` | the lab runtime and the eight programs, draft 1 by the letter |
| `kotlin/cn_rt.kt`, `kotlin/NN-name.kt` | the same for Kotlin |
| `refined/swift/07-state-machine.swift`, `refined/kotlin/07-state-machine.kt` | program 7 with the refined rules (moved payload, R8) |
| `bench/reducer_bench.swift`, `bench/ssr_bench.swift`, `bench/BenchP2.kt` | generated forms (letter, refined) against hand-written code |
| `counter/swift/probes.swift`, `counter/swift/p2c1-two-amp-through-index.swift`, `counter/kotlin/Probes.kt` | what each target does at run time |
| `counter/rust/p2c*.rs`, `counter/p2*.ts` | the counter-examples of the review on Rust and TypeScript |
| `tools/run-p2.sh`, `tools/bench-p2.sh`, `tools/run-counter-p2.sh` | build and run; output under the scratch folder, never in the repository |
| `results/bench-swift-kotlin.txt`, `results/counter-swift-kotlin.txt` | raw output |

Tools: Swift 6.4.2 with `-swift-version 6 -parse-as-library -O -warnings-as-errors`; the Kotlin compiler 2.4.10
with `-language-version 2.2 -api-version 2.2 -Werror` on OpenJDK 25.0.5.1; rustc 1.100.1; Bun 1.4.5. Machine: as
part 1 (Intel Core i9-10850K, Linux, governor `powersave`). Android and macOS were not run.

`tools/run-p2.sh`: 18 of 18 lines `ok` (eight programs on two targets, and program 7 refined on two targets).
Every Swift declaration states its isolation and no file gives a warning. The Kotlin files use `class` with `var`
fields and generated `copy`, `equals`, `hashCode`, `sealed interface` for enums, `Long`, `MutableList`,
`LinkedHashMap`, `LinkedHashSet`, `StringBuilder`.

### P2.2 Swift: what the rules give and what they do not

Swift is the easy target for meaning and the hard one for speed.

- **[S1] Swift has no views and no copy function.** `Alias`, `Copy`, `CopiedBefore`, a `View` loop and a
  `Snapshot` loop print as the plain expression. A copy is a retain of each buffer; the bytes are copied at the
  first write (copy on write). Swift reads a read-only argument before a later argument runs, so
  `sizeThen(queue, grow())` is right with no text (probe f). `for x in xs` takes its own reference, so a loop
  that changes its array is right with no text (probes g, h, k). A type parameter needs no copy function (F6-1 does not apply). All eight programs give
  the expected output with zero lines of ownership text.
- **[S2] A wrong fact cannot be seen on Swift.** Because every fact prints the same text, Swift never shows an
  alias bug. It cannot test the pass. It shows only the cost.
- **[S3] The cost: Swift pays the price of the letter unless three move facts are printed.** Measured on the
  state machine with a payload of 10,000 lines (task E, µs for each event):

  | Swift text | µs |
  |---|---|
  | borrowed parameter, `var next = draft` | 67.31 |
  | owned parameter printed as `consuming` (the text of `swift/07`) | 67.69 |
  | the same, with `consume doc` at the call | 67.68 |
  | moved payload printed as `switch consume doc` with `var` bindings | 0.00 |
  | a second destructuring in the arm that moves (the Rust form of part 1) | 0.02 |
  | field of an `&` record: bind, change, store back | 67.45 |
  | field of an `&` record: bind, **empty the field**, change, store back | 0.01 |

  So: (1) a moved payload must print as `switch consume x`; an arm that uses the whole value again builds it from
  the bindings (`refined/swift/07`). (2) A change of a payload in place (the option for TYP3) has no Swift place:
  the emitter prints "bind, empty the field, change, store back". (3) An owned parameter prints as `consuming`.
  `consume` at the call changes nothing: the optimizer forwards the last use (7.19 and 7.25 µs).
- **[S4] `map` in the immutable style is slow in Swift.** `state.items.map { … }` builds a new array and retains
  every item: 382.51 µs for each action. The refined facts (owned `state`, a consuming `map` with the same element
  type) let the emitter print a loop in place on the `consuming` parameter: 7.19 µs. Hand-written "copy, then
  change" costs 101.39 µs; hand-written `consuming` code costs 0.05 µs. So the Swift emitter must use the
  `consuming` mark of the prelude call. The letter and the refined rules print the same `map` text when it does
  not.
- **[S5] Exclusivity is checked at run time, by the whole variable.** This confirms R4 ("for a shared variable
  the root decides"). `bump(&state.total, state.items.count)` is fine: the value argument is read before the
  access starts (probe a). `&state.total` while the callee reads or writes another field of the same top-level
  variable stops the program: "Simultaneous accesses", status 134 (probes b, c, e, i). The same for a captured
  variable (probe j) and for C09c (probe d; with copy in, copy out it prints 1, probe d2). A path rule for shared
  variables would be a crash in Swift.
- **[S6] The natural Swift loop is wrong for `MutCopyInOut`.** `for (&x of queue)` over a top-level array whose
  body calls a function that changes `queue`: the loop by index keeps the element that the callee added
  (`[2, 4, 10, 0]`, probe r); copy in, copy out loses it (`[2, 4, 10]`, probe r2), as Rust does. The emitter must
  print the fact, not the natural form.
- **[S7] ASY3 needs two more sentences.** A method of a `nonisolated` type must be `@MainActor` (it may read
  module state); this compiles. A function type that is stored in a record, returned or bound to a name must be
  written `@MainActor (…) -> T`: only then is the record `Sendable`, and a `@Sendable` closure cannot change a
  captured `var`. A parameter that is only called is a plain function type. A record with a function field is not
  `Equatable` (F5-3 holds).
- **[S8] Closures need no cell text.** Swift captures the variable itself. `Cell`, `StackCell`, `ShareCell` and
  `changes_captures` print nothing.
- **[S9] Runtime notes (TGT4).** The ordered map and set must be `Sendable` and `Equatable` under conditions, or
  no record that holds one is. `Result` must be an enum of the runtime (Swift's needs an `Error`). A byte writer
  cannot give its bytes to a `String`: `toString` copies (R6 has no Swift form); it is still the faster writer
  (374.7 µs for the page against 455.1 µs with a `String` buffer). `buf.append(contentsOf: s.utf8)` walks the
  bytes one by one; the writer must use the contiguous storage. `replacing` of the Swift library makes the page
  2.2x slower (821.6 against 374.7 µs); the runtime needs its own `replaceAll`. `rounded()` does not link on Linux
  without a C library import. A spread has no Swift form (every field is printed). A public type needs a written
  `init`. Swift does not narrow: every use after `x != nil` prints `x!`.

Swift form of R10 (asked by part 1): a plain `struct`. A copy of 10,000 items already costs what the `Rc` form
costs in Rust (51.50 µs; Rust 49.11 µs). A `final class` with `let` fields makes the history cheaper (84.03
against 126.68 µs for each action: the array holds 8 bytes for each item in place of 48) and a change of one item
dearer (1.17 against 0.05 µs). Keep the `struct` in [0.1].

### P2.3 Kotlin: what the rules give and what they do not

Kotlin behaves like TypeScript: every hole of part 1 exists here too.

- **[K1] `&` on a value that cannot change in place.** A Kotlin parameter is a `val`: the emitter renames the
  parameter, opens a local `var` and returns it. The rule "a record, array, map or set is passed itself" leaves
  open which other types are stored back. The lab needs: numbers, `bool`, `string`, **enums, optionals, tuples and
  values of a type parameter** (a sealed class object cannot become another variant). With a result, or with two
  such parameters, the function needs a holder. Measured on HotSpot for `fn take(&n: int, by: int): bool`:
  generated holder class 0.35 ns for each call, `Pair` (boxed) 0.67 ns, a cell from the caller 0.38 ns. All are
  removed by the JIT when the call is inlined. Android was not measured.
- **[K2] Copy functions.** `copy()` on every record class; `ArrayList(xs)` for a list of shared values; a runtime
  helper with a lambda for a list of records; a hidden parameter `copyT: (T) -> T` for a generic function (F6-1
  holds; the caller passes `Member::copy`). An enum with a changeable part needs a copy function too (R8): with
  the refined move of a payload and the shared enum object of draft 1, program 7 prints `editing a: 1|2` in place
  of `editing a: 1` (last lines of `results/counter-swift-kotlin.txt`). That is C08 of part 1, now on Kotlin.
- **[K3] A loop that changes its own list.** Without the `Snapshot` fact the JVM throws
  `ConcurrentModificationException` when the length changes, and gives a wrong value with no exception when an
  element changes (10 in place of 0). So a wrong `View` fact is loud in Kotlin for one half of the cases.
- **[K4] Aliases need the same facts as TypeScript.** `rd(p, bump())` with the object itself prints 11 (reference
  2): `CopiedBefore` is needed.
- **[K5] Smaller points (TGT5).** `int[]` is `MutableList<Long>`: every element is boxed, and `(Long) -> Long` is
  a `Function1` that boxes. An index is a `Long`: the conversion to `Int` must check (`Math.toIntExact`), or 2^32
  becomes 0. Kotlin warns "condition is always 'true'" for `current != null` after an assignment: generated files
  need a file-level `@Suppress` list, or `-Werror` cannot be used. `TextWriter` is the `StringBuilder` itself;
  `toString` copies (R6 has no JVM form). A lambda captures a `var` itself: no cell text.

### P2.4 Measurements

µs for each action, call or event. Best of 9 runs (Kotlin after 3 runs to warm up). Rust and Bun are the numbers
of part 1.

| Task | Swift | Kotlin | Rust | Bun |
|---|---|---|---|---|
| A reducer, in place (generated = hand) | 0.05 | 0.21 | 0.07 | 0.20 |
| A immutable style, letter | 382.51 | 153.71 | 1029.51 | 199.63 |
| A immutable style, refined | 382.51 as `map`; 7.19 as a loop in place | 37.34 as `mapTo`; 10.93 as a loop in place | 28.02 | 72.20 |
| A immutable style, hand | 101.39 (copy, then change); 0.05 (`consuming`) | 34.94 (data class, `map`); 4.58 (list copy) | 72.22; 11.92 | 80.60; 5.78 |
| B history, in place and a copy | 126.68 | 149.43 | 586.66 | 170.08 |
| B history, immutable, letter | 409.03 | 324.71 | 1765.36 | 353.29 |
| B history, immutable, refined | 140.16 | 192.11 | 659.00 | 228.21 |
| B history, hand | 129.69 | 39.84 (`map`, sharing); 6.25 (list copy, sharing) | 653.89; 40.64 (`Rc`) | 68.81; 9.65 |
| C `recount`, letter | 6.43 (same text) | 177.61 | 942.71 | 219.31 |
| C `recount`, refined | 6.43 (hand 6.54) | 19.79 | 8.44 | 20.01 |
| D one copy of 10,000 items | 51.50 (copy on write) | 187.34 (deep) | 634.90; 49.11 (`Rc`) | |
| E state machine, letter | 67.69 | 8.28 | 243.99 | 12.36 |
| E state machine, refined | 0.00 | 0.03 | 0.05 | 0.01 |
| E field of an `&` record | 66.58 | 8.19 | 244.99 | 12.57 |
| E field, changed in place (TYP3) | 0.01 | 0.03 | 0.05 | 0.01 |

SSR, µs for one page of 94,277 characters, best of 15:

| Form | Swift | Kotlin |
|---|---|---|
| generated, letter (template string, then a copy) | 562.3 | 228.7 |
| generated, refined (R9: parts into the writer) | 374.7 | 188.9 |
| hand, first try (`String` and `+=`; `buildString` with templates) | 1450.6 | 250.3 |
| hand, tuned (sized buffer, escape in one pass) | 287.3 | 209.8 |

What the numbers say:

1. **Kotlin repeats TypeScript.** Refined code is 1.07x of hand-written `map` code (37.34 against 34.94) and the
   letter is 4.4x. `recount` by the letter is 9.0x. The state machine by the letter is 276x. SSR refined is 0.90x
   of tuned hand code.
2. **The history is the open cost on Kotlin too:** 149.43 and 192.11 µs against 39.84 µs for hand-written sharing
   (3.8x and 4.8x) and 6.25 µs for a list copy (24x and 31x). R10 is needed for Kotlin as for TypeScript.
3. **Swift has the history for free and pays for moves that are not printed.** History: 126.68 µs, equal to hand
   code (129.69). Missing move forms: 67 µs against less than 0.01 µs for one event [S3], and 382.51 against 7.19
   µs for one action [S4].
4. **SSR in Swift:** refined is 1.30x of tuned hand code and 3.9x faster than the first hand form. The letter is
   1.96x.

Budgets that the lab supports for TEST4: Kotlin as TypeScript (reducer in place 1.1x, immutable style 1.2x,
`recount` 1.5x, SSR 1.1x). Swift: reducer in place 1.1x; state machine 1.1x with the forms of [S3]; SSR 1.4x of
tuned code. The Swift immutable reducer has no fair hand form: 7.19 µs is the price of the scan that the Canoa
source asks for.

### P2.5 Review of the pass: what it handles wrongly

Each case names the section of the pass in `survey/critique-ownership-model.md`.

**[P2-C1] `overlap` after an index (4.4). Rust: four borrow errors. Swift: a compile error.**
`overlap(p, q)` is "one path is a prefix of the other". `grid.Index.cells` and `grid.Index.count` have no prefix
relation, so:

```canoa
const cells = grid[0].cells                                         // a view
grid[1].count = 5                                                   // "no overlap": the view stays
for (const c of grid[0].cells) { grid[0].total = grid[0].total + c.v }   // loop = View
swap2(&grid[0].count, &grid[1].total)                               // no error X1
addInto(&grid[1].count, grid[0].cells)                              // View and MutDirect
```

rustc rejects all four: E0502, E0502, E0499, E0502 (`counter/rust/p2c1_index_then_field.rs`); an index borrows
the whole `Vec`. swiftc rejects the third: "overlapping accesses to 'grid'". TypeScript runs the same facts and
prints the right result (`2`, `9 3 8 0`): these aliases are safe with a garbage collector and not in Rust. This
is the one decision of the pass that depends on the target. It must not: X1 is a compile error, and an error
must be the same on four targets. Fix: cut both paths after their first index or map-entry step
(`p2c1_ok_cut_at_index.rs` prints `2`, `9 3 8 0`).

**[P2-C2] `extern fn` has an empty summary (4.6). TypeScript and Kotlin: alias bug. Swift: stopped at run time.**
"An `extern fn`: … no `reads` and no `writes`", and `unknown` is false. One extern function keeps a lambda,
another runs it:

```canoa
onTick(() => { scores.push(4) })
const before = scores          // a view: `runTicks()` has an empty summary
runTicks()
print(`${before.length} ${scores.length}`)     // reference "3 4"
```

TypeScript and Kotlin print `4 4`. With `fn addAll(&xs: int[]) { runTicks(); xs.push(0) }` and
`addAll(&scores)` the pass gives `MutDirect`, and Swift stops with "Simultaneous accesses", status 134 (probe o).
Rust would panic with "already borrowed". Fix: `unknown` is true for an `extern fn`.

**[P2-C3] The initializer of a top-level `const` has effects (4.15, VAL8). Swift: stopped at run time.**
"A top-level `const` is initialized at its first use." `const label = makeLabel()` reads the top-level
`counter`. `fn describe(&n: int) { n = n + 1; print(label) }` has `reads = {}` for `counter`, so
`describe(&counter)` is `MutDirect`. The first use of `label` runs inside the access: status 134 (probe p). Fix:
a use of a top-level `const` adds the effects of its initializer.

**[P2-C5] `MutCopyInOut` is not one thing on four targets (4.17, VAL6).** `bumpBox(&box)` where the callee also
writes the top-level record `box` by its name. Rust and Swift with copy in, copy out print 2 (probe q; the
variable itself stops the program, probe q2). VAL6 says "in TypeScript and Kotlin a record is passed itself":
both print 12. With a real copy and a store back both print 2. Part 1 tested this with an `int` only. Fix: the
fact has one expansion on every target. The same holds for a `for (&x of …)` loop [S6].

### P2.6 Review of the pass: what it does not define

- **[P2-C6] A projection of a temporary (4.4).** `const first = makeList().first()!` and `makeList()[1]`. As a
  view: rustc E0716. As a move out of an index: E0507 (`counter/rust/p2c6_view_of_temporary.rs`). The other
  targets accept both. Rule: a projection of a temporary is a temporary; the binding is an Owner; a field or
  payload step moves the part; an index or entry step uses a consuming form of the prelude (`p2c6_ok.rs`).
- **[P2-C4] "Changes after the capture" (4.14, VAL7).** `for (…) { n = n + 1; fs.push(() => n) }`: the change is
  written before the lambda and runs after it. Read as text order, `n` is no cell and Rust prints 1; TypeScript,
  Kotlin and Swift capture the variable and print 3. Rule: "at a node that the creation of the lambda can reach".
- **The order of evaluation has two texts.** VAL6 (part 1): "the values of the other arguments are evaluated
  first; then the `&` accesses start". Section 4.2: "the place of each `&` argument is located first (its index
  values are evaluated), then the values of the other arguments". They differ for `set2(v(), &xs[i()])`. Swift
  prints `v i` by itself (probe n). TypeScript and Kotlin run what the emitter writes first, so source order
  needs no extra rule there. Rule: strict left to right, accesses last. Rust needs a temporary only in the case
  that 4.12 already names.
- **Step 5 of 4.8 uses `range(b)` before step 6 computes liveness.** `range(b)` is the liveness of the binding
  alone and needs no kinds. Say so, or the two steps look circular.
- **"Dead after" for a consuming prelude method (4.12).** After which node? It must be the node of the receiver:
  the call node uses every place that a lambda argument uses. With the other reading `xs.map((x) => x + xs.length)`
  consumes `xs` while the lambda reads it.
- **W1 is silent for a lambda value.** `apply(&total, bump)` where `bump` is a lambda value that writes the cell
  `total`: copy in, copy out, and the write of `bump` is lost with no warning. W1 should also fire when an
  argument is a function value that captures the variable.
- **Swift isolation of methods and of function types** [S7], and **the list of types that are stored back** in
  TypeScript and Kotlin [K1].

### P2.7 A simpler formulation

**One rule for views.** Sections 4.8 (a `const` view), 4.12 (`copy_before`), 4.13 (`View` or `Snapshot`; `View`
or `Copied`) state the same test four times with different words. Part 2 checked them clause by clause: they are
equal, except that 4.12 is more exact for a lambda written at the call. One definition gives the same facts:

```
view(p, R) is valid  iff  stable(p, R);  else the value is copied at the first node of R

  const b = e (Candidate)          p = place(e)                  R = range(b)
  read-only argument a of call c   p = place(a)                  R = the nodes after a, up to and with c
  for (const x of P)               p = place(P).Index            R = the body
  pattern binding b of match (P)   p = place(P).Payload(V, n)    R = the nodes of the arm where b is live

may_change(n, p):
  p.root is Param:                                                            never
  n assigns a place q, or passes q in a Mut context, with overlap(p, q)
  n is a call c with summary s:
      a lambda written as an argument of c has a body with a node that may_change p
      shared_root(p.root) and (s.unknown or p.root in s.writes or s.awaits
                               or s calls an argument that is not a lambda written at c)
  n is a call of a function value, or an `await`, and shared_root(p.root)
```

`copy_before` of 4.12 becomes `not stable(place(a), R)`. The moved binding of 4.13 stays as it is.

**Strict left to right** (above) removes the special order of 4.2.

### P2.8 "The four emitters only print": where the target matters

| Point | Depends on the target? | How the IR carries it |
|---|---|---|
| Overlap of two paths through an index [P2-C1] | yes in part 1: safe with a garbage collector, rejected by Rust and Swift | one conservative `overlap`; no per-target bit, because X1 is an error |
| A view of a projection of a temporary [P2-C6] | yes: only Rust ends the temporary | the binding is an Owner on every target |
| A capture of a value that nobody changes afterwards | yes: TypeScript, Kotlin and Swift can share it; Rust must copy | new bit `frozen` on the `Copy` fact (below) |
| `MutCopyInOut` [P2-C5, S6] | the natural text differs on three targets | one expansion, written in 4.17 |
| A moved payload, an owned parameter, a consuming `map`, a payload changed in place [S3, S4] | Swift needs its own text | the facts exist (`Moved`, mode, `consuming`); 4.17 lists the Swift forms; one new fact on a `match`: `consumed` |
| Store back for `&` [K1] | TypeScript and Kotlin | the type decides; 4.17 lists the types |
| Cells, hidden copy parameters | Rust; TypeScript and Kotlin | facts exist; Swift prints nothing |

**The `frozen` bit.** `const items = load(); onClick(() => show(items)); render(items)`: by 4.14 the capture is
a store, `items` is live after it, so it is a copy. In Rust that is right. In TypeScript and Kotlin it is a deep
copy for each lambda (187.34 µs for 10,000 items in Kotlin, task D) that hand-written code never pays. Sharing is
safe there when nobody can change the value afterwards. The pass can prove it; the emitter cannot.

```
frozen(a Copy of place p into a capture of lambda L, at node n) =
  p.root is an Owner Local
  and no node that n can reach assigns p, changes p in place, passes p in a Mut context or stores p
  and the body of L only reads the captured value
```

Rust prints `.clone()`. TypeScript, Kotlin and Swift print the plain capture. The copy count of VAL9 stays one
number: a `frozen` copy is listed with its own reason. Not measured as a workload; the price is the one of task D.

**What each target can check.** Rust: the compiler proves every fact about locals (13 rejections in part 1, 6
here). Kotlin: a wrong loop fact throws when the length changes. Swift: status 134 for a wrong `MutDirect` on a
shared variable; nothing for views [S2]. TypeScript: nothing. So the conformance suite must run every program
under the interpreter that copies, and the Rust build of the suite is the proof for locals.

### P2.9 The corrected algorithm

Changes to section 4 of `survey/critique-ownership-model.md`. Everything else stays.

**4.2 Evaluation order.** Replace the text with:

> Left to right, in source order. The receiver and every argument are evaluated in turn. For an `&` argument
> (and a `&self` receiver) this evaluates the index and key values of its place; the access does not start. When
> every argument is evaluated, the `&` accesses start, then the call runs. A value argument that reads a place
> overlapping an `&` argument is a temporary before the call.

**4.4 Places.** Replace `overlap` and add the temporary rule:

```
cut(steps)     = the steps up to and with the first Index or Entry step
overlap(p, q)  = p.root == q.root and
                 (shared_root(p.root) or cut(p.steps) is a prefix of cut(q.steps)
                                      or cut(q.steps) is a prefix of cut(p.steps))
```

> A projection (`.f`, `[i]`, `.get(k)`, `!`, a prelude projection) of a temporary is a temporary. A binding of it
> is an Owner. A Field, Payload, Elem or Some step moves the part out. An Index or Entry step uses the consuming
> form of the prelude, which traps as `xs[i]` does.

**4.6 Summaries.** Replace the `extern fn` sentence with:

> An `extern fn`: modes as declared; every function parameter is called and kept (`only_called` false);
> `unknown` is true. A declaration can state that the function keeps no lambda and runs no Canoa code except its
> own lambda arguments; then `unknown` is false.

**4.8 One function.** Step 5: "`range(b)` is the liveness of the binding `b` alone; it is computed before this
step and does not depend on the kinds." Steps 5 and 7 use the one rule of P2.7.

**4.12 Calls.** `copy_before = not stable(place(a), R)` with `R` of P2.7. The consuming form: "a receiver that is
a temporary, or `movable` and dead after **the node of the receiver**".
`MutCopyInOut` also when `s` is an `extern fn` (by `unknown`). W1 also when an argument is a function value that
captures the variable.

**4.14 Closures.** Replace the definition of cells:

```
cells = { v | v is a `let` of f, some Value lambda L captures v, and v is assigned or changed in place
              inside a lambda, or at a node that the creation of L can reach in the control-flow graph }
```

Add the `frozen` test of P2.8 to `capture[L, v]`.

**4.15 Effects.** Add:

```
a use of a top-level `const` c:   add the effects of the initializer of c
a call of an `extern fn`:         unknown = true (unless declared otherwise)
```

**4.17 What the IR carries.** Add two rows and replace the last paragraph:

| On | Fact |
|---|---|
| a `match` | `consumed`: the subject moves into the bindings; an arm that uses the whole subject again builds it from the bindings |
| a `Copy` on a capture | `frozen` |

> `MutCopyInOut` has one expansion on every target: copy the value into a temporary (`.clone()` in Rust, a plain
> assignment in Swift, the generated copy function in TypeScript and Kotlin), pass the temporary, assign it back
> at the return. A `for (&x of P)` loop with this fact copies `P`, loops over the copy and assigns it back.
>
> Print forms that are not decisions. Rust: `iter_mut()` or a loop by index; `..state` for a spread; a second
> destructuring for a moved payload. Swift: `consuming` for an owned parameter; `switch consume x` with `var`
> bindings for a `consumed` match; a loop in place for a consuming `map` with the same element type; "bind, empty
> the place, change, store back" for a change of a payload in place; the plain expression for `Alias`, `Copy`,
> `View`, `Snapshot` and `CopiedBefore`; no text for cells and for copy parameters. TypeScript and Kotlin: a
> record, an array, a map and a set are passed themselves to `&`; a number, `bool`, `string`, an enum, an
> optional, a tuple and a value of a type parameter are returned and stored back; with a result or with two such
> parameters the function returns a generated holder; a `Snapshot` is a copy before the loop.

### P2.10 Final rule changes for VAL1 to VAL11

The list of part 1 (section 2 of the critique) with the changes of part 2. **Bold** marks what part 2 changed.

**VAL1 [Owner].** Keep. Add the definition that VAL6, VAL7, VAL8 and TYP9 use:

> A **shared variable** is a top-level `let`, or a local `let` that a lambda value captures and that is changed
> inside a lambda **or at a point that the creation of the lambda can reach**.

**VAL2.** Keep. Add: "A `const` whose value is a string literal on every path is a view of the literal."

**VAL3.** Replace the last sentence with:

> One pass over the typed IR decides for every store: **move**, **alias** (a read-only view) or **copy**. "Copy" is
> always correct. The pass must prove a move or an alias. A declared thing (`const`, `&`, `async`) can give a
> compile error. An inferred thing (a parameter mode, an effect, "only called") never gives an error and never
> changes a result; it only removes copies.
> A type is **shared** when no part of a value can change: numbers, `bool`, `char`, `string`, function values, and
> enums, tuples and optionals whose parts are all shared. TypeScript and Kotlin never copy a value of a shared
> type. Every other type, also an enum or a tuple with a record or a collection inside, has a generated copy
> function, and its parts can move. The set of shared types is the same on four targets.
> A copy of a value of a type parameter uses the copy function of the real type (a bound in Rust, a hidden
> parameter in TypeScript and Kotlin, **nothing in Swift, where every copy is a plain expression**).

**VAL4.** Replace with:

> **Views.** A field or index access, `map.get(k)`, `find`, `x!`, a pattern binding and a loop variable give a
> **view**: a name for a place of another binding. A read-only parameter is a view. Reading never copies. A use of a
> view is a use of its place. **A projection of a temporary is a temporary: its binding owns the value.**
> **Stores.** A binding, an assignment, a field or element of a literal, an owned argument, `return`, a spread and
> a capture by a lambda value store a value. A store **moves** when the source is a temporary, or a place that is
> dead after the store and that is reached from an owner local through fields, payloads and tuple elements only
> (never through an index, a map entry, an `&` parameter or a shared variable). It **aliases** when the target is
> a `const` that is only read and no overlapping place can change before the last use of that `const`. Otherwise
> it **copies**.
> **Last use** is liveness on the control-flow graph, for each place. A use in a loop of a variable declared
> outside the loop, and a use in a lambda body, are never last uses.
> **Overlap.** Two places overlap when they have the same root and, **with both paths cut after their first index
> or map-entry step**, one path is a prefix of the other. A change of the length **or the order** of a collection
> is a write to the collection. For a shared variable the root decides.
> **One rule.** **A `const` view, a read-only argument, a loop variable and a pattern binding are views over a
> range: the life of the `const`, the rest of the call, the loop body, the arm. A view is valid when nothing in
> its range can change an overlapping place. Otherwise the value is copied at the start of the range.** A pattern
> binding is moved out in place of the copy when the matched variable is an owner whose old value is dead.

Reason text: "The Rust borrow checker checks the decisions about local variables. **Swift checks `&` on shared
variables at run time.** Nothing checks TypeScript, **and Kotlin checks only a loop whose list changes length**:
the conformance suite does (TEST)."

**VAL5.** Replace with the text of part 1, unchanged:

> A parameter is read-only by default. It is **owned** when the body stores the whole parameter on some path
> (a binding, an assignment, a field of a literal, an owned argument, `return`, a spread, a capture by a lambda
> value). A part that is stored is copied, and the parameter stays read-only. Modes are the least answer for
> functions that call each other: start read-only, repeat until nothing changes. The mode is part of the summary.
> A function value uses the read-only convention; a named function with an owned parameter that is used as a value
> gets an adapter that copies. A function result is owned by the caller. A prelude projection (`get`, `find`,
> `first`, `at`, `x!`) gives a view. The mode of a parameter of a `public` function is part of the public API:
> `canoa check` compares it with the recorded API and reports a change.

**VAL6.** Replace the exclusivity sentence and the mapping sentence with:

> **Order.** **The receiver and the arguments are evaluated left to right. For an `&` argument this evaluates the
> index and key values of its place. When every argument is evaluated, the `&` accesses start, then the call
> runs.** A read-only argument that overlaps an `&` argument of the same call is copied.
> **Errors**, all from the text of one function: two `&` arguments of one call overlap (the receiver of a `&self`
> method counts); a lambda argument names a place that overlaps an `&` argument of the same call; the body of
> `for (&x of xs)` uses a place that overlaps `xs`; `spawn f(&x)`; a shared variable passed with `&` to an `async`
> call; a lambda value captures an `&` parameter; `&` on a place that cannot change.
> **Shared variables: copy in, copy out.** When a shared variable, **or a part of it,** is passed with `&` and the
> callee may reach **the variable** by its name, the callee works on a copy that is stored back at the return, and
> the compiler warns that a write by name is lost. **"May reach": its summary reads or writes the variable, it
> calls a function value that is not a lambda written at the call, or it is an `extern fn`. The copy is a real
> copy on four targets, also for a record or a collection in TypeScript and Kotlin. The same rule holds for
> `for (&x of xs)` over a shared variable.** When the summaries show that the callee cannot reach it, the variable
> itself is passed.
> **After a trap**, a place that the trapped task was changing through `&` holds a valid value that this
> specification does not fix.
> **Mapping.** `&mut` in Rust, `inout` in Swift. **In TypeScript and Kotlin a record, an array, a map and a set
> are passed themselves; a value of every other type (a number, `bool`, `string`, an enum, an optional, a tuple, a
> value of a type parameter) is returned and stored back by the caller; a function with a result, or with two
> such parameters, returns a generated holder.**

Add `xs.swap(i, j)` to the prelude; the error for two `&` elements names it.

**VAL7.** Replace the third to fifth sentences with:

> A lambda written as an argument of a parameter that the callee only calls is a **direct** lambda: it borrows its
> captures. Every other lambda is a **lambda value**. A `let` that a lambda value captures and that is changed
> inside a lambda, **or at a point that the creation of the lambda can reach (a loop makes an earlier line
> reachable)**, is a **shared variable** and is stored as a cell **in Rust; the other targets capture the
> variable itself**. Every other capture of a lambda value is a store: shared, moved at the last use, or copied.
> **A copied capture is shared in TypeScript, Kotlin and Swift when neither the function nor the lambda changes
> or stores the value afterwards.** A view of a shared variable does not live across a call of a function value or
> an `await`; the compiler copies. When one direct lambda of a call writes a `let` that another argument of the
> same call uses, the `let` is a cell for that call, or the argument is copied.

**VAL8.** Replace the last sentence with:

> A top-level `let` is a shared variable. The summary of a function lists the top-level `let`s that it may read
> and may write, through every call. A call of a function value that is not a known lambda, **a call of an
> `extern fn` that does not declare the contrary,** and an `await`, may change every shared variable. **The first
> use of a top-level `const` runs its initializer: a function that uses the `const` has the effects of the
> initializer.** A view of a shared variable never lives across such a point; the compiler copies.

**VAL9.** Keep and extend: a reason code on each copy; golden files with the number of copies of each
conformance program; `count(f)` and a lint for `xs.filter(f).length`; warnings W1 and W2. **W1 also when an
argument is a function value that captures the variable. A `frozen` copy has its own reason. The golden numbers
are the same for Rust, TypeScript and Kotlin; Swift has no copy text.**

**VAL10.** Keep.

**VAL11.** Immutable record types (R10): decide before the freeze. **Kotlin confirms the need (history 3.8x to
4.8x of hand-written sharing). Swift form: a plain `struct`; nothing changes in the text.** Prelude projections
give views now. Later, each with a benchmark: `take(&place)`; a second entry point for the other mode;
persistent collections; `Rc<str>` in Rust; **`Rc` for a `frozen` value in Rust; a view through an index whose
element is known to be the same (`orders[i]` twice with one `i`); a loop over the first length in place of a
`Snapshot` when the body only appends; a `final class` for an immutable record in Swift.**

Related decisions that part 2 touches: **ASY3** (methods and stored function types are `@MainActor` in Swift
[S7]); **TGT4** (the Swift forms of P2.9, the runtime notes [S9]); **TGT5** (the store-back types and the holder
[K1], the copy function of an enum [K2], the checked index and the `@Suppress` list [K5]); **TYP3** (the change of
a payload in place has a form on every target: `&mut` binding in Rust, "empty the field first" in Swift, `var`
payload fields in Kotlin, a plain write in TypeScript); **STR4** ("`toString` moves the buffer" holds for Rust
only; Swift and the JVM copy); **TEST4** (budgets of P2.4).

### P2.11 What part 2 did not test

- Android (ART) and Swift on macOS. Every number is from the JVM of JDK 25 and from Swift on Linux.
- `async`, `spawn` and `await` on Swift and Kotlin.
- The `frozen` bit as a workload. The Rust side of [P2-C2] and [P2-C3] (expected: a `RefCell` panic).
- A real emitter. Every file is hand-written; a rule that looks printable here can still be awkward to print.
