# Reducer with a history (measured, no budget)

The input is the decimal size `n`, from 0 through 10,000. The immutable reducer of `reducer-immutable`, on a state of 500 records, keeps every old state in a list. The digest is the checksum of the last state, the length of the history and the sums of the versions and totals of the old states. The references share the unchanged records between states (`Rc` in Rust, references in TypeScript and Kotlin, copy on write in Swift); Canoa copies the state when it is pushed (C-10).

The time and memory budgets (testing §12.3) need a run on a qualified host.
