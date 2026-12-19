# `i32` scalar loop

The input is the decimal size `n`, from 0 through 100,000,000. The programs fold the
`i32` values 0 through n−1 into an FNV-1a style hash: an exclusive or, a
multiplication that wraps, and an addition. Each step depends on the one before
it, so no compiler replaces the loop with a formula. No array, clock, random seed
or external input file is involved. At zero the loop does no work and the digest
is the start value `-2128831035`. The configured size is fixed before any
measurements.

The oracle of the workspace tests computes the same fold with exact integers and
reduces it to 32 bits after each step. Run the release programs and their
handwritten references with

```sh
cargo test -p canoa_conformance numeric_references_match_the_independent_exact_digest -- --ignored --nocapture
```

The 1.1 time and memory budgets require a separate run on a qualified host.
