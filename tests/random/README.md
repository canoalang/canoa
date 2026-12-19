# Random programs

`canoa_conformance --random tests/random/seeds.txt` runs the program of each seed (testing, section 8.3). Each
program runs on the four targets, with the ownership pass and without it, and the eight runs must give the same
output and end with `exit: 0`. There is no golden file. `--random-search <first> <count>` runs a range of seeds. Neither
combines with case filters, gate lists, modes or blessing.

One seed always gives the same text (`crates/canoa_conformance/src/random/program.rs`). The runner writes it to
`target/conformance/random/<seed>/main.cn`, and the native projects to `target/conformance/random-<mode>/<target>/`.

The list starts with the seeds 1 to 200, and CI runs it on every change. `.github/workflows/nightly.yml` runs 10,000 new
seeds each night. A change of the generator changes every program, so a seed in this list does not keep an old
failure: the fix of a failure comes with a run case of its own, made from the shortest program that fails.
