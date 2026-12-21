# Matrix product 160 x 160

The input is the decimal size `n`, from 0 through 10,000. Two 160 x 160 matrices of small whole `float` values are stored row by row in `float[]`. Each of `n` rounds computes `c = a * b` into a new zeroed array (`i * n + j` indices of type `int`), adds the sum of `c` to the digest and writes one element of `c` (mod 10) back into `a`, so no round can be reused. All values are whole numbers below 2^53, so any order of the sums is exact. The digest is an `int`.

**Compiler gap.** The lab form `a[i * n + k]` makes the frozen compiler copy the whole read-only array `a` at every read (`a.to_vec()` in Rust, `cn_copy_1(a)` in TypeScript), which is quadratic and cannot be measured. `main.cn` stores each index of `a` and `b` in a `const` first (`const ia = row + k` and `a[ia]`), and the copies are gone. The index rule of NUM1 is therefore not what this program measures until the gap is closed. The Rust reference zips rows (no bounds checks), the TypeScript one uses `Float64Array`.

The time and memory budgets (testing §12.3) need a run on a qualified host.
