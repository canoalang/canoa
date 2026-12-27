# TOOL. Toolchain

The chapters of `../toolchain/` hold the details of this area. `../toolchain/architecture.md` has the pipeline, the crates, the data types of each step, diagnostics, span maps and determinism. `../toolchain/ir.md` has the IR, the intrinsics, the capability table and `legalize`. `../toolchain/cli-and-projects.md` has the CLI. `../toolchain/editors-and-lsp.md` has the language server, the VS Code and Zed extensions and the grammars. `../toolchain/npm-and-vite.md` has the npm packages, the Vite plugin and its protocol.

C-n and R1-n to R5-n name items of the design lead rulings (`canoa-specs/survey/design-lead-rulings.md`; the R1 to R4 keys are in Part 6, and the R5 keys are in Part 7).

## TOOL1 — One Rust program, one slot per file

Everything is one Rust program: compiler, formatter, watcher, language server, build service. Edition 2024. Pure passes over immutable data.

**Incremental work** is one slot per file. A slot keeps the output of each phase together with the value of the inputs it was made from (one small `Memo` type). An output is made on demand and made again only when that value changed. Summaries are compared with `==`, not with a hash.

Snapshots are immutable; one thread changes the workspace. No file's check asks for another file's check, so the slots cannot deadlock.

No query engine, no async runtime, no C code, and no cache on disk in 0.1.

## TOOL2 — Pipeline: seven steps

Each step is a pure function with one output type. The data types of each step are in `../toolchain/architecture.md`; the IR and `legalize` are in `../toolchain/ir.md`.

(1) File, parallel: `text -> tokens -> lossless tree -> HIR + summary`.

(2) Project, sequential, small: `summaries -> signatures` (names, types of declarations, indirect fields).

(3) File, parallel: `HIR + signatures -> types, control-flow graphs, diagnostics, local facts`.

(4) Project, sequential, linear: `local facts -> facts` (MOD7).

(5) File, parallel: `HIR + types + control-flow graphs + facts -> IR with ownership` (lowering, order of evaluation, the ownership pass, derived functions).

(6) File and target, parallel: `IR -> legalize -> print`, giving text and a span map.

(7) Project and target: `module records -> project files` (PRJ7).

**One entry.** The CLI, the language server, the Vite service and the test runner reach the steps only through the workspace and its snapshots. No client calls a step function itself. The workspace runs step 1 when it takes a text, and step 2 when it makes a snapshot. `Snapshot::build` runs the steps from 3 to 7 that a request asks for. `Snapshot::native_head` runs step 4 and the path of the recorded API (MOD2) on one declaration, for the native signature on hover (TOOL7; FFI9, rule 7). It uses the functions that `build` uses, so its text for a `public` declaration is its line of the recorded API.

**Errors.** Every error of a program comes from steps 1 to 3 (G6). The one exception is an error of target text: only the compiler of the target can find it (FFI11). Steps 4 to 7 report no error of the program.

Step 3 builds the control-flow graph of each function. With the graph it decides X1 to X6 (VAL13), the no-cycle rule (VAL7) and the dead-change error (VAL9). Step 5 reuses the graph.

These rules read no fact of step 4. The class of a lambda that they use is syntax (VAL7): a lambda is direct only as an argument of a prelude function whose parameter the prelude text declares "only called". The inferred fact "only called" chooses the representation and nothing else.

**What `canoa check` runs.** Plain `canoa check` runs steps 1 to 3. After them it runs two named stages. The stages give warnings and target-text errors only.

- **The API comparison:** step 4, and then the comparison with the recorded API (MOD2).
- **The TypeScript check,** for a build unit with the target `ts`: steps 5 to 7 for that target into `.canoa/check/ts/` (ID3), and then the project's `tsc` (FFI11). Of step 7 the stage writes only the runtime file, which the generated files import. Before `tsc` the stage also writes `.canoa/tsconfig.json` (FFI8) with its fixed bytes when the file on disk differs (changed in the chapter review). The stage runs only when steps 1 to 3 and the project model gave no error. When the project's `tsc` cannot run, the stage runs no step and writes no file, and it gives only the warning of FFI11.

Outside the steps, plain `canoa check` and `canoa check --compile` also read native manifests for two warnings: a native dependency that the manifest does not list (TGT6), and `panic = "abort"` in a Cargo profile (ERR3, point 6). `canoa build` and `canoa watch` give the first warning too. The language server and the service do not run these checks, because they read files that the workspace does not hold.

`canoa check --copies` (VAL9) also runs steps 4 and 5, and gives warnings and the list of copies only.

The 0.5 s of a cold `canoa check` in TEST4 is for steps 1 to 3.

**Warnings and hints of ownership.** W1 and W2 of VAL13 and the lints and hints of VAL9 come from step 5. They come with tier 2 (TOOL7). The warning of VAL8 for a top-level initializer reads facts, so it comes after step 4: with the API comparison of `canoa check`, in a build, and at tier 2 (TOOL7). It is never an error (G11).

**Lowering.** Sugar is rewritten in step 5, never in the parser. Step 5 runs one time for all targets. For a file with `#if` it runs one time for each different list of chosen branches: configurations that choose the same branches share one IR. A configuration holds the conditions that Canoa resolves: the target, the TypeScript and Kotlin platform, and `debug` on TypeScript and Kotlin (FFI4). A system condition and `debug` on Swift and Rust stay in the IR as one node, `native_if(cond, a, b)`. Each branch of the node is lowered alone. Only the Swift and Rust printers print the node. Lowering reads the build mode only to choose branches. Outside `#if` the build mode changes only the Kotlin output: in a `--debug` build the Kotlin printer (step 6) prints the debug check of FFI10.

**Derived functions** (equality, order, text, copy, JSON) are IR items with bodies, never source text. Equality, order, text and copy are emitted with the type, in the module that declares it, used or not (decided, C-13). So the output of a module does not depend on its users (MOD6). M2 measures the cost of this rule (ROAD). A JSON codec is the exception: it is emitted in the module that uses it, as private functions (the wire format makes two copies equal). On Rust and Swift, the codec of a named type is its impl of the runtime trait (Rust) or its conformance to the runtime protocol (Swift), which the `Json` bound of TYP13 reaches; such an impl cannot be private to a module. So on these two targets every named type that is `Json` gets its codec in its declaring module, next to the type, used or not, as C-13 does for the copy and the equality; M2 measures the cost. The runtime holds the generic impls for optionals, arrays, maps, sets and tuples, and the project file of PRJ7 holds those of the shape types. TypeScript and Kotlin keep the private codec items of the module that uses them. A type that a declaration file declares has no declaring module in the output. The runtime holds all its derived functions, the JSON codec included, on every target, with the one exception of TGT6. These functions are runtime text, not IR items: a call names them with an operation of the runtime (`../toolchain/ir.md`, section 8.1, rule 4). A derived hash comes with record keys **[next]** (TYP5). On TypeScript, `legalize` removes a private derived item, such as the equality of a private type, when its module does not use it (TGT7; `../toolchain/ir.md`, section 11.1). Under `noUnusedLocals` (TEST3), `tsc` rejects a declaration that is not exported and not used (TS6133). Only its own module can use a private item, so the output of a module still does not depend on its users (MOD6).

**Why.** An error must not wait for a build, and an inferred fact must not give an error (G6, G11). X1 to X6 and the dead-change error need places, overlap and liveness, so step 3 builds the graph. The facts exist only after step 4, so an error rule cannot read a fact; the class of a lambda is syntax for that reason. Plain `canoa check` already needed later steps: FFI11 runs `tsc` over generated files, and MOD2 compares the recorded API, which needs the facts. The two stages give that work a name and a folder, and a `tsc` run cannot fit in 0.5 s. On a fresh clone `tsc` stopped with TS5083 until the stage wrote `.canoa/tsconfig.json`: the file is not committed, and under Vite and Bun the tsconfig of the check folder extends the project's `tsconfig.json`, which extends that file (`tsc` 6.0.3 and 7.0.2; `../language/interop.md`, section 12.2) (changed in the chapter review). A printer cannot write `#if os(iOS)` from an IR that holds one configuration, so the conditions of the native build stay in the IR. Derived functions are emitted with the type because the output of a module must not depend on its users. Only simple types are keys in 0.1 (TYP5), so no hash is derived. `tsc` 7.0.2 with `noUnusedLocals` rejected a derived function of a private type that nothing used (TS6133). Without that function, it rejected the private type that only the function named (TS6196). Rust (`dead_code` is allowed, TGT3), swiftc 6.4.2 and Kotlin 2.4.10 accept an unused private function under TEST3 (R2-046). Two modules of one crate or of one Swift module that both encoded a `Box<User>` did not compile: rustc 1.100.1 gave E0119 (conflicting implementations of the trait for `User`), and swiftc 6.4.2 gave an invalid redeclaration (R4-002). The TypeScript stage started "with a `typescript` package" and also gave a result without one. So the target starts it, and a `tsc` that cannot run gives its one warning. A file with an error has no IR, so the stage needs a check with no error (R5-081).

## TOOL3 — Crates and their borders

Crates under `crates/`:

- `canoa_base`: spans, ids, interner, diagnostics, the code table, line index, `par_map`.
- `canoa_syntax`: lexer, parser, lossless tree, typed views, the keyword table.
- `canoa_fmt`.
- `canoa_check`: HIR, summaries, signatures, types, checks (also the errors of ownership, with the control-flow graph of TOOL2, step 3), local facts and their solver; the prelude and `std` declarations as embedded `.canoa` text.
- `canoa_ir`: IR types, intrinsics, code writer, span maps.
- `canoa_lower`: HIR to IR, order of evaluation, the ownership pass, derived functions, the capability table, `legalize`.
- `canoa_emit_ts`, `canoa_emit_rust`, `canoa_emit_swift`, `canoa_emit_kotlin`: each depends on `canoa_base` and `canoa_ir` only, and embeds the runtime source of its target.
- `canoa_project`: project file, module graph, slots, build plan; pure.
- `canoa_ide`: editor features as pure functions.
- `canoa_npm`: the packages of `canoa install` (TOOL14): versions, `.npmrc`, the tree of `node_modules`, the lockfiles of npm, bun and pnpm, and the files of an archive; pure.
- `canoa_host`: the only code that touches files, processes and the network.
- `canoa_lsp`.
- `canoa_cli`: binary `canoa`.

Outside the shipped graph: `canoa_conformance` (the runner of TEST1; it uses the build plan of `canoa test`), and `canoa-build` (**[next]**, PRJ2). There is no interpreter of the IR, so no crate holds one (TOOL13).

Cargo enforces the borders: no emitter sees another emitter or the checker; the formatter needs only syntax. CI builds `canoa_project` and everything below it for `wasm32-unknown-unknown`, so that the core stays portable to a wasm build of the compiler ([later], ROAD). The Clippy lints `disallowed-types` and `disallowed-methods` check that the core touches no file and no process. They forbid the files, the processes, the environment, the network and the clocks of `std` in every crate except `canoa_host`, and CI runs Clippy with them as errors. A benchmark is not shipped, so it may allow them at its own root.

**Why.** The wasm build was said to prove that the core touches no file and no process. It does not: `std::fs`, `std::process`, `std::env` and `std::time::SystemTime` compile for `wasm32-unknown-unknown` and fail only when they run (rustc 1.100.1). Cargo keeps the borders between crates, and Clippy keeps the border of the machine (R1-106).

## TOOL4 — Dependencies of the compiler

Dependencies: `rustc-hash`, `unicode-ident`, `serde`, `serde_json`, `lexopt`, `annotate-snippets`, `notify`, `lsp-server`, `gen-lsp-types`, `miniz_oxide`; for the registry of TOOL14 `ureq`, `rustls`, `ring` and `flate2`; `expect-test` for tests. Each behind one Canoa module.

The compiler core (syntax, check, IR, lowering, emitters) has no third-party crate except the hasher and the Unicode tables. A crate is added when a measurement or a feature asks for it. No TOML crate and no other parser of a native manifest (`Cargo.toml`, a Gradle build file) is a dependency. The checks that read a native manifest (TGT6; ERR3, point 6) test its text line by line, and they give warnings only. The completion of the editor reads the lines of its dependencies in the same way. A native manifest that cannot be read gives no warning and no failure.

## TOOL5 — The CLI, diagnostics and the code table

**Commands:**

- `canoa new` and `canoa init` (PRJ3).
- `canoa check`, with `--compile` (FFI11) and `--copies` (VAL9). TOOL2 says what plain `canoa check` runs.
- `canoa build [--target t] [--out-dir dir] --debug|--release`. `--target` builds one target of `canoa.json` (the default is every target), and `--out-dir` replaces the `out` of that target (PRJ1); the build hooks of PRJ2 use both. The flag `--debug|--release` gives the value of the condition `debug` (SYN13) on TypeScript and Kotlin, where Canoa resolves it (FFI4). The default is `--debug`. The Vite plugin takes the Vite mode (TOOL10). On Rust and Swift the flag changes nothing: there `debug` is a native condition (FFI4). On Kotlin `--debug` also turns on the debug check of FFI10, which the printer writes (TOOL2).
- The build mode of other commands: `canoa watch`, `canoa run`, `canoa test` and `canoa sync` take the same flag with the same default; the TypeScript stage of `canoa check` uses `--debug`; a build hook of PRJ2 passes the mode of the host build (`--release` for a release variant of Gradle or Android).
- `canoa watch`.
- `canoa run [--target t]`. It builds the scratch host of MOD4 and runs `cn_main`. The default is the first target of `canoa.json`. `canoa run` returns the exit status of the program when its build has no error.
- `canoa test` (MOD4).
- `canoa fmt` (TOOL6).
- `canoa fix [files]`. It applies every fix that is marked safe, in rounds: check, take the fixes whose edits do not conflict, apply them, and check again, at most 16 rounds. `../language/typescript-forms.md`, section 2.7 holds the one algorithm. The fix-all action of the language server (TOOL7) runs the same rounds on one file.
- `canoa lsp` (TOOL7).
- `canoa service --stdio`, for the Vite plugin (TOOL10).
- `canoa sync`. It writes `.canoa/`.
- `canoa install [packages]`, also `canoa add`, and `canoa remove <packages>` (TOOL14).
- `canoa --exe-path`.

Every command except `lsp`, `service` and `--exe-path` has `--message-format human|json` and `--timings` (changed in the chapter review). With `--message-format json`, each message is one JSON object on one line, and every command uses the one schema of messages of `../toolchain/cli-and-projects.md`. The first field of an object is `type`. `canoa check --copies` prints each copy as a message of type `copy`, and its `summary` message counts the copies of each reason (VAL9).

**Exit codes:** 0 ok; 1 errors in the program; 2 configuration errors (also a configured target that could not be checked); 3 internal error. When several codes apply, a command exits with the first that applies, in this order: 3 for a bug of the compiler, then 2, then 1, then 3 for an error of a target compiler inside code that the compiler made (TOOL11), else 0. A bug of the compiler is a panic (TOOL12) or an error in the prelude or `std` declarations that the compiler embeds (TOOL3). `canoa run` uses this order for its build, and it returns the exit status of the program only when the build has no error.

**A diagnostic is one value:** a code, a severity (error, warning, hint), one primary span, a message, labels, notes, fixes, and the mark "unnecessary". A fix is a title, text edits, and the mark "safe". No two edits of one fix conflict. Two edits of one file conflict when they start at one offset, or when one starts at a byte that the other replaces. Edits of two files never conflict. One mistake gives one diagnostic: the type `Error` of the checker reports nothing again.

**One table of codes:** CN0xxx internal, CN1xxx syntax, CN2xxx names and types, CN3xxx values and ownership, CN4xxx targets and foreign code, CN5xxx project, CN9xxx style. A code is in the range of the subject of its rule, not of the step that finds it or of the chapter that defines it. The table is in `../language/diagnostics.md`. Each code has one name and one severity, and no flag changes a severity in 0.1. So an error and a warning of a target compiler have two different codes (FFI11). Each code except a CN0xxx code has a documentation page and at least one case in `tests/check/`, the one home of the programs that must not compile (TEST2). A CN0xxx code is an internal error. The page of a code is the file `website/errors/<code>.md`, served at `https://canoalang.org/errors/<code>` (ID1); the language server gives this address as the link of the code (TOOL7). The forms of a case for a warning, a hint and a project code are in TEST2. Spans are byte offsets in UTF-8. Each client, such as the CLI, the language server or the Vite service, converts them to lines and columns at its border. A step writes a line number only into text that it makes: a message or a note of a diagnostic, the explanation of a copy (VAL9), or the generated code (the position comments of TOOL11, the lines that `canoa test` prints, the probe lines of TEST7).

**Schemas.** A JSON Schema of the toolchain that has an `$id` has it under `https://canoalang.org/schema/` (ID1).

**Why.** No rule said where `debug` comes from on TypeScript and Kotlin, and `canoa run` had no rule for the target or the host. Programs that must not compile had two homes; one home stays, `tests/check/` with `//~` marks (TEST2). The order of the exit codes: a bug of the compiler can cause every other diagnostic, so it comes first. An error inside made code often follows from an error of the program, so 1 comes before it (R1-031). `canoa fix` had two algorithms, with 10 and with 16 rounds, and two rules for edits that meet. The rule "edits never overlap" let through an empty edit at the start of a replaced range or inside it. Such edits have no fixed order, so two tools could write two texts. Edits that do not conflict have one order and give one text. An offset is a place in one file, so edits of two files never conflict (R5-079). `canoa_host` is the code that touches files and processes (TOOL3), and it converts no span. Step 1 makes the line index of each file, because the steps write line numbers into text (R5-092). The JSON lines of `canoa check --copies` had no `type` and ended with an object of their own, unlike every other command (R5-094). LSP `codeDescription.href` needs the address of the page of a code, and two chapters had named two hosts for the schemas (R5-112).

## TOOL6 — The parser and the formatter

The parser never fails and never hangs: it returns a tree for any text, with error nodes. Nesting deeper than 256 levels is a syntax error, not a stack overflow. A level is a level of the tree: each link of a chain that the parser reads in a loop also counts one level (a binary operator of `a + b + c`, a postfix operation of `a.b().c`, an `else if`). So no later step meets a tree deeper than 256 levels, and a walk of the tree can recurse. Every loop of the parser consumes a token or ends. The parser is linear in the size of the text.

The formatter is a real pretty printer over the lossless tree; `canoa fmt` does not change a file that has a syntax error.

## TOOL7 — Language server [0.1]

Language server: `canoa lsp` over stdio.

**The first set of features [0.1]:** diagnostics, hover (types, and the native signature of a `public` or `extern` declaration, FFI9), go to definition, completion with resolve (also variants after `.` where an enum is expected, and after `"` where a raw-value enum is expected), signature help, document symbols, formatting, code actions for the fixes of SYN14.

**The TypeScript engine [0.1], at step M7:** hover, completion and signature help on foreign values and inside raw `ts` text (FFI5a, the editor part). The answers come from `tsc --api` of the project's `typescript` package (7.0 or later), started as a child process. The span map (TOOL11) turns Canoa positions into positions of the generated file and back. For these requests the server asks the child process; every other request follows the design below. Details: the engine reads the generated TypeScript in `.canoa/check/ts/`, which the TypeScript stage of TOOL2 writes; the event loop sends a request to the child process and answers when the child answers, so it never waits; when the project's `typescript` is older than 7.0, the engine is off and the server says so one time. M7 is the last step, and it is not a gate of the release (ROAD). Lab L4, the first task of M5, fixes the interface and measures the size of the client. If the API cannot be used, this part moves to [next], and 0.1 ships with the check alone (FFI11).

**The second set of features [0.1], after M4:** references and document highlights, rename, semantic tokens, inlay hints (types, copies, parameter names).

**Design:**

- One thread with one event loop.
- The server holds one workspace for each root package (PRJ4) that it serves. The owner of a file is the package of the nearest `canoa.json` above it (PRJ1). A request about a file is answered from the workspace of its owner, and a text goes to every workspace whose build unit holds the file.
- A request is answered by a pure function on an immutable snapshot. A request that checks a text that the editor does not hold (the rounds of `source.fixAll.canoa`, the probe of the TypeScript engine) changes a fork of the workspace, which shares its slots, and never the workspace itself.
- Positions are UTF-8 when the editor lists `utf-8` in `general.positionEncodings` (LSP 3.17), and UTF-16 in every other case. The server names its choice in `positionEncoding` and converts the byte offsets of TOOL5 at its border, with the text of the snapshot.
- A request whose `$/cancelRequest` stands later in the queue is answered with the error `RequestCancelled` (-32800), with no work.
- A later event in the queue that changes the document of a request has no effect on that request: the request is answered on the snapshot of the workspace after the events before it. The server never answers `ContentModified` (-32801) because of such a change.
- Diagnostics are pulled in two tiers: tier 1, the diagnostics of steps 1 to 3 and of the project model, on every edit; tier 2, the copy warnings, hints and lints of step 5, when the editor is idle. The project model checks the `canoa.json` files, their paths, the source folders, the dependencies and the entry module, before step 2. Its diagnostics are on `canoa.json` files.
- The word "tier" names only these two sets of diagnostics.
- The initializer warning of VAL8 reads facts, so it comes at tier 2.
- The editor gets no other diagnostic: none of the API comparison (MOD2), none of `canoa check --compile` (FFI11), and none of the checks of the host project, which read its native manifest or the manifest of an output folder (TGT6).
- Rename reads the role of each name occurrence from the checker, never from text. It never changes the meaning of a program: the server builds a fork with the edits, and it refuses a rename that makes an error or gives a name another meaning (TEST2). It never changes target text and never changes a file of a dependency package.
- The server writes no file, except the tool folder `.canoa/check/ts/` of the TypeScript check, which it runs on save (FFI11), and the file `.canoa/tsconfig.json`, which that check writes with its fixed bytes when the file on disk differs (TOOL2, FFI8); the diagnostics of that check come with tier 2 (changed in the chapter review).

**Budget:** tier 1 is inside the budget of TEST4 for the path from an edit of one function body to the diagnostics of its file (50 ms). TEST4 holds the one number.

**Why.** The owner asked for TypeScript libraries with types and suggestions (C-5). The language part needs no engine, because the project's `tsc` already checks generated files (FFI11). Only the editor part needs `tsc --api`, so it is the last step and cannot block the release. The path from an edit to the diagnostics had three numbers: 20 ms here, 50 ms in TEST4 and 100 ms in the gate of M4. One number stays, in TEST4. The tiers named only the errors of steps 1 to 3, so the warnings of those steps, the diagnostics of `canoa.json` and the warnings of the TypeScript check had no tier (R5-091). A UTF-8 position needs only a line lookup, because spans are UTF-8 byte offsets (TOOL5); UTF-16 is the default of LSP 3.17, which every editor supports (R5-110). LSP 3.17 says that a server should not answer `ContentModified` for a change that it sees in its own unprocessed messages, because a result on the older text can still be of use, and that a client cancels a request whose result it no longer needs. VS Code and Zed send that cancel. The loop handles the events in order, so when it reaches a request, the workspace holds the events before that request (R5-113).

## TOOL8 — Editors and grammars

Editors: `editors/vscode` (thin TypeScript client, TextMate grammar `source.canoa`, snippets, the JSON schema of `canoa.json`), `editors/zed` (Rust to wasm, own Cargo workspace), `grammars/tree-sitter-canoa` (generated parser committed).

Both editors register `.cn` and `.canoa` under the one language id. An editor starts the real executable that PRJ5 finds, never `node_modules/.bin`. In a project that pins `canoa`, that is the executable of its platform package, unless `CANOA_BINARY` names another. So the editor and the project's `canoa check` give the same diagnostics. An editor holds no executable and downloads none.

**Generated lists.** The keyword and operator lists of the TextMate grammar, of `grammar.js` and of `highlights.scm` are generated from the table in `canoa_syntax`; CI fails when a generated file is old, when a query does not compile against the generated parser, or when an example parses with an `ERROR` node or a `MISSING` node. The embedded-language rule for raw text is the fence of FFI3. A raw text that holds a line end is colored as the language of its target only in the canonical shape: its opening fence is the last thing on its line, and its closing fence is the first thing on its line after white space. A raw text with a line end in another shape gets the style warning `raw-text-shape` (CN9xxx). The warning reads only where the fences stand, never the content. It has no fix: moving a fence changes the raw text, and the formatter never changes raw text (FFI3).

**Order:** VS Code at M4; the tree-sitter grammar and Zed after the syntax is frozen, at M6 (ROAD); the TypeScript engine in the editor at M7 (TOOL7).

**The tree-sitter grammar** is one full grammar, written one time at M6. For text with no syntax error, it builds the nodes of the parser (TOOL6), expressions included, with the names and the fields of `../language/grammar.md`, section 8.4. Text with a syntax error can parse with an `ERROR` node or a `MISSING` node of tree-sitter. A `MISSING` node is the empty node that tree-sitter puts where a token is missing. No first form keeps expressions as tokens.

**Suggestions on foreign values and inside raw text.** On foreign values and inside raw `ts` text, the TypeScript engine gives hover, definition, completion and signature help at step M7 (TOOL7; FFI5a, the editor part). Raw text of the other targets has completion, hover and definition from the packages on the disk, and no signature help in 0.1 (the native editor serves host files). Completion also gives the modules of a target in an import, and their names.

**Why.** The owner asked for TypeScript libraries with types and suggestions (C-5), so the suggestions of the TypeScript engine are in 0.1, as the last step. The evidence calls declarations as nodes and expressions as tokens the smallest useful step from the token-level grammar of the POC (`canoa-specs/survey/research-editors.md`, section 5). The grammar comes after the syntax is frozen, so it is written one time (ROAD), and a smaller first form would be a second grammar. The highlight queries need the expression nodes for calls and member names. With them, the CI check for `ERROR` and `MISSING` nodes tests every form of expression in the examples (R2-011). A missing token gives a `MISSING` node and no `ERROR` node, and `tree-sitter parse -q` fails on it: with tree-sitter 0.27.2, `a = (b;` gave a `MISSING` node for `)` and the exit code 1 (R5-109).

## TOOL9 — npm packages

npm: `canoa` (a JavaScript launcher with `process.execve`, `canoa/vite`, `canoa/bun`, `canoa/binary`), six platform packages (`darwin-arm64`, `darwin-x64`, `linux-x64`, `linux-arm64` as static musl, `win32-x64`, `win32-arm64`), exact-pinned `optionalDependencies`, no install script; and `create-canoa` (PRJ3).

`typescript` is an optional peer dependency, with a table of supported minor versions in the compiler: a Swift or Rust project downloads no TypeScript, and a web project uses the one it has.

This table is "the supported `tsc` versions" of FFI5a, FFI11, TEST3 and the gate of M7. Lab L4 fixes its first content; the proposal is 6.0, 7.0 and 7.1. Until lab L4 ends, the table holds the proposal. Lab L4 keeps a row, and a later release of Canoa adds a row, only for a minor version that has a stable release on npm (TEST3). The check of FFI11 runs on every version of the table; the editor part of FFI5a uses only the versions from 7.0, and the gate of M7 takes its oldest version from 7.0.

The same binaries go to GitHub Releases. A machine without Node takes the executable from a release and puts it on `PATH` or names it in `CANOA_BINARY` (PRJ5). `linux-x64` and `darwin-arm64` are published at M4, the other four at M6. A release publishes nothing unless its jobs of TEST6 are green: the jobs of the three hosts, the smoke job of each platform package of its stage, and the install test.

One release job publishes a release (`../toolchain/npm-and-vite.md`, section 4.4). It publishes the platform packages of its stage first. It publishes `canoa`, and then `create-canoa`, only after those platform packages are visible in the registry. So the exact pins of `canoa` never name a version that the registry does not have. When a step before the publish fails, the job stops and publishes nothing.

**Why.** With one job for each package, `canoa` could be published before its platform packages, and an install in between would find no executable. One job in this order also lets all packages pass the one-day age gates of pnpm and Yarn together (`canoa-specs/survey/research-npm-vite.md`, section 8; R5-126). Three platforms have no host of TEST6, so a smoke job on a machine of each platform tests its executable, and a red smoke job stops the whole release (R5-124).

## TOOL10 — The Vite plugin and the service

Vite: a thin plugin that keeps `.canoa` / `.cn` ids, talks to one long-lived `canoa service` process, and returns JavaScript with a source map. The chapter is `../toolchain/npm-and-vite.md`.

**Protocol:** JSON-RPC with `Content-Length` frames on stdio (the framing code of the language server).

- `project {}` answers `{version, root, packages, serverPlatform, optimize, diagnostics}`, so that the plugin knows the packages before the first transform (changed in the chapter review). The Bun loader also sends `project` at its start, for the source folder of the root package (`virtual:canoa/host`, TGT2).
- `transform {path, platform, mode}` answers `{code, map, diagnostics}` (changed in the chapter review).
- `runtime {platform, mode}` answers `{code}`: the module `virtual:canoa/runtime` (changed in the chapter review).
- `update {path, text}`, with `text` the new text of the file or `null` for a removed file, answers `{changed: [paths]}`: every module whose JavaScript changed or that has an error, and `virtual:canoa/runtime` when a build gives a runtime that differs from the runtime of the base of its pair, or that base has none, so that the plugin invalidates them (the output of a file depends on other files, MOD6) (changed in the chapter review).
- `shutdown` ends it.

The fields of each request and answer are in `../toolchain/npm-and-vite.md`, section 5.4 (changed in the chapter review).

A client starts the service in the folder of the nearest `canoa.json` at or above its start folder: the Vite root for the plugin, the current folder for the Bun loader. The service serves the `canoa.json` of its current folder. It does not search the folders above, and it exits with 2 when that folder has no `canoa.json` (TOOL5).

**The base.** A pair is one platform and one build mode. The first `transform` or `runtime` of a pair builds all files for that pair, and the pair is then in use. The base of the pair holds the module outputs of that build, and its runtime when the build gives one. An `update` that runs its builds (`../toolchain/npm-and-vite.md`, section 5.4.4) builds all files again for each pair in use; the slots of TOOL1 make again only what the edit changed. It compares each build with the base of its pair: a module whose JavaScript differs, or that only one of the two has, counts as changed. The module outputs of the new build become the base, also when the build has an error. The runtime of the base changes only when a build gives a runtime. The build of one file for a `transform` does not change the base.

**Real paths.** The service names each file by its real path, with symbolic links resolved, as Vite and Bun do. Vite and Bun resolve a relative import from the real folder of the importing module, and no output may depend on an absolute path (TOOL12). A relative path between two real paths exists only when they have one root: on Windows one drive letter or one share. So the service serves a build unit only when the real folder of each package and of each source folder has the root of the real project folder. Else `project`, `transform` and `runtime` answer an error that names the folder. On Linux and macOS every path has the one root `/`, so only Windows can give this error.

The service checks the whole project when it starts, because the facts need every body. After that, an edit that leaves the summary of its file unchanged (for example an edit inside a function body) costs the check of that file, the solve of the facts, and the printing of the changed modules. An edit that changes the summary also checks again the files that can reach it (MOD6).

**Plugin:**

- It takes the platform from the Vite environment of each transform: `client` is `browser`; `server` is the value of the key `serverPlatform` of the `ts` target in `canoa.json` (PRJ1), default `node`.
- It takes the build mode (`--debug` or `--release`, TOOL5) from the Vite mode: `production` is `--release`, and every other mode is `--debug`.
- It serves the runtime as `virtual:canoa/runtime`, and it resolves `virtual:canoa/host` to `<src>/host.ts` of the root package (TGT2).
- It adds the source folder of each dependency package to `server.fs.allow` and the npm packages of `ts:` imports to `optimizeDeps.include`.
- Generated imports keep real file ids (`./util.cn`). With files on disk, generated imports name the generated file (`./util.cn.ts`, TGT2).
- A change of a Canoa file is a full reload by default.
- The same plugin is given to `worker.plugins`.
- The service writes the declaration mirror (FFI8) when it starts and after each `update` that runs its builds, from a build of all files for the `platform` of the `ts` target with `--debug`. When that build has an error, the mirror stays as it is.

**Files on disk.** `canoa watch` writing files to disk is the second mode for every other tool. With files on disk (Node, Deno, `tsc`) a TypeScript file imports the generated file, `./todos.cn.ts`. The generated file has explicit types, so no mirror is needed. The form `./todos.cn` with the mirror is for Vite and Bun (FFI8).

**Why.** With files on disk the generated file is `todos.cn.ts`. `tsc` keeps the specifier `./todos.cn`, and the Node loader is [next]. So a program that imports `./todos.cn` passes the type check and then fails at run time (`ERR_UNKNOWN_FILE_EXTENSION`). An unknown key of `canoa.json` is an error (PRJ1), so the server platform needs a key with a name. The client has already searched for `canoa.json`, so the service does not search again. The service writes the mirror when it starts, so the editor has the types of a new checkout before the first edit. The base is the last build of all files, also after an error: with the build before the error as the base, a file whose fix gives back its old JavaScript is not in `changed`, so the page keeps the error of that file until a reload by hand (R5-114).

## TOOL11 — Span maps [0.1] and [next]

Every output file of every target has a span map: a sorted list of (byte range in the output, byte range in the source, kind). The kind is source, made by the compiler, raw text, or host reference. The printer writes the span map while it prints; nothing reads the output text to find positions. The source range of every entry is a range of the one source file of its output file. A made item that no single node of that file causes, such as a derived function of a structural type or the JSON codec of a named type of another module (TOOL2, STD3), has the kind made by the compiler and the range of the first node of that file that needs it.

**Readers:**

- the Source Map v3 file of TypeScript and JavaScript;
- `canoa check --compile` and the TypeScript check of plain `canoa check` (FFI11, TOOL2), which read the machine form of each target compiler's errors;
- the TypeScript engine in the editor (TOOL7, step M7), which also needs the other direction: from a Canoa position to a position of the generated file;
- in **[next]**, `#sourceLocation` lines in Swift.

Rust and Kotlin maps are files under `.canoa/maps/`. Each generated declaration carries a comment with its Canoa position.

An error of a target compiler inside code made by the compiler is an internal error of Canoa (CN0xxx), reported with the Canoa position and a request to file a bug. Code at the border with target text is not made code, because an error there comes from that text (FFI11). Host references map to the name of an `extern fn`: a check line or check function, the name of a host function in a generated import, the specifier of the TypeScript import of `host.ts`, the TypeScript export of a host-form `extern fn` by its Canoa name, and the wrapper with the catch of ERR5. Some modules call a host-form `extern fn` of another module. In such a module, the name of its host function in a generated import maps to the first use of that `extern fn` in the module. When the module declares no host-form `extern fn`, the specifier maps to the first use of a host function that the import names (FFI11). The generated function around inline text, outside the text, has the kind source and maps to the name of its `extern fn`. The conversion of a foreign value to a Canoa type and the entry conversion of the result of a host-form `extern fn` have the kind source and map to their Canoa construct.

## TOOL12 — Determinism and internal errors

The same sources and options give the same bytes, with any number of threads and on every host. The numbers in names made by the compiler follow source order: temporaries and labels are numbered for each function, and made functions such as `cn_show_3` and `cn_from1` for each file. Lowering numbers the made functions of a file in step 5 (TOOL2), so the targets that share one IR share these numbers. `legalize` numbers temporaries and labels again for each function, but it keeps the number of each made function. An item that it removes leaves its number unused, and an item that it adds takes a number after those of lowering. So a function that lowering makes has one name on every target that shares its IR, and a printed file can skip a number. No output depends on a hash order, a time or an absolute path. Diagnostics are sorted by path, position, code.

A panic inside a step (TOOL2) is caught for each file and for each request and becomes CN0001 on that file. A panic in a project step (TOOL2, steps 2, 4 and 7) has no file, so it becomes CN0001 at the start of the `canoa.json` of the root package. `canoa` then exits with 3 (TOOL5). The language server and the build service (TOOL10) go on after every panic inside a step: the client sees CN0001. A panic outside the steps while one of them changes its workspace (a new text, a removed file, or a new load of the build unit) ends the process with exit code 3 (TOOL5), because the workspace may then be half changed. Any other panic outside the steps while one of them answers a request gives the error answer `InternalError` (-32603), and the process goes on. A background job of the language server (tier 2 or the TypeScript check, TOOL7) that panics outside the steps ends with no diagnostics, and the process goes on. Every other panic outside the steps ends the process with exit code 3: a panic in a command of the CLI, and a panic of the language server or the build service outside every request and every job. The message of a panic outside the steps says that it is a bug of Canoa, as CN0001 does.

**Why.** One IR serves several targets (TOOL2), and the four target chapters print one shared sample. TOOL12 did not say whether `legalize` numbers made functions again. In that sample no target prints the JSON items 5 to 7: TypeScript and Kotlin remove them, and Rust and Swift make them native. The TypeScript chapter numbered the items after `legalize` and printed `cn_show_5` for the text of `Map<string, int>`, and the other three chapters printed `cn_show_8`. If each target numbered the made functions again, the name of an item would depend on the target, and `legalize` would have to rename every use of it (R5-054).

## TOOL13 — POC techniques that are not ported [no]

The compiler does not port these techniques of the POC:

- Rewrites of sugar in the parser.
- Helpers made as source text.
- Changing the tree in place.
- One class for everything.
- Side tables keyed by node identity.
- `unknown` with three meanings.
- Global registries.
- Names made from byte offsets.
- Each generator lowering on its own.
- Run-time copy marks and `Rc` around every value.
- Copy rules "proved" on one target.
- Narrowing through call summaries.
- Errors of a target compiler mapped by output line with a regular expression.
- Caches that need a `stat` for each request.
- `std` as virtual files.
- Editing `Cargo.toml`.
- Editor features from regular expressions.
- A target compiler on the request thread.
- Parsing that depends on white space.
- Four test harnesses.
- Three syntax descriptions kept by hand.

Also rejected in the critique round: run-time `cn_copy`, `cn_equal` and `cn_hash` helpers that decide by a type test (4.1 to 7.1 times slower in TypeScript, and they cannot tell a record from a foreign object; `canoa-specs/survey/critique-performance.md`, E16).

Also rejected after the critique round: a reference interpreter of the IR as the oracle of the ownership pass. It needs every intrinsic and every runtime rule a fifth time, and STD2 guards only four emitters. The `--ownership=off` build is the oracle (TEST7).

## TOOL14 — `canoa install` and the npm registry [0.1]

Canoa packages come from the npm registry, and `canoa` installs them itself: `canoa install`, `canoa add words`, `canoa remove words`. It needs no Node, npm or bun. The same command installs every other npm package of the project.

**The format of a Canoa package** is an npm package with a `canoa.json` that has a `name` (PRJ4). There is no registry of Canoa, no new file format and no new field. When a package that the user names has a `canoa.json`, the command adds the line `"<name>": "./node_modules/<package>"` to the `dependencies` of the project's `canoa.json`, and `canoa remove` takes it out. The compiler does not know npm: for it, the package is a folder (PRJ4).

**A project keeps its lockfile.** `canoa install` reads and writes `package-lock.json` of npm, `bun.lock` of bun and `pnpm-lock.yaml` of pnpm. It uses the one that the project has and never makes a second one. A project without a lockfile gets `package-lock.json`. The other tool accepts the file after a change, also in its frozen mode, so one person of a team can use `canoa` and another one npm. There is no lockfile of Canoa.

- Two lockfiles in one folder are an error, because nobody can know which one is right. `yarn.lock`, `bun.lockb` and `npm-shrinkwrap.json` are an error with the way out in the message.
- A version in the lockfile stays while it is right for `package.json`. An install without a change writes no file and asks the registry nothing. The links that the lockfile itself gives count as right, also when a range says something else: the tool that wrote the file decided them.
- **Peer dependencies** follow the tool of the lockfile. Their versions decide with the others, so `canoa add eslint eslint-plugin-import` takes the ESLint that the plugin works with. When no version fits, a project of npm gets an error, because `npm ci` refuses such a lockfile, and a project of bun or pnpm gets a note.
- When the lockfile has rules for versions that the command does not know (`overrides`, `resolutions`, a catalog), it installs what the file says and refuses a change.
- Workspaces, and dependencies from a folder, from git or from an address, are **[next]**. Until then they are an error, and nothing changes.

**`node_modules` has the flat layout of npm and bun**, also in a project of pnpm. With the links of pnpm, a Canoa package does not find the folder of a package next to it, because Canoa follows no symbolic link (PRJ4). `pnpm install` makes its own layout again.

**Safety.** No script of a package runs, and the command names the packages that ask for one. Every archive is loaded, compared with its hash and unpacked in a folder of its own inside `node_modules` before the first package changes, so a failure leaves the project as it was. A path of an archive stays inside the folder of its package, links in an archive are left out, and the command follows no link inside `node_modules`. Two runs in one project wait for each other. A token of `.npmrc` goes only to the address that its line names, never over a redirect to another place, and never over `http` when the settings name no such registry. The smallest age of a version, which the settings of npm and pnpm can ask for, holds here too; in a project of pnpm it is one day without a setting, as pnpm 11 has it.

**TLS.** `rustls` with `ring`, and the root certificates of Mozilla in the executable. `rustls` marks `ring` as deprecated because it has no key exchange that resists a quantum computer. The other provider, `aws-lc-rs`, needs more tools and more time to build on each platform (TEST6), and the traffic is public packages with a hash. This choice is open again when `ring` gets no more repairs.

**Why.** The owner asked for `canoa install <package>` that works like the command of bun, with the registry of npm, and for respect of every lockfile. npm already has the accounts, the tokens, the private registries and the mirrors, and one package can bring Canoa code with its TypeScript, Rust, Swift and Kotlin files (FFI). A registry of Canoa would have none of it. A project in Rust, Swift or Kotlin has no Node, and it does not need one for a Canoa package now (O7). A tool that writes its own lockfile into a project of another tool gives two truths, and the two drift apart.
