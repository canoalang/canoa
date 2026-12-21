# Derived list: filter then reduce

The input is the decimal size `n`, from 0 through 4,000,000. `n` records (`id`, `qty`) are built. Ten rounds each keep the records with `(qty + round) % 3 == 0` and add up their `id`. The digest is the sum of the ten sums. The references do the filter and the sum in one pass, with no temporary list (loops, and iterators in Rust).

The time and memory budgets (testing §12.3) need a run on a qualified host.
