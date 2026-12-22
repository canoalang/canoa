# Matrix product 160 x 160

The input is the decimal size `n`, from 0 through 10,000. Two 160 x 160 matrices of small whole `float` values are stored row by row in `float[]`. Each of `n` rounds computes `c = a * b` into a new zeroed array (`i * n + j` indices of type `int`), adds the sum of `c` to the digest and writes one element of `c` (mod 10) back into `a`, so no round can be reused. All values are whole numbers below 2^53, so any order of the sums is exact. The digest is an `int`.

The program is the `matmul` of `spec/language/numbers-and-text.md`, section 3.3.7, so it measures the index rule of NUM1: each `+` and `*` of an index has the mark `Index` and no range test. Until 2026-12-22 `main.cn` first stored each index in a `const`, because an earlier compiler copied the whole array for `a[i * n + k]`; the compiler no longer does. The Rust reference zips rows (no bounds checks), the TypeScript one uses `Float64Array`.

The time and memory budgets (testing §12.3) need a run on a qualified host.
