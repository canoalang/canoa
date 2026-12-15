# Conformance runner modes

The default suite run selects `normal`, `ownership-off` and `facts-conservative`.
Repeat `--mode` to select independent builds; duplicates are removed and report
order is normal, ownership-off, facts-conservative. M1 checks continue to select
`--mode normal`. Case filters and gate lists select the same cases in each mode.

Native projects live under `<work-dir>/<mode>/<target>/`. Normal mode checks both
TypeScript versions, runs the selected Node/Bun engines, and builds both Rust and
Swift variants. Each other mode checks newest TypeScript with Node, stable Rust,
default Swift and Kotlin JVM. Every run compares stdout and its end with the case
goldens. JSON failures include the first mismatch alongside case, target, variant,
mode and TypeScript engine. `--bless` waits for agreement across all selected modes,
variants and engines before writing a case's output and end.

The older `--ownership=off` and `--facts=conservative` flags each select one mode.
Combining them, or mixing them with `--mode`, is a usage error. The hand-made
`--self-test` fixtures exercise normal native builds; compiler modes use suite cases.

M2-04 prepares the five mode configurations and comparison interfaces. Requests
for `probe` or `probe-off` currently fail with status 2: M2-15 must first instrument
lowering on TypeScript and Kotlin. The ordered probe-line and copy-text comparison
functions have negative self-tests, including missing copy goldens; real probe
pairs and normal-build copy reports connect in M2-15. Ordinary runs do not yet
claim either check. See [seed replay](../../tests/random/README.md) for the prepared
random input contract and its current availability.
