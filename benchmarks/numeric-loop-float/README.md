# Floating-point scalar loop

The input is the decimal size `n`, from 0 through 100,000,000. The programs
construct the same floating values 0 through n−1 and sum them in order. No array,
clock, random seed or external input file is involved. At zero, the loop does no
work and the digest is `0`. The configured size is fixed before any measurements.

The independent digest oracle is n(n−1)/2. Every intermediate value is an integer
below 2^53 at the supported bound, so the floating-point operations are exact.
The native programs print the integral decimal digest; the Canoa float printer
has the same text in this range. This gives `499999500000` at the preflight size
1,000,000 and `4999999950000000` at the configured size 100,000,000.

The canonical program reads its size with `int.parse(args[0])!`. The workspace
tests compile this source for all four targets. With the native toolchains
installed, run the release programs and their handwritten references with

```sh
cargo test -p canoa_conformance floating_references_match_the_independent_exact_digest -- --ignored --nocapture
```

The test checks both programs against the formula at 0, 1, 2, 9, 100, 1,000,000
and 100,000,000 on Node, Bun, Rust, Swift and the JVM. The 1.1 time and memory
budgets require a separate run on a qualified host.
