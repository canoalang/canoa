# Cache hit that returns a part (measured, no budget)

The input is the decimal size `n`, from 0 through 1,000,000. A cache has 20 entries of 20 lines each. Each of `n` lookups asks for one of 24 keys (4 miss), and a hit returns the list of lines of the entry, which the caller reads. The references lend the list (`&[String]` in Rust) or share it. The digest is a hash and the number of hits (C-9).

The time and memory budgets (testing §12.3) need a run on a qualified host.
