# Conformance corpus provenance

[The corpus map](../../benchmarks/corpus-map.json) accounts for all 175 programs of
testing §10.3. It records each original path, transitive local helper, source hash,
original output path and hash, destination, milestone, and required oracle. Source
paths are relative to the original `nuclo-specs/nns-poc` checkout; the table's
`test/` paths resolve under `vscode-extension/test/` there.

| Classification | Programs | Oracle for the Canoa port |
| --- | ---: | --- |
| unchanged | 18 | keep the original output |
| respelled | 62 | keep the original output |
| rewritten | 60 | keep the original output, except the six rows explicitly requiring a new golden |
| check | 13 | diagnostic marks |
| parked | 22 | no port in 0.1 |

The map currently finds all 175 original sources and original output files,
including their local helper modules. Two destinations exist, 151 await ports,
and 22 are parked. `present-unverified` describes file availability: it is not an
execution verdict. Each port still needs its feature checks and the native runs
on every required target. The runner's case reports supply that evidence.

Eight Step cells in §10.3 contain golden notes rather than milestone names:
rows 7, 25, 33, 54, 101, 103, 109 and 125. The map retains each cell as `rawStep`.
For these unchanged programs, it derives M2 from §10.4, which assigns all
unchanged cases except e02 to M2, and records that authority explicitly. The
result is 2 M1 programs, 97 additional M2 programs, 38 M3 programs, 16 M5 programs
and 22 parked programs. The M2 corpus gate includes the two M1 programs, for 99.
The specification table itself is unchanged.

Reproduce or verify the map from the repository root:

```sh
python3 -B benchmarks/map_corpus.py --legacy-root /path/to/nuclo-specs/nns-poc
python3 -B benchmarks/map_corpus.py --legacy-root /path/to/nuclo-specs/nns-poc --verify
python3 -B -m unittest discover -s benchmarks -p test_map_corpus.py
```

Missing original sources, helpers and output files are explicit map entries.
An empty output has its own hash and remains distinct from a missing file.
Refreshing a map does not bless a Canoa golden or change a case's classification.
Review the map alongside each port and its source comparison (testing §10.2).
