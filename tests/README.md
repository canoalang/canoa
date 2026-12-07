# tests

The programs of the conformance suite. `canoa_conformance` runs both kinds of case from the folder
`canoa/` (`cargo run --release -p canoa_conformance -- --help`). The unit tests of each crate live next
to its code.

- `conformance/` (TEST1): `run/<area>/<name>/` holds `main.cn` or `main.canoa` and its helper modules,
  `expected.txt` (standard output, byte for byte), and when needed `expected.end` (`exit: <code>` or
  `trap: <first line>`; the default is `exit: 0`), `args.txt` (one argument on each line), a
  `canoa.json` and `host/<target>/`. Without a `canoa.json`, the runner uses one with the case folder as
  the source folder, the module `main` as the entry, and the four targets (TypeScript on Node, Kotlin on
  the JVM). A case passes when every target gives `expected.txt` and `expected.end`.
- `conformance/skip.json` is the only way to turn a case off on one target; its form is
  `conformance/skip.schema.json`. `unsupported` names the decision that allows it, and the case does not
  run there. `xfail` names an issue; the case runs, its failure is expected, and a pass fails the run.
- `check/` (TEST2): programs that must not compile. A case is one file, `check/<area>/<name>.cn`, or a
  folder, `check/<area>/<name>/`. A mark at the end of a line, `//~ CN2001`, names the code that the line
  must get (several codes after one mark: several diagnostics); no other line may get a diagnostic.

The runner builds each `run` case in its own name space (`c0001`, ...), writes one native project for
each target that holds every case, one runtime copy and one entry that chooses the case by its first
argument, builds each project one time under the settings of TEST3 (Swift two times), and runs each case
as one process with a time limit. The projects are in `target/conformance/<target>/` (`--work-dir`).
`--bless` writes `expected.txt` where every target gives the same output and end; the host writes
`conformance/.canoa-manifest.json` with it, which git ignores. Exit status: 0 when every case passes,
1 when one fails, 2 when the runner cannot run.

`--self-test` builds and runs the hand-made programs of `crates/canoa_conformance/fixtures/` instead of
the cases: 200 copies of two cases on the four targets, with a pass, a failure, a trap and a timeout
that the runner must tell apart, and the time of each target.
