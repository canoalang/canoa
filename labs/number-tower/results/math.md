**Float functions: results whose bits differ from Node, of the cases of each function**

| Function | Cases | Bun | Rust | Swift | Kotlin (JVM) |
| --- | ---: | ---: | ---: | ---: | ---: |
| `f.pow` | 20256 | 1885 | 0 | 0 | 15 |
| `f.exp` | 20000 | 1954 | 1954 | 1954 | 1935 |
| `f.log` | 20000 | 379 | 379 | 379 | 382 |
| `f.sin` | 20000 | 698 | 698 | 698 | 703 |
| `f.sqrt` | 20000 | 0 | 0 | 0 | 0 |
