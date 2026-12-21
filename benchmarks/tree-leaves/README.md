# Tree leaves

The input is the decimal size `n`, from 0 through 4,000,000. A balanced binary tree with `n` leaves (the numbers 0 through n−1) is built. Five rounds walk it and store only the leaves in a list; the digest is the number of leaves and a rolling hash of them. The walk reads the tree and must not copy a subtree. At `n = 0` there is no tree and the digest is `0 0`.

The time and memory budgets (testing §12.3) need a run on a qualified host.
