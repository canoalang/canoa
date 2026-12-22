# B-04 · A browser playground and a Wasm output target

**Status.** Proposal, not scheduled. It changes no decision and nothing in 0.1. [README.md](README.md) explains the marks of the samples.

The word "wasm" names two different things here. In part 1 the **compiler** runs as Wasm in a page. In part 2 the **output** of the compiler is Wasm. They share no code and no reason, so each has its own recommendation.

## Recommendations

| | Recommendation | In one sentence |
| --- | --- | --- |
| [Part 1](#part-1--the-playground). A playground in the browser | **Go, after 0.1.** Start with a probe of a few days that can still say no. | The core of the compiler already builds for Wasm in CI, the page needs no server, and only TypeScript output has to run. |
| [Part 2](#part-2--a-wasm-output-target). A Wasm output target | **Defer.** Do not put it on a list of [ROAD](../decisions/ROAD-scope-and-order.md). | It is a fifth target with a fifth emitter, runtime and test set, no program asks for it, and native tools can already make Wasm from some of today's output. |

**Neither changes the promise of the release.** Canoa compiles to TypeScript, Rust, Swift and Kotlin, with one result (G1), and a feature lands on those four (G8). The playground is a client of the compiler, as the CLI is. It adds no target.

| Item of the card | Section |
| --- | --- |
| A browser-hosted compiler on the existing portable core | [1.2](#12-the-proposed-form), [1.3](#13-what-the-core-needs) |
| The new output target, its runtime dependencies, its conformance cost | [2.2](#22-what-a-fifth-target-costs), [2.3](#23-runtime-dependencies) |
| Isolated execution, time and memory budgets | [1.4](#14-isolated-execution), [1.5](#15-budgets) |
| Test inputs, with no user code on a server | [1.6](#16-test-inputs) |
| Separate go or defer | the table above |
| Neither changes the four-target promise | the paragraph above, [2.6](#26-what-would-reopen-this) |

## Part 1 · The playground

### 1.1 The problem

A TypeScript developer who hears of Canoa wants to know one thing: what does my code become? Today the answer needs the npm package, a project, and a toolchain for each target that they want to run. The [quick start](../../website/guide/quick-start.md) is the shortest path. This program shows what a page should answer in one second:

<!-- sample: today run -->
```canoa
type User = { name: string, tags: string[] }

export fn main() {
  const first: User = { name: "Ana", tags: ["admin"] }
  let second = first
  second.tags.push("editor")
  print(first)
  print(second)
}
```

```text
{ name: "Ana", tags: ["admin"] }
{ name: "Ana", tags: ["admin", "editor"] }
```

In TypeScript the two names share one list. In Canoa they do not, and the four outputs show how each target keeps that. No text of a guide explains it as well as four tabs beside the source.

### 1.2 The proposed form

A static page with an editor on the left and tabs on the right: the diagnostics, the output of the program, and the code of TypeScript, Rust, Swift and Kotlin.

| Part | Runs where | Does |
| --- | --- | --- |
| The page | the main thread | the editor, the tabs, the address with the source in its fragment |
| The compiler | a worker, `compiler.wasm` | `check`, `fmt`, the output of four targets, the list of copies |
| The program | a worker inside a sandboxed frame | the JavaScript form of the TypeScript output |
| A server | none | the host serves files only |

1. **Only TypeScript output runs.** Rust, Swift and Kotlin are shown as text. The page says so beside each tab. It must not say "the four targets print this", because it ran one.
2. **One file, no packages, no foreign code** in the first version. A `ts:` import or an `extern fn` compiles, and Run is off for it, because no `tsc` checks a foreign value here (FFI11).
3. **A link holds the source** in the fragment of the address. A browser does not send a fragment to a server, so nobody stores the program.
4. **A link never runs by itself.** Whoever opens one presses Run.
5. The page shows the version of the compiler and the revision of its build.

What each target prints does not change. The page calls `Snapshot::build` with `Goal::Emit`, as the CLI does ([architecture](../toolchain/architecture.md), section 12.8), so the text of a tab is the text of `canoa build`, byte for byte. A test compares them.

### 1.3 What the core needs

**What exists.** The CI job `core-wasm` builds `canoa_project`, every crate below it, and `canoa_fmt` for `wasm32-unknown-unknown` on each change. Clippy keeps files, processes and clocks out of them (TOOL3). The TypeScript emitter has a JavaScript form that only blanks out types (TGT2), so the page needs no `tsc` to run a program.

**What is missing.** The job compiles libraries. It links no module and runs nothing. `canoa-specs/survey/recommendations.md` already names the missing crate.

| Work | Why |
| --- | --- |
| A crate `canoa_wasm`, a `cdylib` over `canoa_project`, `canoa_fmt` and `canoa_ide` | Functions that take UTF-8 text and give JSON. A small interface by hand; the survey advises against wasm-bindgen for it. |
| One thread | `par_map` starts no thread when the count is 1. The 8 MB stack of its worker threads (`canoa_base::STACK_SIZE`) does not exist here, so the linker must set the stack of the module. |
| A panic ends the instance | On native targets `catch_unwind` turns a panic of a step into CN0001 (architecture, section 16). On this target a panic probably aborts. The page then starts a new instance and shows CN0001. To confirm in the probe. |
| The runtime text of TypeScript as one module for the worker | The worker has no files. The runtime finds its host through `globalThis`, so a worker should do. To test: today's tests cover a page and servers. |

The crate stays outside the shipped npm packages. It adds no dependency to the list of TOOL4, except what the owner accepts for the page itself (an editor component).

### 1.4 Isolated execution

The program is a stranger's code: a link can come from anybody. Three walls stand between it and the reader:

1. **A sandboxed frame** with `sandbox="allow-scripts"` and not `allow-same-origin`. Its origin is unique, so it reads no cookie, no storage and nothing of the page.
2. **A content policy** in the frame: no network (`connect-src 'none'`), no images, no forms, no other frames. Scripts come from the frame itself.
3. **A worker** in the frame, which has no document. The page can end it from outside at any moment, also in the middle of a loop.

The worker sends text messages: lines of `print`, a trap line, the end. The page writes them as text and never as HTML. A new Run makes a new worker, so no state survives.

**No code goes to a server.** Not for a Rust run, not for a shared link, not for a crash report. To run Rust, Swift or Kotlin for a visitor would mean strangers' native code on our machines, with a sandbox, quotas and somebody on call. That is a different product, and this proposal excludes it.

### 1.5 Budgets

A browser gives a page no limit for a worker's memory, and a worker in an endless loop answers no message. So the page counts, and ends the worker.

| Resource | Limit (proposed, to confirm in the probe) | When it is reached |
| --- | --- | --- |
| Time of the program | 5 s from Run, or from the last press of "continue" | end the worker; "Stopped after 5 s." |
| Output | 1 MB or 10,000 lines | end the worker; keep what was printed |
| Memory of the program | none that a page can set: the time limit bounds it | the browser may end the frame; the page shows "The program used too much memory." |
| Size of the source | 200 kB | no compile; a message |
| Time of one compile | 2 s for that size | restart the compiler worker; a message |
| Memory of the compiler | the maximum of the Wasm memory, set at link time: 512 MB | the instance ends; restart |
| First load of the page | 1.5 MB after compression, compiler included | a release check of the page fails |

The numbers are start values. The repository holds no measurement of the compiler as Wasm: not its size, not its speed. The budgets of the native compiler (TEST4: 100,000 lines checked in 0.5 s on 8 cores) say nothing about one thread in a browser.

**What the reader sees.**

<!-- sample: today -->
```canoa
export fn main() {
  let n = 0
  while (true) {
    n = (n + 1) % 1000
  }
}
```

```text
Stopped after 5 s. The program did not end.
```

This is a message of the page, not a diagnostic and not a trap. The language has no time limit.

**Invalid example.** A program for which Run is off:

<!-- sample: today error CN4402 -->
```canoa
import * as http from "std:http"

export async fn main() {
  match (await http.fetch({ url: "https://example.com" })) {
    .Ok(response) => print(response.status),
    .Err(error) => print(error.message),
  }
}
```

The project of the page has four targets, and `http.fetch` exists on one. So the compiler of today already gives the right error. The page adds one line under it: "The playground has no network."

### 1.6 Test inputs

Each input runs in a real browser in CI, against the built page, with no network but the page's own files.

| Input | Expected |
| --- | --- |
| Each `run` case of the conformance suite with one file, no host file and no server module | the golden output of the case |
| The program of 1.1 | the four tabs equal the files of `canoa build` |
| `xs[5]` on a list of 3 | the lines before it, then `canoa: trap: index out of range` |
| An endless loop (1.5) | stopped at the limit; the next Run works |
| A loop that prints | stopped at the output limit; the page stays usable |
| A loop that adds longer and longer strings to a list | stopped; the page and the compiler worker live |
| The four hard inputs of [testing](../toolchain/testing.md), section 12.7, at the source limit | a result inside the compile limit |
| 256 levels of nesting, and 257 | a result; `nesting-too-deep` (the stack of the module is large enough) |
| The mutation test of TEST2, 1,000 inputs | a result, or a restart with CN0001; never a dead page |
| A program that reads `document`, storage, or the network through raw text | it fails inside the frame; nothing reaches the page |
| A link with 10 MB in its fragment | a message, no compile |

### 1.7 Alternatives

| Alternative | Why not |
| --- | --- |
| A server that compiles and runs | It can run all four targets. It also runs strangers' code on our machines, costs money for each visitor, and stops when nobody pays. |
| A server that only compiles | Safer, but each key press is a request, and the source leaves the reader's machine. The Wasm form needs no more code than its API. |
| Fixed examples with their recorded outputs | Cheap, honest and possible today: `examples/` has the sources. It does not answer "what does **my** code become?". It is the fallback if the probe fails. |
| A remote editor with a full container | It runs everything, takes a minute to start, and needs an account. |
| The playground of the POC | It exists (`canoa-specs/survey/poc-impl-examples-apps.md`, section 3.13) and compiles with a compiler in TypeScript. Its runner in a worker is a model for 1.4. The rest belongs to another language. |

### 1.8 Graduation criteria

**The probe** ends with a written result: one HTML file, one program, one tab. It continues only when

1. the module links, compiles the program of 1.1, and gives the bytes of `canoa build` on four targets;
2. its compressed size and its time for 100, 1,000 and 5,000 lines are recorded, in Chromium, Firefox and Safari;
3. a panic made on purpose does not end the page.

**The page** can go public when all inputs of 1.6 pass in the three browsers, the limits of 1.5 hold with the measured values, a review of 1.4 by a second person finds no way out of the frame, and each release of Canoa builds its page from the same commit.

### 1.9 Cost and risk

- **Cost.** One small crate, one page, one CI job with browsers, one more thing in the release job. The compiler does not change.
- **Risk: a wrong promise.** A visitor sees four tabs and one run. Rule 1 of 1.2 is the answer.
- **Risk: size.** The runtime sources and templates of four targets are embedded. If the module is too large, the templates leave it first.
- **Risk: a stranger's program under our name.** A program can print a false login text. The frame has no forms and no links, output is plain text in a marked area, and no link runs by itself.

## Part 2 · A Wasm output target

### 2.1 The question

Should `canoa.json` accept `"wasm": {}`? Today it does not:

```text
error[CN5003]: `targets` has no key `wasm`. Its keys are `ts`, `rust`, `swift`, `kotlin`.
```

The reasons that people give are speed in a browser and plugins for hosts that load Wasm. No example, no lab and no program of the survey needs either. A Canoa developer who wants fast numeric code in a page has `i32` and `float` on TypeScript, with a budget of 1.1 times the hand-written code (TEST4). What hurts in a page today is the cost of copies, and Wasm does not remove it: a value that crosses into Wasm memory is a copy too.

### 2.2 What a fifth target costs

G8 and ROAD (rule 1) make every feature land on every target. So the cost is not one time. Each later feature pays it again.

| Piece | Size of the same piece today, at `e4b21d7` |
| --- | --- |
| An emitter crate that prints every intrinsic (`enum Intrinsic` has no `_` arm, STD2) | 7,743 to 10,879 lines of Rust in `src/` for each target; 3,063 to 3,987 of them are tests |
| A runtime: numbers, text, collections, JSON, tasks, traps | 1,128 to 3,218 lines for each target, without its tests |
| A column in the capability table, the reserved names, the project file, the templates, the span map | one for each target |
| The conformance suite | 613 `run` cases, each in three modes, on one more target and its engines |
| Budgets | one more number for each workload, and one more hand-written program |
| Boundary | a new rule for each type of FFI9: Wasm functions pass numbers, and everything else needs a layout |

And one decision without a cheap answer: **which strings and which collector?** With linear memory the target needs an allocator and copies text at each call. With the garbage-collected types of Wasm the strings of the host differ from UTF-8, and the hosts outside browsers differ in what they support.

### 2.3 Runtime dependencies

The other way is to let an existing target print and let its toolchain make the Wasm. Each path meets a stop today:

| Path | State of the toolchain (`canoa-specs/survey/key-facts.md`) | What stops it in Canoa |
| --- | --- | --- |
| Rust output to `wasm32-unknown-unknown` or `wasm32-wasip3` | `wasm32-wasip3` is Tier 2 since Rust 1.100 | The generated crate holds `assert!(usize::BITS == 64)` ([rust.md](../targets/rust.md); TGT3), so it does not compile for a 32-bit target. `int` and index arithmetic rely on it. tokio, hyper and the clock need a host. |
| Swift output with the Wasm SDK | the SDK exists since Swift 6.2 | `int` is `Int`, which has 32 bits there. The runtime uses signals and the process. |
| Kotlin output with Kotlin/Wasm | stable since Kotlin 2.5.0 | The runtime uses the JVM library (`java.*`). A second runtime is most of a new target. |
| TypeScript | not needed | It already runs in the browser. |

The Rust path is the shortest. It is a **variant** of the Rust target and not a fifth target: same emitter, same golden output. The work is to remove the 64-bit assumption, which means a check at each conversion from `int` to an index on 32-bit hosts. Its cost must be measured before anybody promises it.

### 2.4 Invalid example

If the Rust variant exists one day, a module without a host for it must fail in the check, not in `cargo`:

<!-- sample: proposed -->
```canoa-proposed
import * as http from "std:http"

export async fn main() {
  _ = await http.serve({ port: 80 }, handle)
}
```

```text
error[CN4402]: `http.serve` does not exist on target `rust` with the platform `wasm`.
```

Until then CN5003, as shown in 2.1, is the right answer. It names the four keys.

### 2.5 Alternatives

| Alternative | Verdict |
| --- | --- |
| A fifth emitter that writes Wasm | The cost of 2.2, with no user. |
| The Rust output as Wasm, as a documented variant | The first step if a need appears. No new emitter. |
| An `extern fn` to a Wasm module that the user builds by hand | Works in 0.1 on TypeScript, through the `ts:` import of its loader. It is the answer to give today. |
| A Wasm target in place of one of the four | Breaks the promise of the release. Rejected. |

### 2.6 What would reopen this

All of these, in writing:

1. Two real programs that need Wasm output, with the reason why TypeScript output is not enough, and a measurement of one hand-written version.
2. A lab with the Rust output and the assertion removed: 20 conformance cases of numbers, text and collections on a 32-bit target, their results, the size of the module, and the cost of the index checks.
3. An answer for text and memory at the boundary, with the count of copies for one call with a list of 10,000 records.
4. An owner for one more row in each of the tables of 2.2, for each later feature.

**Test cases, if it reopens.** The same `run` cases as the four targets, with the same golden files: `hello`; integer edges at 2^53; an index above 2^31; a text of scalars above U+FFFF; a JSON round trip; a trap with its line and status; three tasks and `Task.all`. The expected output on TypeScript, Rust, Swift and Kotlin is the golden file, and a Wasm variant must print the same bytes.

**Risk of the deferral.** Low. Nothing of 0.1 closes the door: the core has no 64-bit assumption in the language, only in the output for Rust and Swift.

## Tests on four targets

| Case | TypeScript | Rust, Swift, Kotlin |
| --- | --- | --- |
| The program of 1.1 | runs in the frame; prints the golden text | shown as text; equal to `canoa build`; the golden output is proved by the conformance suite and not by the page |
| A trap | the trap line in the output area | the same line, in the conformance suite |
| A diagnostic | the same code, text and span as `canoa check` | the same: the check knows all configured targets |
| `canoa fmt` in the page | the bytes of the CLI | not target work |

## Evidence and limits

- The CI job, the crate borders, `STACK_SIZE`, the catch of panics and the assertion were read in the repository at `e4b21d7`.
- The samples of Part 1 and the message CN5003 come from runs of the compiler.
- **Not measured, not claimed:** the size and the speed of the compiler as Wasm, the behaviour of a panic there, the TypeScript runtime inside a worker of a sandboxed frame, and any Wasm output.

## Open questions for the owner

1. Does the playground need a decision ID of its own, so that TOOL3 lists the crate `canoa_wasm`?
2. Is it right that Run stays off for foreign TypeScript code? A page without DOM code hides a strong side of Canoa.
3. Which domain serves the frame? A second origin is stronger than the sandbox attribute alone.
4. Who answers when a browser release breaks the page?
5. Should ROAD name the Wasm output under [no], with a link to 2.6, so that the question does not come back each month?
