# Map: word count and lookups

The input is the decimal size `n`, from 0 through 10,000,000. For each of `n` steps the programs count the word `w<i * 7919 % 127>` in a `Map<string, int>` (a get, then a set) and read the count of another key, `w<i * 31 % 181>`, which is absent for part of the keys. The digest is the number of entries and the sum of the counts that were read. The key strings are built in the loop by every program.

References: `Map`, `HashMap` with `entry`, `Dictionary` with a default, `HashMap.merge`.

The time and memory budgets (testing §12.3) need a run on a qualified host.
