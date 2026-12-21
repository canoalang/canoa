# Module state

The input is the decimal size `n`, from 0 through 100,000,000. A counter and a list of 1,000 numbers live in module state. For each of `n` steps `bump` adds to the counter, `record` adds the counter into the list slot `counter % 1000` and `peek` reads the counter and the slot `counter * 7 % 1000`; a rolling hash takes the value of `peek`. The digest is the hash and the sum of the list. TypeScript and Kotlin use module variables; Rust and Swift pass the state as `&mut` and `inout`, because safe Rust has no mutable module variable and Swift 6 refuses one.

The Kotlin list is a `LongArray`, as in the primitive list of TGT5. The list is read by `values.length` nowhere: on Rust the frozen compiler clones a module list at every `.length`, `.last()` or `.at()`, so the functions read elements by index only.

The time and memory budgets (testing §12.3) need a run on a qualified host.
