# Deterministic random replay

`canoa_conformance --random tests/random/seeds.txt` selects the ordered seeds 1–200.
`--random-search <first> <count>` selects a nonempty consecutive range of unsigned
64-bit seeds; a range that would wrap is a usage error. Replay cannot combine with
case filters, gate lists, explicit modes, blessing, or the native runner self-test.

M2-04 prepares this input contract. Requests currently end with status 2 and name
the unavailable generator, after validating the seed input. They do not report a
passing random test. M2-15 connects the bounded SplitMix64 generator and real
comparisons; its asynchronous forms depend on M5-04.

The generator must derive identical source from one seed and write it to
`target/conformance/random/<seed>/main.cn`. The two native builds use
`target/conformance/random-normal/<target>/` and
`target/conformance/random-ownership-off/<target>/`, one variant per target.
All eight runs must agree on stdout and end with `exit: 0`. Preserve a failing seed
and its source for replay; add the seed to this list with the regression fix.
See testing §8.3 for the complete generator limits and nightly search contract.
