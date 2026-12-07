**Text of 1,000,000 doubles: lines that differ from Node, and the time for one value**

| Target | Lines that differ | Time |
| --- | ---: | --- |
| rust | 0 | helper 186 ns standard library `{}` 113 ns (144617902) |
| swift | 0 | helper 292 ns standard library `description` 76 ns (35455916) |
| kotlin | 0 | helper 131 ns standard library `toString` 61 ns (176122095) |
| node | 0 | no helper `String(x)` 76 ns (88040385) |
| bun | 0 | no helper `String(x)` 72 ns (88040385) |
| kotlin-old | 0 | helper 19174 ns standard library `toString` 60 ns (176122095) (path for JDK 18 and older) |
