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

The canonical Canoa program uses the argument reader required by testing §12.1.
Current frontend support for array arguments and optional unwrapping is missing;
integer parsing belongs to M2-17. The runner must report those compiler errors
and collect no candidate timing. Native-reference correctness alone does not
prove generated/native equivalence or meet the 1.1 budget. M2-07, M2-08 and
M2-17 own the remaining compiler dependencies.
