**Size of each runtime helper: lines of code / bytes of source (comments and blank lines not counted)**

| Helper | Rust | Swift | Kotlin | TypeScript | What it is |
| --- | ---: | ---: | ---: | ---: | --- |
| `trap` | 5 / 83 | 4 / 90 | 2 / 119 | 13 / 345 | the trap functions (never inlined, so the fast path stays small) |
| `int-a` | 48 / 1,137 | 43 / 1,249 | 51 / 1,689 | 50 / 1,858 | design A: `+ - *` with the 53-bit check, `div`, `%`, `**`, float to `int` |
| `int-b` | 13 / 694 |  |  | 26 / 726 | design B: `+ - *` with the 32-bit check, `div` |
| `int-n64` | 9 / 411 |  |  |  | reference: 64-bit overflow check alone |
| `int-32` |  | 15 / 482 | 5 / 222 |  | `div` and `%` of 32-bit values where the target traps or differs (`MIN.div(-1)`) |
| `index` |  |  |  | 22 / 946 | TypeScript: element access with a bounds check |
| `fixed-width` |  |  |  | 34 / 1,302 | TypeScript: `div` and `%` of the fixed-width types |
| `convert` |  |  | 10 / 1,086 | 17 / 1,168 | `T(x)` with a trap and `T.wrap(x)` where the target has no single expression |
| `float-to-int` | 5 / 108 | 5 / 121 | 8 / 283 |  | `Math.round` as ECMAScript rounds (half toward +infinity) |
| `float-pow` | 5 / 137 | 5 / 151 |  |  | `**` on floats: the three cases where C `pow` and ECMAScript differ |
| `float-text` | 74 / 2,673 | 53 / 1,516 | 60 / 2,174 |  | text of a `float` by the ECMAScript rules (NUM5) |
| `float-text-old-jdk` |  |  | 22 / 1,118 |  | Kotlin: shortest digits for a JDK older than 19 (slow path, see the float text table) |
| `parse` | 29 / 1,022 | 32 / 1,332 | 44 / 1,341 | 16 / 886 | `int.parse`, `float.parse` (strict grammar) |
| `string-scalars` | 20 / 661 | 74 / 2,505 | 32 / 1,664 | 55 / 2,206 | `length`, `at`, `slice`, `indexOf` with scalar positions (STR2) |
| `text-writer` |  | 36 / 950 |  |  | Swift: the byte writer of STR4 over `[UInt8]` |
| `text-writer-raw` |  | 54 / 1,276 |  |  | Swift: the byte writer of STR4 over raw memory |
| **total** | **208 / 6,926** | **321 / 9,672** | **234 / 9,696** | **233 / 9,437** | |

**Machine code of the largest helpers (x86-64, `nm -S` on the edge programs), in bytes**

| Helper | Rust | Swift |
| --- | ---: | ---: |
| `float_text` (Rust), `cnFloatText` (Swift) | 2234 | 3038 |
| `parse_float` (Rust), `cnParseFloat` (Swift) | 384 | 1343 |
| `parse_int` (Rust), `cnParseInt` (Swift) | 401 | 1067 |
