# Text scan

The input is the decimal size `n`, from 0 through 100,000. A text of 3,000 lines `id,user<id>,score` (about 53 kB) is built once. Each of `n` rounds cuts it into lines and each line into three fields, parses the first and the third as numbers and tests the second for the prefix `user1`. The digest is a rolling hash. The Rust reference walks the iterators without a list of fields, and the Swift reference walks the UTF-8 bytes by index, so neither builds a list of fields.

The time and memory budgets (testing §12.3) need a run on a qualified host.
