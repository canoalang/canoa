# VAL. Values and memory

The ownership pass is written as an algorithm in the chapter `../language/values-and-ownership.md`, with the places, the views, the stores, and the facts with their solver. That chapter is the reference for the implementation.

**Evidence.** The ownership lab (`canoa/labs/ownership-model/README.md`) wrote eight programs by hand as each emitter would print them, on four targets, tried to break the rules with 32 counter-examples (26 in its first part, 6 in its second part), and measured the result. Its verdict: the model of the earlier rules holds; their text did not. The decisions below are the rules that the lab validated (its rules P0 and R1 to R12, with the corrections of its part 2), with the rulings of the design lead applied. The decision tables of the eight programs are in section 3 of the lab README. The first text of the algorithm is in `canoa-specs/survey/critique-ownership-model.md`, section 4, with the corrections of P2.9. That text is older than the rulings. Where it and the decisions below disagree, the decisions win: for example the class of a lambda (VAL7), the step that decides the errors (VAL13), "every path" (VAL5) and `m.get(k)!` (VAL4).

In the "Why" paragraphs, "the ownership lab" is that lab. "C-n" and "issue n" name rulings of the design lead (`canoa-specs/survey/design-lead-rulings.md`).

## VAL1 — Mutable value semantics [Owner]

Every binding has its own value. A value has no identity. `const b = a` gives `b` its own value. There are no classes and no shared objects in portable code, and no collector of cycles is needed on any target.

**Shared variable.** This definition is used by VAL4, VAL6, VAL7, VAL8, VAL9, VAL13 and TYP9. A **shared variable** is a top-level `let`, or a local `let` that a lambda value captures and that is changed inside a lambda or at a point that the creation of the lambda can reach (a loop makes an earlier line reachable).

"Lambda value" is the class of VAL7, and that class is syntax: every lambda is a lambda value, except a lambda that is written as an argument of a prelude function whose parameter the prelude text declares only-called. The definition uses no inferred fact. So an edit inside another function never makes a local `let` a shared variable.

Shared state in portable code is exactly: shared variables, and what a `Task` or a foreign value refers to.

**Why.** An owner decision, from the POC: NS 31, 32. Native in Swift, natural in Rust, and it removes aliasing bugs. Cost, shown (not reversed): a program that keeps old states (history, undo) copies the state for each snapshot: 2.5 to 6 times the usual `map` style of TypeScript, 18 to 57 times its best style, 3.8 to 4.8 times on Kotlin, 14 times hand-written `Rc` sharing in Rust; Swift pays nothing (VAL11, O6). A second cost, shown by a hint (issue 16): `let user = users[0]` gives `user` its own value, so a change of `user` does not change `users[0]`, and a TypeScript developer expects that it does (W3 of VAL9, O13). Issue 1: the definition of a shared variable uses a class that is syntax, because with the inferred fact "only called" in it an edit inside a callee created an error in a caller (G11).

## VAL2 — `const` and `let`

`const` protects the whole value (a `const` record cannot change a field). `let` allows change in place of records, arrays, maps, sets and enum payloads (TYP3). Parameters are `const`.

A `const` whose value is a string literal on every path is a view of the literal (no allocation in Rust).

A lint reports a `let` that never changes ("write `const`").

**Why.** NS 31. The TypeScript habit `const s = {...}; s.count = 1` is a compile error that says "use `let`".

## VAL3 — Ownership is static

No run-time mark, no wrapper type, and no reference count for a value that is not a handle (below). The cell of a local shared variable in Rust (VAL7) counts the references to the variable, not to a value. TGT3 lists every reference count of the Rust output.

**The pass.** Lowering writes a copy at every store. Then one pass over the typed IR decides for every store: **move**, **alias** (a read-only view) or **copy**. "Copy" is always correct; the pass must prove a move or an alias, and it reports no error. The errors of ownership are decided before the pass (VAL13). The pass works on bit sets. Liveness runs on a worklist: a node goes back into the worklist only when a set that it reads grows. A set grows at most once for each binding and part that it tracks. So the work of liveness grows with the size of a function and with the number of tracked bindings and parts, and not with the depth of the loops (`../language/values-and-ownership.md`, sections 9.6 and 9.16). A solve in rounds costs the size times the loop depth, and the depth series of TEST4 rejects it (R5-129). The stability test of a view reads only the nodes of its range. So the pass is linear in the size of a function when the number of tracked bindings and parts is bounded. TEST4 checks this linear-time contract on its four hard inputs. The result is written into the IR; the four emitters only print it.

**Shared types.** A type is shared when no part of a value can change: numbers, `bool`, `char`, `string`, `Bytes`, a range (SYN7), `Error` (ERR5), function values, `Task<T>`, foreign types (TYP12), and enums, tuples and optionals whose parts are all shared. A foreign value (FFI5a) is shared too. A function value, a `Task`, a value of a foreign type and a foreign value are handles: a second binding refers to the same function, task or native object (VAL1, TYP12). A store never copies what a handle refers to. TypeScript and Kotlin never copy a value of a shared type. Every other type, also an enum or a tuple with a record or a collection inside, has a generated copy function, and its parts can move. A `TextWriter` is not shared: it is a value with a buffer, and a copy copies the buffer (STR4). The set of shared types is the same on four targets.

**Copy.** `.clone()` in Rust; a plain expression in Swift; the generated copy function of the type in TypeScript and Kotlin (in TypeScript a record literal that names every field). A copy of a value of a type parameter uses the copy function of the real type (TYP13).

**Why.** The POC marked values at run time in TypeScript and Kotlin (13 to 21% on Node, four aliasing defects) and wrapped every value in `Rc` in Rust (not `Send`, 10 times slower text). Ownership lab: "enums are shared" of draft 1 was an alias bug as soon as a payload moved (C08, C21, also on Kotlin). The Rust borrow checker checks the decisions about local variables; Swift checks `&` on shared variables at run time; Kotlin checks only a loop whose list changes length; nothing checks TypeScript. The conformance suite does (TEST7). Issue 34: `TextWriter` was in no list of this decision or of VAL6, and nothing said whether `const w2 = w` copies the buffer. The first sentence said "no reference count for values". A function value is an `Rc<dyn Fn>` (VAL7), and the Rust runtime keeps the state of a `Task` behind an `Rc`: both are handles. The gate of M2 read the sentence as "no `Rc` in a value" (R5-135).

## VAL4 — Views

A field or index access, `map.get(k)`, `find`, `first`, `last`, `at`, `x!`, `trim`, a pattern binding and a loop variable give a **view**: a name for a place of another binding. A read-only parameter is a view. Reading never copies. A use of a view is a use of its place. A projection of a temporary is a temporary: its binding owns the value.

**A change through a projection.** An assignment to a field or to an element changes the place itself (`todos[0].done = true` on a `let`). `p!` of a place `p` that can change is a place that can change too: `user!.name = "Ann"` on a `let user: User?` changes the value inside `user`, and it traps with `null value` when `user` is `null` (ERR2). On a `let` or `&` map, `m.get(k)!` is also a place that can change: `m.get(k)!.push(x)`, `m.get(k)!.n += 1` (the rule, its trap and its mapping are in TYP5). An assignment through `find`, `first`, `last` or `at` is the error X6 (VAL13).

**Stores.** A binding, an assignment, a field or element of a literal, an owned argument, `return`, a spread and a capture by a lambda value that does not borrow its captures (VAL7) store a value. A `spawn` stores into the task its callee when the callee is a function value, its receiver and every argument (ASY1). Each of them is an owned argument. `await t`, where the operand `t` is a value of type `Task<T>` and not a call of an `async` function, stores the result that the task holds. `Task.all(ts)` stores the result of each task into its result array. That source is never a temporary, and it never moves and is never aliased, because a second `await` of the same task gives it again (ASY1). So the store shares a handle (VAL3) and copies every other value, with the reason "the source cannot move" (VAL9). A `string` result is copied too: Rust clones the `String` that the task keeps. Each target prints the copy by VAL3. So TypeScript and Kotlin print no copy for a result of a shared type, such as a `string` or `Bytes`, and they call the generated copy function of the type for a result of every other type. `await f(x)` with a call of an `async` function gives the result of the call: a temporary.

- A store **moves** when the source is a temporary, or a place that is dead after the store and that is reached from an owner local (a local `let` that is not a shared variable, a local `const`, or an owned parameter) through fields, payloads and tuple elements only; never through an index, a map entry, an `&` parameter or a shared variable. A lambda value that does not borrow its captures stores them where it is written (VAL7), and a lambda that borrows its captures uses them during the call where it is written. So an owner local that a lambda captures can move at its last use after that point or after that call. Inside the lambda body a captured variable never moves (last use, below).
- It **aliases** when the target is a `const` that is only read and no overlapping place can change before the last use of that `const`.
- Otherwise it **copies**.
- A conditional (`c ? a : b`, `??`, a `match` expression, `x!`, `try`) is transparent: each result operand is decided alone.

**A value given to foreign code is a store** (FFI5a): an argument of a foreign operation, a value assigned to a foreign member or index, an element of an object or array literal in a foreign argument position. The value is moved when it is dead afterwards, and copied otherwise; a value of a shared type (VAL3) is passed as it is. So foreign code can keep or change what it gets, and no Canoa binding sees it.

**Last use** is liveness on the control-flow graph, for each place. A use of a place `p` is a last use when no path after it reaches a use of a place that overlaps `p` before an assignment to `p` or to a prefix of `p`. An assignment to a place below `p` writes into the storage of `p`, so it is a use of `p`: after `let pos = u.pos`, the line `u.pos.x = 0` makes `let pos = u.pos` a copy. So a use in a loop of a variable declared outside the loop is not a last use when the next round can use the variable before it is assigned again. `b = reduce(b, action)` in a loop assigns `b` before any later use, so the call moves `b`. A use of a captured variable in a lambda body is never a last use, because the lambda can run again. The locals and parameters of a lambda body follow the general rule.

**Overlap.** Two places overlap when they have the same root and, with both paths cut after their first index or map-entry step, one path is a prefix of the other. A change of the length or the order of a collection is a write to the collection. For a shared variable the root decides.

**One rule for views.** A `const` view, a read-only argument, a loop variable and a pattern binding are views over a range: the life of the `const`, the rest of the call, the loop body, the arm. A view is valid when nothing in its range can change an overlapping place. Otherwise the value is copied at the start of the range. A pattern binding is moved out in place of the copy when the matched variable is an owner whose old value is dead.

**Prelude functions have summaries** (decided, C-9): a function that builds a collection from the elements of another (`filter`, `map`, `slice`, `concat`, a spread) stores each element; when the receiver is a temporary or is dead after the node of the receiver, the function is the consuming form and its lambda gets each element as an owner.

**What 0.1 holds** (decided, C-9): the element projections of the first paragraph, the consuming forms, and the chain nodes of STD1. Results of user functions and selection views are [next] (VAL11).

**Why.** Ownership lab: with places and liveness in place of "a local at its last use", rustc accepts the eight programs with exactly the predicted clones. By the letter of draft 1: `recount` copied an array to change another field of the same record, 116 times slower in Rust and 12 times in TypeScript (now 1.04 to 1.49 of hand-written code); the state machine copied its payload at every event, 244 µs against 0.05 µs. Overlap by full path was accepted by TypeScript and rejected four times by rustc and one time by swiftc; cutting at the first index makes the decision the same on four targets. Issue 13: `groups.get(k)!.push(x)` is the usual TypeScript line. With an entry that cannot change, the only form was get, change, `set`: one copy of the list for each push, and grouping was quadratic. The result of a task was in no list of stores. With a plain use of `await t`, two `await`s of one task got one array in TypeScript, and the second saw the change made through the first: it printed 4 where 3 is right.

## VAL5 — Parameter modes [0.1] and [next]

A parameter is read-only by default: a view. It is **owned** when the body stores the whole parameter **on every path** (decided, C-1): a binding, an assignment, a field of a literal, an owned argument (also the receiver or an argument of a `spawn`), `return`, a spread, a capture by a lambda value that does not borrow its captures (VAL7), a value given to foreign code (VAL4).

- A parameter that only some paths store stays read-only and is copied at the store. So inference never adds a copy.
- A stored part is copied, and the parameter stays read-only.
- `self` of a method is a parameter (SYN12) and follows the same rule. It is owned when the body stores the whole `self` on every path, and the receiver of a call is then an owned argument. An owned `self` still cannot change, because parameters are `const` (VAL2; SYN12, "write `&self`"). `&self` is an `&` parameter and follows VAL6. A method has the visibility of its type (SYN12), so a method of a `public` type takes `self` read-only (C-2).
- `const d = doc` as the first line of a body takes the parameter over on every path, and so does `let d = doc` for a body that then changes `d`. The copy hint of VAL9 offers the `const` line as a fix when a parameter is stored on some paths only.
- Lab L6 (ROAD) measures "every path", "some path" and two entries for each function, as the first task of M2. It can change this rule one time, in writing.

**Inference.** Modes are the least answer for functions that call each other: start read-only, repeat until nothing changes. The facts (MOD7) record for each parameter whether it is stored on no path, on some paths or on every path. A parameter of function type is the exception: it is "kept" when some path stores or returns it, or captures it in a lambda value that does not borrow its captures (VAL7). A `spawn` that calls it, or that passes it as an argument, stores it (VAL4), also when the callee only calls that parameter. It is kept too when one part of a call holds it and another part of the same call names it. The parts are the callee, the receiver and the arguments. A part holds the parameter when it is the parameter, a conditional with the parameter as a result operand, or a lambda whose body names the parameter. A part names the parameter when the parameter occurs anywhere in it. An argument that calls the parameter names it and does not hold it: that call ends before the next part. So `f(f(x))` and `twice(f, (x) => f(x))` keep `f`, and `g(f(1), f(2))` does not (VAL7). A function result is owned by the caller.

**The mode is a fact (G11), not part of the type** (decided, C-2): the native signature of a `public` function, of an `extern fn` and of a function used as a value takes data read-only and function parameters as kept, always. Its result is owned, always. A generic one also takes the copy function of every type parameter, always (TYP13; `T: Clone` in Rust). Only the Swift isolation of a `public` function follows the facts (ASY3); it is recorded in `.canoa/api/swift.txt`, and `canoa check` warns when a body edit changes it (MOD2).

A named function with an owned parameter that is used as a value gets an adapter that copies.

A second, owning entry of a function for callers that can move is **[next]**, with a benchmark.

**Why.** Moves across calls without annotations. Evidence against "some path" (`canoa-specs/survey/critique-compiler-architecture.md`, E9): a recursive walk that stores only leaves copied 1,966,082 nodes in place of 65,536 on a binary tree (97.97 ms against 3.63 ms) and 4,501,500 in place of 1 on a chain of 3,000 (392.60 ms against 0.12 ms), and the developer cannot repair it. Evidence for "some path": the ownership lab validated it on eight programs; under "every path" its program 7 (`step`) needs the take-over line to keep 0.05 µs against 67 to 244 µs for one event, and its program 3 (`reduce`) is owned under both rules. C-1 keeps "every path": inference then never adds a copy, and one line repairs a missed move. A `public` signature that followed the body broke hand-written callers (E0308, "expected `Todo`, found `&Todo`"). C-2 takes the hybrid: no body changes the data part of a `public` signature, and only the Swift isolation follows the facts, because an isolation fixed by declaration would make every `public` function `@MainActor` (`canoa-specs/survey/critique-synthesis.md`, C-2). Issue 4 narrows C-2: the hidden copy function followed the body in the same way, and `public fn pair<T>(x: T): T[]` lost a parameter in TypeScript and Kotlin when its body stopped copying. Known cost: a `public` function that stores an argument copies it, one copy for each call. The chapter kept `self` always read-only, while this decision and the IR made it owned when the body stores it on every path. Read-only, `fn renamed(self, n: string): User { let u = self; u.name = n; return u }` copies the receiver at each call. Owned, a caller that drops the receiver moves it: Rust prints `self`, and Swift prints `consuming func`.

## VAL6 — `&` parameters

`fn bump(&p: Point)` changes the caller's variable; the call writes `bump(&point)`. A method with `&self` is called as `value.name()` on a `let`. `for (&x of xs)` changes elements in place. `xs.swap(i, j)` is in the prelude.

**Order:** VAL12. A read-only argument that overlaps an `&` argument of the same call is copied.

**Errors:** VAL13; all come from the text of one function.

**Shared variables: copy in, copy out.** When a shared variable, or a part of it, is passed with `&` and the callee may reach the variable by its name, the callee works on a copy that is stored back at the return. When the compiler sees that the callee, or a function value passed to it, uses the variable by its name, it warns: that use sees the old value, and a write by name is lost (W1, VAL13). A copy in, copy out that comes only from an `unknown` callee, an `extern fn` or a function value whose body the compiler cannot see gives no W1.

- "May reach": the facts of the callee (MOD7) say that it reads or writes the variable or that it is `unknown`; or the call passes a function value that is not a lambda written at the call; or the callee is an `extern fn`; or a lambda written at the call may reach the variable.
- A lambda written at the call may reach the variable when its body calls a function whose facts say that it reads or writes the variable, or holds a point that may change every shared variable (VAL8). A lambda written at a call inside that body is part of that body. A lambda that names the variable is the error X2 (VAL13).
- The copy is a real copy on four targets, also for a record or a collection in TypeScript and Kotlin.
- The same rule holds for `for (&x of xs)` over a shared variable: copy `xs`, loop over the copy, assign it back.
- When the facts show that the callee cannot reach the variable, the variable itself is passed.

**After a trap**, a place that the trapped task was changing through `&` holds a valid value that this specification does not fix (G10, point 5).

**Mapping.** `&mut` in Rust, `inout` in Swift. In TypeScript and Kotlin:

- a record, an array, a map, a set and a `TextWriter` (STR4) are passed themselves;
- a value of every other type (a number, `bool`, `string` in TypeScript, an enum, an optional, a tuple, a value of a type parameter) is returned and stored back by the caller;
- a function with a result, or with two such parameters, returns a generated holder.

In Kotlin an `&string` parameter is a `StringBuilder` in every function, so the choice needs no fact about the body (MOD7), and a `public` signature does not follow the body (MOD2). A read of the parameter calls `toString()`.

**Why.** NS 33, 34, 44. No `Cell` objects (POC cost). Ownership lab: draft 1 looked only at the arguments; `bumpTwice(&counter)` whose body also writes `counter` by name compiled and panicked in Rust ("already borrowed"), stopped Swift (status 134) and lost a write in TypeScript. With copy in, copy out all four print the same. Kotlin holder: 0.35 ns for each call against 0.67 ns for a boxed `Pair`. A `StringBuilder` for an appended `&string` is 138 and 930 times faster than returning the string (`canoa-specs/survey/critique-performance.md`, E4). "May reach" did not read the lambda written at the call, which adds the effects of its body to the call (VAL8). In `apply(&total, (x) => { addToTotal(x) })`, `apply` only calls its parameter, and `addToTotal` writes `total` by name. `total` was passed in place: Rust panicked ("RefCell already borrowed"), Swift stopped with an exclusivity conflict (status 134), and TypeScript and Kotlin printed 12. With copy in, copy out all four print 2.

## VAL7 — Closures

A lambda captures variables, not values (as in TypeScript and Swift). A captured `const` is read.

**The class of a lambda is syntax.**

- A lambda is **direct** only when it is written as an argument of a prelude function whose parameter the prelude text declares only-called (STD1). A direct lambda borrows its captures.
- Every other lambda is a **lambda value**. A lambda that is written as an argument of a user function is a lambda value, also when that function only calls it. A lambda in a foreign argument position is a lambda value (FFI5a).
- The class reads no body. The definition of a shared variable (VAL1), the no-cycle rule below, X4 and X5 (VAL13) and narrowing (TYP9) use this class and no inferred fact.

**Captures of a lambda value.**

- A `let` that a lambda value captures and that is changed inside a lambda, or at a point that the creation of the lambda can reach, is a shared variable (VAL1).
- Every other capture of a lambda value that does not borrow its captures (below) is a store: shared, moved at the last use, or copied.
- A copied capture is shared in TypeScript, Kotlin and Swift when the root of the captured place is an owner local (VAL4; for a view, the root of the place that it views) and neither the function nor the lambda changes or stores the value afterwards (the mark `frozen` of the IR, TGT7). Only the function itself can change an owner local, so this test sees every change, and after the function returns no code can reach it. A top-level `let`, a shared variable, and the place behind a read-only parameter, an `&` parameter, `&self` or the variable of `for (&x of ...)` can change through another name, in the function or after it returns. A capture whose root is not an owner local is never frozen, also when the root is a top-level `const`.
- A view of a shared variable does not live across a point that may change the variable (VAL8); the compiler copies.

**The representation follows the facts.** The inferred fact "only called" (MOD7) chooses the representation and nothing else: borrow or cell, `impl FnMut` or `Rc<dyn Fn>`, and in Swift a plain function type or `@MainActor (...) -> T` for the parameter (ASY3). It never changes the class of a lambda, an error or a result (G11).

- When the facts show that the callee only calls a parameter, a lambda value that is written as the argument of that parameter borrows its captures, as a direct lambda does. No cell is made for it, and its captures are not stored. In a `spawn` this rule does not hold: the task stores every argument (VAL4), and the callee runs after the `spawn` (ASY5). So a lambda value that is written as an argument of the call of a `spawn` does not borrow its captures.
- A local shared variable is stored as a cell in Rust (`Rc<Cell<T>>` or `Rc<RefCell<T>>`; every read of a cell ends before a write of the same cell starts) when a lambda value that does not borrow its captures captures it; the other targets capture the variable itself.
- When one lambda of a call borrows its captures and writes a `let` that another argument of the same call uses, the `let` is a cell for that call, or the argument is copied.
- "Only called" is a fact for the emitter, never a rule for the user: a `public` function, an `extern fn` and a function value always take function parameters as kept. So in Swift a `public` function with a parameter of function type is `@MainActor` (ASY3).
- A function value is a reference. Rust prints `impl FnMut` for a lambda that borrows its captures (`&mut dyn FnMut` when the callee has the fact `recursive`, TGT3) and `Rc<dyn Fn>` for a function value. The `impl FnMut` type is written on the parameter of the callee, which cannot depend on the lambda of a caller; `impl FnMut` accepts a lambda that changes a capture and one that does not (TGT3).
- A function value that is not a lambda written at the call is a read-only argument at a parameter that is only called (VAL4): the callee does not keep it. A `spawn` stores it, as it stores every argument (VAL4). Rust passes `&*f` for an `Rc<dyn Fn>` value, also for a temporary, and `&mut f` for an own `impl FnMut` parameter; TGT3 gives the forms at a `&mut dyn FnMut` parameter. rustc lends an `impl FnMut` parameter to one part of a call at a time. So a call in which one part holds an own only-called parameter and another part names it keeps that parameter (VAL5). In Swift a function is `@MainActor` when it passes a value of type `@MainActor (...) -> T`, a named `@MainActor` function or an `extern fn` to such a parameter whose type is not `async` (ASY3). In Kotlin such a parameter of an `inline fun` is `crossinline` when it is an inline parameter of TGT5, and `noinline` otherwise. At a kept parameter a function value is stored, and a store shares a handle (VAL3).

**No cycle.** The type of a `let` that becomes a shared variable through a capture is plain data: no function type, no `Task` and no foreign type anywhere inside it (a type parameter there needs `extends Equatable`). Otherwise it is a compile error that names the part; the rule reads only the function itself. So a cell never reaches a lambda, and VAL1 holds without a collector.

**Why.** The POC taught "no shared state" and allowed it through closures. TypeScript developers expect this behaviour. No `Ref<T>` type is needed. Ownership lab: `impl Fn` of draft 1 is rejected by rustc when the lambda changes a capture (E0594); "changed after the capture" read as text order printed 1 in Rust and 3 on the other targets for a lambda made in a loop. A cell that holds a lambda that holds the cell leaks in Rust (`canoa-specs/survey/critique-semantics-soundness.md`, E11). A deep copy for each capture cost 187 µs for 10,000 items in Kotlin; `frozen` removes it. A call of a function value in Rust costs 3.21 times a direct call (`canoa-specs/survey/critique-performance.md`, E6). Issue 1: draft 2 defined a direct lambda by the inferred fact "only called". Then an edit inside a callee (it now stores its callback) created an error in a caller, `--facts=conservative` gave X5 on cases that compile, and the errors needed facts that exist only after step 4 (TOOL2). Now the class is syntax, and the fact chooses the representation and nothing else. Cost: X5, the no-cycle rule and TYP9 point 4 hold also for a lambda that a user function only calls. Issue 3: in Swift a kept parameter of function type has the type `@escaping @MainActor (...) -> T`, and swiftc rejects a call of it from a `nonisolated` function. So the fact also chooses the Swift type of the parameter, and a function that calls a parameter that is not only called is `@MainActor` (ASY3). A lambda value in a `spawn` borrowed its captures when the callee only called it, but the task runs after the `spawn`. Rust printed 0 in place of 6, because `async move` copied the captured `total`, or it rejected the program (E0382). Swift and TypeScript printed 6. In the same way, `spawn g(k)`, where `g` only calls `k`, let `k` enter the task as an `impl FnMut`, and rustc rejected it (E0310: "the parameter type `impl FnMut(i64)` may not live long enough"). The first test of `frozen` did not name the root. A capture of a view of a top-level `let` passed it, and a later write of the module state changed the shared value: TypeScript printed `red`, while Swift and the copy print `blue`. A view of the variable of `for (&x of xs)` passed it too, because a later write through `xs` has another root. P2.8 of the ownership lab requires an owner local. rustc rejected an `Rc<dyn Fn>` at an `impl FnMut` parameter (E0277: "expected an `FnMut(&i64)` closure, found `Rc<dyn for<'a> Fn(&'a i64)>`"). `&*f`, `&*make()` and `&mut f` compile and print the expected values. A part of a call that holds `&mut f` blocks every other use of `f` in the same call. `twice(&mut f, &mut f)`, `pass(&mut f, wrap(&mut f))` and `f(f(x))` are E0499 ("cannot borrow `f` as mutable more than once at a time"). Program 5 of the ownership lab (`applyTwice`, `f(f(x))`) is E0499 with an `impl FnMut` parameter, and it prints the expected output with a kept `Rc<dyn Fn>`. `g(f(1), f(2))` compiles: each call of `f` ends before the next part. Known cost: such a parameter is kept on four targets, also where only Rust needs it.

## VAL8 — Module state

A top-level `const` or `let` is a cell that is initialized at its first use (a read or a write), one time per isolate.

- The cell has four states: not initialized, running, done, failed.
- A use while the initializer runs is a trap (`<name> is used while it is being initialized`).
- If the initializer traps, the cell is failed, and every later use traps (`initializer of <name> failed`).
- `spawn` in the text of an initializer is an error. The text of an initializer is the initializer without the body of each lambda value in it (VAL7). So it holds the body of each direct lambda outside those bodies: the prelude calls such a lambda only during its call, while the initializer runs. A `spawn` that the initializer reaches through a call is not an error, because an error never reads a fact (G11). That `spawn` starts a task, as in any other function. The body of the task does not start before the current task reaches its next `await` or ends (ASY5).
- The compiler warns when an initializer has an effect or reads a top-level `let`: "this runs at the first use of `<name>`, not at import; do it in `main`". The warning reads the same text as the `spawn` error. It warns when that text calls `print`, a `std` function that reaches outside the program (in 0.1: `time.now`, `time.monotonic`, `env.get`, `process.args` and `process.exit`) or an `extern fn`; when it holds an operation on a foreign value that can run TypeScript code (FFI5a, point 11); when it reads or writes a top-level `let`; or when it calls a function whose facts (MOD7) say that it may read or write a top-level `let`, that it `spawns`, or that it is `unknown`. A hidden call (below) counts as a call. A read counts because the value then depends on the time of the first use. Two effects are not reported, because no fact shows them: I/O inside a called Canoa function (MOD7 has no fact for I/O), and an effect in the body of a lambda value that a callee only calls (the fact "only called" chooses the representation and nothing else, VAL7). The warning reads facts, so it comes after step 4 (TOOL2) and is never an error (G6, G11).

**Where nothing can be observed the emitter is free:** a constant initializer (literals, operators on them, and record, array, tuple and enum literals of them; a record literal that leaves out a field with a default is not one, because the default runs at the literal) is a native constant with no guard; a binding whose initializer has no effect and cannot trap may be built before `main`. Here "no effect" means that the initializer, also through its calls and hidden calls, does no I/O, calls no `extern fn`, holds no operation on a foreign value that can run TypeScript code (FFI5a, point 11), starts no task, and reads and writes no top-level `let`. No fact shows I/O inside a called function, so in 0.1 no emitter uses this freedom (`../language/execution.md`, section 4.1).

**TypeScript.** In TypeScript the cell has its own state field (`x ??= init()` is wrong for an optional type), and no top-level expression names an import (MOD8). So the generated module of `main.cn` has no top-level call (MOD3), and the check lines of the host-form `extern fn`s of a module stand inside one function that is never called (FFI2).

**Swift.** The run-time exclusivity check of Swift stays on for module state (decided, C-18; TGT4).

**Effects.** A top-level `let` is a shared variable. The facts of a function (MOD7) list the top-level `let`s that it may read and may write, through every call. These points may change every shared variable: a call of a function value (also of a parameter of the function); a call that passes a function value that is not a lambda written at the call; a call of an `extern fn` or of a function that is `unknown` (MOD7); an operation on a foreign value that can run TypeScript code (FFI5a, point 11); an `await`. A lambda written at the call adds the effects of its body to the call (MOD7). **Hidden calls** run code that the text does not show: a use of a top-level `const` or `let` runs its initializer when it is the first use; a call that leaves out an argument with a default runs the default; a record literal that leaves out a field with a default runs the default (VAL12, point 5). A hidden call is a call of that initializer or default: the function that holds it has the effects of that code (MOD7), and the hidden call may change what that code may change. A constant initializer runs no code. A view of a shared variable never lives across a point that may change it; the compiler copies.

**Tests.** Module state is kept between the tests of one test program. After a trap in a test, the tool starts the program again at the next test, on every target (MOD4). So that test starts with fresh module state on four targets.

**Why.** NS 21. Seven native forms of a cycle of two top-level constants gave six results (`canoa-specs/survey/critique-compiler-architecture.md`, E4). Ownership lab: an `extern fn` with an empty summary was an alias bug on TypeScript and Kotlin and stopped Swift; a `const` initializer that reads state stopped Swift with status 134. A missing effect fact costs 15 to 16 times in TypeScript and 82 times in Rust for one loop over 10,000 records of module state (the same critique, E10). C-18: the exclusivity check is the only check of the ownership pass on Swift (TGT4). Issues 10 and 32: a start call at the end of the module of `main.cn` ran `main` whenever that module was first loaded (from a test entry, a TypeScript file or an import cycle). A check line at the top level named an import, and in an import cycle it read a name before its module ran. Issue 36: after a test that trapped, only Swift started the test program again. A later test that read a top-level `let` then gave another result on Swift, and `canoa test` reported a difference that was not a bug of the program.

## VAL9 — Copies are visible [0.1] and [next]

**Reasons.** Every copy in the IR has a reason from a closed list:

- the source is used later;
- the source cannot move: a place through an index or a map entry; a place of an `&` parameter, of `&self` or of the variable of `for (&x of ...)`; a place of a shared variable or of a top-level `const` (VAL4); the result of a task, which a second `await` gives again (ASY1);
- the source can change while the view lives;
- a read-only parameter, or a part of it, is stored;
- a shared variable across a call or an `await`;
- copy in, copy out;
- a capture;
- a `frozen` capture;
- "Swift payload": on Swift only, a payload change in place of a `public` enum copies the payload (TGT4);
- "boundary": a foreign value becomes a Canoa record, array, map or set (FFI5a, point 3), and, on Kotlin only, a list from generic or native code is stored into a primitive list class (`CnLongList.of`, TGT5); on Rust only, a generic function takes the whole value of a text or a list of which only a view stands there, or a new optional with the value in it (TGT3).

Each copy has one reason. A copied capture (VAL7) whose captured place has a read-only parameter as its root has the reason "a read-only parameter, or a part of it, is stored", not "a capture": the capture stores that parameter (VAL5). So a capture of the whole parameter on some paths only carries the fix below, as every other store of it does. Every other copied capture has the reason "a capture" or "a `frozen` capture", also when its source is used later or cannot move.

`canoa check --copies` lists the copies with their reasons and with what is copied (one record, a list of n). A copy of a parameter that only some paths store carries a fix: `const d = doc` as the first line of the body (VAL5).

**Warnings and lints.** The warning W2 (VAL13) reports a copy of a type that is not shared whose node stands in the body of a `for` or a `while`, in the condition of a `while`, or in the body of a direct lambda (VAL7) of an array, map or set method: such a node can run once for each round or for each element. A copy before a loop, such as a copy of the collection of a `for`, gives no W2, and neither does a copy with the reason "swift-payload" or "boundary", which only one target makes. A lint reports `xs.filter(f).length` and names `xs.count(f)`.

**Golden files.** The conformance suite holds a golden file with the number and the reasons of the copies of each case. The ownership pass runs one time for all targets, and for a file with `#if` one time for each different list of chosen branches (TOOL2). So the numbers are the same on four targets, with two exceptions. A copy of a reason that names one target counts on that target only. A copy that only some configurations have counts in those configurations only. A copy counts also where a target prints no copy text: Swift prints every copy as a plain expression (VAL3), and TypeScript and Kotlin print no copy for a value of a shared type (VAL3) and for a `frozen` capture (VAL7).

**A dead change is an error:** a change of a local `let` that no later code reads and that no lambda captures (an assignment, a change of a field or an element, `x++`, a compound assignment, a prelude method that changes the value). When the local was made from a place, the message says so: "This changes a copy of `todos[0]`, and the copy is not used afterwards. To change the element write `todos[0].done = true`"; for a result of `find` it names `for (&t of todos)` and `findIndex`. The error is decided in step 3, with the errors of VAL13 (TOOL2).

**W3, a hint** (the second tier of diagnostics, TOOL7; never an error): a `let` that is made from a place of another variable (an element, a field, a result of `find` or `get`) and is then changed, while the source is still used. The message: "This changes a copy; `users[0]` keeps its value. To change the element write `users[0].active = true` or `for (&u of users)`." A spread (`let user = { ...users[0] }`) says that the copy is wanted and gives no hint. An assignment to the whole variable (`x = e`, `x += 1`, `x++`) gives no hint, because it means the same in TypeScript.

The editor shows the same copies as inlay hints (TOOL7).

**Why.** Invisible copies are the first trap of value semantics. `rustc` and `swiftc` give no warning for a change of a copy that is never read (`canoa-specs/survey/critique-ts-developer-experience.md`, E5), and that line is the first mistake of a TypeScript developer. Issue 16: `let user = users[0]; user.active = true; save(user)` reads as "change the element" to a TypeScript developer. In Canoa it changes a copy, and `users[0]` keeps its value. The dead-change error does not fire, because `user` is read afterwards, and the inlay hints are [next]. Without W3 this line fails in silence in 0.1. C-1: a parameter that only some paths store is copied at the store, so the list of reasons names the whole parameter and the copy carries the take-over line. Issue 24: the Swift emitter cannot empty the place of a `public` enum without a hidden case, so that change copies and has its own reason.

## VAL10 — Equality and order

`==` is equality by content, derived. Order and text are derived the same way (TYP7).

**Floats.** `==`, `!=`, `<`, `<=`, `>`, `>=` on `float` are the IEEE 754 comparisons on every target: `NaN == NaN` is `false`, `0.0 == -0.0` is `true`. The derived `==` of a type that holds a float uses the same `==` for that part, also in generic code and inside collections: `[NaN] == [NaN]` is `false` and `xs.includes(NaN)` is `false`.

**Order for sorting** is a second derived function, `compare(a, b)`, which returns -1, 0 or 1 and is total.

- On floats: numbers by value, `-0.0` equal to `0.0`, every NaN equal to every NaN and after all numbers.
- `sort()`, `toSorted()`, `sortBy`, `min()` and `max()` of a collection, and the derived order of records, tuples, arrays and enums use `compare`.
- On a type that is not a number, `a < b` means `compare(a, b) < 0`.
- `Math.min` and `Math.max` are the ECMAScript functions: NaN when an argument is NaN, and `-0.0` below `0.0`.

**Listed differences from TypeScript.** `sort()` and `toSorted()` order by `compare`, so numbers sort by value (`[10, 9, 1].sort()`). `includes`, `indexOf` and `lastIndexOf` compare with `==`, so a record is found by content, and `xs.includes(NaN)` is `false` (`true` in TypeScript). These names keep the TypeScript name and give another result for some inputs. The table of STD1 holds them in the state "same name, listed difference".

**Mapping.**

- Kotlin never uses `equals`, `compareTo`, `contains`, `indexOf`, `sorted()` or a `data class` for a value that can hold a `Double`.
- Rust uses `partial_cmp` for the operators and the runtime `compare` for sorting, and a type that holds a float derives `PartialEq` only.
- TypeScript never sorts numbers with `(a, b) => a - b`.

**A record that holds itself** (`next: Node?`) is legal: name resolution marks the field as indirect, and the emitter boxes it (`Box` in Rust, an indirect box in Swift).

**Why.** NS 11, 131. In Kotlin `NaN == NaN` is `false` on a `Double` and `true` in a generic function, in a `data class` and in `contains`: one Canoa function gave two answers on one target. A sort with one NaN is not a sort on three targets. Issue 17 and ruling R1-045: these listed differences keep the TypeScript name and give no error, so the table of STD1 must print them. Issues 14 and 40: draft 1 also derived a hash here. Draft 2 dropped it, because only simple types are keys in 0.1 (TYP5); a derived hash comes with record keys [next].

## VAL11 — Options that change no result [next] and [later]

None of these options changes a result.

**Immutable record types [next]** (decided, C-10): a record type declared immutable is never changed in place at any depth, and no part moves out; a part that is stored into a changeable place is copied. Then a value is shared and a copy is free: the same object in TypeScript and Kotlin, `Rc<T>` in Rust, a plain `struct` in Swift. The rule is specified now and built right after 0.1 (SCOPE, [next] item 2), behind the workload "a reducer with a history" (TEST4). The word `readonly` is reserved for it now (SYN4). Its exact form is decided with the owner when it is built (O6).

**Wider views [next]** (decided, C-9), behind the two workloads of TEST4 that 0.1 cannot pass:

- results of user functions that are views of a parameter or of module state;
- selection views (`filter`, `slice`, `keys`, `values` that are bound to a name and only read);
- `string` results that are a part of the receiver (`trimStart`, `trimEnd`, `slice`, `before`, `after`, `beforeLast`, `afterLast`, `stripPrefix`, `stripSuffix`, `splitOnce`) and that are bound to a name and only read.

The second, owning entry of a function is [next] too (VAL5; lab L6 of ROAD).

**[later]**, each with a benchmark:

- `take(&place)`;
- persistent collections in `std`;
- `Rc<str>` strings and a borrowed record type in Rust;
- a view through an index whose element is known to be the same;
- a loop over the first length in place of a copy when the body only appends;
- a `final class` for an immutable record in Swift;
- a form by which an `extern fn` declares that it touches no shared state.

**Why.** Ownership lab: with an immutable `Item` the history workload costs 0.96 to 1.07 of hand-written `map` code in TypeScript. One deep copy of 10,000 items in Rust: 635 µs plain, 28 µs with `Vec<Rc<Item>>`. Swift already shares (51.50 µs, copy on write). C-10: immutable record types are not in 0.1, because they are one more kind of record with a spelling that nobody has reviewed, and work on four emitters before any user asked. The rule is written now, so the pass and the IR keep room for it (`canoa-specs/survey/critique-synthesis.md`, C-10). C-9: a view result is a borrowed return in every signature, the lab did not test it, and a wrong view is an alias bug on two targets (the same file, C-9).

## VAL12 — Order of evaluation

(1) Left to right, one time: the operands of an operator, the receiver and the arguments of a call, the fields of a record literal in the order written (not the order of the type), the elements of an array, tuple, map or set literal, and the holes of a template. `&&`, `||`, `??`, `?.` and `? :` evaluate their right side only when it is needed. The subject of a `match`, the collection of a `for`, and the bounds and the step of a range are evaluated one time, before the first iteration.

(2) `place = value`: first the index expressions inside `place`, left to right; then `value`; then the checks of the store and the store. `place op= value`, `place++`, `place--`: first the index expressions inside `place`, one time; then the old value is read, with its check; then `value`; then the operation with its checks; then the store.

(3) A value is fixed when it is evaluated: a later operand of the same expression, and the callee, cannot change the value that an earlier operand gave (the pass copies a view that a later operand or the callee may write).

(4) For an `&` argument and a `&self` receiver, the index and key values of its place are evaluated in argument order; the access starts when every argument, a default value included, is evaluated and ends when the call returns; the checks of its place (an index in range, a present key for `m.get(k)!`, a present value for `p!`) run when the access starts.

(5) A default value of a parameter is evaluated at each call that leaves the argument out, after the written arguments. A field default of a record is evaluated at each literal that leaves the field out, after the written fields.

(6) One place decides: `legalize` (TGT7) rewrites every expression whose native order differs on some target into temporaries, from one table of native orders that the conformance suite checks. An emitter never reorders.

**Why.** No target is "the reference": Swift reads the left side of `+=` after the right side; Rust evaluates the right side of an assignment before the index of the left side; Swift wants literal fields in declaration order. Draft 1 had no rule, and the lab found two texts for `&` arguments.

## VAL13 — Errors and warnings of ownership

Every error is decided from the text of one function and from declared signatures; an edit inside another function can never make one appear.

- No error reads an inferred fact (G11). "Shared variable" in X4 is the definition of VAL1, and "lambda value" in X5 is the class of VAL7. Both are syntax.
- A case in `tests/check/` (TEST2) holds this: a callee that starts to store its callback creates no error in a caller.
- X1 to X6, the no-cycle rule of VAL7 and the dead-change error of VAL9 are decided in step 3 of the pipeline (TOOL2), on the control-flow graph of each function. The ownership pass in step 5 reuses the graph and reports no error (VAL3).

**Errors.**

- **X1** two `&` arguments of one call overlap, the receiver of a `&self` method counts (fix: `xs.swap(i, j)`, or two statements).
- **X2** a lambda argument names a place that overlaps an `&` argument of the same call (fix: read it into a `const` before the call).
- **X3** the body of `for (&x of xs)` uses a place that overlaps `xs`, other than through `x` (fix: use `x`, or loop over `0..<xs.length`).
- **X4** `spawn f(&x)`, or `spawn x.m()` where `m` takes `&self`; a shared variable passed with `&`, or as the receiver of a `&self` method, to an `async` call; `for (&x of shared)` with an `await` in the body (fix: pass the value and return the new value).
- **X5** a lambda value captures an `&` parameter, `&self`, or the variable of `for (&x of ...)` (fix: copy it to a local `let` and assign it back).
- **X6** `&` on a place that cannot change: a `const`, a read-only parameter, a view, a temporary, a place inside a tuple or inside a pattern binding (fix: "use `let`", or build a new value). "A view" here is a binding that is a view (a `const` view, a loop variable without `&`, a pattern binding) or a result of `find`, `first`, `last`, `at`, or `map.get(k)` without `!`. A field, an element or `p!` of a `let` or `&` place is not such a view: it can change (VAL4). An assignment through `find`, `first`, `last` or `at` is X6 too; the fix names `xs[i]` and `findIndex`. `m.get(k)!` on a `let` or `&` map is a place that can change (TYP5), so it is not X6.

**Warnings and hints**, never errors (the second tier of diagnostics, TOOL7):

- **W1** copy in, copy out where the callee, or a function value passed to it, also uses the variable by its name ("it sees the old value and its write is lost"; the note lists the call chain).
- **W2** a copy of a type that is not shared inside a loop or inside the direct lambda of an array, map or set method (VAL9 gives the places).
- **W3** a `let` that is made from a place of another variable and is then changed, while the source is still used (the hint of VAL9).

Everything else that looks like a conflict is answered with a copy. `addLen(&todos[0], todos.length)` is legal (values first, VAL12).

**Why.** "The same call cannot read or pass the same variable again" of draft 1 rejected legal code and accepted the code that panics. Issue 1: X4 and X5 used a class that came from the inferred fact "only called", so an edit inside a callee created an error in a caller, against G11 and against the first sentence of this decision. Issue 7: every error of a program comes from the steps that `canoa check` runs (G6), and the facts exist only after step 4; so the errors are decided in step 3, not inside the pass. Issue 13: without a rule, `todos.find(f)!.done = true` had two readings: a change of the element, or X6.
