# Recount: read one field, change another

The input is the decimal size `n`, from 0 through 1,000,000. The state holds 10,000 records and a `total`. Each of `n` rounds adds a small number to the `qty` of one record, then `recount` sets `total` to zero and adds every `qty` to it, so the loop reads `state.items` and writes `state.total` of one root. The digest is a rolling hash of the `total` of each round and the last `total`. The reference must not copy the list in the loop.

The Swift reference sums in a local variable and stores the `total` once, as the exclusivity rules of `inout` ask.

The time and memory budgets (testing §12.3) need a run on a qualified host.
