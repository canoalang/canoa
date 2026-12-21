# `int` scalar loop

The input is the decimal size `n`, from 0 through 100,000,000. The programs fold the numbers 0 through n−1 into a hash with `hash = (hash * 31 + value) % 1000000007`, starting at 7. Every value stays below 2^53, so Canoa `int` never traps and TypeScript is exact. Each step depends on the one before. At zero the digest is `7`. The references use plain 64-bit integers (`Number` in TypeScript) with no checks.

The time and memory budgets (testing §12.3) need a run on a qualified host.
