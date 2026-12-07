**What the plain native operation answers (real runs, no helper)**

| Case | Rust | Swift | Kotlin (JVM) | Node 26 | Bun |
| --- | --- | --- | --- | --- | --- |
| round to nearest of 0.5 | "1" | "1" | "0" Math.round: 1 | "1" | "1" |
| round to nearest of 1.5 | "2" | "2" | "2" Math.round: 2 | "2" | "2" |
| round to nearest of 2.5 | "3" | "3" | "2" Math.round: 3 | "3" | "3" |
| round to nearest of -0.5 | "-1" | "-1" | "0" Math.round: 0 | "0" (it is -0) | "0" (it is -0) |
| round to nearest of -1.5 | "-2" | "-2" | "-2" Math.round: -1 | "-1" | "-1" |
| round to nearest of -2.5 | "-3" | "-3" | "-2" Math.round: -2 | "-2" | "-2" |
| round to nearest of 0.49999999999999994 | "0" | "0" | "0" Math.round: 0 | "0" | "0" |
| float to whole number: 2.9 | 2 | 2 | 2 | Math.trunc: 2, \| 0: 2 | Math.trunc: 2, \| 0: 2 |
| float to whole number: -2.9 | -2 | -2 | -2 | Math.trunc: -2, \| 0: -2 | Math.trunc: -2, \| 0: -2 |
| float to whole number: 10000000000000000000 | 9223372036854775807 | trap | 9223372036854775807 | Math.trunc: 10000000000000000000, \| 0: -1981284352 | Math.trunc: 10000000000000000000, \| 0: -1981284352 |
| float to whole number: -10000000000000000000 | -9223372036854775808 | trap | -9223372036854775808 | Math.trunc: -10000000000000000000, \| 0: 1981284352 | Math.trunc: -10000000000000000000, \| 0: 1981284352 |
| float to whole number: 4294967296.5 | 4294967296 | 4294967296 | 4294967296 | Math.trunc: 4294967296, \| 0: 0 | Math.trunc: 4294967296, \| 0: 0 |
| float to whole number: NaN | 0 | trap | 0 | Math.trunc: NaN, \| 0: 0 | Math.trunc: NaN, \| 0: 0 |
| float to whole number: Infinity | 9223372036854775807 | trap | 9223372036854775807 | Math.trunc: Infinity, \| 0: 0 | Math.trunc: Infinity, \| 0: 0 |
| text of the float 100 | "100" | "100.0" | "100.0" | "100" | "100" |
| text of the float 0.30000000000000004 | "0.30000000000000004" | "0.30000000000000004" | "0.30000000000000004" | "0.30000000000000004" | "0.30000000000000004" |
| text of the float 1e+21 | "1000000000000000000000" | "1e+21" | "1.0E21" | "1e+21" | "1e+21" |
| text of the float 1e-7 | "0.0000001" | "1e-07" | "1.0E-7" | "1e-7" | "1e-7" |
| text of the float 10000000 | "10000000" | "10000000.0" | "1.0E7" | "10000000" | "10000000" |
| text of the float 0.001 | "0.001" | "0.001" | "0.001" | "0.001" | "0.001" |
| text of the float 0.0001 | "0.0001" | "0.0001" | "1.0E-4" | "0.0001" | "0.0001" |
| text of the float 5e-324 | "0.000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000005" | "5e-324" | "4.9E-324" | "5e-324" | "5e-324" |
| text of the float 10000000000000000 | "10000000000000000" | "1e+16" | "1.0E16" | "10000000000000000" | "10000000000000000" |
| text of the float -0 | "-0" | "-0.0" | "-0.0" | "0" | "0" |
| text of the float NaN | "NaN" | "nan" | "NaN" | "NaN" | "NaN" |
| text of the float Infinity | "inf" | "inf" | "Infinity" | "Infinity" | "Infinity" |
| 32-bit `/`: 7, 2 | 3 | 3 | 3 | / gives 3.5 | / gives 3.5 |
| 32-bit `%`: 7, 2 | 1 | 1 | 1 | 1 | 1 |
| 32-bit `/`: -7, 2 | -3 | -3 | -3 | / gives -3.5 | / gives -3.5 |
| 32-bit `%`: -7, 2 | -1 | -1 | -1 | -1 | -1 |
| 32-bit `/`: -2147483648, -1 | trap | trap | -2147483648 | / gives 2147483648 | / gives 2147483648 |
| 32-bit `%`: -2147483648, -1 | trap | trap | 0 | -0 | -0 |
| 32-bit `/`: 7, 0 | trap | trap | trap | / gives Infinity | / gives Infinity |
| 32-bit `%`: 7, 0 | trap | trap | trap | NaN | NaN |
| 32-bit `%`: -4, 2 | 0 | 0 | 0 | -0 | -0 |
| 32-bit `<<`: 1, 31 | -2147483648 | -2147483648 | -2147483648 | -2147483648 | -2147483648 |
| 32-bit `<<`: 1, 32 | 1 | 0 | 1 | 1 | 1 |
| 32-bit `<<`: 1, 33 | 2 | 0 | 2 | 2 | 2 |
| whole number to `f32`: 16777217 | 16777216 | 16777216 | 16777216 | 16777216 (no direct conversion: two roundings) | 16777216 (no direct conversion: two roundings) |
| whole number to `f32`: 2^60 + 2^36 + 1 | 1152921642045800400 | 1152921642045800400 | 1152921642045800400 | 1152921504606847000 (no direct conversion: two roundings) | 1152921504606847000 (no direct conversion: two roundings) |
| power: 1 ** Infinity | "1" | "1" | "NaN" | "NaN" | "NaN" |
| power: -1 ** Infinity | "1" | "1" | "NaN" | "NaN" | "NaN" |
| power: 1 ** NaN | "1" | "1" | "NaN" | "NaN" | "NaN" |
| power: NaN ** 0 | "1" | "1" | "1" | "1" | "1" |
| power: 0 ** 0 | "1" | "1" | "1" | "1" | "1" |
| power: -8 ** 0.3333333333333333 | "NaN" | "NaN" | "NaN" | "NaN" | "NaN" |
| power: 2 ** 0.5 | "1.4142135623730951" | "1.4142135623730951" | "1.4142135623730951" | "1.4142135623730951" | "1.4142135623730951" |
| power: 10 ** -2 | "0.01" | "0.01" | "0.01" | "0.01" | "0.01" |

The native operations of the first rows: Rust `f64::round`, Swift `.rounded()`, Kotlin `kotlin.math.round` (and Java `Math.round`), JavaScript `Math.round`; Rust `as i64`, Swift `Int(x)`, Kotlin `.toLong()`, JavaScript `Math.trunc(x)` and `x | 0`; Rust `{}`, Swift `description`, Kotlin `toString()`, JavaScript `String(x)`.

**Texts where a native parser and the Canoa grammar disagree (real runs)**

| Function | Text | Canoa | Rust `str::parse` | Swift `Int(_:)`, `Double(_:)` | Kotlin `toLongOrNull`, `toDoubleOrNull` | Node `parseInt(s, 10)`, `Number(s)` | Bun |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `int` | `-0` | 0 | 0 | 0 | 0 | -0 | -0 |
| `int` | `+5` | none | 5 | 5 | 5 | 5 | 5 |
| `int` | ` 5` | none | none | none | none | 5 | 5 |
| `int` | `5 ` | none | none | none | none | 5 | 5 |
| `int` | `1_000` | none | none | none | none | 1 | 1 |
| `int` | `0x10` | none | none | none | none | 0 | 0 |
| `int` | `0b11` | none | none | none | none | 0 | 0 |
| `int` | `1e3` | none | none | none | none | 1 | 1 |
| `int` | `1.0` | none | none | none | none | 1 | 1 |
| `int` | `1.` | none | none | none | none | 1 | 1 |
| `int` | `9007199254740992` | none | 9007199254740992 | 9007199254740992 | 9007199254740992 | 9007199254740992 | 9007199254740992 |
| `int` | `-9007199254740992` | none | -9007199254740992 | -9007199254740992 | -9007199254740992 | -9007199254740992 | -9007199254740992 |
| `int` | `99999999999999999999` | none | none | none | none | 100000000000000000000 | 100000000000000000000 |
| `int` | `9223372036854775807` | none | 9223372036854775807 | 9223372036854775807 | 9223372036854775807 | 9223372036854776000 | 9223372036854776000 |
| `int` | `9223372036854775808` | none | none | none | none | 9223372036854776000 | 9223372036854776000 |
| `int` | `-9223372036854775808` | none | -9223372036854775808 | -9223372036854775808 | -9223372036854775808 | -9223372036854776000 | -9223372036854776000 |
| `int` | `12a` | none | none | none | none | 12 | 12 |
| `int` | `\u{663}` | none | none | none | 3 | none | none |
| `int` | `\u{ff11}\u{ff12}` | none | none | none | 12 | none | none |
| `int` | `5-` | none | none | none | none | 5 | 5 |
| `int` | `\t5` | none | none | none | none | 5 | 5 |
| `int` | `1,000` | none | none | none | none | 1 | 1 |
| `float` | `1.` | none | 1 | 1 | 1 | 1 | 1 |
| `float` | `.5` | none | 0.5 | 0.5 | 0.5 | 0.5 | 0.5 |
| `float` | `-.5` | none | -0.5 | -0.5 | -0.5 | -0.5 | -0.5 |
| `float` | `0x1p3` | none | none | 8 | 8 | none | none |
| `float` | `0x10` | none | none | 16 | none | 16 | 16 |
| `float` | `1f` | none | none | none | 1 | none | none |
| `float` | `1d` | none | none | none | 1 | none | none |
| `float` | `1.0f` | none | none | none | 1 | none | none |
| `float` | `NaN` | NaN | NaN | NaN | NaN | none | none |
| `float` | `nan` | none | NaN | NaN | none | none | none |
| `float` | `-NaN` | none | NaN | NaN | NaN | none | none |
| `float` | `+Infinity` | none | Infinity | Infinity | Infinity | Infinity | Infinity |
| `float` | `inf` | none | Infinity | Infinity | none | none | none |
| `float` | `-inf` | none | -Infinity | -Infinity | none | none | none |
| `float` | `infinity` | none | Infinity | Infinity | none | none | none |
| `float` | `INFINITY` | none | Infinity | Infinity | none | none | none |
| `float` | ` 1` | none | none | none | 1 | 1 | 1 |
| `float` | `1 ` | none | none | none | 1 | 1 | 1 |
| `float` | (empty text) | none | none | none | none | 0 | 0 |
| `float` | `+1` | none | 1 | 1 | 1 | 1 | 1 |
| `float` | `\t1` | none | none | none | 1 | 1 | 1 |

66 of the 109 texts get the same answer from every native parser and from the Canoa grammar.
