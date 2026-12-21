# View model built from parts of the state (measured, no budget)

The input is the decimal size `n`, from 0 through 10,000,000. A state holds 10 records, an owner and 10 labels. Each of `n` steps builds a view model from the owner, the labels, the number of records and one record, and reads it. The references borrow (Rust) or share the parts; Canoa copies the labels and the record into the view (C-9). The digest is a rolling hash.

The time and memory budgets (testing §12.3) need a run on a qualified host.
