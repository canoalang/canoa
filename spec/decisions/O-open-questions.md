# O. Open, for the owner

C-n, A1 to A6, "issue n" and R1-n to R4-n name items of the design lead rulings (`canoa-specs/survey/design-lead-rulings.md`; the R keys are in Part 6).

Only the owner can answer these. Each question has a proposal, an answer that the design lead gave (O5, O6, O12), or an answer of the owner (O2, O19, O21). The owner can reverse every answer. The decisions hold the proposal or the answer until the owner answers.

## O1 — Free npm names

**Question.** Are the npm scope `@canoa`, the name `canoa` and the name `create-canoa` free?

**Proposal.** Check before the first publish; fallback `@canoalang` and `create-canoalang`.

## O2 — License of the repository

**Question.** License of the repository.

**Answer** (the owner, 2026-12-22). MIT OR Apache-2.0, the usual choice of Rust tools. The texts are `LICENSE-MIT` and `LICENSE-APACHE`; each published package holds both (`../toolchain/npm-and-vite.md`, section 3.3). The Zed extension cannot be published without a license file.

## O3 — The 53-bit `int` against the POC rule

**Question.** `int` as the 53-bit safe integer (NUM1) changes the POC rule (32 bits).

**Proposal.** **Answered by the number lab: accept NUM1.** 32 bits with a trap gains nothing on Rust, Swift and Node and makes every value above 2^31 a `bigint` in TypeScript.

Cost to accept: an arithmetic kernel on `int` runs 1.31 to 2.05 times slower than wrapping 32-bit code; a developer who needs that speed writes `i32` (NUM3).

## O4 — The leading dot and `impl` with `self`

**Question.** Two spellings differ from the POC. First, a variant of an enum can be written with a leading dot (`.Circle(1)`) wherever the expected type is that enum or its optional (SYN5). The POC wrote the bare name there (NS 10). In Canoa a bare name is an error with a fix. Second, inside an `impl`, a function whose first parameter is `self` is a method, and a plain function is called only as `name(value)` (SYN12). The POC also called a plain function with a dot (NS 45), and it rewrote an `impl` into plain functions of the file (NS 102).

**Proposal.** Keep both. Review them with the surface on one page in `../language/tour.md`, section 18.

## O5 — TypeScript libraries with types in 0.1

**Question.** How much "TypeScript library interop with types" must 0.1 hold (C-5)?

**Answer** (decided, C-5; A2). Typed access to TypeScript libraries is in 0.1, in two parts (FFI5a). The design lead answered this question; the owner can reverse it.

- The language part, in step M5. A name from a `ts:` import is a foreign value. The project's own `tsc` checks the generated file (FFI11), and its errors come back at Canoa positions.
- The editor part, in step M7. Hover, completion and signature help on foreign values and inside raw `ts` text come from `tsc --api`. M7 is not a gate of the release. If lab L4 shows that the API cannot be used, this part moves to [next], and 0.1 ships with the check alone.

FFI5b stays [next]. Declarations by hand (`extern fn`, `extern type`) stay legal in 0.1, and `tsc` checks them (FFI5, FFI11).

Lab L4, the first task of M5, measures the size of the engine client. The owner reviews this answer with that number (ROAD).

**Why.** The owner asked for TypeScript libraries with types and suggestions, and the owner's own libraries are called with lambdas and object literals. The language part needs no engine: the project's `tsc` already checks generated files (FFI11). Only the editor part needs `tsc --api`, and it cannot block the release (C-5). Draft 2 proposed 0.1 with checked declarations by hand, and the engine as the first step after 0.1. The engine in M5 would move the release by about one month of one engineer (the estimate of the interop critique, `canoa-specs/survey/critique-interop-project-integration.md`).

## O6 — Immutable record types

**Question.** Immutable record types (VAL11, C-10). Without them a program that keeps old states (undo, history, time travel) copies the state for each step: 2.5 to 6 times slower than usual TypeScript code. With them the cost is gone, and the language has one more kind of record and one more keyword.

**Answer** (decided, C-10; A4). The rule is specified now (VAL11), and the types are built right after 0.1 (SCOPE). The word `readonly` is reserved now (SYN4), before the syntax is frozen at M3. The design lead answered this part; the owner can reverse it.

**Still open.** The exact form of the types. It is decided with the owner when they are built.

**Why.** The proposal said "reserve the form now", but no word was reserved, and the syntax is frozen after M3 (issue 40). The reserved word is `readonly` (A4).

## O7 — `npm install` as the one install path

**Question.** Is `npm install` the one install path also inside Cargo, SwiftPM and Gradle projects (PRJ5)? A Rust, Swift or Android developer then needs Node and a `package.json` in the project.

**Since TOOL14** the packages of a project need no Node: `canoa install` reads the npm registry itself. The question stays open for the compiler: a hook finds it through the npm package `canoa` (PRJ5).

**Proposal.** Yes for 0.1 (one compiler version for editor and build); `CANOA_BINARY` and `PATH` are the ways without npm. Native channels (crates.io, an artifact bundle, Maven Central) are [next] with the build plugins.

## O8 — Two limits on Swift in 0.1

**Question.** Two limits on Swift in 0.1: all stateful Canoa code runs on the main actor (ASY3), and a trap always stops the process, also in a task, a request handler and a test (ERR3).

**Proposal.** Accept both for 0.1. The first ends with workers (ASY4). The second has no fix that Swift allows.

## O9 — The shape of the examples

**Question.** The shape of the examples (TEST5): a Swift package built on Linux and macOS, or an iOS app; a JVM application, or an Android app.

**Proposal.** A Swift package with a command-line target, and a JVM application, are built and run in CI. An iOS app and an Android module are templates that CI builds when a macOS host and the Android SDK exist (O10).

## O10 — CI hosts

**Question.** CI hosts (TEST6): macOS arm64 and Windows x64 runners cost money, and Swift on Apple platforms cannot be tested without macOS.

**Proposal.** Linux, macOS and Windows as in TEST6. Without macOS no `darwin` package and no Apple claim is published.

## O11 — The first user in the order of work

**Question.** The order of work (ROAD) puts a library with tests on four targets and an editor (M4) before async, `std` and the web app (M5). Is that the right first user?

**Proposal.** Yes: shared logic inside existing projects is useful early and tests the hard parts first. If the first user must be a web developer, M5 comes before M4.

## O12 — Where the HTTP server lives in 0.1

**Question.** Where the HTTP server lives in 0.1 (C-6): inside `std` for Rust only, in the templates as hand-written host code, or on four targets.

**Answer** (decided, C-6). `http.serve` in `std`, in the Rust runtime only; `fetch` on TypeScript only; the types on four targets (STD4). The design lead answered this question; the owner can reverse it.

Lab L3, the first task of M5 (A3), confirms it or moves the server to the template. The first item of [next] for `std:http` is `serve` on TypeScript (Node, Bun, Deno).

## O13 — Costs that stay in 0.1

**Question.** The costs that stay in 0.1 and that the documentation must say plainly:

- A copy of a record or a collection is a deep copy.
- `int` checks cost 1.3 to 2 times in arithmetic kernels.
- A value that enters from native code is checked at every depth: a `public` function with a read-only `int[]` parameter checks every element at each native call (FFI9, rule 5).
- A `public` function that stores an argument copies it.
- A user function that returns a part of state copies it (a cached page of 52.8 kB: 99 times in Rust).
- A call of a function value costs 3.2 times a direct call in Rust.
- The ordered map costs 1.25 times in Rust.
- String `==` on Swift costs 7 to 8 ns more on short equal strings.
- `i64` and `u64` are `bigint` in TypeScript (2.8 to 65 times slower than `number`).
- An index loop over a string is quadratic (use `for of`).
- `let user = users[0]; user.active = true; save(user)` changes a copy, and `users[0]` keeps its value. A TypeScript developer reads it as a change of the element. In 0.1 the hint W3 of VAL9 says so (issue 16).
- A reference cycle through native objects is never freed on Rust and Swift (TYP12).

**Proposal.** Accept, and print this list in the performance chapter. Each item has a named way out (VAL11, NUM3, C-1, C-9, STR2). For the copy of an element, W3 names the way out: `users[0].active = true` or `for (&u of users)`. For the entry check, a `float[]` parameter is never checked, and a fixed-width array (`i32[]`, NUM3) is not checked on Rust, Swift and Kotlin. For a cycle through native objects, host code breaks the cycle (TYP12).

## O14 — Runtime floors

**Question.** Are the runtime floors right for the first users: Node 24 and Bun 1.4 (TGT2); Rust 1.98 (TGT3); Swift 6.2, with macOS 15, iOS 18, tvOS 18 and visionOS 2 and no watchOS (TGT4); JDK 21 and Android API 34 (TGT5)?

**Proposal.** Yes. A lower floor makes the Unicode version of G10, point 4, older, and the chapters then name the new version. A Node older than 24 lacks parts of ES2025 (TGT2). watchOS stays out, because its `arm64_32` code has a 32-bit `Int` (TGT4).

## O15 — A generic type that grows inside itself

**Question.** What does a type such as `type Nest<T> = { value: T, next: Nest<T[]>? }` mean? Each step holds a new type, so the list of types has no end. Rust and the Swift and Kotlin copy functions need that list.

**Proposal.** Make it an error with its own code. A generic type may hold itself with its own type parameters (`Tree<T>?`) or with types that name no type parameter. The compiler does this: the error is CN2132 `growing-type-arguments`, and a generic function that calls itself with larger type arguments gives it too (`../language/types-and-checking.md`, sections 4.4 and 10.1, CD-types-80).

## O16 — An `extern fn` inside an `impl`

**Question.** May an `impl` hold an `extern fn`? The grammar accepts it (`FnDecl` is an `ImplItem`), but FFI2 describes only a top-level function: the host form names a top-level native function, and no rule gives the native name of a static function or the name of the receiver in a raw text.

**Proposal.** No: a function of the `impl` calls a top-level `extern fn`. Make the form an error with its own code. The compiler does this: the error is CN4016 `extern-in-impl` (`../language/interop.md`, section 3.8, rule 8, CD-interop-50).

## O17 — The main thread of Swift on Linux

**Question.** What is "the main thread" for the output buffer and the trap function of the Swift runtime (`targets/swift.md`, sections 11.2 and 11.3)? The chapter records the thread of `cnStart` one time. On Linux the main actor leaves that thread at its first wait and goes on in a thread of the dispatch pool. After that, `print` takes the path for other threads, and a trap does not flush the buffer: the output before the trap is lost.

**Proposal.** The thread that the main actor has now. The runtime records it again when a task starts and when a wait ends (`cnResumed`). The compiler does this today, because the case `async/task-trap-later` loses a line with the text of the chapter.

## O18 — The Rust form of an `async` function value with captures

**Question.** How does Rust print an `async` lambda that captures a value? CD-rust-12 gives a nested `fn`, because a closure with no expected type cannot name the lifetime of its argument in its result. But a nested `fn` cannot hold a capture.

**Proposal.** A closure with an expected type. `let cn_v: Rc<dyn for<'cn_a> Fn(&'cn_a str) -> CnFuture<'cn_a, R>> = Rc::new(move |a: &str| { let c = c.clone(); Box::pin(async move { f(a, &c).await }) });` takes the lifetimes from the written type, and each call owns its copy of the captures. The compiler prints this form for every `async` function value with captures (`async/lambda`, `async/function-generic`). Without captures nothing has to live around the call, so the box holds its future alone (CD-rust-41), and a lambda that only hands on returns the future of its call with no box (CD-rust-40).

## O19 — The budget of the TypeScript stage on TypeScript 6.0

**Question.** Does the budget of 1 second for the TypeScript stage (ROAD, L4) hold on every supported `tsc` version? `canoa check` on one page with the `dom` library takes 0.25 s with 7.0.2 and 1.01 s with 6.0.3 (`labs/typescript-check`). On 6.0.3 an empty project takes 0.35 s with no `dom` library and 1.16 s with it, so the generated code is almost none of the time.

**Answer** (the owner, 2026-12-22). The budget holds from 7.0. Version 6.0 stays in the table of TOOL9 with no budget, because a project can move to 7.0 and the check gives the same errors on both.

## O20 — A spread argument of a TypeScript call

**Question.** Does a call of a foreign value take a spread argument, as in `div({ className: "bar" }, ...children)`? The table of `language/interop.md`, section 6.2 does not list it, and CD-types-35 allows a spread argument only for a rest parameter. Libraries such as Nuclo take their children as a rest parameter, so a list of children has no other direct form.

**Proposal.** Yes, as the last argument of a call or of `new`, with an array or a foreign value. It is printed as written, and `tsc` checks it against the rest parameter. The compiler does this today, because the CRM needs it (CRM-03).

## O21 — The measure of the `int` loop

**Question.** What does lab L8 judge? TEST4 bounds "a numeric loop with `int`", but it names no program and no reference. The lab measured eight kernels against two references, 64-bit and wrapping 32-bit, and 13 of its 64 rows are above their start value (`labs/interval-proof/CONCLUSION.md`).

**Answer** (the owner, 2026-12-22). The workload `numeric-loop-int` of `benchmarks/`, one fold against plain 64-bit code with no checks. The budgets stay at 2.0 on TypeScript, Rust and Swift and 2.2 on Kotlin. The kernels of the lab stay as a record and have no budget. The gate still needs a run on the fixed machine (TEST4).

## O22 — The runtime files in the project of a user

**Question.** `canoa build` writes the runtime of a target (`cn_rt.ts`, `cn_rt.rs`, `cn_rt.swift`, `cn_rt.kt`) into the project of the user. Under O2 a program that ships them must carry a license notice of Canoa. Is that wanted?

**Proposal.** No. Give the generated output and the runtime files that `canoa build` writes an exception that asks for no notice, as compilers usually do. Until the answer, O2 holds for them.

## O23 — The exclusivity check of module state on Swift

**Question.** C-18 keeps the run-time exclusivity check of Swift on, also for a top-level `let`. The workload module-state sits at the limit of its budget on Swift, with runs on both sides. Does the check stay?

What is known:

- The check no longer runs in each turn. A small function that uses module state is printed `@inline(__always)` (`../targets/swift.md`, section 5.7), and Swift then proves that one check covers the loop.
- The rest of the distance to the reference is the range test of NUM1 on each `int` operation, and the test that the list has one owner. The branch to a trap keeps that second test inside the loop.
- A hand-written Swift program with a struct for the state and the same range tests and traps is not faster than the generated one. So the usual Swift form does not reach the limit with a margin either.
- One form with all checks is a little faster: the loop holds the list in a local, gives it to the functions as a hidden `inout` argument, and puts it back at its end. Swift then tests the owner of the list one time. The compiler does not write this form. It needs a proof that nothing else in the loop reaches the binding.
- The same generated program with the check off is faster by about as much. The check still costs something, but it is not the main part.

**Proposal.** (a) Keep C-18: with the check off, the row would pass only by a small margin, and the check finds real errors. (b) Decide the budget of this workload on Swift again on the fixed machine (TEST4), against a reference that does the same tests. (c) Mark the storage of module state `@exclusivity(unchecked)`, as the runtime classes are: this needs a proof that no generated code holds a write access to a cell while another access to it starts. (d) Write the form with the list in a local, for a gain on loops of this shape only. Until the answer, C-18 and the budget hold, and a run over the budget is a miss.

## O24 — The limits of `http.serve`

**Question.** `serve` read a body of any size into memory, and it waited without end for a client that stopped in a head, in a body or in the read of a response. One client could take all memory or all connections of a server. Which limits does `serve` have, and which of them does a program choose?

**Proposal.** The option `maxBodyBytes` with the default 2 MiB, and a fixed wait of 30 seconds for each part (`language/prelude-and-std.md`, section 19.5, step 7). The compiler does this today. A program that takes uploads above 2 MiB sets the option.

## O25 — The measure of the linear-time contract

**Question.** The linear-time contract (TEST4; `../toolchain/testing.md`, section 12.7) bounds a time by 1.10 times the growth of the tokens. No step of the compiler is known that is not linear for the inputs of the contract (generic calls nested below a narrowing are outside them, types 6.4), and 1 to 7 of the 35 series still miss on the quiet development computer. Does the contract stay a measure of time by tokens?

The measured note of section 12.7 has the numbers. The contract found two quadratic steps on 2026-12-24, which are repaired: 28 to 34 series hold now, and 19 held before. On 2026-12-26 two runs on the quiet computer held 28 and 29; input 1 for `canoa check` missed in both with 1.25, in the one step from 4,000 to 8,000 reads; that is cause 5. Five causes are left, and none is a step that does work for each pair of nodes:

1. A computer that runs other work changes the best of five of the same binary by a factor of 1.44 in the median. The bound allows 1.10.
2. In the depth series of nested calls and of the chain, the tokens outside the levels cost less than the tokens of a level. The instructions for each token grow by up to 1.094 in the first step, although each level costs the same.
3. In the depth series of nesting, the indentation makes the source and the output of Rust, Swift and Kotlin grow with the square of the depth.
4. The data of a large input leave the caches: the chain costs the same for each token at each depth with 5 functions, and up to 1.12 times more in a step with 200.
5. The allocator of the C library gives memory back to the kernel between two runs. If each of the five runs of one size has to get it again, that size costs about 1.2 times more, and the step to it fails. The length of the path of the program is enough to change which size it is. The work of input 1 (allocations, bytes, taken branches) doubles in each step.

**Proposal.** None is adopted, and the bound stays. First run the contract on the fixed machine with nothing beside it (section 12.4); only that run says what the caches cost. Then, if it still fails: (a) judge a count of instructions with the bound 1.10, which finds each quadratic step and does not depend on the load or on the allocator, and keep the time as a report; or (b) keep the time, and compare a depth series by its levels, with the time of the same functions without levels taken off. Until the answer, a miss of the contract is a miss.

## O26 — A local with the name of a variant on Rust

**Question.** TGT3 lists the lints that the generated Rust module turns off. The list did not hold `bindings_with_variant_name`, which rustc makes an error (E0170). So `enum Dir { up, down }` with `const up: Dir = Dir.up` ran on three targets, and Rust refused it. Is one more lint in the list right?

**Proposal.** Yes. The lint finds a pattern that forgot the path of its variant, and the printer writes the path in each pattern. The compiler does this today. The other way is to rename such a local, against TGT7.
