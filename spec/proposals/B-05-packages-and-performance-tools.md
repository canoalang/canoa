# B-05 · Package distribution and performance tooling

**Status.** Proposal, not scheduled. It changes no decision and nothing in 0.1. [README.md](README.md) explains the marks of the samples.

This note holds two decision records. They share no code, no user and no date. Each can be adopted or rejected alone.

| Record | Recommendation | In one sentence |
| --- | --- | --- |
| [1. Package distribution](#record-1--package-distribution) | **Defer** a registry, a version solver and a lockfile of our own. **Document** the way through npm now. | npm already delivers a Canoa package with a version, a lockfile and a hash, and `canoa.json` reads it as a folder, with no change of the compiler. |
| [2. Measured allocations](#record-2--a-report-of-measured-allocations) | **Go**, as a tool of the benchmark runner and after a lab, never as a part of `--copies`. | A copy that the compiler infers and an allocation that a run makes are different facts, and today only the first has a tool. |

| Item of the card | Section |
| --- | --- |
| Local paths, host managers, registry, solver, lockfile compared | [1.3](#13-comparison) |
| A separate report for measured allocations against inferred copies | [2.2](#22-the-proposed-form), [2.3](#23-two-lists-two-questions) |
| Source links | [2.4](#24-links-to-the-source) |
| Reproducible benchmark examples | [2.5](#25-a-reproducible-example) |
| Independent decision records | the two records |
| Compatibility constraints | [1.4](#14-compatibility-constraints), [2.6](#26-compatibility-constraints) |
| Reproducibility tests | [1.6](#16-tests), [2.8](#28-tests) |
| Data needed before funding | [1.7](#17-data-needed-before-funding), [2.9](#29-data-needed-before-funding) |

## Record 1 · Package distribution

### 1.1 The problem

In 0.1 a dependency is a folder (PRJ4). That is right inside one repository. A team with two repositories, or an author with a library for strangers, asks for more: a version, a way to fetch it, and the same bytes tomorrow. The first thing that a TypeScript developer writes fails:

```json
{ "name": "app", "src": "src", "main": "main.cn", "dependencies": { "units": "^1.2.0" },
  "targets": { "ts": { "platform": "node" } } }
```

```text
error[CN5105]: The dependency folder `^1.2.0` has no canoa.json.
```

The message is correct and does not help. A better help line is the one small change that this record proposes for `canoa` (1.5).

### 1.2 What works today

A Canoa package is source text and a `canoa.json`. npm can carry it. This was run for this note, with no network and no change of Canoa.

The library, with `"files": ["canoa.json", "src"]` in its `package.json`:

<!-- sample: today -->
```canoa
/** Meters of a length in feet. */
export fn meters(feet: float): float {
  return feet * 0.3048
}

test "ten feet" {
  assertEqual(meters(10.0), 3.048)
}
```

`npm pack` made `units-1.2.0.tgz`, and `npm install --offline` put it into `node_modules/units` of the application. The application names the folder, `"dependencies": { "units": "./node_modules/units" }`, and imports it:

<!-- sample: today package -->
```canoa
import { meters } from "units/length"

export fn main() {
  print(meters(10.0))
}
```

```text
3.048
```

The output is the same on TypeScript, Rust, Swift and Kotlin. `package-lock.json` holds the version, the address and a `sha512` hash of the archive. After `node_modules` was deleted, `npm ci` and a second build gave the same bytes for Rust. An archive with one byte more was refused (`EINTEGRITY`) when the cache of npm was empty; with a full cache npm took the good copy from there. The compiler compiles them as source into the one build unit of the application, with one runtime copy (TGT6).

**The limits of this way,** also tried:

| Case | Result today |
| --- | --- |
| Two packages need two versions of `units`, so npm nests one of them | CN5109, "Duplicate package name `units`." at the second entry |
| `node_modules/units` is a symbolic link to one folder | works; the path is text (PRJ4) |
| Two links lead to one folder | CN5109, by the rule of [cli-and-projects.md](../toolchain/cli-and-projects.md), section 6.2 |
| A library that lists its own dependency as `./node_modules/x` | works only if npm puts `x` there; npm usually lifts it to the top |

The last row is the real gap. A library cannot know where its own dependency lies.

### 1.3 Comparison

| | Local paths (0.1) | A host manager: npm | Cargo, SwiftPM, Gradle | A registry of our own |
| --- | --- | --- | --- | --- |
| Fetch and versions | none | yes | yes | to build |
| Solver | none | npm's; can give two versions | each has its own rules | to build; must give **one** version of each name |
| Lockfile and hash | the revision of the repository | yes | yes, each in its own form | to build |
| Path that `canoa.json` can name | yes | yes, except nested packages | no stable folder inside the project by default; not tested | the tool decides |
| Works for four kinds of project | yes | needs Node, which O7 accepts for the compiler itself | each serves its own users only | yes |
| Accounts, names, removal, abuse, uptime | none | npm runs it | their owners run it | a service for ever |
| Work in Canoa | none | a page of documentation; 1.5 | one adapter each | a server, a client, a solver, a policy |

**Why not a registry now.** O7 already says that `npm install` is the one install path of 0.1, so each project that has Canoa has npm. A registry adds nothing for them until there are packages. No package of a third person exists today.

**Why a solver of our own would still be needed one day.** One build unit has one name space, so it can hold one version of a package (PRJ4). npm solves another problem: it may install both. A Canoa solver would have to choose the one version or explain why there is none.

### 1.4 Compatibility constraints

Any later form must keep these:

1. **One name, one package** in a build unit (CN5109), and one runtime copy (TGT6).
2. **Every target of the root** is promised by each package (CN5110). A registry would have to show the targets of a version.
3. **Source, not output.** A package is compiled by the compiler of its user. So its language version matters. In 0.1 nothing in `canoa.json` states it.
4. **The compiler touches no network** and edits no host manifest (G7). Fetching is another program, or another command.
5. **Same sources, same bytes** (TOOL12). The path of a package must not reach the output. The order of the packages comes from the keys in the files.
6. A `canoa.json` with paths stays legal for ever.

### 1.5 The small step

Proposed, each on its own, and all without a registry:

- **A guide page** "Share a package through npm", with the example of 1.2 and its limits.
- **A better help line for CN5105**, when the text looks like a version:

```text
error[CN5105]: The dependency folder `^1.2.0` has no canoa.json.
  help: A dependency is a folder. Install `units` with npm, then write "./node_modules/units".
```

- **A rule for a dependency of a dependency.** The root may say where a package lies, and every package of the build unit uses that place. This needs one new field and removes the last row of the table in 1.2. The form is a question for the owner.

**Alternatives that were rejected**

| Alternative | Why not |
| --- | --- |
| A registry in the first year | A service without packages. Its cost does not end. |
| Git addresses in `canoa.json` | It needs a fetch, a cache, a lockfile and credentials in our tool. npm accepts git addresses already. |
| Copy the sources of a library into the project (vendor) | Works today with a path. Updates are by hand. It is the right answer for an air-gapped team, and the guide should say so. |
| Publish compiled output to four registries | It gives a native library to native users, which FFI9 covers. For Canoa users it loses generics, and it brings a second runtime copy. |

### 1.6 Tests

| Case | Expected on the four targets |
| --- | --- |
| Pack `units`, install it offline, run the application of 1.2 | `3.048` |
| Delete `node_modules`, `npm ci`, build again | the same bytes in every output folder |
| The same lockfile on Linux, macOS and Windows | the same bytes |
| The project at another absolute path | the same bytes |
| One byte of the archive changed, empty npm cache | `npm ci` refuses it; Canoa never sees it |
| Two versions of `units` | CN5109 with both folders |
| A package without the target `kotlin`, a root with it | CN5110 |
| `"units": "^1.2.0"` | CN5105 with the new help line |

### 1.7 Data needed before funding

A registry, a solver or a lockfile gets work only when these are on the table:

1. at least 10 Canoa packages from people outside the project, and their addresses;
2. for each, how it is delivered today and what failed;
3. the number of projects that met CN5109 through two versions;
4. how many users have no Node in their project, and what they do instead (O7);
5. a person who will run the service, a rule for names and removals, and a yearly cost.

**Graduation of the small step:** two repositories use a package through npm for one release cycle, all tests of 1.6 pass in CI on three hosts, and nobody had to edit a path by hand after an update.

### 1.8 Cost and risk

The guide and the help line cost days. The field for a dependency's place touches the project model and four diagnostics. **Risk of the deferral:** people agree on npm in ways that we did not design, such as Canoa sources beside a built JavaScript package. The guide should name one layout early. **Risk of npm:** a Rust team must accept Node. O7 holds that question already.

## Record 2 · A report of measured allocations

### 2.1 The problem

`canoa check --copies` answers "where does the compiler copy, and why?" (VAL9). A developer who sees slow code asks another question: "where does my program allocate?" This program makes 1,000 lists of 5 strings:

<!-- sample: today run -->
```canoa
type Line = { id: int, words: string[] }

export fn main() {
  let lines: Line[] = []
  for (const i of 0..<1000) {
    lines.push({ id: i, words: `line ${i} of the file`.split(" ") })
  }
  print(lines.length)
}
```

```text
1000
```

And `--copies` says, correctly:

```text
0 copies
```

The list of copies is no list of costs, in both directions:

- **No copy, many allocations.** Each `split` above makes a new list and new strings. [rust.md](../targets/rust.md) names more: a kept result of `trim` costs one allocation and has no entry in the list.
- **One copy, four costs.** One deep copy of 10,000 items took 634.90 µs in Rust, 187.34 µs in Kotlin and 51.50 µs in Swift, where the storage is shared until a change ([ownership lab](../../labs/ownership-model/README.md)). The list shows one line for all.

The runner of the benchmarks records the peak memory (TEST4). It says that a program is too big, and not where.

### 2.2 The proposed form

A report of the benchmark runner, for one workload, one target and one engine:

<!-- sample: proposed -->
```text
cargo run --release -p canoa_conformance -- --bench text-scan --target rust --allocations

text-scan  rust  release  <machine>  <commit>
     bytes   count  at                 copy
     <n>     <n>    src/main.cn:12:16  used-later
     <n>     <n>    src/main.cn:20:9   -
     <n>     <n>    cn_rt (runtime)    -
     <n>     <n>    outside            -
```

`<n>` stands for a number that a run gives. This note has none, because nobody has measured one.

1. **Measured, not inferred.** Every number comes from a run of the program with the real flags of the target. A target without a working profiler has the row "not measured". The tool never estimates.
2. **One target, one table.** Numbers of two targets do not stand in one column, because their allocators count different things.
3. **The last column** joins the two lists by position. It holds the reason of VAL9 when `--copies` has an entry at that place, and `-` when not.
4. **Two runs.** The runner counts the workload at two sizes, `n` and `2n`. A row that grows with `n` is a cost of the work. A row that does not is a cost of the start.
5. The JSON form has the same fields. It is the input for later tools.

It is a tool for people who work on Canoa and on its benchmarks. A form for users, such as `canoa run --allocations`, comes only after this one is trusted.

### 2.3 Two lists, two questions

| | `canoa check --copies` | The report |
| --- | --- | --- |
| Question | Where does the language make a second value? | Where does the running program take memory? |
| Source | the ownership pass, no run | a profiler of the target, one run |
| Same on four targets | yes, except reasons with a target mark | no |
| Changes with the input | no | yes |
| In the golden files | yes, `copies.txt` | never |
| Can fail CI | yes: a golden file | no; the budgets of TEST4 do that |

They stay two commands. One list with both would invite the reader to add numbers that do not add up.

### 2.4 Links to the source

Each compiled file has a span map, written while it is printed (TOOL11). A profiler gives a place in the generated file. The report maps it back to the line and column of the `.cn` file, and the place is a link in an editor and in the HTML form.

| Target | Tool (candidate, to confirm in the lab) | From a frame to Canoa |
| --- | --- | --- |
| TypeScript | the sampling heap profiler of V8, on Node only; Bun has no row until a tool exists for it | the Source Map v3 file |
| Rust | a global allocator that counts, in the benchmark binary only, with a backtrace for a sample | the map under `.canoa/maps/`; needs line tables in a release build |
| Swift | the malloc hooks of the system on Linux; Instruments on macOS | the span map; the comment at each declaration as a fallback |
| Kotlin | the allocation events of the JVM; bytes for each thread as a check of the sum | the map under `.canoa/maps/` |

Three rows have no source line: the runtime (`cn_rt`), the standard library of the target, and the host. For those the report goes up the stack to the first frame in generated code. It names that place and marks the row "through the runtime".

### 2.5 A reproducible example

A report without its conditions is a rumour. Each one holds what a second person needs to repeat it:

- the commit of Canoa, the workload folder with its size, the target, the engine and its version, the flags of TGT6;
- the machine by the rule of [testing.md](../toolchain/testing.md), section 12.4;
- the command, as one line that can be copied;
- the rate of the sampling and the number of runs. A sampled number is marked `~`.

The first two examples are workloads that exist: `text-scan`, whose cost is new strings, and [reducer-history](../../benchmarks/reducer-history/README.md), whose cost is one copy with the reason `used-later`. The report must show the difference: a `-` in the last column for the first, a reason for the second. If it cannot, the tool has failed.

### 2.6 Compatibility constraints

1. The compiler does not change. No emitter prints a counter, so a measured program is the program that users run.
2. The output format of `--copies` and its JSON do not change.
3. A crate for a profiler lives in the benchmark runner, which does not ship (TOOL3), and not in the list of TOOL4.
4. No number of the report enters a golden file, a budget or a rule of the checker (G11, G10 point 1).
5. A missing profiler never fails a build.

### 2.7 Invalid example

A report on a build that is older than its source would point at wrong lines. The tool must refuse it:

```text
error: The span map of `src/main.cn` does not belong to this binary.
  help: Build the workload again with `--release`.
```

An empty table is a second trap: it reads as "no allocations". So a target without a tool prints this and exits with an error status:

```text
text-scan  ts  bun  not measured: no allocation profiler is known for this engine.
```

**Alternatives**

| Alternative | Why not |
| --- | --- |
| Add an estimate of bytes to `--copies` | It would be a guess. The size of a list is not known before a run, and targets differ by a factor of 12 for one copy (2.1). |
| Count in the runtime (`cn_rt`) | It misses what generated code and the target's library allocate, and it changes the program that it measures. |
| Leave it to the native tools | They work today, on generated names and lines. The mapping is the part that only Canoa can do. A first step may be only that: a script that maps a profile. |
| Peak memory only, as today | It says when, not where. |

### 2.8 Tests

| Case | TypeScript (Node) | Rust | Swift | Kotlin |
| --- | --- | --- | --- | --- |
| The program of 2.1 at 1,000 and 2,000 lines | the row of line 6 about doubles | the same | the same | the same |
| A program that only adds numbers | no row in generated code above the start | none | none | none |
| `history.push(state)` of [B-01](B-01-value-and-interop.md#b1-the-problem) | the reason `used-later` at that line | the same | the row stands where the first change happens, not at the push | the same as Rust |
| The same commit, two runs | places equal, order of the first 5 equal | counts equal | counts equal | places equal |
| The sum of all rows against the total of the profiler | equal | equal | equal | equal |

The Swift cell of row 3 is what copy on write should give. If the lab shows something else, this note is wrong there, and the lab wins.

### 2.9 Data needed before funding

A lab in `labs/allocations/`, on one Linux machine, answers with written results:

1. Which tool works on each target with the release flags, and what it costs in run time.
2. The share of allocated bytes that maps to a line of a `.cn` file. Proposed limit to go on: 90% for the program of 2.1 and for `text-scan`.
3. Whether two runs agree, as in 2.8.
4. Whether one real finding came out of it: a place in a workload that nobody had named, with a change that lowers its time or its peak memory.

**Graduation:** items 1 to 3 hold on at least three targets, item 4 holds once, and the runner prints "not measured" for the rest.

### 2.10 Cost and risk

The mapping is small, because the span maps exist. The profilers are the work: four tools, four formats, and each release of a toolchain can break one. **Risk:** readers compare targets by bytes and draw wrong conclusions; rule 2 of 2.2 is there for that. **Risk:** inlined code. A release build moves an allocation into another function, and the line tables decide if the row is right. The lab must check it by hand on ten rows.

## Evidence and limits

| Claim | How it was checked |
| --- | --- |
| The npm way of 1.2, `npm ci`, the changed archive, the first two limits | run in scratch projects with an archive and no network |
| CN5105 for a version, CN5109 for two folders | output of the compiler |
| `0 copies` for the program of 2.1 | output of `canoa check --copies` |
| Times of one deep copy | the README of the ownership lab |
| The other package managers; the output bytes on macOS, Windows and at another path | **not run** |
| The profilers of 2.4 | **not tested**; no allocation number exists in the repository |

## Open questions for the owner

1. Is npm the documented way to share a package, or only a way that happens to work?
2. Where does the root say the place of a package that a dependency needs: in `dependencies` itself, or in a new field?
3. Must `canoa.json` state the version of the language before the first package is shared (1.4, point 3)?
4. Does the report live in the benchmark runner for good, or does a user get it one day?
5. Is a mapping script for native profiles enough as the first step of record 2?
