# Reducer, change in place

The input is the decimal size `n`, from 0 through 10,000,000. The programs build a state of 10,000 records (`id`, `name`, `qty`, `tags`) and apply `n` actions one at a time. An action adds to the `qty` of one record, renames one record or, every 2,000 actions, sets every `qty` to zero. The state changes in place (`&state` in Canoa, `&mut` in Rust, `inout` in Swift). The digest is a rolling checksum of the records plus the total and the version. At `n = 0` the state is built and not changed; the digest is that of the start state, and the harness subtracts the build in its zero runs.

The lab program of `spec/language/values-and-ownership.md`, section 12.3, has the same state and reducer.

The time and memory budgets (testing §12.3) need a run on a qualified host.
