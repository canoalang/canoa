# Tests

Run the suite from the product repository root:

```sh
cargo run --release -p canoa_conformance -- --list tests/gates/m1.txt --mode normal
```

The M1 gate lists 13 run cases, including the 1,000-float table, and five check cases.
The complete M1 suite has 20 run cases and nine check cases. Regenerate the float
table with `node ci/float-table.cjs`: it reads the 285 curated lab bit patterns and
expected texts, then adds 715 finite SplitMix64 outputs from seed 1.
A run case lives in `conformance/run/<area>/<name>/`, with `main.cn` or `main.canoa`,
its helper modules and `expected.txt`. `expected.end` names a nonzero exit or trap;
its absence means `exit: 0`. `args.txt` has one argument per line. `engines.txt`
selects `node` and/or `bun`; without it TypeScript runs on Node.

Without its own `canoa.json`, a case uses the case folder as its source folder and
all four targets, with Swift module `Conformance`, Kotlin package `conformance`,
and the Node/JVM platforms. The entry module is discovered from `main.cn` or
`main.canoa`. Each selected case gets a namespace `c0001`, `c0002`, and so on.
The runner compiles one project per target, then runs one process per case and
variant with a ten-second limit. Projects stay in `target/conformance/normal/`.

Both TypeScript versions pinned in `conformance/package-lock.json` check the
same output. Rust builds on 1.98 and stable, Swift builds with default isolation
and MainActor isolation, and Kotlin uses language/API 2.2, JVM21 and `-Werror`.
The Kotlin jars can come from Gradle 9.8.1 or a Kotlin compiler distribution:
pass its library folder with `--kotlin-lib`.

A check case is one file `check/<area>-<name>.cn` (or `.canoa`) or a folder
`check/<area>-<name>/`. End-of-line marks such as `//~ division-gives-float`
name exactly the diagnostics expected on that line. Numeric codes also work.
Unknown marks are errors of the suite. Expectations follow the specification.

`--bless` writes the run case golden output and end only when all configured
runs agree. Review these changes as code. `skip.json` is the only way to skip
a target or expect a failure, using `skip.schema.json`. Gate lists reject xfails.

`--json` selects the JSON report (default `target/conformance/report.json`).
Exit codes are 0 for passing cases, 1 for a failed case and 2 for a suite error.

`--self-test` runs 20 hand-made target programs. It checks that the runner can
distinguish success, output mismatch, traps and timeout on every native variant.
The ignored native unit test runs the same self-test when explicitly requested.

CI definitions are in `.github/workflows/ci.yml`; `ci/gate.sh m1` becomes blocking
when the reviewed gate is added to `gates/met.txt`. Linux/macOS run all targets;
Windows runs TypeScript and Rust. A local Linux run does not verify the other hosts.
